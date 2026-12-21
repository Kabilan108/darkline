//! Editing text: the Edit text tool (Edit ▸ Mark up, the selection's menu). The page's paragraphs
//! are outlined, and its other lines; a click on a paragraph opens it for typing where it stands,
//! set anew a line at a time as it's typed, and a click on a line (⌥-click on a paragraph's) opens
//! the line. What can only change a line at a time says why. Under what's open, what its font can
//! do: the font kept, or which characters it lacks and the font that will set them instead (the
//! engine's font chain), before anything is changed. Return (or a click elsewhere) changes it as
//! one edit; Esc leaves it as it was.
//!
//! What's being typed is drawn as the edit will draw it (`engine::Editing`: the page walked once
//! when it opens, each keystroke setting only its text, its glyphs' outlines in its own fonts and
//! the fonts that set what they lack), so nothing changes look when editing starts or ends. A text
//! field under it, its own text unseen, takes the keys; the caret and selection are drawn from the
//! preview.
//!
//! A paragraph that grows pushes the text below it in its column down; where that doesn't fit,
//! Return asks: set it smaller to fit, let it overlap (marked until saved), or undo. One that
//! shrinks a line or more offers to close up the space. Where the page's blocks are told wrong, a
//! paragraph can be split before a line, or joined with the next.

use reader_i18n::t;
use super::markup::Tool;
use crate::app::App;
use reader_ops::edit::Op;
use reader_ops::edit::text::{self as engine, Coverage, Grow, Preview, Run};
use rune::shape::Shape;
use rune::{Color, Drag, El, Icon, Phase, TextEdit, Tx, canvas, el, row, text, text_input};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

pub static ICON: Icon = Icon { name: "markup-text", view: 16.0, body: r#"<path d="M3.5 4.5V3.5H10.5V4.5M7 3.5V12.5M5.5 12.5H8.5" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/><path d="M12.5 7.5V13.5M11.5 7.5H13.5M11.5 13.5H13.5" stroke="currentColor" stroke-linecap="round"/>"# };

/// What's being edited.
pub struct Open {
    tab: u64,
    page: usize,
    what: What,
    /// Its text as editing started.
    from: String,
    /// Characters typed that a line's font lacks, once looked for in the rest of its face (the
    /// document's other subsets of it: the index of them is built on a worker, `prepare`, and
    /// when it has more this is looked at again) and down the font chain.
    seen: RefCell<HashMap<char, Seen>>,
    generation: Cell<u64>,
    /// It worked out for drawing as it's typed, and what for (the pixels per point, as bits, and
    /// what the document's font index knew).
    editing: RefCell<Option<((u32, u64), engine::Editing)>>,
}

/// A line (its run, what its font has, and why it's edited alone where its block can't be a
/// paragraph's edit), or a paragraph.
enum What {
    Line { run: Run, cov: Coverage, why: Option<String> },
    Para(Para),
}

impl Open {
    /// Where it is (page space).
    fn rect(&self) -> [f64; 4] {
        match &self.what {
            What::Line { run, .. } => run.rect,
            What::Para(p) => p.rect,
        }
    }

    fn para(&self) -> Option<&Para> {
        match &self.what {
            What::Para(p) => Some(p),
            What::Line { .. } => None,
        }
    }
}

/// Where a character a line's font lacks is set.
#[derive(Clone, PartialEq)]
enum Seen {
    /// In its face after all.
    Face,
    /// In another font (its name).
    Other(String),
    /// Nowhere: the edit is refused.
    Nowhere,
}

/// A block of a page's text as the tool outlines it.
type Para = engine::PageBlock;

/// A block split or joined by hand, on a page: split before its line whose top-left is `at`, or
/// joined with the one above where its first line's top-left is.
#[derive(Clone, Debug, PartialEq)]
pub enum Manual {
    Split { page: usize, at: [f64; 2] },
    Join { page: usize, at: [f64; 2] },
}

impl Manual {
    fn page(&self) -> usize {
        match self {
            Manual::Split { page, .. } | Manual::Join { page, .. } => *page,
        }
    }
}

/// Each page's runs, for the document shown (keyed by its id: an edit shows a new one).
type Lines = RefCell<HashMap<(u64, usize), Rc<Vec<Run>>>>;
/// Each page's blocks, for the document shown, worked out on a worker.
type Paras = Arc<Mutex<HashMap<(u64, usize), Arc<Vec<Para>>>>>;

#[derive(Default)]
pub struct State {
    runs: Lines,
    paras: Paras,
    asked: RefCell<HashSet<(u64, usize)>>,
    /// How many times a worker has told a page's blocks, and how many the view has drawn.
    told: Arc<std::sync::atomic::AtomicU64>,
    drawn_told: Cell<u64>,
    /// Each tab's document's measures its blocks are told by (reading mode's), once worked out.
    passes: Arc<Mutex<HashMap<u64, Arc<reader_export::Pass>>>>,
    /// Each tab's blocks split and joined by hand.
    pub manual: HashMap<u64, Vec<Manual>>,
    pub open: Option<Open>,
    pub text: TextEdit,
    /// Why what was clicked can't be edited, until the next click.
    pub note: Option<String>,
    /// The paragraph or line under the pointer, what a click opens: its tab, page and rectangle.
    hover: Option<(u64, usize, [f64; 4])>,
    /// What's open as typed so far, drawn: what it was drawn for (the text, the pixels per
    /// point), and the drawing.
    drawn: RefCell<Option<(DrawnFor, Rc<Drawn>)>>,
    /// Something just changed: drawn over the page until the page's new pixels are on screen.
    linger: Option<Linger>,
    /// The open paragraph didn't fit below it, and Return asked what to do: the size that would
    /// fit it (of its size, and in points), where there's one.
    ask: Option<Option<(f64, f64)>>,
    /// What the paragraph just changed offers: closing up the space it left.
    offer: Option<Offer>,
    /// Paragraphs let to overlap what's below them, marked until saved: each one's tab, page and
    /// area, and the history it was made at (undone, it isn't marked).
    pub overlaps: Vec<(u64, usize, [f64; 4], usize)>,
}

struct Linger {
    tab: u64,
    page: usize,
    /// The document the edit made (another edit, or an undo, ends it).
    doc: u64,
    key: DrawnFor,
    drawn: Rc<Drawn>,
}

/// Closing up the space a paragraph's edit left: on the tab's page, for the document the edit
/// made, the bar where (page space) and what it does.
struct Offer {
    tab: u64,
    page: usize,
    doc: u64,
    at: [f64; 2],
    close: engine::CloseUp,
}

/// What the open text was drawn for: the text, the pixels per point (as bits), and what the
/// document's font index knew ([`engine::fonts_generation`]: a sibling found since is drawn in).
type DrawnFor = (String, u32, u64, reader_core::PageTheme);

/// The open text as typed: the preview, and its glyphs as pixels (by the renderer's own
/// rasteriser, as the page's tiles are drawn) over paper at `origin` (view points on the page, at
/// zoom `zoom`), `size` big.
struct Drawn {
    preview: Preview,
    pixels: rune::Pixels,
    origin: [f32; 2],
    size: [f32; 2],
    zoom: f32,
}

/// The open text as typed, drawn as the edit would draw it: worked out again only when the text
/// changes; text that can't be set (a character no font has) keeps the last that could.
fn drawn(s: &App, o: &Open, z: f32) -> Option<Rc<Drawn>> {
    // Hinted and drawn for the pixels it's shown on, as the page's tiles are.
    let ds = s.scale;
    let px = (z * ds) as f64;
    let tab = s.tab()?;
    let ed = tab.edit.editor.as_ref()?;
    let key = (s.edit.te.text.text.clone(), px.to_bits() as u32 ^ (px.to_bits() >> 32) as u32, engine::fonts_generation(&ed.doc), tab.view.page_theme);
    let mut cache = s.edit.te.drawn.borrow_mut();
    if let Some((was, d)) = cache.as_ref()
        && *was == key
    {
        return Some(d.clone());
    }
    let t0 = rune::time::now();
    // What's known of the document's fonts: what's typed before the index is ready is drawn in a
    // standard font until it is.
    let mut editing = o.editing.borrow_mut();
    if editing.as_ref().is_none_or(|(k, _)| *k != (key.1, key.2)) {
        let e = match &o.what {
            What::Line { run, .. } => engine::Editing::run(&ed.doc, o.page, run.index, px),
            What::Para(p) => engine::Editing::block(&ed.doc, o.page, &p.lines, px),
        };
        *editing = e.ok().map(|e| ((key.1, key.2), e));
    }
    let t1 = rune::time::now();
    let Some(Ok(p)) = editing.as_mut().map(|(_, e)| e.preview(&key.0, engine::Search::Indexed)) else { return cache.as_ref().filter(|c| c.0.3 == key.3).map(|c| c.1.clone()) };
    let t2 = rune::time::now();
    let d = Rc::new(paint(o, p, z, ds, key.3));
    if s.trace {
        let (p, [w, h]) = (&d.preview, d.size.map(|v| (v * ds) as u32));
        eprintln!("trace: text: preview of {} glyphs drawn in {:.1} ms (worked out {:.1} ms, set {:.1} ms, drawn {:.1} ms, {}x{} px)", p.glyphs.len(), t0.elapsed().as_secs_f32() * 1000.0, (t1 - t0).as_secs_f32() * 1000.0, (t2 - t1).as_secs_f32() * 1000.0, t2.elapsed().as_secs_f32() * 1000.0, w, h);
    }
    *cache = Some((key, d.clone()));
    Some(d)
}

/// Preview `p` of what's open drawn at zoom `z` on a screen of `ds` pixels per point.
fn paint(o: &Open, p: Preview, z: f32, ds: f32, theme: reader_core::PageTheme) -> Drawn {
    // The area it takes now and took before (and the caret after it), on whole pixels (a
    // paragraph with nothing set anew: its own).
    let (end, was) = (p.carets.last().copied().unwrap_or(p.rect[2]), o.rect());
    let now = if p.rect[2] > p.rect[0] { p.rect } else { was };
    let r = [now[0].min(was[0]), now[1].min(was[1]), now[2].max(was[2]).max(end + 1.0), now[3].max(was[3])];
    let snap = |v: f32| (v * ds).floor() / ds;
    let origin = [snap(r[0] as f32 * z - 3.0), snap(r[1] as f32 * z - 2.0)];
    let (w, h) = (((r[2] as f32 * z + 3.0 - origin[0]) * ds).ceil() as u16, ((r[3] as f32 * z + 2.0 - origin[1]) * ds).ceil() as u16);
    let to_px = kurbo::Affine::scale(ds as f64) * kurbo::Affine::translate((-origin[0] as f64, -origin[1] as f64)) * kurbo::Affine::scale(z as f64);
    let rgba = |c: [f32; 3]| {
        let c = c.map(|v| (v * 255.0).round() as u8);
        theme.ink([c[0], c[1], c[2], 255], true)
    };
    let pixels = rune::Pixels::new();
    // A paragraph's lines set anew over paper (its others are the page's own), each word in its
    // colour.
    let data = if o.para().is_some() {
        let paper = (p.rect[2] > p.rect[0]).then(|| to_px * kurbo::Shape::to_path(&kurbo::Rect::new(p.rect[0] - 1.0, p.rect[1] - 1.0, p.rect[2] + 1.0, p.rect[3] + 1.0), 0.1));
        let colors = p.glyphs.iter().enumerate().map(|(i, _)| p.colors.get(i).copied().unwrap_or(p.color));
        let each: Vec<(kurbo::BezPath, [u8; 4])> = paper.map(|r| (r, theme.paper())).into_iter().chain(p.glyphs.iter().zip(colors).map(|(g, c)| (to_px * g.clone(), rgba(c)))).collect();
        reader_core::fill_paths_each(&each, [0; 4], w, h)
    } else {
        let glyphs: Vec<kurbo::BezPath> = p.glyphs.iter().map(|g| to_px * g.clone()).collect();
        reader_core::fill_paths(&glyphs, rgba(p.color), theme.paper(), w, h)
    };
    pixels.set(w as u32, h as u32, data);
    Drawn { preview: p, pixels, origin, size: [w as f32 / ds, h as f32 / ds], zoom: z }
}

/// The character boundary nearest page-space (x, y) in what's open, of type `size`: on the line
/// whose baseline is nearest below the point's middle, the caret nearest x there (of two in one
/// place, a line's start, the later: after the space that ends the line before).
fn caret_at(p: &Preview, x: f64, y: f64, size: f64) -> usize {
    let line = p.baselines.iter().copied().min_by(|a, b| (a - 0.3 * size - y).abs().total_cmp(&(b - 0.3 * size - y).abs()));
    p.carets
        .iter()
        .enumerate()
        .filter(|(i, _)| line.is_none_or(|b| p.baselines.get(*i).is_none_or(|v| (v - b).abs() < 0.01)))
        .min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()).then(b.0.cmp(&a.0)))
        .map_or(0, |c| c.0)
}

fn runs(s: &App, page: usize) -> Rc<Vec<Run>> {
    let Some(tab) = s.tab() else { return Rc::default() };
    let (Some(doc), Some(ed)) = (tab.doc.as_ref(), tab.edit.editor.as_ref()) else { return Rc::default() };
    let key = (doc.id(), page);
    let mut cache = s.edit.te.runs.borrow_mut();
    if let Some(r) = cache.get(&key) {
        return r.clone();
    }
    cache.retain(|k, _| k.0 == key.0);
    let t0 = rune::time::now();
    let r: Rc<Vec<Run>> = Rc::new(engine::runs(&ed.doc, page).unwrap_or_default().into_iter().filter(|r| !r.text.trim().is_empty()).collect());
    if s.trace {
        eprintln!("trace: text: page {} read as {} lines in {:.1} ms", page + 1, r.len(), t0.elapsed().as_secs_f32() * 1000.0);
    }
    cache.insert(key, r.clone());
    r
}

/// Page `page`'s blocks, once a worker has told them (reading mode's blocks, as hand-made splits
/// and joins change them, each checked as a paragraph's edit is): none till then.
fn paras(s: &App, page: usize) -> Option<Arc<Vec<Para>>> {
    let tab = s.tab()?;
    let (doc, ed) = (tab.doc.as_ref()?, tab.edit.editor.as_ref()?);
    let key = (doc.id(), page);
    let mut cache = s.edit.te.paras.lock().ok()?;
    if let Some(p) = cache.get(&key) {
        return Some(p.clone());
    }
    cache.retain(|k, _| k.0 == key.0);
    drop(cache);
    let mut asked = s.edit.te.asked.borrow_mut();
    asked.retain(|k| k.0 == key.0);
    if asked.insert(key) {
        let (doc, ed, out, passes, told, id, trace) = (doc.clone(), ed.doc.clone(), s.edit.te.paras.clone(), s.edit.te.passes.clone(), s.edit.te.told.clone(), tab.id, s.trace);
        let manual: Vec<Manual> = s.edit.te.manual.get(&tab.id).into_iter().flatten().filter(|m| m.page() == page).cloned().collect();
        crate::background::spawn("text-blocks", move || {
                reader_core::memtag::set(reader_core::memtag::Tag::Edit);
                let t0 = rune::time::now();
                let cancel = reader_core::CancelToken::new();
                let had = passes.lock().ok().and_then(|p| p.get(&id).cloned());
                let Some(pass) = had.or_else(|| reader_export::Pass::sample(&doc, &cancel).ok().map(Arc::new)) else { return };
                if let Ok(mut p) = passes.lock() {
                    p.insert(id, pass.clone());
                }
                let found = blocks(&doc, &ed, page, &pass, &manual);
                if trace {
                    eprintln!("trace: text: page {} told as {} blocks in {:.1} ms", page + 1, found.len(), t0.elapsed().as_secs_f32() * 1000.0);
                    for p in &found {
                        eprintln!("trace: text:   {} lines at {:.0}, {:.0}: {}", p.lines.len(), p.rect[0], p.rect[1], p.why.as_deref().unwrap_or("a paragraph"));
                    }
                }
                if let Ok(mut c) = out.lock() {
                    c.insert(key, Arc::new(found));
                }
                told.fetch_add(1, std::sync::atomic::Ordering::Release);
                crate::boot::wake();
            })
            .expect("spawn text-blocks");
    }
    None
}

/// Page `page`'s blocks: reading mode's (`doc`'s, its measures `pass`), as `manual`'s splits and
/// joins change them, each checked as a paragraph's edit of `ed` is (`engine::blocks`).
fn blocks(doc: &reader_core::Document, ed: &reader_ops::pdf::EditDoc, page: usize, pass: &reader_export::Pass, manual: &[Manual]) -> Vec<Para> {
    let Ok(found) = reader_export::text_blocks(doc, page, pass, &reader_core::CancelToken::new()) else { return Vec::new() };
    let found = found.iter().map(|b| (b.lines.iter().map(|l| [l.rect.x0 as f64, l.rect.y0 as f64, l.rect.x1 as f64, l.rect.y1 as f64]).collect(), b.line_only().map(str::to_owned))).collect();
    let manual: Vec<engine::Manual> = manual.iter().map(|m| match *m {
        Manual::Split { at, .. } => engine::Manual::Split(at),
        Manual::Join { at, .. } => engine::Manual::Join(at),
    }).collect();
    engine::page_blocks(ed, page, found, &manual).unwrap_or_default()
}

fn active(s: &App) -> bool {
    s.edit.mk.tool == Tool::Text
}

/// The characters typed that the line's face lacks (set in another font: the first such font's
/// name), and those no font has (refused). Until the index of the document's fonts is ready, what
/// it hasn't found yet is neither: nothing is said that it may yet take back.
fn lacking(o: &Open, run: &Run, cov: &Coverage, doc: Option<&reader_ops::pdf::EditDoc>, t: &str) -> (Vec<char>, Option<String>, Vec<char>) {
    let pending = doc.is_some_and(|d| !engine::fonts_ready(d, o.page));
    if let Some(g) = doc.map(engine::fonts_generation)
        && o.generation.replace(g) != g
    {
        o.seen.borrow_mut().clear();
    }
    let new: String = t.chars().filter(|c| !matches!(c, '\n' | '\r') && !cov.chars.contains(c) && !o.seen.borrow().contains_key(c)).collect();
    if let (false, Some(d)) = (new.is_empty(), doc)
        && let Ok(c) = engine::coverage_for(d, o.page, run.index, &new, engine::Search::Indexed)
    {
        let mut seen = o.seen.borrow_mut();
        for ch in new.chars() {
            let s = if c.refused.contains(&ch) {
                Seen::Nowhere
            } else {
                c.fallbacks.iter().find(|f| f.chars.contains(&ch)).map_or(Seen::Face, |f| Seen::Other(f.font.clone()))
            };
            seen.insert(ch, s);
        }
    }
    let (mut sub, mut font, mut none) = (Vec::new(), None, Vec::new());
    let seen = o.seen.borrow();
    for c in t.chars() {
        if pending || matches!(c, '\n' | '\r') || cov.chars.contains(&c) || sub.contains(&c) || none.contains(&c) {
            continue;
        }
        match seen.get(&c) {
            Some(Seen::Other(f)) => {
                sub.push(c);
                font.get_or_insert_with(|| f.clone());
            }
            Some(Seen::Nowhere) => none.push(c),
            _ => {}
        }
    }
    (sub, font, none)
}

// ---- Acting ----

/// A press on page `page` at `pt` (page space) with the tool: the paragraph under it opens, or
/// the line (`alt`: the line, in a paragraph too).
/// Whether a press at `pt` of page `page` lands on text the tool opens (`press`): a paragraph's
/// block or a line's run.
pub fn on_text(s: &App, page: usize, pt: [f64; 2]) -> bool {
    let on = |r: &[f64; 4]| pt[0] >= r[0] - 1.0 && pt[0] <= r[2] + 1.0 && pt[1] >= r[1] - 1.0 && pt[1] <= r[3] + 1.0;
    paras(s, page).is_some_and(|ps| ps.iter().any(|p| on(&p.rect))) || runs(s, page).iter().any(|r| on(&r.rect))
}

/// What a plain click at `pt` on `page` opens (`press`): the paragraph's rectangle, or the
/// line's, and whether it can change.
fn target(s: &App, page: usize, pt: [f64; 2]) -> Option<([f64; 4], bool)> {
    let on = |r: &[f64; 4]| pt[0] >= r[0] - 1.0 && pt[0] <= r[2] + 1.0 && pt[1] >= r[1] - 1.0 && pt[1] <= r[3] + 1.0;
    if let Some(p) = paras(s, page).and_then(|ps| ps.iter().filter(|p| on(&p.rect)).min_by_key(|p| p.why.is_some()).cloned()).filter(|p| p.why.is_none()) {
        return Some((p.rect, true));
    }
    runs(s, page).iter().rev().find(|r| on(&r.rect)).map(|r| (r.rect, r.blocked.is_none()))
}

/// The pointer at view point (x, y) of the pages while the tool is on: the paragraph or line a
/// click would open is marked (`overlay`). True when that changed.
pub fn hover(s: &mut App, x: f32, y: f32) -> bool {
    let h = (|| {
        if !active(s) || s.edit.te.ask.is_some() {
            return None;
        }
        let tab = s.tab()?;
        let l = &tab.view.layout;
        let page = l.to_page(reader_core::Point::new(tab.view.scroll[0] + x, tab.view.scroll[1] + y)).0;
        let pt = [((tab.view.scroll[0] + x - l.lefts.get(page)?) / l.zoom) as f64, ((tab.view.scroll[1] + y - l.tops.get(page)?) / l.zoom) as f64];
        let (rect, can) = target(s, page, pt)?;
        can.then_some((tab.id, page, rect))
    })();
    std::mem::replace(&mut s.edit.te.hover, h) != h
}

pub fn press(s: &mut App, page: usize, pt: [f64; 2], alt: bool) {
    if s.trace {
        eprintln!("trace: text: press on page {} at {:.1}, {:.1}", page + 1, pt[0], pt[1]);
    }
    // (A paragraph that doesn't fit stays open till its question's answered.)
    if !commit(s) {
        return;
    }
    s.edit.te.linger = None;
    s.edit.te.note = None;
    s.edit.te.offer = None;
    // (Where blocks overlap, the one that's a paragraph's edit.)
    let on = |p: &&Para| pt[0] >= p.rect[0] - 1.0 && pt[0] <= p.rect[2] + 1.0 && pt[1] >= p.rect[1] - 1.0 && pt[1] <= p.rect[3] + 1.0;
    let hit = paras(s, page).and_then(|ps| ps.iter().filter(on).min_by_key(|p| p.why.is_some()).cloned());
    if let Some(p) = hit.clone().filter(|p| !alt && p.why.is_none()) {
        open_para(s, page, p, pt);
        return;
    }
    let list = runs(s, page);
    let Some(run) = list.iter().rev().find(|r| pt[0] >= r.rect[0] - 1.0 && pt[0] <= r.rect[2] + 1.0 && pt[1] >= r.rect[1] - 1.0 && pt[1] <= r.rect[3] + 1.0).cloned() else { return };
    if let Some(why) = &run.blocked {
        s.edit.te.note = Some(why.clone());
        return;
    }
    let Some(tab) = s.tab() else { return };
    let tab_id = tab.id;
    let Some(ed) = tab.edit.editor.as_ref() else { return };
    prepare(&ed.doc, page, s.trace);
    let cov = match engine::coverage(&ed.doc, page, run.index) {
        Ok(c) => c,
        Err(e) => {
            s.edit.te.note = Some(e.to_string());
            return;
        }
    };
    // The caret at the glyph clicked, from where the line's characters are drawn (it went by a
    // share of the line's width: a click at the end of "Need" put it before the "d").
    let n = run.text.chars().count();
    let at = match engine::preview(&ed.doc, page, run.index, &run.text, 0.0, engine::Search::Indexed) {
        Ok(p) => caret_at(&p, pt[0], pt[1], run.size),
        Err(_) => (((pt[0] - run.rect[0]) / (run.rect[2] - run.rect[0]).max(1.0)) * n as f64).round().clamp(0.0, n as f64) as usize,
    };
    let byte = run.text.char_indices().nth(at).map_or(run.text.len(), |(i, _)| i);
    let mut t = TextEdit::new(run.text.clone());
    t.set_selection(byte, byte);
    t.focused = true;
    if s.trace {
        eprintln!("trace: text: editing line {} of page {} ({}, {} characters in its font)", run.index, page + 1, cov.font, cov.chars.len());
    }
    s.edit.te.text = t;
    *s.edit.te.drawn.borrow_mut() = None;
    // (A line of a block that changes a line at a time says why.)
    let why = hit.and_then(|p| p.why);
    let from = run.text.clone();
    s.edit.te.open = Some(Open { tab: tab_id, page, what: What::Line { run, cov, why }, from, seen: RefCell::default(), generation: Cell::default(), editing: RefCell::default() });
}

#[cfg(all(test, feature = "fs"))]
pub(super) fn open_first_para_for_test(s: &mut App, page: usize) -> bool {
    let Some(ed) = s.tab().and_then(|t| t.edit.editor.as_ref()) else { return false };
    let lines: Vec<[f64; 4]> = engine::runs(&ed.doc, page).unwrap_or_default().into_iter().map(|r| r.rect).collect();
    if lines.is_empty() {
        return false;
    }
    let rect = lines.iter().copied().reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]).unwrap();
    let p = Para { lines, rect, size: 12.0, font: String::new(), why: None };
    open_para(s, page, p, [rect[0], rect[1]]);
    s.edit.te.open.is_some()
}

/// Paragraph `p` of page `page` opened, the caret at the character nearest `pt`.
fn open_para(s: &mut App, page: usize, p: Para, pt: [f64; 2]) {
    let Some(tab) = s.tab() else { return };
    let tab_id = tab.id;
    let Some(ed) = tab.edit.editor.as_ref() else { return };
    prepare(&ed.doc, page, s.trace);
    let t0 = rune::time::now();
    let opened = engine::Editing::block(&ed.doc, page, &p.lines, 0.0).map(|mut e| {
        let from = e.text();
        let at = e.preview(&from, engine::Search::Indexed).map(|v| caret_at(&v, pt[0], pt[1], p.size)).unwrap_or(0);
        (from, at)
    });
    let (from, at) = match opened {
        Ok(o) => o,
        Err(e) => {
            s.edit.te.note = Some(e.to_string());
            return;
        }
    };
    if s.trace {
        eprintln!("trace: text: editing a paragraph of {} lines on page {} ({:.1} ms)", p.lines.len(), page + 1, t0.elapsed().as_secs_f32() * 1000.0);
    }
    let byte = from.char_indices().nth(at).map_or(from.len(), |(i, _)| i);
    let mut t = TextEdit::new(from.clone());
    t.set_selection(byte, byte);
    t.focused = true;
    s.edit.te.text = t;
    s.edit.te.ask = None;
    *s.edit.te.drawn.borrow_mut() = None;
    s.edit.te.open = Some(Open { tab: tab_id, page, what: What::Para(p), from, seen: RefCell::default(), generation: Cell::default(), editing: RefCell::default() });
}

/// A worker has told a page's blocks since the view last drew them, or the document's font index
/// has more than the open text was last worked out with: true, so the view draws them again.
pub fn poll(s: &App) -> bool {
    let told = s.edit.te.told.load(std::sync::atomic::Ordering::Acquire);
    if s.edit.te.drawn_told.replace(told) != told {
        return true;
    }
    let Some(o) = &s.edit.te.open else { return false };
    let Some(ed) = s.tab().filter(|t| t.id == o.tab).and_then(|t| t.edit.editor.as_ref()) else { return false };
    engine::fonts_generation(&ed.doc) != o.generation.get()
}

/// Edit text started on the page in view: the document's font index built for it (and in the
/// browser, the fallback fonts asked for if they haven't all come).
pub fn started(s: &App) {
    #[cfg(target_arch = "wasm32")]
    super::text_fonts::fetch();
    let viewport = s.viewport;
    let Some(tab) = s.tab() else { return };
    let page = tab.view.current_page(viewport);
    if let Some(ed) = tab.edit.editor.as_ref() {
        prepare(&ed.doc, page, s.trace);
    }
}

/// Build the document's index of its fonts for edits on `page` on a worker (nothing to do when
/// it's done), and draw the open text again when it's ready.
fn prepare(doc: &reader_ops::pdf::EditDoc, page: usize, trace: bool) {
    let doc = doc.clone();
    crate::background::spawn("text-fonts", move || {
            reader_core::memtag::set(reader_core::memtag::Tag::Edit);
            let (g, t0) = (engine::fonts_generation(&doc), rune::time::now());
            engine::prepare_fonts(&doc, page);
            if engine::fonts_generation(&doc) != g {
                if trace {
                    eprintln!("trace: text: the document's fonts ready for page {} in {:.1} ms", page + 1, t0.elapsed().as_secs_f32() * 1000.0);
                }
                crate::boot::wake();
            }
        })
        .expect("spawn text-fonts");
}

/// A press or drag on what's open: the caret, or a selection, where the glyphs are.
fn drag(s: &mut App, d: &Drag, origin: [f32; 2], z: f32) {
    let Some(dr) = s.edit.te.drawn.borrow().as_ref().map(|c| c.1.clone()) else { return };
    let size = s.edit.te.open.as_ref().map_or(0.0, |o| match &o.what {
        What::Para(p) => p.size,
        What::Line { run, .. } => run.size,
    });
    let (x, y) = (((origin[0] + d.x) / z) as f64, ((origin[1] + d.y) / z) as f64);
    let at = caret_at(&dr.preview, x, y, size);
    let t = &mut s.edit.te.text;
    let byte = t.text.char_indices().nth(at).map_or(t.text.len(), |(i, _)| i);
    let anchor = if d.phase == Phase::Down { byte } else { t.anchor };
    t.set_selection(anchor, byte);
}

/// The caret to the line above (`dir` -1) or below (1) in what's open (when it has more than one
/// line), nearest where it is along the line (`extend`: the selection with it): true when it moved,
/// a single line's own keys else.
fn line_step(s: &mut App, dir: i32, extend: bool) -> bool {
    let Some(size) = s.edit.te.open.as_ref().map(|o| match &o.what {
        What::Para(p) => p.size,
        What::Line { run, .. } => run.size,
    }) else {
        return false;
    };
    let Some(dr) = s.edit.te.drawn.borrow().as_ref().map(|c| c.1.clone()) else { return false };
    let p = &dr.preview;
    let multi = s.edit.te.open.as_ref().is_some_and(|o| o.para().is_some()) || s.edit.te.text.text.contains('\n');
    if !multi {
        return false;
    }
    let t = &mut s.edit.te.text;
    let at = t.text[..t.focus.min(t.text.len())].chars().count();
    let (Some(&x), Some(&b)) = (p.carets.get(at), p.baselines.get(at)) else { return false };
    // The next baseline that way, then the caret on it nearest x.
    let next = p.baselines.iter().copied().filter(|v| if dir < 0 { *v < b - 0.01 } else { *v > b + 0.01 }).reduce(|a, v| if (dir < 0) == (v > a) { v } else { a });
    let to = match next {
        Some(nb) => caret_at(p, x, nb - 0.3 * size, size),
        None if dir < 0 => 0,
        None => t.text.chars().count(),
    };
    let byte = t.text.char_indices().nth(to).map_or(t.text.len(), |(i, _)| i);
    let anchor = if extend { t.anchor } else { byte };
    t.set_selection(anchor, byte);
    true
}

/// Discard an open text edit for `tab_id` (e.g. when reloading the document from disk).
pub(super) fn discard_tab(s: &mut App, tab_id: u64) {
    if s.edit.te.open.as_ref().is_some_and(|o| o.tab == tab_id) {
        s.edit.te.open = None;
        s.edit.te.ask = None;
    }
}

/// Whether an open text edit has typed text that differs from its original text.
#[cfg(any(test, feature = "updates"))]
pub(super) fn has_uncommitted(s: &App) -> bool {
    s.edit.te.open.as_ref().is_some_and(|o| s.edit.te.text.text != o.from)
}

/// Whether tab `tab_id` has an open text edit with uncommitted changes.
#[cfg(any(test, feature = "fs"))]
pub(super) fn has_uncommitted_in(s: &App, tab_id: u64) -> bool {
    s.edit.te.open.as_ref().is_some_and(|o| o.tab == tab_id && s.edit.te.text.text != o.from)
}

/// Change what's open to what was typed, if it differs: true, unless something's left to answer
/// (a paragraph that doesn't fit below it asks what to do, and stays open). A line that can't be
/// set stays open, saying why.
pub fn commit(s: &mut App) -> bool {
    let Some(o) = &s.edit.te.open else { return true };
    if s.tab().is_none_or(|t| t.id != o.tab) {
        s.edit.te.open = None;
        return true;
    }
    let t = s.edit.te.text.text.clone();
    if t == o.from {
        s.edit.te.open = None;
        return true;
    }
    let (page, tab) = (o.page, o.tab);
    let drawn = s.edit.te.drawn.borrow().clone().filter(|(k, _)| k.0 == t);
    let op = match &o.what {
        What::Line { run, .. } => Op::EditText { page, index: run.index, text: t.clone(), font: None },
        What::Para(p) => {
            // Too long for the room below it: what to do is asked (set smaller, overlap, undo).
            // Check the preview directly when no frame has painted `t` yet (e.g. paste then Cmd+S).
            let overflow = match drawn.as_ref() {
                Some((_, d)) => d.preview.overflow,
                None => {
                    let mut editing = o.editing.borrow_mut();
                    if editing.is_none()
                        && let Some(ed) = s.tab().and_then(|tab| tab.edit.editor.as_ref())
                        && let Ok(e) = engine::Editing::block(&ed.doc, page, &p.lines, 0.0)
                    {
                        *editing = Some(((0, engine::fonts_generation(&ed.doc)), e));
                    }
                    editing.as_mut().and_then(|(_, e)| e.preview(&t, engine::Search::Indexed).ok()).is_some_and(|pv| pv.overflow)
                }
            };
            if overflow {
                if s.edit.te.ask.is_none() {
                    let fit = o.editing.borrow_mut().as_mut().and_then(|(_, e)| e.fit(&t, engine::Search::Full).ok().flatten()).filter(|f| f.0 < 1.0);
                    s.edit.te.ask = Some(fit);
                }
                return false;
            }
            Op::EditBlock { page, lines: p.lines.clone(), text: t, grow: Grow::Push }
        }
    };
    changed(s, op, tab, page, drawn)
}

/// Edit `op` of what's open (on tab `tab`'s page `page`, drawn as `drawn`) made: it closes, and
/// stays drawn over the page till its new pixels land; a paragraph made a line or more shorter
/// offers to close up the space. True when it's made.
fn changed(s: &mut App, op: Op, tab: u64, page: usize, drawn: Option<(DrawnFor, Rc<Drawn>)>) -> bool {
    let para = s.edit.te.open.as_ref().and_then(Open::para).map(|p| (p.rect, p.size));
    let overlap = matches!(op, Op::EditBlock { grow: Grow::Overlap, .. });
    let Some(r) = super::apply(s, op) else { return false };
    if s.trace {
        eprintln!("trace: text: changed ({:?})", match &r { reader_ops::edit::OpResult::Text(set) => set.close_up.as_ref().map(|c| (c.by, c.lines.len())), _ => None });
    }
    s.edit.te.open = None;
    s.edit.te.ask = None;
    // The page's old pixels stay up until its new ones land (`tiles::page_current`): what was
    // typed stays over them till then, so its old text never shows.
    let doc = s.tab().and_then(|t| t.doc.as_ref()).map(|d| d.id());
    let area = drawn.as_ref().map(|d| d.1.preview.rect);
    s.edit.te.linger = drawn.zip(doc).map(|((key, drawn), doc)| Linger { tab, page, doc, key, drawn });
    let made = s.tab().and_then(|t| t.edit.editor.as_ref()).map_or(0, |ed| ed.doc.history().len());
    if let (true, Some(a)) = (overlap, area) {
        s.edit.te.overlaps.push((tab, page, a, made));
    }
    // (Offered in the space, under the paragraph's last line now.)
    if let (reader_ops::edit::OpResult::Text(set), Some(doc), Some((p, size))) = (r, doc, para)
        && let Some(close) = set.close_up
    {
        let last = s.edit.te.linger.as_ref().and_then(|l| l.drawn.preview.baselines.iter().copied().reduce(f64::max)).unwrap_or(p[3] - 0.3 * size);
        s.edit.te.offer = Some(Offer { tab, page, doc, at: [p[0], last + 0.3 * size], close });
    }
    true
}

/// The open paragraph that didn't fit, set as `grow` says (smaller, or over what's below).
fn grow(s: &mut App, grow: Grow) {
    let Some(o) = &s.edit.te.open else { return };
    let Some(p) = o.para() else { return };
    let (page, tab, lines, t) = (o.page, o.tab, p.lines.clone(), s.edit.te.text.text.clone());
    let mut drawn = s.edit.te.drawn.borrow().clone().filter(|(k, _)| k.0 == t);
    // Set smaller: drawn as Fit sets it, what stays over the page till it's drawn anew (not the
    // text as it didn't fit).
    if let (Grow::Fit(f), Some((key, d))) = (grow, drawn.clone())
        && let Some(p) = o.editing.borrow_mut().as_mut().and_then(|(_, e)| e.preview_fit(&t, f, engine::Search::Indexed).ok())
    {
        let theme = key.3;
        drawn = Some((key, Rc::new(paint(o, p, d.zoom, s.scale, theme))));
    }
    changed(s, Op::EditBlock { page, lines, text: t, grow }, tab, page, drawn);
}

fn fit(s: &mut App) {
    if let Some(Some((f, _))) = s.edit.te.ask {
        grow(s, Grow::Fit(f));
    }
}

fn overlap(s: &mut App) {
    grow(s, Grow::Overlap);
}

/// Close up the space the paragraph just changed left below it.
fn close_up(s: &mut App) {
    let Some(o) = s.edit.te.offer.take() else { return };
    let engine::CloseUp { lines, by, leading } = o.close;
    if s.trace {
        eprintln!("trace: text: closing up {by:.1} pt below {} lines", lines.len());
    }
    super::apply(s, Op::CloseUp { page: o.page, lines, by, leading });
}

/// The open paragraph split before the caret's line, or joined with the block below it: its
/// page's blocks told again so.
fn split(s: &mut App) {
    let Some(o) = &s.edit.te.open else { return };
    let (Some(p), Some(dr)) = (o.para(), s.edit.te.drawn.borrow().as_ref().map(|c| c.1.clone())) else { return };
    let caret = s.edit.te.text.text[..s.edit.te.text.focus.min(s.edit.te.text.text.len())].chars().count();
    let Some(&b) = dr.preview.baselines.get(caret) else { return };
    let Some(k) = p.lines.iter().position(|l| b >= l[1] && b <= l[3] + 0.5) else { return };
    if k == 0 {
        return;
    }
    let m = Manual::Split { page: o.page, at: [p.lines[k][0], p.lines[k][1]] };
    retell(s, m);
}

fn join(s: &mut App) {
    let Some(o) = &s.edit.te.open else { return };
    let Some(p) = o.para() else { return };
    let Some(next) = below(s, o.page, p) else { return };
    let m = Manual::Join { page: o.page, at: [next.lines[0][0], next.lines[0][1]] };
    retell(s, m);
}

/// The block below paragraph `p` on page `page` in its column, if there's one.
fn below(s: &App, page: usize, p: &Para) -> Option<Para> {
    let ps = paras(s, page)?;
    ps.iter().filter(|q| **q != *p && q.rect[1] >= p.rect[3] - 1.0 && q.rect[0] < p.rect[2] && q.rect[2] > p.rect[0]).min_by(|a, b| a.rect[1].total_cmp(&b.rect[1])).cloned()
}

/// A block split or joined by hand (`m`): the page's blocks told again with it, and what was open
/// closed.
fn retell(s: &mut App, m: Manual) {
    let Some(tab) = s.tab() else { return };
    let (id, doc) = (tab.id, tab.doc.as_ref().map(|d| d.id()));
    let page = m.page();
    s.edit.te.manual.entry(id).or_default().push(m);
    if let (Some(doc), Ok(mut c)) = (doc, s.edit.te.paras.lock()) {
        c.remove(&(doc, page));
        s.edit.te.asked.borrow_mut().remove(&(doc, page));
    }
    s.edit.te.open = None;
    s.edit.te.ask = None;
}

/// What was just changed, over page `i` at zoom `z` until the page is drawn anew.
pub fn linger(s: &App, i: usize, z: f32, e: El) -> El {
    let Some(l) = s.edit.te.linger.as_ref().filter(|l| l.page == i) else { return e };
    let px = (z * s.scale) as f64;
    let same = s.tab().is_some_and(|t| t.id == l.tab && t.view.page_theme == l.key.3 && t.doc.as_ref().is_some_and(|d| d.id() == l.doc)) && l.key.1 == (px.to_bits() as u32 ^ (px.to_bits() >> 32) as u32);
    if !same || crate::tiles::page_current(s, i) {
        return e;
    }
    if s.trace {
        eprintln!("trace: text: the changed text stays over page {} until it's drawn anew", i + 1);
    }
    let d = &l.drawn;
    e.child(el().key("text-edit-linger").absolute(d.origin[0], d.origin[1]).size(d.size[0], d.size[1]).pixels(&d.pixels))
}

pub fn cancel(s: &mut App) {
    s.edit.te.open = None;
    s.edit.te.ask = None;
    s.edit.error = None;
}

/// Clear the overlap marks for the saved tab.
pub fn saved(s: &mut App, tab: u64) {
    s.edit.te.overlaps.retain(|o| o.0 != tab);
    s.edit.te.offer = None;
}

// ---- Drawing ----

/// The tool's paragraphs and lines on page `i` at zoom `z`, what's open, and what's marked.
pub fn overlay(s: &App, i: usize, z: f32, k: &Kit, mut e: El) -> El {
    // Paragraphs let to overlap what's below them: marked till saved, whatever the tool.
    let tab = s.tab();
    let made = tab.and_then(|t| t.edit.editor.as_ref()).map_or(0, |ed| ed.doc.history().len());
    for (_, _, r, _) in s.edit.te.overlaps.iter().filter(|o| tab.is_some_and(|t| t.id == o.0) && o.1 == i && made >= o.3) {
        let [x0, y0, x1, y1] = r.map(|v| v as f32 * z);
        e = e.child(el().absolute(x0 - 2.0, y0 - 2.0).size(x1 - x0 + 4.0, y1 - y0 + 4.0).radius(2.0).fill(Color { a: 0.08, ..k.c.danger.border }).border(1.5, k.c.danger.border));
    }
    if !active(s) {
        return e;
    }
    let open = s.edit.te.open.as_ref().filter(|o| o.page == i && s.tab().is_some_and(|t| t.id == o.tab));
    let outline = Color { a: 0.45, ..k.c.border_focus };
    let muted = Color { a: 0.35, ..k.c.border_base };
    let ps = paras(s, i);
    // What a click opens, under the pointer: outlined in full, on a wash of the accent.
    let hovered = s.edit.te.hover.filter(|h| h.1 == i && tab.is_some_and(|t| t.id == h.0)).map(|h| h.2);
    let box_at = |r: [f64; 4], c: Color| {
        let [x0, y0, x1, y1] = r.map(|v| v as f32 * z);
        let b = el().absolute(x0 - 1.0, y0 - 1.0).size(x1 - x0 + 2.0, y1 - y0 + 2.0).radius(2.0);
        if hovered == Some(r) { b.fill(Color { a: 0.08, ..k.c.border_focus }).border(1.5, k.c.border_focus) } else { b.border(1.0, c) }
    };
    // Each paragraph as one; each other line (a block's that changes a line at a time, and lines
    // in no block) on its own.
    let mut taken: Vec<[f64; 4]> = Vec::new();
    for p in ps.iter().flat_map(|ps| ps.iter()).filter(|p| p.why.is_none()) {
        taken.push(p.rect);
        if open.is_some_and(|o| o.para() == Some(p)) {
            continue;
        }
        e = e.child(box_at(p.rect, outline));
    }
    let off = |r: &[f64; 4]| !taken.iter().any(|p| (r[1] + r[3]) / 2.0 > p[1] && (r[1] + r[3]) / 2.0 < p[3] && (r[0] + r[2]) / 2.0 > p[0] && (r[0] + r[2]) / 2.0 < p[2]);
    for r in runs(s, i).iter().filter(|r| off(&r.rect)) {
        if open.is_some_and(|o| matches!(&o.what, What::Line { run, .. } if run.index == r.index)) {
            continue;
        }
        e = e.child(box_at(r.rect, if r.blocked.is_some() { muted } else { outline }));
    }
    // What the paragraph just changed offers.
    if let Some(o) = s.edit.te.offer.as_ref().filter(|o| o.page == i && tab.is_some_and(|t| t.id == o.tab && t.doc.as_ref().is_some_and(|d| d.id() == o.doc)))
        && open.is_none()
    {
        let b = Button::new(t::text_close_up()).variant(ButtonVariant::Outline).control_size(ControlSize::Small).on_press(close_up).build(k).key("text-close-up");
        e = e.child(bar(k, Tone::Quiet).key("text-edit-offer").absolute(o.at[0] as f32 * z - 3.0, o.at[1] as f32 * z + 6.0).child(b));
    }
    let Some(o) = open else { return e };
    let paper = crate::chrome::kit(s.dark_pages());
    let size = match &o.what {
        What::Line { run, .. } => run.size,
        What::Para(p) => p.size,
    };
    let style = rune::TextStyle { size: (size as f32 * z * 0.9).max(6.0), line_height: 0.0, ..k.ty.ui };
    let clear = Color { a: 0.0, ..paper.c.text_base };
    // What's typed (its glyphs drawn as the page draws them), over paper hiding the page's own;
    // the caret and selection over it.
    let Some(dr) = drawn(s, o, z) else { return e };
    let p = &dr.preview;
    let ([bx0, by0], [bw, bh]) = (dr.origin, dr.size);
    let mut shape = Shape::new();
    let t = &s.edit.te.text;
    let index = |byte: usize| t.text[..byte.min(t.text.len())].chars().count();
    let x_at = |i: usize| p.carets.get(i).copied().unwrap_or(p.rect[2]) as f32 * z - bx0;
    let rect = o.rect();
    // Each line's top and foot: from its baseline and size when multiline (a paragraph, or a line
    // broken with Return), else the single line's box.
    let multi = matches!(o.what, What::Para(_)) || t.text.contains('\n');
    let span = |i: usize| match (multi, p.baselines.get(i)) {
        (true, Some(b)) => ((b - 0.85 * size) as f32 * z - by0, (b + 0.25 * size) as f32 * z - by0),
        _ => (rect[1] as f32 * z - by0, rect[3] as f32 * z - by0),
    };
    let (a, b) = (index(t.anchor.min(t.focus)), index(t.anchor.max(t.focus)));
    if b > a {
        // A selection line by line: from each line's first selected character to its last's end.
        let mut from = a;
        for c in a..=b {
            let next_line = c == b || p.baselines.get(c + 1).zip(p.baselines.get(from)).is_some_and(|(x, y)| (x - y).abs() > 0.01);
            if next_line {
                let (top, foot) = span(from);
                let x0 = x_at(from);
                let x1 = if c < b { x_at(c).max(x0 + 1.0) + 2.0 } else { x_at(b).max(x0 + 1.0) };
                shape = shape.fill(vec![[x0, top], [x1, top], [x1, foot], [x0, foot]], paper.selection());
                from = c + 1;
            }
        }
    } else if t.focused || s.edit.te.ask.is_some() {
        let (top, foot) = span(a);
        let x = x_at(a);
        shape = shape.line([x, top], [x, foot], 1.0, rune::LineCap::Butt, paper.c.text_base);
    }
    let origin = [bx0, by0];
    // What can't be kept as it is (too long for the room below it, a character no font has) is
    // outlined in the danger colour, the error said under it (DESIGN.md: errors).
    let (msg, tone) = note(s, o, p);
    let frame = if tone == Tone::Error { k.c.danger.border } else { k.c.border_focus };
    e = e.child(
        el().key("text-edit-line")
            .absolute(bx0, by0)
            .size(bw, bh)
            .pixels(&dr.pixels)
            .border(1.5, frame)
            .child(canvas(shape).absolute(0.0, 0.0).size(bw, bh))
            .preserve_focus_on_press(true)
            .on_drag(move |s: &mut App, d: &mut Drag, _tx: &mut Tx| drag(s, d, origin, z)),
    );
    // Takes the keys (Return inserts a new line; Cmd/Ctrl+Return or clicking elsewhere commits);
    // its own text isn't seen.
    let input = text_input(&s.edit.te.text, style)
        .key("text-edit")
        .label(t::stamp_text())
        .absolute(bx0, by0)
        .w(bw)
        .h(bh)
        .px(2.0)
        .color(clear)
        .caret(clear, clear)
        .on_edit(|s: &mut App| &mut s.edit.te.text)
        .text_geometry(geometry(p, &t.text, size, z, origin))
        // (Up and Down go to the line above or below when multiline, where it's drawn.)
        .on_input_key(|s: &mut App, ev: &rune::KeyEvent, _tx: &mut Tx| {
            if ev.mods.cmd || ev.mods.alt || ev.mods.ctrl || s.edit.te.text.preedit().is_some() {
                return false;
            }
            match ev.key {
                rune::Key::Up => line_step(s, -1, ev.mods.shift),
                rune::Key::Down => line_step(s, 1, ev.mods.shift),
                _ => false,
            }
        })
        .on_submit(|s: &mut App, _tx: &mut Tx| s.edit.te.text.insert("\n"))
        // Cmd/Ctrl+Return and Esc close it, focus going with it (`keymap.rs`'s TextEdit layer).
        .on_focus_change(|s: &mut App, on, _tx: &mut Tx| {
            if !on {
                commit(s);
            }
        });
    e = e.child(input);
    // Under it: what its font can do with what's typed, or what to do with a paragraph that
    // doesn't fit, and splitting and joining blocks told wrong.
    let mut chip = bar(k, tone).key("text-edit-note").absolute(bx0, by0 + bh + 6.0);
    let said = !msg.is_empty();
    if said {
        chip = chip.child(match tone {
            Tone::Error => crate::chrome::inline_error("text-edit-error", msg, k),
            Tone::Warn => text(msg).font(k.ty.small).color(k.c.warning.fg),
            Tone::Quiet => text(msg).font(k.ty.small).color(k.c.text_muted),
        });
    }
    let mut offers = false;
    let small = |label: String, key: &'static str, f: fn(&mut App)| Button::new(label).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(f).build(k).key(key).preserve_focus_on_press(true);
    match (&s.edit.te.ask, o.para()) {
        (Some(fits), Some(_)) => {
            if let Some((_, pt)) = fits {
                chip = chip.child(Button::new(t::text_fit(format!("{pt:.1}"))).control_size(ControlSize::Small).on_press(fit).build(k).key("text-fit").preserve_focus_on_press(true));
            }
            chip = chip.child(small(t::text_overlap().into(), "text-overlap", overlap)).child(small(t::undo().into(), "text-undo", cancel));
            offers = true;
        }
        (None, Some(para)) if t.text == o.from => {
            let line = p.baselines.get(index(t.focus)).and_then(|b| para.lines.iter().position(|l| *b >= l[1] && *b <= l[3] + 0.5));
            if line.is_some_and(|k| k > 0) {
                chip = chip.child(small(t::text_split().into(), "text-split", split));
                offers = true;
            }
            if below(s, o.page, para).is_some() {
                chip = chip.child(small(t::text_join().into(), "text-join", join));
                offers = true;
            }
        }
        _ => {}
    }
    if said || offers { e.child(chip) } else { e }
}

/// Where the field's characters are drawn (`p`: it as typed, `text`; its type's `size`, at zoom `z`,
/// the field at `origin`), line by line, each keeping the space it ends at: for the input method's
/// candidate window and what screen readers report, rather than the field's own layout.
fn geometry(p: &Preview, text: &str, size: f64, z: f32, origin: [f32; 2]) -> Vec<rune::TextGeometryLine> {
    let chars: Vec<usize> = text.char_indices().map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
    let n = chars.len() - 1;
    if p.carets.len() != n + 1 || p.baselines.len() != n + 1 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut start = 0;
    for i in 1..=n {
        if i < n && (p.baselines[i] - p.baselines[start]).abs() < 0.01 {
            continue;
        }
        // (A character drawn on the next line, the space a line breaks at, ends this one.)
        let b = p.baselines[start];
        let mut last = p.carets[start] as f32 * z - origin[0];
        let mut carets = Vec::with_capacity(i - start + 1);
        for k in start..=i {
            if k < i && (p.baselines[k] - b).abs() < 0.01 {
                last = p.carets[k] as f32 * z - origin[0];
            }
            carets.push(last);
        }
        let rect = [carets[0], (b - 0.85 * size) as f32 * z - origin[1], carets[carets.len() - 1] - carets[0], (1.1 * size) as f32 * z];
        out.push(rune::TextGeometryLine { range: chars[start]..chars[i], rect, carets });
        start = i;
    }
    if n > 0 && (p.baselines[n] - p.baselines[n - 1]).abs() >= 0.01 {
        let x = p.carets[n] as f32 * z - origin[0];
        let b = p.baselines[n];
        out.push(rune::TextGeometryLine {
            range: chars[n]..chars[n],
            rect: [x, (b - 0.85 * size) as f32 * z - origin[1], 0.0, (1.1 * size) as f32 * z],
            carets: vec![x],
        });
    }
    out
}

/// How the bar under what's open says what it says.
#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Quiet,
    /// Typed text set in another font: a warning's colours.
    Warn,
    /// What's typed can't be kept as it is (DESIGN.md: errors): the outline and the words in the
    /// danger colour after the warning circle, on the base surface.
    Error,
}

/// The bar under what's open, in its tone's colours.
pub fn bar(k: &Kit, tone: Tone) -> El {
    let (fill, border) = match tone {
        Tone::Quiet => (k.c.surface_raised, k.c.border_base),
        Tone::Warn => (k.c.warning.bg, k.c.warning.border),
        Tone::Error => (k.c.bg_base, k.c.danger.border),
    };
    row().px(8.0).py(4.0).gap(6.0).center_y().radius(k.radius.md).fill(fill).border(1.0, border)
}

/// What the bar under what's open says (`p`: it as typed), and its tone.
fn note(s: &App, o: &Open, p: &Preview) -> (String, Tone) {
    if let Some(e) = &s.edit.error {
        return (e.clone(), Tone::Error);
    }
    let quote = |cs: &[char]| cs.iter().map(|c| format!("“{c}”")).collect::<Vec<_>>().join(" ");
    match &o.what {
        What::Para(_) => {
            if let Some(fits) = &s.edit.te.ask {
                return (if fits.is_some() { t::text_wont_fit().into() } else { format!("{} {}", t::text_wont_fit(), t::text_fit_none()) }, Tone::Error);
            }
            if p.overflow {
                return (t::text_wont_fit().into(), Tone::Error);
            }
            match p.setting.fallbacks.first() {
                Some(f) => (t::text_substituted(quote(&f.chars), &f.font, &f.font), Tone::Warn),
                None => (String::new(), Tone::Quiet),
            }
        }
        What::Line { run, cov, why } => {
            let doc = s.tab().filter(|t| t.id == o.tab).and_then(|t| t.edit.editor.as_ref()).map(|e| &e.doc);
            let (sub, font, none) = lacking(o, run, cov, doc, &s.edit.te.text.text);
            let past = past_edge(&runs(s, o.page), run, p);
            let said = match (none.is_empty(), sub.is_empty()) {
                (false, _) => (t::text_cant_set(quote(&none), &cov.font), Tone::Error),
                (true, _) if past => (t::text_past_edge().to_string(), Tone::Error),
                (true, false) => (t::text_substituted(quote(&sub), &cov.font, font.as_deref().unwrap_or_default()), Tone::Warn),
                (true, true) if cov.embedded => (t::text_embedded(&cov.font), Tone::Quiet),
                (true, true) => (t::text_not_embedded(&cov.font), Tone::Quiet),
            };
            match why {
                Some(w) if said.1 == Tone::Quiet => (format!("{} · {}", t::text_line_only(w), said.0), Tone::Quiet),
                _ => said,
            }
        }
    }
}

/// Whether line `run` as typed (`p`) reaches past the text around it, where it didn't: the right
/// edge of the lines above and below it in its column (within three lines), or the start of text
/// beside it on its own line. PDF text doesn't reflow: it would overlap or stick out.
fn past_edge(runs: &[Run], run: &Run, p: &Preview) -> bool {
    let r = run.rect;
    let end = p.carets.last().copied().unwrap_or(p.rect[2]).max(p.rect[2]);
    if end <= r[2] + 0.5 {
        return false;
    }
    let h = (r[3] - r[1]).max(1.0);
    let (mut edge, mut column) = (r[2], false);
    for q in runs.iter().filter(|q| q.index != run.index) {
        let beside = q.rect[1] < r[3] - h * 0.5 && q.rect[3] > r[1] + h * 0.5;
        if beside && q.rect[0] >= r[2] - 0.5 && end > q.rect[0] - 0.5 {
            return true;
        }
        if !beside && q.rect[0] < r[2] && q.rect[2] > r[0] && (q.rect[1] - r[1]).abs() <= h * 3.0 {
            (edge, column) = (edge.max(q.rect[2]), true);
        }
    }
    column && end > edge + 1.0
}

/// The hint while the tool is on (the pill over the pages): what a click does, or why what was
/// clicked can't change.
pub fn hint(s: &App) -> Option<String> {
    if !active(s) || s.edit.te.open.is_some() {
        return None;
    }
    let click = if cfg!(target_os = "macos") { t::text_click_block_mac().into() } else { t::text_click_block(crate::i18n::keycap("Alt")) };
    Some(s.edit.te.note.clone().unwrap_or(click))
}
