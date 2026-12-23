//! Outline (bookmarks), links within the document, and destinations.

use super::strings::{decode_text_lines, decode_text_string, pdf_date};
use crate::gotor::{FileSpec, RemoteDest};
use crate::layers::{LayerId, OcgStateOp, SetOcgStateAction};
use crate::outline::{LinkTarget, OutlineItem, PageAnnot, PageLink};
use hayro_interpret::OcgVisibility;
use hayro_interpret::util::TransformExt;
use hayro_interpret::hayro_syntax::{Pdf, xref::XRef};
use hayro_interpret::hayro_syntax::object::{Array, Dict, MaybeRef, Name, Object, ObjectIdentifier, ObjRef, RawObject, String as PdfString};
use std::collections::{HashMap, HashSet};

const MAX_ITEMS: usize = 20_000;
/// A `/JS` string or stream read for a link or widget action: past this, the action is not run.
const MAX_JS_BYTES: usize = 256 * 1024;

// Optional heading hints must not pay for a full outline or its actions.
// Bound lookup work separately from the titles we keep. A large /Kids or
// /Names array can be perfectly ordinary, even for one requested page.
struct Hints<'a> {
    xref: &'a XRef,
    cancel: &'a crate::CancelToken,
    left: std::cell::Cell<usize>,
    title_bytes: usize,
    titles: HashMap<ObjRef, Option<RawObject<'a>>>,
}

impl<'a> Hints<'a> {
    fn spend(&self, bytes: usize) -> bool {
        // Bound the size of a single dictionary index as well as the pass.
        self.left.set(if bytes > 256 * 1024 { 0 } else { self.left.get().saturating_sub(bytes) });
        self.left.get() != 0 && !self.cancel.is_cancelled()
    }

    // Charge work even for an empty entry, a cached node or an absent field.
    fn visit(&self) -> bool {
        self.spend(64)
    }

    fn title(&mut self, item: &Dict<'a>) -> Option<PdfString<'a>> {
        // Scan a shared indirect string once, including an oversized one.
        // Charge every copy before unescaping, decrypting or converting to
        // UTF-8 (at most three bytes per input byte).
        let raw = if let Some(id) = item.get_ref(b"Title") {
            self.titles.entry(id).or_insert_with(|| item.get(b"Title")).as_ref()?.clone()
        } else {
            item.get::<RawObject<'_>>(b"Title")?
        };
        if raw.encoded_len() > 4096 {
            return None;
        }
        self.title_bytes = self.title_bytes.saturating_sub(raw.encoded_len());
        if self.title_bytes == 0 {
            self.left.set(0);
            return None;
        }
        raw.parse()
    }
}

// Dictionaries, array elements and indirect objects all accept the same borrowed
// value. The full outline and links still read their requested type directly.
macro_rules! lookup {
    ($hints:expr, $src:expr, $op:ident::<$ty:ty>($($key:expr)?)) => {
        match &$hints {
            Some(h) if h.visit() => $src.$op::<RawObject<'_>>($($key)?)
                .filter(|raw| h.spend(raw.encoded_len()))
                .and_then(|raw| raw.parse::<$ty>()),
            Some(_) => None,
            None => $src.$op::<$ty>($($key)?),
        }
    };
}

struct Ctx<'a> {
    hints: Option<Hints<'a>>,
    pdf: &'a Pdf,
    xref: &'a XRef,
    root: Dict<'a>,
    pages: &'a PageRefs,
    /// Pages found from their own objects (`page_index`), before every page's is known.
    found: std::cell::RefCell<HashMap<ObjRef, Option<usize>>>,
    seen: HashSet<ObjRef>,
    count: usize,
    /// Name tree nodes read this pass.
    nodes: std::cell::RefCell<HashMap<ObjRef, std::rc::Rc<Node<'a>>>>,
}

/// Each page's object and number, for resolving destinations, kept with the document: every
/// page's once something needs them all (the outline), or once finding pages one at a time has
/// read as many page tree entries as there are pages. A link's page is counted from its siblings,
/// so a pass over the links of PostgreSQL's manual (3,120 pages under one node) read that node's
/// kids for each link's target: a third of reading its pages for an export.
#[derive(Default)]
pub(crate) struct PageRefs {
    all: std::sync::OnceLock<HashMap<ObjRef, usize>>,
    /// Page tree entries read so far finding pages one at a time.
    read: std::sync::atomic::AtomicUsize,
}

impl PageRefs {
    /// Every page's object and number, read the first time.
    fn all(&self, pdf: &Pdf) -> &HashMap<ObjRef, usize> {
        self.all.get_or_init(|| pdf.pages().iter().enumerate().filter_map(|(i, p)| p.raw().obj_id().map(|id| (ObjRef::from(id), i))).collect())
    }

    /// The number of the page whose object is `r`.
    fn find(&self, pdf: &Pdf, r: ObjRef) -> Option<usize> {
        use std::sync::atomic::Ordering::Relaxed;
        if self.all.get().is_none() && self.read.load(Relaxed) <= pdf.pages().len() {
            let mut read = 0;
            let found = page_index(pdf, r, &mut read, None);
            self.read.fetch_add(read, Relaxed);
            if found.is_some() {
                return found;
            }
        }
        self.all(pdf).get(&r).copied()
    }
}

/// The number of the page whose object is `r`, read up its tree: the pages under each earlier kid
/// of each node above it (`/Count`, or 1 for a page). Checked against the page found at that number
/// (a tree whose counts lie gives None, and `PageRefs::find` reads every page instead). A link's target
/// costs a few nodes, not the whole tree (the Arm manual's 17,150 pages took 130 ms: its first page
/// of contents waited on them). `read` counts the entries read.
fn page_index(pdf: &Pdf, r: ObjRef, read: &mut usize, optional: Option<&Ctx<'_>>) -> Option<usize> {
    let hints = optional.and_then(|ctx| ctx.hints.as_ref());
    let xref = hints.as_ref().map_or(pdf.xref(), |h| h.xref);
    let (mut child, mut dict, mut index) = (r, lookup!(hints, xref, get::<Dict<'_>>(r.into()))?, 0usize);
    if hints.is_some() && lookup!(hints, dict, get::<Name<'_>>(b"Type"))?.as_str() != "Page" {
        return None;
    }
    for _ in 0..64 {
        let Some(up) = dict.get_ref(b"Parent") else {
            // A normal page lookup can index every object stream. For hints
            // check the chain against the catalog without touching that cache.
            if let Some(ctx) = optional {
                return (child == ctx.root.get_ref(b"Pages")? && index < pdf.pages().len()).then_some(index);
            }
            let id = pdf.pages().get(index)?.raw().obj_id();
            return (id.map(ObjRef::from) == Some(r)).then_some(index);
        };
        let parent = lookup!(hints, xref, get::<Dict<'_>>(up.into()))?;
        let mut kids = lookup!(hints, parent, get::<Array<'_>>(b"Kids"))?.raw_iter();
        loop {
            if hints.is_some_and(|h| !h.visit()) {
                return None;
            }
            *read += 1;
            let size = match kids.next()? {
                MaybeRef::Ref(k) if k == child => break,
                MaybeRef::Ref(k) => lookup!(hints, xref, get::<Dict<'_>>(k.into())).map(|d| pages_under(&d, hints)),
                MaybeRef::NotRef(Object::Dict(d)) => Some(pages_under(&d, hints)),
                MaybeRef::NotRef(_) => Some(0),
            };
            index = index.checked_add(size?)?;
        }
        (child, dict) = (up, parent);
    }
    None
}

/// How many pages a page-tree node holds: its `/Count`, or 1 for a page.
fn pages_under(d: &Dict<'_>, hints: Option<&Hints<'_>>) -> usize {
    match lookup!(hints, d, get::<Name<'_>>(b"Type")).as_ref().map(|n| n.as_str()) {
        Some("Pages") => lookup!(hints, d, get::<i64>(b"Count")).map_or(0, |c| c.max(0) as usize),
        _ => 1,
    }
}

fn context<'a>(pdf: &'a Pdf, pages: &'a PageRefs, hints: Option<Hints<'a>>) -> Option<Ctx<'a>> {
    let xref = hints.as_ref().map_or(pdf.xref(), |h| h.xref);
    let root = lookup!(hints, xref, get::<Dict<'_>>(xref.root_id()))?;
    Some(Ctx { pdf, xref, root, pages, hints, found: Default::default(), seen: HashSet::new(), count: 0, nodes: Default::default() })
}

impl Ctx<'_> {
    /// The number of the page whose object is `r`.
    fn page_of(&self, r: ObjRef) -> Option<usize> {
        *self.found.borrow_mut().entry(r).or_insert_with(|| match &self.hints {
            // Never start the full page walk or count this work towards one.
            Some(_) => page_index(self.pdf, r, &mut 0, Some(self)),
            None => self.pages.find(self.pdf, r),
        })
    }
}

pub(crate) fn read(pdf: &Pdf, pages: &PageRefs) -> Vec<OutlineItem> {
    // An outline names pages all over the document.
    pages.all(pdf);
    let Some(mut ctx) = context(pdf, pages, None) else { return Vec::new() };
    let Some(outlines) = ctx.root.get::<Dict<'_>>(b"Outlines") else { return Vec::new() };
    children(&mut ctx, &outlines, 0)
}

pub(crate) fn hints(pdf: &Pdf, pages: &PageRefs, cancel: &crate::CancelToken) -> Vec<OutlineItem> {
    // Even a single short title can live in a large compressed object stream.
    pdf.xref().with_outline_hints(|xref| {
        let hints = Hints {
            xref,
            cancel,
            left: std::cell::Cell::new(4 * 1024 * 1024),
            title_bytes: 1024 * 1024,
            titles: HashMap::new(),
        };
        let Some(mut ctx) = context(pdf, pages, Some(hints)) else { return Vec::new() };
        let Some(outlines) = lookup!(ctx.hints, ctx.root, get::<Dict<'_>>(b"Outlines")) else { return Vec::new() };
        let items = children(&mut ctx, &outlines, 0);
        // A partial tree might mistake its first section for the document title.
        if ctx.hints.is_some_and(|h| h.left.get() == 0) { Vec::new() } else { items }
    }).unwrap_or_default()
}

/// Whether page `page` has annotations other than links, form fields and popups.
pub(crate) fn has_markup(pdf: &Pdf, page: usize) -> bool {
    let Some(p) = pdf.pages().get(page) else { return false };
    let Some(annots) = p.raw().get::<Array<'_>>(b"Annots") else { return false };
    annots.iter::<Dict<'_>>().take(MAX_ITEMS).any(|a| {
        a.get::<Name<'_>>(b"Subtype").is_some_and(|s| !matches!(s.as_str(), "Link" | "Widget" | "Popup") && !crate::media::is_media_subtype(s.as_str()))
    })
}

/// Page `page`'s annotations a click could pick, bottom to top, in page space.
pub(crate) fn annots(pdf: &Pdf, page: usize, vis: &OcgVisibility) -> Vec<PageAnnot> {
    let Some(p) = pdf.pages().get(page) else { return Vec::new() };
    let Some(list) = p.raw().get::<Array<'_>>(b"Annots") else { return Vec::new() };
    let tr = p.initial_transform(true).to_kurbo();
    let bounds = |pts: &[(f64, f64)]| {
        let pts: Vec<kurbo::Point> = pts.iter().map(|&(x, y)| tr * kurbo::Point::new(x, y)).collect();
        let (xs, ys) = (pts.iter().map(|p| p.x as f32), pts.iter().map(|p| p.y as f32));
        [xs.clone().fold(f32::MAX, f32::min), ys.clone().fold(f32::MAX, f32::min), xs.fold(f32::MIN, f32::max), ys.fold(f32::MIN, f32::max)]
    };
    // Every entry counts for its place, whatever it is: the editor's list is the same array.
    let items: Vec<(usize, Option<ObjRef>, Dict<'_>)> = list
        .raw_iter()
        .take(MAX_ITEMS)
        .enumerate()
        .filter_map(|(index, item)| match item {
            MaybeRef::Ref(r) => pdf.xref().get::<Dict<'_>>(r.into()).map(|d| (index, Some(r), d)),
            MaybeRef::NotRef(Object::Dict(d)) => Some((index, None, d)),
            MaybeRef::NotRef(_) => None,
        })
        // A mark whose optional content is off draws nothing, so there is nothing to pick (its
        // true place in `/Annots` is kept: `index` counts every entry).
        .filter(|(_, _, annot)| shown_by_layers(annot, vis))
        .collect();
    // A reply names what it answers by object: its place in this list.
    let places: HashMap<ObjRef, usize> = items.iter().filter_map(|(i, r, _)| r.map(|r| (r, *i))).collect();
    let mut out = Vec::new();
    for (index, _, a) in items {
        let Some(subtype) = a.get::<Name<'_>>(b"Subtype").map(|s| s.as_str().to_string()) else { continue };
        let reply_to = a.get_ref(b"IRT").and_then(|r| places.get(&r).copied()).filter(|&i| i != index);
        // Hidden (annotation flag 2) draws nothing and takes no clicks; a reply is listed with what
        // it answers all the same (a review state is always hidden).
        if matches!(subtype.as_str(), "Link" | "Widget" | "Popup") || crate::media::is_media_subtype(&subtype) || (reply_to.is_none() && a.get::<i64>(b"F").is_some_and(|f| f & 2 != 0)) {
            continue;
        }
        let Some(r) = a.get::<Array<'_>>(b"Rect").map(|r| r.iter::<f64>().collect::<Vec<_>>()).filter(|r| r.len() == 4) else { continue };
        let rect = bounds(&[(r[0], r[1]), (r[2], r[1]), (r[0], r[3]), (r[2], r[3])]);
        let text = |k: &[u8]| a.get::<PdfString<'_>>(k).map(|s| decode_text_lines(s.as_bytes())).filter(|s| !s.is_empty());
        let color = a.get::<Array<'_>>(b"C").map(|c| c.iter::<f32>().map(|v| v.clamp(0.0, 1.0)).collect::<Vec<_>>()).and_then(|c| match c[..] {
            [g] => Some([g; 3]),
            [r, g, b] => Some([r, g, b]),
            [c, m, y, k] => Some([(1.0 - c) * (1.0 - k), (1.0 - m) * (1.0 - k), (1.0 - y) * (1.0 - k)]),
            _ => None,
        });
        let mut annot = PageAnnot {
            subtype,
            index,
            rect,
            lines: Vec::new(),
            // A stamp placed by the editor (reader-ops' edit/stamps.rs, its /ReaderStamp): its words
            // are for screen readers, not a comment on it (in /Contents when placed before they
            // went to /Subj).
            contents: text(b"Contents").filter(|_| a.get::<Dict<'_>>(b"ReaderStamp").is_none()),
            author: text(b"T"),
            modified: a.get::<PdfString<'_>>(b"M").and_then(|s| pdf_date(s.as_bytes())),
            color,
            reply_to,
            state: text(b"State"),
        };
        if annot.text_mark() {
            let q: Vec<f64> = a.get::<Array<'_>>(b"QuadPoints").map(|q| q.iter::<f64>().collect()).unwrap_or_default();
            annot.lines = q.as_chunks::<8>().0.iter().map(|c| bounds(&[(c[0], c[1]), (c[2], c[3]), (c[4], c[5]), (c[6], c[7])])).collect();
        }
        out.push(annot);
    }
    out
}

/// How many form fields' boxes (widget annotations) page `page` has.
pub(crate) fn form_fields(pdf: &Pdf, page: usize) -> usize {
    let Some(p) = pdf.pages().get(page) else { return 0 };
    let Some(annots) = p.raw().get::<Array<'_>>(b"Annots") else { return 0 };
    annots.iter::<Dict<'_>>().take(MAX_ITEMS).filter(|a| a.get::<Name<'_>>(b"Subtype").is_some_and(|s| s.as_str() == "Widget")).count()
}

/// Page `page`'s links to places in the document and to URIs.
pub(crate) fn links(pdf: &Pdf, page: usize, pages: &PageRefs, vis: &OcgVisibility) -> Vec<PageLink> {
    let Some(p) = pdf.pages().get(page) else { return Vec::new() };
    let Some(annots) = p.raw().get::<Array<'_>>(b"Annots") else { return Vec::new() };
    let Some(ctx) = context(pdf, pages, None) else { return Vec::new() };
    let tr = p.initial_transform(true).to_kurbo();
    let mut out = Vec::new();
    for a in annots.iter::<Dict<'_>>().take(MAX_ITEMS) {
        if a.get::<Name<'_>>(b"Subtype").is_none_or(|s| s.as_str() != "Link") || !shown_by_layers(&a, vis) {
            continue;
        }
        let action = a.get::<Dict<'_>>(b"A");
        // A link can carry a media action (a rendition on a text link, the media9 button's
        // RichMediaExecute behind a skipped script): a media target when it isn't navigation.
        let owner = a.obj_id().map(|id| crate::media::ObjId::new(id.obj_number, id.gen_number.max(0) as u16));
        let media = crate::media::rendition::activation(pdf, &a, owner, &crate::media::rendition::Capabilities::default());
        // The action's own target (URI, GoTo, GoToR, Named, JavaScript), then what it chains to.
        // A media action is reported only when the link has no navigation target of its own.
        let mut decoded = Vec::new();
        if let Some(act) = &action {
            decode_chain(&ctx, act, &mut decoded);
        }
        let own = decoded.first().cloned();
        let mut next = if decoded.len() > 1 { decoded[1..].to_vec() } else { Vec::new() };
        // A 3D view, navigation action, media action, /Dest, or fallback /Next target.
        let target = match (go_to_3d_view(&ctx, &a), own, media, destination(&ctx, &a, action.as_ref())) {
            (Some(view), _, _, _) => view,
            (None, Some(target), _, _) => target,
            (None, None, Some(action), _) => LinkTarget::Media(Box::new(action)),
            (None, None, None, Some((Some(page), top))) => LinkTarget::Page { page, top },
            (None, None, None, _) if !next.is_empty() => next.remove(0),
            _ => continue,
        };
        let Some(r) = a.get::<Array<'_>>(b"Rect").map(|r| r.iter::<f64>().collect::<Vec<_>>()).filter(|r| r.len() == 4) else { continue };
        let pts = [(r[0], r[1]), (r[2], r[1]), (r[0], r[3]), (r[2], r[3])].map(|(x, y)| tr * kurbo::Point::new(x, y));
        let (xs, ys) = (pts.map(|p| p.x as f32), pts.map(|p| p.y as f32));
        let rect = [xs.iter().copied().fold(f32::MAX, f32::min), ys.iter().copied().fold(f32::MAX, f32::min), xs.iter().copied().fold(f32::MIN, f32::max), ys.iter().copied().fold(f32::MIN, f32::max)];
        out.push(PageLink { rect, target, next });
    }
    out
}


/// The actions a form widget (a `/Subtype /Widget` annotation) carries: its `/A`, else its
/// `/AA /U`, then each `/Next` target in order, then a media action it names. A push button with
/// no script still acts through these (`SetOCGState`, `Sound`, `Named`, `GoTo`, `URI`, …).
pub(crate) fn widget_actions(pdf: &Pdf, page: usize, annot_obj: u32, pages: &PageRefs, vis: &OcgVisibility) -> Vec<LinkTarget> {
    let Some(p) = pdf.pages().get(page) else { return Vec::new() };
    let Some(annots) = p.raw().get::<Array<'_>>(b"Annots") else { return Vec::new() };
    let Some(ctx) = context(pdf, pages, None) else { return Vec::new() };
    for a in annots.iter::<Dict<'_>>().take(MAX_ITEMS) {
        if a.obj_id().map(|id| id.obj_number) != Some(annot_obj) {
            continue;
        }
        if a.get::<Name<'_>>(b"Subtype").is_none_or(|s| s.as_str() != "Widget") || !shown_by_layers(&a, vis) {
            return Vec::new();
        }
        let action = a.get::<Dict<'_>>(b"A").or_else(|| a.get::<Dict<'_>>(b"AA").and_then(|aa| aa.get::<Dict<'_>>(b"U")));
        let mut out = Vec::new();
        if let Some(action) = action {
            decode_chain(&ctx, &action, &mut out);
            if let Some(view) = go_to_3d_view_action(&ctx, &action) {
                out.push(view);
            }
        }
        // A media action anywhere in `/A` or `/Next` (a rendition, sound, movie or
        // RichMediaExecute) is data for the media player, never run here.
        let owner = a.obj_id().map(|id| crate::media::ObjId::new(id.obj_number, id.gen_number.max(0) as u16));
        if let Some(action) = crate::media::rendition::activation(pdf, &a, owner, &crate::media::rendition::Capabilities::default()) {
            out.push(LinkTarget::Media(Box::new(action)));
        }
        return out;
    }
    Vec::new()
}
/// A named destination in this document (`/Names /Dests`, then the catalog's `/Dests`) as a page
/// and the top in page space.
pub(crate) fn resolve_named(pdf: &Pdf, name: &str, pages: &PageRefs) -> Option<(usize, Option<f32>)> {
    let ctx = context(pdf, pages, None)?;
    let dest = named(&ctx, name.as_bytes())?;
    let (page, top) = resolve(&ctx, dest, 0)?;
    page.map(|page| (page, top))
}

/// Resolve a `/GoToR` destination against this document: named destinations via `resolve_named`,
/// explicit 0-based pages clamped to the page count with user-space `top` transformed to page space.
pub(crate) fn resolve_remote(pdf: &Pdf, dest: &RemoteDest, pages: &PageRefs) -> Option<(usize, Option<f32>)> {
    match dest {
        RemoteDest::Named(name) => resolve_named(pdf, name, pages),
        RemoteDest::Explicit { page, top } => {
            let n = pdf.pages().len();
            if n == 0 {
                return None;
            }
            let p = (*page).min(n - 1);
            let page_top = top.and_then(|t| {
                let page_obj = pdf.pages().get(p)?;
                let tr = page_obj.initial_transform(true).to_kurbo();
                let pt = tr * kurbo::Point::new(0.0, f64::from(t));
                Some(pt.y.max(0.0) as f32)
            });
            Some((p, page_top))
        }
    }
}

/// The target of one action dictionary, decoded as data. Media and 3D views are handled
/// elsewhere; this is the navigation or script a link or widget can mean.
fn action_target(ctx: &Ctx<'_>, action: &Dict<'_>) -> Option<LinkTarget> {
    match action.get::<Name<'_>>(b"S")?.as_str() {
        "URI" => action.get::<PdfString<'_>>(b"URI").map(|u| LinkTarget::Uri(String::from_utf8_lossy(u.as_bytes()).into_owned())),
        "GoTo" => match resolve(ctx, action.get::<Object<'_>>(b"D")?, 0)? {
            (Some(page), top) => Some(LinkTarget::Page { page, top }),
            _ => None,
        },
        "GoToR" => Some(goto_r(action)),
        "Named" => action.get::<Name<'_>>(b"N").map(|n| LinkTarget::Named(crate::action::NamedAction::from_pdf_name(n.as_str()))),
        "SetOCGState" => ocg_state(action).map(LinkTarget::SetOcgState),
        "JavaScript" => javascript(action).map(LinkTarget::JavaScript),
        "SubmitForm" => Some(LinkTarget::SubmitForm {
            url: action.get::<Object<'_>>(b"F").and_then(file_text).unwrap_or_default(),
            fields: submit_fields(ctx, action),
            flags: action.get::<i64>(b"Flags").unwrap_or(0).clamp(0, u32::MAX as i64) as u32,
        }),
        "Launch" => launch_target(action).map(|target| LinkTarget::Launch { target }),
        _ => None,
    }
}

/// A `/JS` string or stream: UTF-16BE/LE and UTF-8 BOMs honoured, else PDFDocEncoding or UTF-8,
/// bounded so a bomb costs no more than the bound.
fn javascript(action: &Dict<'_>) -> Option<String> {
    match action.get::<Object<'_>>(b"JS")? {
        Object::String(s) => {
            let bytes = s.as_bytes();
            Some(crate::decode_js_bytes(&bytes[..bytes.len().min(MAX_JS_BYTES)]))
        }
        Object::Name(n) => Some(String::from_utf8_lossy(n.as_ref()).into_owned()),
        Object::Stream(s) => {
            let data = hayro_interpret::hayro_syntax::with_max_decoded_len(MAX_JS_BYTES, || s.decoded_data().ok().map(|d| d.into_owned()))?;
            Some(crate::decode_js_bytes(&data))
        }
        _ => None,
    }
}

/// A string or file-spec dictionary's text: its /UF, then /F.
fn file_text(object: Object<'_>) -> Option<String> {
    match object {
        Object::String(s) => Some(decode_text_string(s.as_bytes())),
        Object::Dict(d) => d.get::<PdfString<'_>>(b"UF").or_else(|| d.get::<PdfString<'_>>(b"F")).map(|s| decode_text_string(s.as_bytes())),
        _ => None,
    }
}

/// A SubmitForm action's /Fields: strings as written, and field references resolved to /T.
fn submit_fields(ctx: &Ctx<'_>, action: &Dict<'_>) -> Vec<String> {
    let Some(fields) = action.get::<Array<'_>>(b"Fields") else { return Vec::new() };
    let text = |s: &PdfString<'_>| decode_text_string(s.as_bytes());
    let mut out = Vec::new();
    for item in fields.raw_iter().take(1024) {
        let name = match item {
            MaybeRef::NotRef(Object::String(s)) => Some(text(&s)),
            MaybeRef::NotRef(Object::Dict(d)) => d.get::<PdfString<'_>>(b"T").map(|s| text(&s)),
            MaybeRef::Ref(r) => ctx.pdf.xref().get::<Dict<'_>>(r.into()).and_then(|d| d.get::<PdfString<'_>>(b"T")).map(|s| text(&s)),
            _ => None,
        };
        if let Some(name) = name.filter(|n| !n.is_empty()) {
            out.push(name);
        }
    }
    out
}

/// A Launch action's target: its /F, or the /F of its /Win.
fn launch_target(action: &Dict<'_>) -> Option<String> {
    action
        .get::<Object<'_>>(b"F")
        .and_then(file_text)
        .or_else(|| action.get::<Dict<'_>>(b"Win").and_then(|w| w.get::<Object<'_>>(b"F")).and_then(file_text))
        .filter(|target| !target.is_empty())
}

/// One action dictionary's own target, then its `/Next` chain, in order: what a link or a
/// widget's `/A` (else `/AA /U`) means.
fn decode_chain(ctx: &Ctx<'_>, action: &Dict<'_>, out: &mut Vec<LinkTarget>) {
    if let Some(target) = action_target(ctx, action) {
        out.push(target);
    }
    next_chain(ctx, action, out);
}

/// `/S /SetOCGState`: its `/State` array is a flat sequence of operation names (`/ON`, `/OFF`,
/// `/Toggle`) each followed by indirect OCG references until the next name (ISO 32000-2 §12.6.4.13).
/// `/PreserveRB` defaults to `true` when absent.
fn ocg_state(action: &Dict<'_>) -> Option<SetOcgStateAction> {
    let state = action.get::<Array<'_>>(b"State")?;
    let preserve_rb = action.get::<bool>(b"PreserveRB").unwrap_or(true);
    let mut ops: Vec<OcgStateOp> = Vec::new();
    let mut mode: Option<fn(Vec<LayerId>) -> OcgStateOp> = None;
    let mut pending: Vec<LayerId> = Vec::new();
    let flush = |mode: Option<fn(Vec<LayerId>) -> OcgStateOp>, pending: &mut Vec<LayerId>, ops: &mut Vec<OcgStateOp>| {
        if let Some(op) = mode && !pending.is_empty() {
            ops.push(op(std::mem::take(pending)));
        } else {
            pending.clear();
        }
    };
    let mut resolved = state.flex_iter();
    for item in state.raw_iter() {
        // Advance `resolved` on every element so it stays in lockstep with `raw_iter`.
        let value = resolved.next::<Object<'_>>();
        match (&item, &value) {
            (_, Some(Object::Name(name))) => {
                flush(mode, &mut pending, &mut ops);
                mode = match name.as_ref() {
                    b"ON" => Some(OcgStateOp::On),
                    b"OFF" => Some(OcgStateOp::Off),
                    b"Toggle" => Some(OcgStateOp::Toggle),
                    _ => None,
                };
            }
            // Tolerate a nested array of OCG refs if a writer wrapped them, while preserving order.
            (_, Some(Object::Array(ids))) => {
                if mode.is_some() {
                    for sub in ids.raw_iter() {
                        if let Some(r) = sub.as_obj_ref() {
                            pending.push(LayerId::from(ObjectIdentifier::from(r)));
                        }
                    }
                }
            }
            (MaybeRef::Ref(r), _) if mode.is_some() => {
                pending.push(LayerId::from(ObjectIdentifier::from(*r)));
            }
            _ => {}
        }
    }
    flush(mode, &mut pending, &mut ops);
    (!ops.is_empty()).then_some(SetOcgStateAction { ops, preserve_rb })
}

/// Whether an annotation's or link's `/OC` shows it: the same test the interpreter applies to
/// marked content.
fn shown_by_layers(annot: &Dict<'_>, vis: &OcgVisibility) -> bool {
    annot.get::<Dict<'_>>(b"OC").is_none_or(|oc| vis.evaluate_oc_dict(&oc, annot.get_ref(b"OC").map(ObjectIdentifier::from)))
}

/// `/S /GoToR`: the file specification, the destination as the other document wrote it (its page
/// is not checked against this document's count), and `/NewWindow`.
fn goto_r(action: &Dict<'_>) -> LinkTarget {
    let file = action.get::<Object<'_>>(b"F").map(file_spec).unwrap_or_default();
    let dest = action.get::<Object<'_>>(b"D").and_then(|d| remote_dest(d, 0));
    LinkTarget::GoToR { file, dest, new_window: action.get::<bool>(b"NewWindow") }
}

fn file_spec(spec: Object<'_>) -> FileSpec {
    match spec {
        Object::String(s) => FileSpec::from_plain(decode_text_string(s.as_bytes())),
        Object::Dict(d) => {
            let text = |key: &[u8]| d.get::<PdfString<'_>>(key).map(|s| decode_text_string(s.as_bytes()));
            FileSpec {
                unicode: text(b"UF"),
                platform: text(b"F"),
                unix: text(b"Unix"),
                mac: text(b"Mac"),
                dos: text(b"DOS"),
                system: d.get::<Name<'_>>(b"FS").map(|n| n.as_str().to_string()),
            }
        }
        _ => FileSpec::default(),
    }
}

/// A `/D` in a `/GoToR`: an explicit destination in *that* file (a 0-based page and, for the
/// fits that name one, a top in its user space), a named destination, or a dictionary holding one.
fn remote_dest(dest: Object<'_>, depth: u8) -> Option<RemoteDest> {
    if depth > 4 {
        return None;
    }
    match dest {
        Object::Array(a) => {
            // A page reference has no meaning across files; only an integer is a destination.
            let page = match a.raw_iter().next()? {
                MaybeRef::NotRef(Object::Number(n)) => {
                    let v = n.as_f64();
                    if !v.is_finite() || v < 0.0 {
                        return None;
                    }
                    v.trunc() as usize
                }
                _ => return None,
            };
            let mut flex = a.flex_iter();
            let _ = flex.next::<Object<'_>>();
            let kind = flex.next::<Name<'_>>();
            // In user space: there is no target page here to transform through.
            let top = match kind.as_ref().map(|n| n.as_str()) {
                Some("XYZ") => {
                    let _left = flex.next::<f32>();
                    flex.next::<f32>()
                }
                Some("FitH") | Some("FitBH") => flex.next::<f32>(),
                Some("FitR") => {
                    let _left = flex.next::<f32>();
                    let _bottom = flex.next::<f32>();
                    let _right = flex.next::<f32>();
                    flex.next::<f32>()
                }
                _ => None,
            };
            Some(RemoteDest::Explicit { page, top })
        }
        Object::Dict(d) => remote_dest(d.get::<Object<'_>>(b"D")?, depth + 1),
        Object::Name(n) => Some(RemoteDest::Named(String::from_utf8_lossy(n.as_ref()).into_owned())),
        Object::String(s) => Some(RemoteDest::Named(decode_text_string(s.as_bytes()))),
        Object::Number(n) => {
            let v = n.as_f64();
            (v.is_finite() && v >= 0.0).then_some(RemoteDest::Explicit { page: v.trunc() as usize, top: None })
        }
        _ => None,
    }
}

/// The targets a link's `/Next` chain adds, in order: one dictionary or an array, 16 deep, each
/// action dictionary once (a cycle ends the walk).
/// Each action dictionary once: identified by where its bytes are, since a direct dictionary
/// nested in another reports its parent's object number (a cycle of references ends the walk).
type Walked = (usize, usize);

fn identity(action: &Dict<'_>) -> Walked {
    (action.data().as_ptr() as usize, action.data().len())
}

fn next_chain(ctx: &Ctx<'_>, action: &Dict<'_>, out: &mut Vec<LinkTarget>) {
    let mut seen = HashSet::new();
    seen.insert(identity(action));
    walk_next(ctx, action, 0, &mut seen, out);
}

fn walk_next(ctx: &Ctx<'_>, action: &Dict<'_>, depth: usize, seen: &mut HashSet<Walked>, out: &mut Vec<LinkTarget>) {
    if depth >= 16 {
        return;
    }
    let mut chain: Vec<Dict<'_>> = Vec::new();
    if let Some(next) = action.get::<Dict<'_>>(b"Next") {
        chain.push(next);
    } else if let Some(nodes) = action.get::<Array<'_>>(b"Next") {
        chain.extend(nodes.iter::<Dict<'_>>());
    }
    for next in chain {
        if !seen.insert(identity(&next)) {
            continue;
        }
        if let Some(target) = action_target(ctx, &next) {
            out.push(target);
        }
        walk_next(ctx, &next, depth + 1, seen, out);
    }
}

/// A `GoTo3DView` action on annotation `annot`: `/TA` resolved to its page and place in
/// `/Annots`, `/V` to the view it selects. Never executed; the target must be a 3D annotation.
fn go_to_3d_view(ctx: &Ctx<'_>, annot: &Dict<'_>) -> Option<LinkTarget> {
    let action = annot.get::<Dict<'_>>(b"A")?;
    go_to_3d_view_action(ctx, &action)
}

/// A `GoTo3DView` action dictionary on annotation `annot`.
fn go_to_3d_view_action(ctx: &Ctx<'_>, action: &Dict<'_>) -> Option<LinkTarget> {
    use reader_3d::GoTo3DViewTarget;
    if action.get::<Name<'_>>(b"S").is_none_or(|s| s.as_str() != "GoTo3DView") {
        return None;
    }
    let ta_ref = match action.get_raw::<Object<'_>>(b"TA") {
        Some(MaybeRef::Ref(r)) => Some(r),
        _ => None,
    };
    let ta = action.get::<Dict<'_>>(b"TA")?;
    if ta.get::<Name<'_>>(b"Subtype").is_none_or(|s| s.as_str() != "3D") {
        return None;
    }
    // The annotation's page comes from its /P; its place from the page's own /Annots, so a
    // viewer finds it exactly as annotation indices are reported elsewhere.
    let page = match ta.get_raw::<Object<'_>>(b"P") {
        Some(MaybeRef::Ref(r)) => ctx.page_of(r),
        _ => None,
    };
    let target = ta.obj_id().map(ObjRef::from).or(ta_ref);
    let annot_index = page
        .and_then(|p| ctx.pdf.pages().get(p))
        .and_then(|p| p.raw().get::<Array<'_>>(b"Annots"))
        .and_then(|list| {
            list.raw_iter().position(|m| match m {
                MaybeRef::Ref(r) => Some(r) == target,
                MaybeRef::NotRef(Object::Dict(d)) => target.is_some() && d.obj_id().map(ObjRef::from) == target,
                _ => false,
            })
        })
        .map(|i| i as u32);
    let view = match action.get::<Object<'_>>(b"V")? {
        Object::Number(n) => {
            let v = n.as_f64();
            if !v.is_finite() || v < 0.0 || v.fract() != 0.0 {
                return None;
            }
            GoTo3DViewTarget::Index(v as usize)
        }
        Object::String(s) => GoTo3DViewTarget::Name(decode_text_string(s.as_bytes())),
        Object::Name(n) => match n.as_str() {
            "F" => GoTo3DViewTarget::First,
            "L" => GoTo3DViewTarget::Last,
            "N" => GoTo3DViewTarget::Next,
            "P" => GoTo3DViewTarget::Prev,
            "D" => GoTo3DViewTarget::Default,
            _ => return None,
        },
        Object::Dict(d) => GoTo3DViewTarget::Direct(Box::new(super::pdf3d::read_view(ctx.pdf, &d, 0))),
        _ => return None,
    };
    Some(LinkTarget::View3D { page, annot: annot_index, view })
}

/// Resolve an outline link (`/First` or `/Next`) through the xref with a fresh context so a long
/// sibling list doesn't chain every prior sibling into hayro-syntax's `parent_chain` (and trip its
/// resolution depth cap); cycles are guarded by the caller's `seen` set.
fn outline_step<'a>(ctx: &Ctx<'a>, d: &Dict<'a>, key: &[u8]) -> Option<Dict<'a>> {
    match d.get_raw::<Dict<'a>>(key)? {
        MaybeRef::Ref(r) => lookup!(ctx.hints, ctx.xref, get::<Dict<'a>>(r.into())),
        MaybeRef::NotRef(d) => Some(d),
    }
}

fn children<'a>(ctx: &mut Ctx<'a>, parent: &Dict<'a>, depth: usize) -> Vec<OutlineItem> {
    let mut out = Vec::new();
    if depth > 64 {
        return out;
    }
    let mut next = outline_step(ctx, parent, b"First");
    while let Some(item) = next {
        if let Some(id) = item.obj_id()
            && !ctx.seen.insert(id.into()) {
                break;
            }
        ctx.count += 1;
        if ctx.count > MAX_ITEMS {
            break;
        }
        let mut entry = OutlineItem::default();
        if let Some(h) = &mut ctx.hints {
            if !h.visit() {
                break;
            }
            if let Some(title) = h.title(&item) {
                entry.title = decode_text_string(title.as_bytes());
                // A layer action can chain to a GoTo. Never fetch the layer list.
                entry.page = hint_destination(ctx, &item).and_then(|(page, _)| page);
            }
        } else {
            entry.title = item.get::<PdfString<'_>>(b"Title").map(|s| decode_text_string(s.as_bytes())).unwrap_or_default();
            let action = item.get::<Dict<'_>>(b"A");
            entry.action = action.as_ref().filter(|a| a.get::<Name<'_>>(b"S").is_some_and(|s| s.as_str() == "SetOCGState")).and_then(|a| action_target(ctx, a));
            (entry.page, entry.top) = destination(ctx, &item, action.as_ref()).or_else(|| next_goto(ctx, action.as_ref()?, 0)).unwrap_or_default();
            entry.open = item.get::<i64>(b"Count").is_some_and(|n| n > 0);
        }
        entry.children = children(ctx, &item, depth + 1);
        out.push(entry);
        next = outline_step(ctx, &item, b"Next");
    }
    out
}

fn destination(ctx: &Ctx<'_>, item: &Dict<'_>, action: Option<&Dict<'_>>) -> Option<(Option<usize>, Option<f32>)> {
    if let Some(d) = item.get::<Object<'_>>(b"Dest") {
        return resolve(ctx, d, 0);
    }
    goto(ctx, action?)
}

fn hint_destination(ctx: &Ctx<'_>, item: &Dict<'_>) -> Option<(Option<usize>, Option<f32>)> {
    let dest = lookup!(ctx.hints, item, get::<Object<'_>>(b"Dest"));
    let direct = dest.is_some();
    if let Some(found) = dest.and_then(|d| resolve(ctx, d, 0)) {
        return Some(found);
    }
    let action = lookup!(ctx.hints, item, get::<Dict<'_>>(b"A"))?;
    if !direct && let Some(found) = goto(ctx, &action) {
        return Some(found);
    }
    next_goto(ctx, &action, 0)
}

fn goto(ctx: &Ctx<'_>, action: &Dict<'_>) -> Option<(Option<usize>, Option<f32>)> {
    let kind = lookup!(ctx.hints, action, get::<Name<'_>>(b"S"))?;
    if kind.as_str() != "GoTo" {
        return None;
    }
    resolve(ctx, lookup!(ctx.hints, action, get::<Object<'_>>(b"D"))?, 0)
}

/// The first `GoTo` in an action's `/Next` chain: a `SetOCGState` item that also moves the view
/// keeps its page when the layers change.
fn next_goto(ctx: &Ctx<'_>, action: &Dict<'_>, depth: usize) -> Option<(Option<usize>, Option<f32>)> {
    if depth >= 16 {
        return None;
    }
    let follow = |next: Dict<'_>| goto(ctx, &next).or_else(|| next_goto(ctx, &next, depth + 1));
    if let Some(h) = &ctx.hints {
        if !h.visit() {
            return None;
        }
        let next = action.get::<RawObject<'_>>(b"Next").filter(|v| h.spend(v.encoded_len()))?;
        if let Some(dict) = next.parse::<Dict<'_>>() {
            return follow(dict);
        }
        let mut nodes = next.parse::<Array<'_>>()?.flex_iter();
        return std::iter::from_fn(|| lookup!(ctx.hints, nodes, next::<Dict<'_>>())).find_map(follow);
    }
    if let Some(next) = action.get::<Dict<'_>>(b"Next") {
        return follow(next);
    }
    action.get::<Array<'_>>(b"Next")?.iter::<Dict<'_>>().find_map(follow)
}

fn resolve(ctx: &Ctx<'_>, dest: Object<'_>, depth: u8) -> Option<(Option<usize>, Option<f32>)> {
    if depth > 4 {
        return None;
    }
    match dest {
        Object::Array(a) => Some(explicit(ctx, &a)),
        Object::Dict(d) => resolve(ctx, lookup!(ctx.hints, d, get::<Object<'_>>(b"D"))?, depth + 1),
        Object::Name(n) => resolve(ctx, named(ctx, n.as_ref())?, depth + 1),
        Object::String(s) => resolve(ctx, named(ctx, s.as_bytes())?, depth + 1),
        _ => None,
    }
}

fn explicit(ctx: &Ctx<'_>, a: &Array<'_>) -> (Option<usize>, Option<f32>) {
    let mut it = a.raw_iter();
    let page = match it.next() {
        Some(MaybeRef::Ref(r)) => ctx.page_of(r),
        Some(MaybeRef::NotRef(Object::Number(n))) => Some(n.as_f64().max(0.0) as usize),
        _ => None,
    };
    let page = page.filter(|p| *p < ctx.pdf.pages().len().max(1));
    if ctx.hints.is_some() {
        return (page, None);
    }
    let mut flex = a.flex_iter();
    let _ = flex.next::<Object<'_>>();
    let kind = flex.next::<Name<'_>>();
    // The view's top-left corner in user space (a null left counts as 0).
    let corner = match kind.as_ref().map(|n| n.as_str()) {
        Some("XYZ") => {
            let left = flex.next::<f32>();
            flex.next::<f32>().map(|t| (left, t))
        }
        Some("FitH") | Some("FitBH") => flex.next::<f32>().map(|t| (None, t)),
        Some("FitR") => {
            let left = flex.next::<f32>();
            let _b = flex.next::<f32>();
            let _r = flex.next::<f32>();
            flex.next::<f32>().map(|t| (left, t))
        }
        _ => None,
    };
    // PDF user space (y up) to page space (y down, rotated, cropped): on a page turned a
    // quarter, the top comes from the corner's x.
    let top = match (page, corner) {
        (Some(p), Some((l, t))) => ctx.pdf.pages().get(p).map(|page| {
            let tr = page.initial_transform(true).to_kurbo();
            let pt = tr * kurbo::Point::new(l.unwrap_or(0.0) as f64, t as f64);
            pt.y.max(0.0) as f32
        }),
        _ => None,
    };
    (page, top)
}

fn named<'a>(ctx: &Ctx<'a>, name: &[u8]) -> Option<Object<'a>> {
    if let Some(names) = lookup!(ctx.hints, ctx.root, get::<Dict<'_>>(b"Names"))
        && let Some(tree) = lookup!(ctx.hints, names, get::<Dict<'_>>(b"Dests"))
        && let Some(found) = name_tree(ctx, &tree, names.get_ref(b"Dests"), name, 0)
    {
        return Some(found);
    }
    let dests = lookup!(ctx.hints, ctx.root, get::<Dict<'_>>(b"Dests"))?;
    lookup!(ctx.hints, dests, get::<Object<'_>>(name))
}

/// A name tree's node as one pass reads it (`Ctx::nodes`): a leaf's names, or its kids with
/// their limits (none where a kid has none).
enum Node<'a> {
    Leaf(Vec<(Vec<u8>, Object<'a>)>),
    Kids(Vec<(Option<Limits>, Dict<'a>, Option<ObjRef>)>),
}

/// A name tree node's first and last names.
type Limits = (Vec<u8>, Vec<u8>);

fn node<'a>(ctx: &Ctx<'a>, dict: &Dict<'a>, id: Option<ObjRef>) -> std::rc::Rc<Node<'a>> {
    if let Some(n) = id.and_then(|id| ctx.nodes.borrow().get(&id).cloned()) {
        return n;
    }
    let n = std::rc::Rc::new(if let Some(names) = lookup!(ctx.hints, dict, get::<Array<'_>>(b"Names")) {
        let mut it = names.flex_iter();
        let mut out = Vec::new();
        while let (Some(k), Some(v)) = (lookup!(ctx.hints, it, next::<PdfString<'_>>()), lookup!(ctx.hints, it, next::<Object<'_>>())) {
            out.push((k.as_bytes().to_vec(), v));
        }
        Node::Leaf(out)
    } else {
        let kids = lookup!(ctx.hints, dict, get::<Array<'_>>(b"Kids")).map(|kids| {
            kids.raw_iter()
                .take_while(|_| ctx.hints.as_ref().is_none_or(|h| h.visit()))
                .filter_map(|k| {
                    let (kid, id) = match k {
                        MaybeRef::Ref(r) => (lookup!(ctx.hints, ctx.xref, get::<Dict<'a>>(r.into()))?, Some(r)),
                        MaybeRef::NotRef(Object::Dict(d)) => (d, None),
                        _ => return None,
                    };
                    let limits = lookup!(ctx.hints, kid, get::<Array<'_>>(b"Limits")).and_then(|l| {
                        let mut l = l.flex_iter();
                        Some((lookup!(ctx.hints, l, next::<PdfString<'_>>())?.as_bytes().to_vec(), lookup!(ctx.hints, l, next::<PdfString<'_>>())?.as_bytes().to_vec()))
                    });
                    Some((limits, kid, id))
                })
                .collect()
        });
        Node::Kids(kids.unwrap_or_default())
    });
    if let Some(id) = id {
        ctx.nodes.borrow_mut().insert(id, n.clone());
    }
    n
}

/// `key` in a name tree. Each node is read once a pass and searched by halving (names and
/// limits are in order): an index page of the PDF reference resolves 420 named destinations,
/// which reading the tree again for each made 22 ms. A tree out of order is searched in full.
fn name_tree<'a>(ctx: &Ctx<'a>, dict: &Dict<'a>, id: Option<ObjRef>, key: &[u8], depth: u8) -> Option<Object<'a>> {
    if depth > 32 || ctx.hints.as_ref().is_some_and(|h| !h.visit()) {
        return None;
    }
    match &*node(ctx, dict, id) {
        Node::Leaf(names) => match names.binary_search_by(|(k, _)| k.as_slice().cmp(key)) {
            Ok(i) => Some(names[i].1.clone()),
            Err(_) => names.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()),
        },
        Node::Kids(kids) if kids.iter().all(|k| k.0.is_some()) => {
            let i = kids.partition_point(|k| k.0.as_ref().is_some_and(|l| l.1.as_slice() < key));
            let (_, kid, id) = kids.get(i).filter(|k| k.0.as_ref().is_some_and(|l| l.0.as_slice() <= key))?;
            name_tree(ctx, kid, *id, key, depth + 1)
        }
        Node::Kids(kids) => kids
            .iter()
            .filter(|(l, _, _)| l.as_ref().is_none_or(|(lo, hi)| key >= lo.as_slice() && key <= hi.as_slice()))
            .find_map(|(_, kid, id)| name_tree(ctx, kid, *id, key, depth + 1)),
    }
}
