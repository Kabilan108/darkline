//! Adding images: a PNG or JPEG dropped on a page lands where it's dropped; Edit ▸ Add Image…
//! puts one in the middle of the page in view. Either way it's placed at the size its file
//! records (at most half the page), drawn into the page's content as an image (see
//! `reader_ops::edit::picture`), and picked (a click picks it again), so it can be dragged
//! into place, resized by its corners with its shape kept, or removed with ⌫. Each step is one
//! edit, undone like the others; saving is an incremental update.
//!
//! Copy and paste carry an image between documents: ⌘C on a picked image copies it as Copy image
//! does (`reading::images::copy_page_image`), and ⌘V with no field focused (Rune's root paste), Edit ▸
//! Paste or a page's Paste puts the clipboard's image on the page in view, or where pressed, the
//! same way as a dropped one. The image copied last is kept here too, for where the system's
//! clipboard refused it or can't be read (a headless run, a browser without the permission).
//!
//! The Edit text tool picks the images the page itself draws the same way, under any annotation (see
//! `reader_ops::edit::page_images`); one clipped with other drawing is picked to be removed, with
//! a pill saying why it can't move.
//!
//! A press goes to an annotation or a link over the page's drawing first (both are above its
//! content, an added image included), so a link over an image is still followed; only a press on
//! the image itself, or on a corner of the picked one, is the image's.

use reader_i18n::t;
use super::markup::Tool;
use super::sign::{beyond, corner_at, dragged, frame, moved};
use crate::app::App;
use crate::tab::Tab;
use reader_ops::edit::Op;
use reader_ops::edit::page_images::{self, PageImage};
use reader_ops::edit::picture::{self as engine, ImageData, Placed};
use rune::{El, FileDialogOptions, PointerEvent, Tx, el};
use rune_kit::Kit;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

pub(crate) const KINDS: [&str; 3] = ["png", "jpg", "jpeg"];

/// A picked image: one added here (its id) or one the page's own content draws (its index).
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Added(String),
    Drawn(usize),
}

#[derive(Clone)]
struct Grab {
    page: usize,
    what: Pick,
    from: [f64; 2],
    start: [f64; 4],
    rect: [f64; 4],
    corner: Option<usize>,
    /// Where it can go (page space).
    room: [f64; 4],
    /// The pointer has gone a drag's distance: it's a drag, not a click.
    going: bool,
}

/// Each page's images, for the document shown (keyed by its id: an edit shows a new one).
type Cache<T> = RefCell<HashMap<(u64, usize), Rc<Vec<T>>>>;

#[derive(Default)]
pub struct State {
    /// The picked image and its page, and the tab it was picked on (read through [`current`]:
    /// another tab shows nothing picked, however it came to the front).
    pub picked: Option<(usize, Pick)>,
    tab: Option<u64>,
    grab: Option<Grab>,
    /// Where files being dragged over a page are: the page and the point (page space).
    drop_at: Option<(usize, [f64; 2])>,
    /// The page images are being dragged over, ringed in the accent.
    drop_over: Option<usize>,
    cache: Cache<Placed>,
    drawn: Cache<PageImage>,
    /// The image copied last (PNG), and whether the system's clipboard refused it.
    pub clip: Option<(Arc<Vec<u8>>, bool)>,
}

/// Page `page`'s images from `cache`, read with `read` when the document shown is new.
fn cached<T>(s: &App, page: usize, cache: &Cache<T>, read: impl Fn(&reader_ops::edit::EditDoc) -> Vec<T>) -> Rc<Vec<T>> {
    let Some(tab) = s.tab() else { return Rc::default() };
    let (Some(doc), Some(ed)) = (tab.doc.as_ref(), tab.edit.editor.as_ref()) else { return Rc::default() };
    let key = (doc.id(), page);
    let mut cache = cache.borrow_mut();
    if let Some(p) = cache.get(&key) {
        return p.clone();
    }
    cache.retain(|k, _| k.0 == key.0);
    let p = Rc::new(read(&ed.doc));
    cache.insert(key, p.clone());
    p
}

fn placed(s: &App, page: usize) -> Rc<Vec<Placed>> {
    cached(s, page, &s.edit.pi.cache, |d| engine::placed(d, page).unwrap_or_default())
}

/// The images the page's own content draws (those added here included, marked).
fn drawn(s: &App, page: usize) -> Rc<Vec<PageImage>> {
    cached(s, page, &s.edit.pi.drawn, |d| page_images::list(d, page).unwrap_or_default())
}

fn inside(r: &[f64; 4], pt: [f64; 2]) -> bool {
    pt[0] >= r[0] && pt[0] <= r[2] && pt[1] >= r[1] && pt[1] <= r[3]
}

/// The picked image and its page, when it was picked on the tab shown.
pub fn current(s: &App) -> Option<&(usize, Pick)> {
    s.edit.pi.picked.as_ref().filter(|_| s.edit.pi.tab.is_some() && s.tab().map(|t| t.id) == s.edit.pi.tab)
}

/// Pick `what` on page `page` of the tab shown.
pub(crate) fn pick(s: &mut App, page: usize, what: Pick) {
    s.edit.pi.tab = s.tab().map(|t| t.id);
    s.edit.pi.picked = Some((page, what));
}

/// The picked image drawn by the page, if that's what's picked.
fn picked_drawn(s: &App, page: usize) -> Option<PageImage> {
    let Some((p, Pick::Drawn(i))) = current(s) else { return None };
    (*p == page).then(|| drawn(s, page).get(*i).cloned()).flatten()
}

/// Why the picked image can't be moved, for the pill over the pages.
pub fn pill(s: &App) -> Option<String> {
    let (page, _) = current(s)?;
    picked_drawn(s, *page)?.fixed
}

/// Put the image in file `path` on page `page`, centred on `at` (page space), and pick it.
fn insert(s: &mut App, page: usize, at: [f64; 2], path: &Path) {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match crate::files::read(path) {
        Ok(b) => insert_bytes(s, page, at, name, b),
        Err(e) => s.edit.error = Some(t::cant_read(name, e)),
    }
}

/// Put image `bytes` (PNG or JPEG) named `name` on page `page`, centred on `at`, and pick it.
fn insert_bytes(s: &mut App, page: usize, at: [f64; 2], name: String, bytes: Vec<u8>) {
    let natural = match engine::natural_size(&name, &bytes) {
        Ok(n) => n,
        Err(e) => {
            s.edit.error = Some(t::cant_add(name, e));
            return;
        }
    };
    let Some(size) = s.tab().and_then(|t| t.view.layout.sizes.get(page).copied()) else { return };
    let (pw, ph) = (size.w as f64, size.h as f64);
    let k = (pw * 0.5 / natural[0]).min(ph * 0.5 / natural[1]).min(1.0);
    let (w, h) = (natural[0] * k, natural[1] * k);
    let x = (at[0] - w / 2.0).clamp(0.0, (pw - w).max(0.0));
    let y = (at[1] - h / 2.0).clamp(0.0, (ph - h).max(0.0));
    let id = reader_ops::edit::annots::stamp().0;
    let image = ImageData { name: name.clone(), bytes: Arc::new(bytes) };
    if super::apply(s, Op::AddImage { page, rect: [x, y, x + w, y + h], image, id: id.clone(), opts: Default::default() }).is_some() {
        if s.trace {
            eprintln!("trace: image {name} added to page {} at {:?}", page + 1, [x, y, x + w, y + h].map(|v| v.round()));
        }
        // Picked, to be dragged into place.
        super::markup::set_tool(s, Tool::Select);
        pick(s, page, Pick::Added(id));
    }
}

/// Edit ▸ Add Image…: the middle of the page in view.
pub fn add_dialog(s: &mut App, tx: &mut Tx) {
    if !s.tab().is_some_and(|t| t.doc.is_some()) {
        return;
    }
    let options = FileDialogOptions { title: t::add_image_title().into(), ..Default::default() }.filter(t::images_filter(), &KINDS);
    crate::files::ask_open(tx, options, |s: &mut App, paths, _tx| {
        let Some((page, [x, y])) = middle(s) else { return };
        for (n, p) in paths.iter().enumerate() {
            insert(s, page, [x + 18.0 * n as f64, y + 18.0 * n as f64], p);
            crate::files::release(p);
        }
    });
}

/// The page in view and the middle of what shows of it (page space).
fn middle(s: &App) -> Option<(usize, [f64; 2])> {
    let tab = s.tab()?;
    let page = tab.view.current_page(s.viewport);
    let size = tab.view.layout.sizes.get(page).copied()?;
    let l = &tab.view.layout;
    let top = (tab.view.scroll[1] - l.tops[page]) / l.zoom;
    let mid_y = (top + s.viewport[1] / l.zoom / 2.0).clamp(0.0, size.h);
    Some((page, [size.w as f64 / 2.0, mid_y as f64]))
}

/// The picked image, on pages shown with no text selected (⌘C copies the selection then).
pub fn picked_image(s: &App) -> bool {
    current(s).is_some() && !crate::export::has_selection(s) && !s.tab().is_some_and(|t| t.reading.shows())
}

/// ⌘C on the picked image: Copy image's, of the image the page draws there.
pub fn copy(s: &mut App, tx: &mut Tx) {
    let Some((page, what)) = current(s).cloned() else { return };
    let rect = match what {
        Pick::Added(id) => placed(s, page).iter().find(|p| p.id == id).map(|p| p.rect),
        Pick::Drawn(_) => picked_drawn(s, page).map(|p| p.rect),
    };
    let Some(r) = rect.map(|r| r.map(|v| v as f32)) else { return };
    // The one drawn nearest the picked box of those it overlaps (a clip may hide its middle),
    // the topmost of equals, as the press picks.
    let Some(hits) = crate::reading::images::hits(s, page) else { return };
    let over = |h: &&reader_ops::inspect::PageImageHit| {
        let b = h.visible_bbox;
        b[0] <= r[2] && b[2] >= r[0] && b[1] <= r[3] && b[3] >= r[1]
    };
    let off = |h: &&reader_ops::inspect::PageImageHit| h.visible_bbox.iter().zip(r).map(|(a, b)| (a - b).abs()).sum::<f32>();
    if let Some(hit) = hits.iter().rev().filter(over).min_by(|a, b| off(a).total_cmp(&off(b))) {
        crate::reading::images::copy_page_image(s, hit, tx);
    }
}

/// Keep `png`, just copied, for a paste the system's clipboard can't serve; `refused` marks it
/// when that clipboard turned the write down.
pub(crate) fn remember(s: &mut App, png: Arc<Vec<u8>>) {
    s.edit.pi.clip = Some((png, false));
}

pub fn refused(s: &mut App, png: &Arc<Vec<u8>>) {
    if let Some(c) = s.edit.pi.clip.as_mut().filter(|c| Arc::ptr_eq(&c.0, png)) {
        c.1 = true;
    }
}

/// Paste is offered: a document shown as pages, not presented (an edit would end it).
pub fn pastes(s: &App) -> bool {
    s.tab().is_some_and(|t| t.doc.is_some() && !t.reading.shows()) && !crate::present::is_active(s)
}

/// A paste can put an image on the page in view: [`pastes`], with nothing modal over it.
fn can_paste(s: &App, tx: &Tx) -> bool {
    pastes(s) && !crate::keymap::document_blocked(s, tx)
}

/// Edit ▸ Paste (⌘V off the browser): the clipboard read on purpose, which answers even when
/// it holds nothing readable, so the image kept here pastes then too.
pub fn paste_command(s: &mut App, tx: &mut Tx) {
    paste_at(s, None, tx);
}

/// The clipboard read for a paste on the tab shown (`at`: where its page was pressed).
pub fn paste_at(s: &App, at: Option<(usize, [f64; 2])>, tx: &mut Tx) {
    let tab = s.tab().map(|t| t.id);
    tx.read_clipboard(move |s: &mut App, content, tx| {
        // Another tab came to the front meanwhile: the page and point were this one's.
        if s.tab().map(|t| t.id) == tab {
            paste(s, at, content, tx);
        }
    });
}

/// Rune's root paste, with no field focused (the browser's ⌘V, the system's Edit ▸ Paste on
/// macOS): the image in the middle of the page in view.
pub fn on_paste(s: &mut App, content: &rune::ClipboardContent, tx: &mut Tx) {
    paste(s, None, content, tx);
}

/// What the clipboard holds as an image, on the page: the system's image or image file first (a
/// screenshot, a picture copied in another app since), else the one copied here when the system's
/// clipboard gave nothing or refused it.
fn paste(s: &mut App, at: Option<(usize, [f64; 2])>, content: &rune::ClipboardContent, tx: &mut Tx) {
    if !can_paste(s, tx) {
        return;
    }
    let Some((page, at)) = at.or_else(|| middle(s)) else { return };
    if let Some(img) = content.image() {
        return insert_bytes(s, page, at, "clipboard.png".into(), img.png().to_vec());
    }
    let image = |p: &&PathBuf| p.extension().is_some_and(|x| KINDS.contains(&x.to_string_lossy().to_lowercase().as_str()));
    if let Some(p) = content.files().iter().find(image) {
        return insert(s, page, at, p);
    }
    if let Some((png, _)) = s.edit.pi.clip.clone().filter(|c| c.1 || content.is_empty()) {
        insert_bytes(s, page, at, "clipboard.png".into(), png.to_vec());
    }
}

/// Page `i` takes dropped images (at zoom `z`), and draws the picked one's frame.
pub fn page(s: &App, i: usize, z: f32, k: &Kit, mut e: El) -> El {
    e = e
        .accepts_extensions(&KINDS)
        .on_drop_hover(move |s: &mut App, over: bool, tx: &mut Tx| {
            tx.instant();
            if over {
                s.edit.pi.drop_over = Some(i);
            } else if s.edit.pi.drop_over == Some(i) {
                s.edit.pi.drop_over = None;
            }
        })
        .on_drop_move(move |s: &mut App, p: PointerEvent, _tx: &mut Tx| s.edit.pi.drop_at = Some((i, [(p.x / z) as f64, (p.y / z) as f64])))
        .on_drop_files(move |s: &mut App, files: &[PathBuf], _tx: &mut Tx| {
            s.edit.pi.drop_over = None;
            let at = s.edit.pi.drop_at.take().filter(|d| d.0 == i).map(|d| d.1);
            let Some(size) = s.tab().and_then(|t| t.view.layout.sizes.get(i).copied()) else { return };
            let at = at.unwrap_or([size.w as f64 / 2.0, size.h as f64 / 2.0]);
            for (n, f) in files.iter().enumerate() {
                insert(s, i, [at[0] + 18.0 * n as f64, at[1] + 18.0 * n as f64], f);
            }
        });
    // Pinned over the page, since the tiles paint over the page's own border.
    if s.edit.pi.drop_over == Some(i) {
        e = e.child(el().key("image-drop-ring").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).border(2.0, k.c.border_focus));
    }
    let rect = match (&s.edit.pi.grab, current(s)) {
        (Some(g), _) if g.page == i => Some(g.rect),
        (Some(_), _) => None,
        (None, Some((p, Pick::Added(id)))) if *p == i => placed(s, i).iter().find(|p| &p.id == id).map(|p| p.rect),
        (None, Some((p, Pick::Drawn(_)))) if *p == i => match picked_drawn(s, i) {
            // One that stays put: its outline, no handles.
            Some(im) if im.fixed.is_some() => {
                let [x0, y0, x1, y1] = im.rect.map(|v| v as f32 * z);
                return e.child(el().key("sign-frame").absolute(x0 - 1.5, y0 - 1.5).size(x1 - x0 + 3.0, y1 - y0 + 3.0).radius(2.0).border(1.5, k.c.border_focus));
            }
            im => im.map(|im| im.rect),
        },
        _ => None,
    };
    match rect {
        Some(r) => frame(e, r, z, k),
        None => e,
    }
}

/// A press's target: the image it takes, and the corner of the picked one it resizes (none: the
/// image itself is picked).
type Target = (Placed, Option<usize>);

/// What a press with `tool` at page point `pt` on `page` takes, in PDF stacking order: a corner
/// of the picked image (over anything), else nothing when an annotation or a link is over the
/// page's drawing — links and markup annotations are above the page's content, added images
/// included, so a link there is followed rather than the image under it picked — else the image
/// under the press. Added images are the select tool's: the edit text tool leaves them be.
fn target(tab: &mut Tab, tool: Tool, page: usize, pt: [f64; 2], images: &[Placed], picked: Option<&Placed>, zoom: f32) -> Option<Target> {
    if tool != Tool::Select {
        return None;
    }
    if let Some(p) = picked
        && let Some(c) = corner_at(&p.rect, pt, zoom)
    {
        return Some((p.clone(), Some(c)));
    }
    if super::markup::hit_in(tab, page, pt).is_some() || tab.link_at_point(page, pt).is_some() {
        return None;
    }
    images.iter().rev().find(|p| inside(&p.rect, pt)).cloned().map(|p| (p, None))
}

/// An image grabbed to move or (by a corner of the picked one) resize: one added here, with no
/// tool armed; with Edit text, under any annotation, one the page draws. False leaves the press
/// to markup (an annotation, a link) or the viewer.
pub fn on_drag(s: &mut App, page: usize, pt: [f64; 2], d: &rune::Drag) -> bool {
    use rune::Phase;
    match d.phase {
        Phase::Down => {
            let tool = s.edit.mk.tool;
            if !matches!(tool, Tool::Select | Tool::Text) {
                return false;
            }
            let z = s.tab().map_or(1.0, |t| t.view.layout.zoom);
            let list = placed(s, page);
            let picked = match current(s) {
                Some((p, Pick::Added(id))) if *p == page => list.iter().find(|a| &a.id == id),
                _ => None,
            };
            let taken = s.tab_mut().and_then(|tab| target(tab, tool, page, pt, &list, picked, z));
            let room = s.tab().and_then(|t| t.view.layout.sizes.get(page).copied()).map_or([0.0; 4], |p| [0.0, 0.0, p.w as f64, p.h as f64]);
            if let Some((p, corner)) = taken {
                s.edit.mk.picked = None;
                pick(s, page, Pick::Added(p.id.clone()));
                s.edit.pi.grab = Some(Grab { page, what: Pick::Added(p.id), from: pt, start: p.rect, rect: p.rect, corner, room, going: false });
                return true;
            }
            // Annotations are over the page's drawing; the page's own images are the Edit text
            // tool's (it changes the page itself), so a press on a scan selects its text.
            if tool != Tool::Text || super::markup::hit(s, page, pt).is_some() {
                s.edit.pi.picked = None;
                return false;
            }
            let list = drawn(s, page);
            let corner = picked_drawn(s, page).filter(|p| p.fixed.is_none()).and_then(|p| corner_at(&p.rect, pt, z).map(|c| (p, Some(c))));
            // Words drawn over an image are in front of it: a press on a line the tool outlines
            // is the line's (`text_edit::press`), not the image's under it. A page that is one
            // picture with its words on top could not be edited at all.
            if corner.is_none() && super::text_edit::on_text(s, page, pt) {
                s.edit.pi.picked = None;
                return false;
            }
            let body = || list.iter().rev().find(|p| p.added.is_none() && inside(&p.rect, pt)).map(|p| (p.clone(), None));
            let Some((p, corner)) = corner.or_else(body) else {
                s.edit.pi.picked = None;
                return false;
            };
            s.edit.mk.picked = None;
            pick(s, page, Pick::Drawn(p.index));
            // One that can't move is picked to be removed; the pill says why.
            if p.fixed.is_none() {
                s.edit.pi.grab = Some(Grab { page, what: Pick::Drawn(p.index), from: pt, start: p.rect, rect: p.rect, corner, room: p.room, going: false });
            }
            true
        }
        Phase::Move => {
            let z = s.tab().map_or(1.0, |t| t.view.layout.zoom);
            let Some(g) = s.edit.pi.grab.as_mut() else { return false };
            g.going |= beyond(g.from, pt, z);
            if g.going {
                g.rect = dragged(g.start, g.corner, g.from, pt, g.room);
            }
            true
        }
        Phase::Up => {
            let z = s.tab().map_or(1.0, |t| t.view.layout.zoom);
            let Some(g) = s.edit.pi.grab.take() else { return current(s).is_some_and(|p| matches!(p.1, Pick::Drawn(_))) };
            if g.going && moved(g.rect, g.start, z) {
                if s.trace {
                    eprintln!("trace: image moved on page {} to {:?}", g.page + 1, g.rect.map(|v| v.round()));
                }
                let op = match g.what {
                    Pick::Added(id) => Op::MoveImage { page: g.page, id, rect: g.rect },
                    Pick::Drawn(index) => Op::MovePageImage { page: g.page, index, rect: g.rect },
                };
                super::apply(s, op);
            }
            true
        }
    }
}

/// ⌫ on the picked image.
pub fn delete(s: &mut App) -> bool {
    let Some((page, what)) = current(s).cloned() else { return false };
    s.edit.pi.picked = None;
    if s.trace {
        eprintln!("trace: image removed from page {}: {what:?}", page + 1);
    }
    super::apply(
        s,
        match what {
            Pick::Added(id) => Op::RemoveImage { page, id },
            Pick::Drawn(index) => Op::RemovePageImage { page, index },
        },
    );
    true
}

/// Esc: nothing picked.
#[cfg(feature = "fs")]
pub(crate) fn grabbing(s: &App) -> bool {
    s.edit.pi.grab.is_some()
}

pub fn reset(s: &mut App) -> bool {
    s.edit.pi.grab = None;
    s.edit.pi.picked.take().is_some_and(|_| s.edit.pi.tab.take() == s.tab().map(|t| t.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::Layout;
    use reader_core::Document;
    use reader_ops::Bytes;
    use std::path::PathBuf;
    use std::sync::Arc;

    /// A two-page PDF whose first page has a link annotation to the second. In page space (y
    /// down from the top of its 612×792 page) the link is [70, 70, 220, 182].
    fn linked_pdf() -> Vec<u8> {
        let objs = [
            "<</Type/Catalog/Pages 2 0 R>>".to_string(),
            "<</Type/Pages/Kids[3 0 R 4 0 R]/Count 2>>".to_string(),
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Resources<<>>/Annots[5 0 R]>>".to_string(),
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Resources<<>>>>".to_string(),
            "<</Type/Annot/Subtype/Link/Rect[70 610 220 722]/Border[0 0 0]/A<</S/GoTo/D[4 0 R/XYZ 0 792 null]>>>>".to_string(),
        ];
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offs = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            offs.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let x = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f\r\n", objs.len() + 1).as_bytes());
        for o in offs {
            out.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
        out
    }

    /// A 1×1 PNG: AddImage reads its format and size from it.
    fn png() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, 1, 1);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&[0, 0, 0, 0]).unwrap();
        }
        out
    }

    /// A tab showing `doc` at zoom 1.
    fn shown(doc: Document) -> Tab {
        let mut tab = Tab::new(1, PathBuf::from("linked.pdf"));
        tab.view.layout = Layout::new(Arc::new(doc.page_sizes()), 1.0, [800.0, 600.0], 1.0);
        tab.doc = Some(doc);
        tab
    }

    /// A link over an added image takes the press (it's followed), while the image away from the
    /// link is picked, and its corner still resizes it once picked (G17).
    #[test]
    fn a_link_over_an_added_image_is_followed_not_picked() {
        let bytes = linked_pdf();
        let base = Document::from_bytes(bytes.clone(), None).unwrap();
        let mut doc = reader_ops::edit::open(Arc::new(Bytes::Owned(bytes)), None, None).unwrap();
        let image = ImageData { name: "dot.png".into(), bytes: Arc::new(png()) };
        doc.apply(Op::AddImage { page: 0, rect: [80.0, 80.0, 300.0, 300.0], image, id: "image-1".into(), opts: Default::default() }).unwrap();
        let images = engine::placed(&doc, 0).unwrap();
        assert_eq!(images.len(), 1, "the image is on the page");
        let mut tab = shown(base.with_overlay(doc.overlay().unwrap()).unwrap());
        assert_eq!(tab.doc.as_ref().unwrap().links(0).len(), 1, "the link is on the page");
        assert!(tab.link_at_point(0, [145.0, 126.0]).is_some(), "the point is on the link");
        // The link is over the image, its top-left corner included: it takes the press, so a
        // click follows it (`nav::follow`) instead of picking the image.
        assert!(target(&mut tab, Tool::Select, 0, [145.0, 126.0], &images, None, 1.0).is_none());
        // Off the link, the image is picked as ever.
        let (p, corner) = target(&mut tab, Tool::Select, 0, [280.0, 280.0], &images, None, 1.0).expect("the image away from the link is picked");
        assert_eq!((p.id.as_str(), corner), ("image-1", None));
        // Picked, its corner resizes it, even with the link under it.
        let (p, corner) = target(&mut tab, Tool::Select, 0, [80.0, 80.0], &images, images.first(), 1.0).expect("the picked image's corner is a resize");
        assert_eq!((p.id.as_str(), corner), ("image-1", Some(0)));
    }
}
