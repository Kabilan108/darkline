//! Reading mode: the document as one column of text (`reader_export::flow`, the blocks
//! `reader.flow/1` has, as iOS and Android show them), its type set by the person: Page | Text
//! in the toolbar, ⌥⌘R (Ctrl+Alt+R), Esc back to the page.
//!
//! The flow comes in windows of pages, on a worker: the document's measures once (`Pass`, a
//! sample of its pages), then the window the reader is in, then its neighbours as the column
//! nears them. Nothing runs before reading mode is asked for. The column is a virtual list of
//! the windows' blocks; a window added above keeps the reader's line where it is (`virtual_rows`
//! anchors the visible row). Figures and tables are their page regions rendered for the column.
//!
//! Switching keeps the place: the paragraph at the top of the column is the one the page view
//! opens on, and back; a mark in its margin shows it for `MARK`.

pub mod copy;
mod grid;
pub mod images;
pub mod view;

use crate::app::App;
use crate::tab::OutlineRow;
use reader_core::{CancelToken, Document, RenderRequest};
use reader_export::{Block, Flow, FlowBlock, Pass};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use rune::time::Instant;
use std::time::Duration;

/// Pages a window flows at once: a few screens of text, read in tens of milliseconds.
pub const WINDOW: usize = 6;
/// How long the margin mark shows where a switch landed.
pub const MARK: Duration = Duration::from_secs(2);
/// The page view stays up this long while the first window is read (DESIGN.md: keep the current
/// view up to 150 ms while the next gets ready); only then the column shows, with a loader.
pub const HOLD: Duration = Duration::from_millis(150);
/// A frame or so between a landing's aims.
const SETTLE_STEP: Duration = Duration::from_millis(12);
/// The pointer on Read this long: it means to press it, so the place is read ahead.
pub const AHEAD: Duration = Duration::from_millis(80);
/// Windows kept flowed (their blocks, not their pictures).
const FLOWED: usize = 24;
/// Blocks from either end of the loaded windows at which the next window is asked for.
const NEAR: usize = 12;
/// Windows kept loaded: the farthest from the reader goes when another comes, with its rendered
/// regions (a figure at the column's width is a few megabytes), so a long read stays as light as
/// a short one.
const KEEP: usize = 5;

/// The reader's type: its size's step and size in points, serif or sans, and theme. Kept in the
/// prefs, read the first time reading mode opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub step: i8,
    pub size: f32,
    pub sans: bool,
    pub theme: Theme,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Theme {
    /// The app's: light or dark.
    #[default]
    Auto,
    Light,
    Sepia,
    Dark,
}

impl Theme {
    pub const ALL: [Theme; 4] = [Theme::Auto, Theme::Light, Theme::Sepia, Theme::Dark];
    fn id(self) -> &'static str {
        match self {
            Theme::Auto => "auto",
            Theme::Light => "light",
            Theme::Sepia => "sepia",
            Theme::Dark => "dark",
        }
    }
}

/// Text sizes as the iOS and Android readers have them: 17 points, then steps of 10%, three
/// down and eight up (they start from the system's text size; the desktop has none).
pub const STEPS: std::ops::RangeInclusive<i8> = -3..=8;
fn size_of(step: i8) -> f32 {
    (17.0 * 1.1f32.powi(step.into())).round()
}
impl Style {
    /// As the settings file has it (`[reading]`): each the default unless set.
    fn load() -> Style {
        let theme = crate::config::string("reading.theme").unwrap_or_default();
        let step = crate::config::integer("reading.size").unwrap_or(0).clamp((*STEPS.start()).into(), (*STEPS.end()).into()) as i8;
        Style {
            step,
            size: size_of(step),
            sans: crate::config::switch("reading.sans").unwrap_or(false),
            theme: Theme::ALL.into_iter().find(|t| t.id() == theme).unwrap_or_default(),
        }
    }
    /// Only what differs from the defaults goes in the file.
    fn save(self) {
        crate::config::set("reading.size", (self.step != 0).then_some(i64::from(self.step)));
        crate::config::set("reading.sans", self.sans.then_some(true));
        crate::config::set("reading.theme", (self.theme != Theme::default()).then_some(self.theme.id()));
    }
}

/// One block of the column: the flow's, keyed by its window and place there so it keeps its
/// row (and measured height) as windows come and go around it; and its text, for search.
pub struct Row {
    pub key: String,
    pub block: FlowBlock,
    pub text: String,
    /// Where it stands among its window's figure runs (`images::place_runs`).
    pub at: images::At,
}

/// A figure's or table's page region, rendered for the column.
pub struct Region {
    pub px: rune::Pixels,
}

/// Where a switch or a jump should land, once its window is in.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub page: usize,
    /// Page points from its top.
    pub top: f32,
}

enum Done {
    Pass(Arc<Pass>),
    Window(usize, Result<Flow, String>),
    Region(String, reader_core::Bitmap),
    Contents(Vec<OutlineRow>),
}

/// A tab's reading mode.
#[derive(Default)]
pub struct Reading {
    pub on: bool,
    /// Its document was left in reading mode and opened again: into it once it's shown.
    pub resume: bool,
    /// The pointer on Read since: reading ahead once it stays (AHEAD).
    pub ahead: Option<Instant>,
    /// The document the flow is of (`Document::id`): another (an edit saved, a reload) starts over.
    doc: u64,
    pass: Option<Arc<Pass>>,
    /// Windows already flowed, by window, the latest last: a switch or jump back to one shows it
    /// at once (the pictures drawn again), and so does one read ahead.
    flowed: HashMap<usize, Flow>,
    flowed_order: Vec<usize>,
    /// The loaded windows' blocks, in order.
    pub rows: Vec<Row>,
    /// The windows loaded: `lo..hi`.
    lo: usize,
    hi: usize,
    /// The window being read, and since when (the first one: the switch's time).
    loading: Option<(usize, Instant)>,
    /// What the last switch asked for, from when; the column shows once it's in.
    pub asked: Option<Instant>,
    rx: Option<Receiver<Done>>,
    tx: Option<Sender<Done>>,
    cancel: CancelToken,
    pub regions: HashMap<String, Region>,
    /// The document's figures in reading order, for the image viewer (`images`): read once.
    pub figures: Option<Arc<Vec<reader_export::FigureRef>>>,
    figures_asked: bool,
    /// Tables shown the other way (as text for a region, as the page for text).
    pub flipped: HashSet<String>,
    /// The rows in view (`on_visible_rows`).
    pub visible: std::ops::Range<usize>,
    /// Where to land once its window is in.
    want: Option<Spot>,
    /// The row a switch or jump landed on, and when: its margin mark.
    pub landed: Option<(String, Instant)>,
    /// A footnote open: its number and the mark's box (window points).
    pub note: Option<(u32, [f32; 4])>,
    /// Contents when the document has no outline: its headings, found once.
    pub contents: Option<Vec<OutlineRow>>,
    contents_asked: bool,
    /// The document has its own outline (Contents shows it).
    outline: bool,
    /// The rows above the paragraph a switch opened on, put back once the column is in view.
    held: Vec<Row>,
    /// A row landed on but not yet confirmed first in view, and the tries so far.
    settling: Option<(String, u8)>,
    /// A switch to the column not yet landed: the page view (then a loader) stays until it is.
    pub entering: bool,
    /// The landing came from the page view (a switch), which stays up to `HOLD`; a jump in the
    /// column keeps the column, its loader meanwhile. The page view came back for a jump to pages
    /// not yet read: column, white page, loader, column (End in attention.pdf: 0.3 s of page 1).
    from_page: bool,
    /// The search's current hit, already shown (page, index on it).
    shown_hit: Option<(usize, usize)>,
    /// Back on the page view: the paragraph's place there, for its mark.
    pub page_mark: Option<(usize, [f32; 4], Instant)>,
    /// Cmd+A over the column and the whole document's text for its copy.
    pub all: copy::All,
    /// The column's text selection, as it last changed (its menu and Copy as Markdown read it).
    pub selection: Option<std::rc::Rc<rune::TextSelection>>,
    /// The loaded rows for the copy handler.
    copy_rows: copy::Rows,
}

impl Reading {
    /// Ready to show: something read, or waited long enough to show a loader instead.
    pub fn shows(&self) -> bool {
        self.on && ((!self.rows.is_empty() && !self.entering) || (self.entering && !self.from_page) || self.asked.is_some_and(|a| a.elapsed() >= HOLD))
    }

    fn reset(&mut self) {
        self.cancel.cancel();
        self.all.cancel();
        *self = Reading { on: self.on, resume: self.resume, asked: self.asked, entering: self.entering, from_page: self.from_page, contents: self.contents.take(), contents_asked: self.contents_asked, outline: self.outline, ..Default::default() };
    }

    /// More of the document to come below the loaded windows.
    pub fn more_below(&self, doc: &Document) -> bool {
        self.hi < windows(doc)
    }

    /// Start over elsewhere in the same document: its measures and the windows flowed kept.
    fn restart(&mut self) {
        let (pass, flowed, order, doc) = (self.pass.take(), std::mem::take(&mut self.flowed), std::mem::take(&mut self.flowed_order), self.doc);
        let figures = (self.figures.take(), self.figures_asked);
        let all_text = self.all.text.take();
        self.reset();
        (self.pass, self.flowed, self.flowed_order, self.doc) = (pass, flowed, order, doc);
        self.all.text = all_text;
        (self.figures, self.figures_asked) = figures;
    }
}

fn window_of(page: usize) -> usize {
    page / WINDOW
}

fn windows(doc: &Document) -> usize {
    doc.page_count().div_ceil(WINDOW)
}

/// The block's plain text, as the column shows it (search finds hits in it).
pub fn plain(b: &Block) -> String {
    use reader_export::plain as p;
    match b {
        Block::Title(t) | Block::Para(t) | Block::Caption(t) => p(t),
        Block::Heading { text, .. } => p(text),
        Block::Footnote { mark, text, .. } => format!("{mark} {}", p(text)),
        Block::List { items, .. } => items.iter().map(|(_, _, t)| p(t)).collect::<Vec<_>>().join("\n"),
        Block::Code(lines) => lines.join("\n"),
        Block::Table { rows, .. } => rows.iter().map(|r| r.join(" ")).collect::<Vec<_>>().join("\n"),
        Block::Figure { alt, .. } => alt.clone(),
        Block::Page { .. } => String::new(),
    }
}

/// Where a block starts on the pages: its region's, else its first line's.
pub fn start(fb: &FlowBlock) -> Option<(usize, reader_core::Rect)> {
    fb.region.or_else(|| fb.source.first().map(|s| (s.page, s.rect)))
}

// ---- Switching ----

/// Page | Text, ⌥⌘R: to reading mode at the paragraph the page view shows, or back.
pub fn toggle(s: &mut App) {
    if s.tab().is_some_and(|t| t.reading.on) { to_page(s) } else { to_text(s) }
}

/// Where the page view is: the line a tenth of the way down the view, what the eye is on.
fn place(s: &App) -> Option<Spot> {
    spot_at(s, s.viewport[1] * 0.1)
}

/// The spot at the very top of the page view, with no nudge down it.
fn top_place(s: &App) -> Option<Spot> {
    spot_at(s, 0.0)
}

fn spot_at(s: &App, down: f32) -> Option<Spot> {
    let tab = s.tab()?;
    let l = &tab.view.layout;
    if l.is_empty() {
        return None;
    }
    let y = tab.view.scroll[1] + down;
    let page = l.page_at(y);
    Some(Spot { page, top: ((y - l.tops[page]) / l.zoom).max(0.0) })
}

/// Read ahead (DESIGN.md: on hover and keyboard focus, in a queue that never delays a press):
/// the measures and the window where the page view is, so the switch finds them flowed.
pub fn prefetch(s: &mut App) {
    if !style(s).sans {
        ensure_serif_fonts();
    }
    let Some(spot) = place(s) else { return };
    let Some(tab) = s.tab_mut() else { return };
    let Some(doc) = tab.doc.clone() else { return };
    let r = &mut tab.reading;
    if r.on {
        return;
    }
    if r.doc != doc.id() {
        r.reset();
        r.doc = doc.id();
    }
    let w = window_of(spot.page);
    if r.flowed.contains_key(&w) || (!r.rows.is_empty() && (r.lo..r.hi).contains(&w)) {
        return;
    }
    request(r, &doc, w);
}

/// Reading mode, at the paragraph at the top of the page view.
pub fn to_text(s: &mut App) {
    let Some(spot) = place(s) else { return };
    at(s, spot);
}

/// Reading mode again on a document left in it, where reading stopped: the session put the page
/// view at the flow's own place (`kept_place`), which a switch's nudge down the view would miss.
pub fn resume_text(s: &mut App) {
    let Some(spot) = top_place(s) else { return };
    at(s, spot);
}

/// Reading mode at `spot`.
fn at(s: &mut App, Spot { page, top }: Spot) {
    let Some(tab) = s.tab() else { return };
    let Some(doc) = tab.doc.clone() else { return };
    if s.style.is_none() {
        s.style = Some(Style::load());
    }
    if !style(s).sans {
        ensure_serif_fonts();
    }
    // Find and goto run on the page; the column has its own find (the same bar).
    s.goto_open = false;
    let tab = s.tab_mut().expect("tab");
    let outline = !tab.outline.is_empty();
    let r = &mut tab.reading;
    r.outline = outline;
    r.on = true;
    r.entering = true;
    r.from_page = true;
    r.asked = Some(Instant::now());
    r.note = None;
    r.page_mark = None;
    land(r, &doc, Spot { page, top });
    remember(s, true);
    s.mark_dirty();
}

/// The page view, at the paragraph at the top of the column, marked in its margin.
pub fn to_page(s: &mut App) {
    let Some(tab) = s.tab_mut() else { return };
    let r = &mut tab.reading;
    if !r.on {
        return;
    }
    r.on = false;
    r.note = None;
    r.asked = None;
    if let Some((page, rect)) = top(r) {
        r.page_mark = Some((page, [rect.x0, rect.y0, rect.x1, rect.y1], Instant::now()));
        s.go_to_page(page, Some((rect.y0 - 24.0).max(0.0)));
    }
    remember(s, false);
    s.mark_dirty();
}

/// The session keeps which documents were left in reading mode, as the iOS and Android readers
/// do: they reopen in it.
fn remember(s: &mut App, on: bool) {
    let Some(path) = s.tab().map(|t| t.path.clone()) else { return };
    let keep = on || s.tabs.iter().any(|t| t.path == path && t.reading.on);
    s.reading_docs.retain(|p| *p != path);
    if keep {
        s.reading_docs.insert(0, path);
        s.reading_docs.truncate(256);
    }
}

/// Back to the pages if reading (a page tool asked for while reading).
pub fn leave(s: &mut App) {
    if active(s) {
        crate::nav::jump(s, to_page);
    }
}

/// Where the flow is, as the session keeps a place (`tab::Restore`: a page and the fraction
/// down it the view's top sits at). The page view under the flow stays where the switch left it,
/// so without this the session would bring a document left in reading mode back to the page it
/// was switched on, not the one reading got to.
pub fn kept_place(tab: &crate::tab::Tab) -> Option<(usize, f32)> {
    if !tab.reading.on {
        return None;
    }
    let (page, rect) = top(&tab.reading)?;
    let l = &tab.view.layout;
    let h = l.sizes.get(page)?.h * l.zoom + crate::layout::GAP;
    Some((page, ((rect.y0 * l.zoom + crate::layout::GAP) / h).clamp(0.0, 1.0)))
}

/// Where the paragraph at the top of the column starts on the pages.
fn top(r: &Reading) -> Option<(usize, reader_core::Rect)> {
    r.rows.get(r.visible.start..)?.iter().filter(|row| !matches!(row.block.block, Block::Page { .. })).find_map(|row| start(&row.block))
}

/// Land on `spot`: at once when its window is in, else once it's read (the windows there
/// replace those loaded, unless they're neighbours).
fn land(r: &mut Reading, doc: &Document, spot: Spot) {
    if r.doc != doc.id() {
        r.reset();
        r.doc = doc.id();
    }
    let w = window_of(spot.page);
    r.want = Some(spot);
    if !r.rows.is_empty() && (r.lo..r.hi).contains(&w) {
        return;
    }
    if !r.rows.is_empty() && !(w + 1 == r.lo || w == r.hi) {
        r.restart();
        r.want = Some(spot);
        // The column opens there afresh (a loader if the read takes longer than the hold).
        r.from_page = r.from_page && r.entering;
        r.entering = r.on;
        r.asked = Some(Instant::now());
    }
    if r.rows.is_empty() {
        r.lo = w;
        r.hi = w;
    }
    request(r, doc, w);
}

/// Read window `w` on a worker (the measures first, once).
fn request(r: &mut Reading, doc: &Document, w: usize) {
    if r.loading.is_some() || w >= windows(doc) {
        return;
    }
    if r.tx.is_none() {
        let (tx, rx) = channel();
        r.tx = Some(tx);
        r.rx = Some(rx);
        r.cancel = CancelToken::new();
    }
    r.loading = Some((w, Instant::now()));
    let (tx, doc, pass, cancel) = (r.tx.clone().expect("tx"), doc.clone(), r.pass.clone(), r.cancel.clone());
    // The page the reader lands on: its figures first.
    let near = r.want.map_or(w * WINDOW, |s| s.page);
    let cached = r.flowed.get(&w).cloned();
    let need_contents = !r.contents_asked && !r.outline;
    r.contents_asked |= need_contents;
    let _ = crate::background::spawn("reading", move || {
        let wake = crate::ocr::wake;
        let flow = match cached {
            Some(f) => Ok(f),
            None => {
        let pass = match pass {
            Some(p) => p,
            None => match Pass::sample(&doc, &cancel) {
                Ok(p) => {
                    let p = Arc::new(p);
                    let _ = tx.send(Done::Pass(p.clone()));
                    p
                }
                Err(e) => {
                    let _ = tx.send(Done::Window(w, Err(e.to_string())));
                    wake();
                    return;
                }
            },
        };
        let pages: Vec<usize> = (w * WINDOW..((w + 1) * WINDOW).min(doc.page_count())).collect();
        reader_export::flow(&doc, &pages, &pass, &cancel).map_err(|e| e.to_string())
            }
        };
        let mut regions: Vec<(String, usize, reader_core::Rect)> = flow.as_ref().map(|f| f.blocks.iter().enumerate().filter_map(|(i, b)| b.region.map(|(p, rect)| (format!("r{w}.{i}"), p, rect))).collect()).unwrap_or_default();
        regions.sort_by_key(|(_, p, _)| p.abs_diff(near));
        // Each region on the rasteriser's threads (as print's renders): a heavy figure on the
        // calling thread alone took seconds, and the one landed on waited behind the window's
        // others, a white box meanwhile (Figure 5 of attention.pdf: 5-7 s, the CLI 0.18 s).
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1)) as u16;
        let _ = tx.send(Done::Window(w, flow));
        wake();
        // The regions after the text: each drawn at the column's width, sharp on a 2× screen.
        for (key, page, rect) in regions {
            if cancel.is_cancelled() {
                return;
            }
            let scale = (1400.0 / rect.width().max(1.0)).clamp(1.0, 4.0);
            let mut req = RenderRequest::page(page, scale).threads(threads);
            let px = |v: f32| (v * scale).round().max(0.0) as u32;
            req.region = Some(reader_core::PixelRect { x: px(rect.x0), y: px(rect.y0), w: px(rect.width()).max(1), h: px(rect.height()).max(1) });
            if let Ok(b) = doc.render(&req, &cancel) {
                let _ = tx.send(Done::Region(key, b));
                wake();
            }
        }
        if need_contents && let Ok(g) = doc.generate_outline(reader_core::outline::GenerateFrom::Headings, &cancel) {
            let _ = tx.send(Done::Contents(crate::app::outline_rows(&g.items)));
            wake();
        }
    });
}

/// What the workers sent, every frame: true when the view changed.
pub fn poll(s: &mut App, tx: &mut rune::Tx) -> bool {
    let mut changed = false;
    copy::poll(s, tx);
    // A document left in reading mode, opened again: into it once its tab is shown and laid out.
    if s.tab().is_some_and(|t| t.reading.resume && t.doc.is_some() && !t.view.layout.is_empty()) {
        if let Some(t) = s.tab_mut() {
            t.reading.resume = false;
        }
        resume_text(s);
        changed = true;
    }
    // The pointer stayed on Read: read ahead.
    if let Some(at) = s.tab().and_then(|t| t.reading.ahead) {
        if at.elapsed() >= AHEAD {
            if let Some(t) = s.tab_mut() {
                t.reading.ahead = None;
            }
            prefetch(s);
        } else {
            tx.wake_after(AHEAD - at.elapsed());
        }
    }
    for tab in &mut s.tabs {
        let Some(doc) = tab.doc.clone() else { continue };
        let r = &mut tab.reading;
        // The page view's margin mark goes when its time is up.
        if let Some((_, _, at)) = r.page_mark {
            match MARK.checked_sub(at.elapsed()) {
                Some(left) if !left.is_zero() => tx.wake_after(left),
                _ => {
                    r.page_mark = None;
                    changed = true;
                }
            }
        }
        if let Some((_, at)) = &r.landed {
            match MARK.checked_sub(at.elapsed()) {
                Some(left) if !left.is_zero() => tx.wake_after(left),
                _ => {
                    r.landed = None;
                    changed = true;
                }
            }
        }
        if r.on && (r.rows.is_empty() || r.entering) && let Some(a) = r.asked {
            if a.elapsed() < HOLD {
                tx.wake_after(HOLD - a.elapsed());
            } else if !changed {
                changed = true;
            }
        }
        // The document changed under the column (an edit, a save): read again where the reader is.
        if r.on && r.doc != 0 && r.doc != doc.id() {
            let at = top(r);
            r.reset();
            if let Some((page, rect)) = at {
                land(r, &doc, Spot { page, top: rect.y0 });
            }
            changed = true;
        }
        let Some(rx) = &r.rx else { continue };
        let msgs: Vec<Done> = rx.try_iter().collect();
        for m in msgs {
            changed = true;
            match m {
                Done::Pass(p) => r.pass = Some(p),
                Done::Window(w, flow) => {
                    let since = r.loading.take().map(|(_, at)| at.elapsed());
                    let flow = match flow {
                        Ok(f) => f,
                        Err(e) => {
                            tracing::warn!("reading: window {w} of {}: {e}", tab.title);
                            // Nothing more will come for it: show what there is (or the loader's place).
                            r.entering = false;
                            r.want = None;
                            continue;
                        }
                    };
                    tracing::debug!("reading: window {w} ({} blocks) in {:.1} ms", flow.blocks.len(), since.unwrap_or_default().as_secs_f64() * 1000.0);
                    // Kept, the latest last: put in the column or not (read ahead elsewhere).
                    r.flowed_order.retain(|&k| k != w);
                    r.flowed_order.push(w);
                    r.flowed.insert(w, flow.clone());
                    if r.flowed_order.len() > FLOWED {
                        let old = r.flowed_order.remove(0);
                        r.flowed.remove(&old);
                    }
                    let runs = flow.runs;
                    let mut rows: Vec<Row> = flow.blocks.into_iter().enumerate().map(|(i, b)| Row { key: format!("r{w}.{i}"), text: plain(&b.block), block: b, at: images::At::Alone }).collect();
                    images::place_runs(&mut rows, &runs);
                    if r.rows.is_empty() {
                        r.rows = rows;
                        r.lo = w;
                        r.hi = w + 1;
                    } else if w + 1 == r.lo {
                        // Above: the virtual list keeps the reader's row where it is.
                        let n = rows.len();
                        r.rows.splice(0..0, rows);
                        r.lo = w;
                        r.visible = r.visible.start + n..r.visible.end + n;
                    } else if w == r.hi {
                        r.rows.extend(rows);
                        r.hi = w + 1;
                    }
                    // Past KEEP windows, the one at the far end from the window just read goes.
                    if r.hi - r.lo > KEEP {
                        let gone = if w == r.lo { r.hi - 1 } else { r.lo };
                        let prefix = format!("r{gone}.");
                        let before = r.rows.len();
                        r.rows.retain(|row| !row.key.starts_with(&prefix));
                        r.regions.retain(|k, _| !k.starts_with(&prefix));
                        r.flipped.retain(|k| !k.starts_with(&prefix));
                        let n = before - r.rows.len();
                        if gone == r.lo {
                            r.lo += 1;
                            r.visible = r.visible.start.saturating_sub(n)..r.visible.end.saturating_sub(n);
                        } else {
                            r.hi -= 1;
                        }
                    }
                }
                Done::Region(key, b) => {
                    let px = rune::Pixels::new();
                    px.set(b.width, b.height, b.data);
                    r.regions.insert(key, Region { px });
                }
                Done::Contents(rows) => r.contents = Some(rows),
            }
        }
        // A switch or jump whose window is in: its paragraph at the column's top, marked.
        if let Some(spot) = r.want
            && !r.rows.is_empty()
            && (r.lo..r.hi).contains(&window_of(spot.page))
        {
            let key = nearest(&r.rows, spot);
            r.want = None;
            match key {
                // A column not yet shown opens on the paragraph at its top: the rows above it held
                // aside (unmeasured, they'd misplace it), put back once it's in view.
                Some(key) if r.entering => {
                    // The switch's time: from the press to the column (a read ahead's or a kept
                    // window's: no wait; the measures included the first time otherwise).
                    tracing::debug!("reading: shown {:.1} ms after the switch", r.asked.map_or(0.0, |a| a.elapsed().as_secs_f64() * 1000.0));
                    let at = r.rows.iter().position(|x| x.key == key).unwrap_or(0);
                    r.held = r.rows.drain(..at).collect();
                    // To the top from wherever the viewport was the column's last time.
                    tx.scroll_key_to(key.clone(), 0.0);
                    r.entering = false;
                    r.landed = Some((key, Instant::now()));
                    tx.wake_after(MARK);
                }
                // A column in view: there, then checked (`settling`).
                Some(key) => {
                    tx.scroll_key_to(key.clone(), 0.0);
                    r.settling = Some((key, 0));
                    tx.wake_after(SETTLE_STEP);
                }
                None => r.entering = false,
            }
            changed = true;
        } else if !r.held.is_empty() && !r.visible.is_empty() {
            let held = std::mem::take(&mut r.held);
            let n = held.len();
            r.rows.splice(0..0, held);
            r.visible = r.visible.start + n..r.visible.end + n;
            changed = true;
        }
        // The jump goes where the list's estimates put the paragraph; its rows above then measure
        // as they are. Aimed again until it's the first row in view (a few frames, the page view
        // still up for a switch), then shown and marked.
        if let Some((key, n)) = r.settling.take() {
            let at = r.rows.iter().position(|x| x.key == key);
            if at.is_none_or(|i| r.visible.start == i) || n >= 3 {
                r.entering = false;
                r.landed = Some((key, Instant::now()));
                tx.wake_after(MARK);
            } else {
                tx.scroll_key_to(key.clone(), 0.0);
                r.settling = Some((key, n + 1));
                tx.wake_after(SETTLE_STEP);
            }
            changed = true;
        }
        // The next window as the column nears the loaded ones' ends, once it has landed and says
        // what's in view (a window read above while a switch lands would move its paragraph).
        let landed = !r.entering && r.held.is_empty() && r.settling.is_none() && !r.visible.is_empty();
        if r.on && r.loading.is_none() && !r.rows.is_empty() {
            if landed && r.visible.end + NEAR >= r.rows.len() && r.hi < windows(&doc) {
                request(r, &doc, r.hi);
            } else if landed && r.visible.start < NEAR && r.lo > 0 {
                request(r, &doc, r.lo - 1);
            } else if let Some(spot) = r.want
                && !(r.lo..r.hi).contains(&window_of(spot.page))
            {
                let w = window_of(spot.page);
                request(r, &doc, if w < r.lo { r.lo - 1 } else { r.hi });
            }
        }
    }
    changed |= follow_hit(s, tx);
    changed
}

/// The row nearest `spot`: the first of its page that starts at or below it, else its page's last.
fn nearest(rows: &[Row], spot: Spot) -> Option<String> {
    let mut last = None;
    for row in rows {
        // A form's page opens on its number and the note under it, not on its first line.
        if let Block::Page { page, reflows: false, .. } = row.block.block
            && page == spot.page
        {
            return Some(row.key.clone());
        }
        let Some((page, rect)) = start(&row.block) else { continue };
        if matches!(row.block.block, Block::Page { .. }) {
            continue;
        }
        if page == spot.page {
            if rect.y1 >= spot.top {
                return Some(row.key.clone());
            }
            last = Some(row.key.clone());
        } else if page > spot.page {
            return last.or(Some(row.key.clone()));
        }
    }
    last
}

/// The page's spot for a link, a figure or Contents: lands there in the column.
pub fn go(s: &mut App, page: usize, top: Option<f32>) {
    s.goto_open = false;
    let Some(tab) = s.tab_mut() else { return };
    let Some(doc) = tab.doc.clone() else { return };
    land(&mut tab.reading, &doc, Spot { page, top: top.unwrap_or(0.0) });
    s.mark_dirty();
}

/// The page view at a block's place (a figure's "Show on page", a page marker).
pub fn show_on_page(s: &mut App, key: &str) {
    let Some(tab) = s.tab_mut() else { return };
    let at = tab.reading.rows.iter().find(|r| r.key == key).and_then(|r| start(&r.block));
    tab.reading.visible = tab.reading.rows.iter().position(|r| r.key == key).map_or(0..0, |i| i..i + 1);
    to_page(s);
    if let Some((page, rect)) = at {
        s.go_to_page(page, Some((rect.y0 - 24.0).max(0.0)));
    }
}

// ---- Type ----

/// The settings file changed on disk: its reading style, if one is in use.
pub fn reread(s: &mut App) {
    if s.style.is_some() {
        s.style = Some(Style::load());
    }
}

pub fn style(s: &App) -> Style {
    s.style.unwrap_or(Style { step: 0, size: size_of(0), sans: false, theme: Theme::Auto })
}

fn set_style(s: &mut App, f: impl FnOnce(&mut Style)) {
    let mut st = style(s);
    f(&mut st);
    st.step = st.step.clamp(*STEPS.start(), *STEPS.end());
    st.size = size_of(st.step);
    if s.style != Some(st) {
        s.style = Some(st);
        st.save();
        s.mark_dirty();
    }
}

/// ⌘+ and ⌘− in reading mode: the text a step bigger or smaller.
pub fn bigger(s: &mut App) {
    set_style(s, |st| st.step += 1);
}

pub fn smaller(s: &mut App) {
    set_style(s, |st| st.step -= 1);
}

pub fn set_sans(s: &mut App, sans: bool) {
    if !sans {
        ensure_serif_fonts();
    }
    set_style(s, |st| st.sans = sans);
}

static SERIF_REGISTERED: [AtomicBool; 4] = [const { AtomicBool::new(false) }; 4];
static SERIF_GEN: AtomicU8 = AtomicU8::new(0);

/// Registers any available faces of `reader_ops`'s bundled serif family (`Caladea`: Regular,
/// Bold, Italic, BoldItalic) with Rune's font collection so reading mode's Serif setting renders
/// a real serif face in the browser (where Rune only embeds Inter and IBM Plex Mono) and on
/// desktops that lack every system serif in `view::SERIF`.
pub fn sync_serif_fonts() -> bool {
    let mut added = false;
    for (i, face) in reader_ops::edit::text::bundled_serif_faces().into_iter().enumerate() {
        let Some(bytes) = face else { continue };
        if SERIF_REGISTERED[i].load(Ordering::Acquire) {
            continue;
        }
        if !rune::text::add_font(bytes).is_empty() {
            SERIF_REGISTERED[i].store(true, Ordering::Release);
            SERIF_GEN.fetch_add(1, Ordering::AcqRel);
            added = true;
        }
    }
    added
}

/// Ensures the bundled serif fallback faces are registered (native) or being fetched (browser).
pub fn ensure_serif_fonts() {
    sync_serif_fonts();
    #[cfg(target_arch = "wasm32")]
    if SERIF_REGISTERED.iter().any(|r| !r.load(Ordering::Acquire)) {
        crate::edit::text_fonts::fetch_serif();
    }
}

pub fn serif_gen() -> u8 {
    SERIF_GEN.load(Ordering::Acquire)
}

pub fn set_theme(s: &mut App, theme: Theme) {
    set_style(s, |st| st.theme = theme);
}

/// The page at the middle of the column's view, in reading mode (the toolbar's page number, as
/// the iOS and Android readers' "Page N of M"): the last page once the column's end is in view
/// (a short last page never reaches the middle). The place kept is still the top line's.
pub fn current_page(s: &App) -> Option<usize> {
    let tab = s.tab()?;
    let r = &tab.reading;
    if !r.on {
        return None;
    }
    let n = tab.doc.as_ref()?.page_count();
    // At the top of the document (nothing above the view but page markers: a switch or Home opens
    // on the first paragraph, its page's marker just above), its first page: a short cover put
    // page 2 at the middle (the PDF Reference's), as iOS and Android have it.
    let at_top = r.rows.get(..r.visible.start).is_some_and(|above| above.iter().all(|x| matches!(x.block.block, Block::Page { .. })));
    if !r.rows.is_empty() && r.lo == 0 && r.held.is_empty() && !r.visible.is_empty() && at_top {
        return Some(0);
    }
    if !r.rows.is_empty() && r.visible.end >= r.rows.len() && r.hi >= n.div_ceil(WINDOW) {
        return Some(n.saturating_sub(1));
    }
    let mid = (r.visible.start + r.visible.end) / 2;
    r.rows.get(mid..)?.iter().find_map(|row| match row.block.block {
        Block::Page { page, .. } => Some(page),
        _ => start(&row.block).map(|(p, _)| p),
    }).or_else(|| top(r).map(|(p, _)| p))
}

/// The active tab is in reading mode.
pub fn active(s: &App) -> bool {
    s.tab().is_some_and(|t| t.reading.on)
}

// ---- Find ----

/// The search's current hit in the column: the k-th match of its page among that page's rows,
/// its window read first. True when the view changed.
fn follow_hit(s: &mut App, tx: &mut rune::Tx) -> bool {
    let Some(tab) = s.tab_mut() else { return false };
    let r = &mut tab.reading;
    if !r.on || tab.search.current == r.shown_hit {
        return false;
    }
    let Some((page, k)) = tab.search.current else {
        r.shown_hit = None;
        return false;
    };
    let Some(doc) = tab.doc.clone() else { return false };
    if !(r.lo..r.hi).contains(&window_of(page)) {
        land(r, &doc, Spot { page, top: 0.0 });
        return true;
    }
    if let Some((key, _)) = hit_row(r, &tab.search.query, page, k) {
        tx.scroll_center_in("reading", format!("{key}/hit"));
        r.shown_hit = Some((page, k));
        return true;
    }
    false
}

/// The row holding the k-th match on `page`, and the match's byte range in its text.
pub fn hit_row(r: &Reading, query: &str, page: usize, k: usize) -> Option<(String, std::ops::Range<usize>)> {
    let mut n = 0;
    for row in r.rows.iter().filter(|row| start(&row.block).is_some_and(|(p, _)| p == page)) {
        for m in matches(&row.text, query) {
            if n == k {
                return Some((row.key.clone(), m));
            }
            n += 1;
        }
    }
    None
}

/// Where `query` is in `text`, ignoring case: byte ranges of `text` (a letter whose lower case
/// is longer, as some are, still maps back to its own bytes).
pub fn matches(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut lower = String::with_capacity(text.len());
    // For each byte of `lower`, the start of the character of `text` it came from.
    let mut back = Vec::with_capacity(text.len() + 1);
    for (at, ch) in text.char_indices() {
        for l in ch.to_lowercase() {
            for _ in 0..l.len_utf8() {
                back.push(at);
            }
            lower.push(l);
        }
    }
    back.push(text.len());
    // The end of the character of `text` that lower byte `b` came from.
    let end_of = |b: usize| -> usize {
        let s = back[b];
        s + text[s..].chars().next().map_or(0, char::len_utf8)
    };
    lower.match_indices(&q).map(|(a, m)| back[a]..end_of(a + m.len() - 1)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serif_and_sans_resolve_distinct_families_without_system_fonts() {
        let serif_style = Style { step: 0, size: size_of(0), sans: false, theme: Theme::Auto };
        let sans_style = Style { sans: true, ..serif_style };
        let serif_body = view::body(&serif_style);
        let sans_body = view::body(&sans_style);
        assert_ne!(serif_body.family, sans_body.family);

        // 1. Isolated text system with OS system fonts disabled (mirrors the browser build and
        //    minimal desktops): without bundled serif faces, SERIF falls back to Inter; once
        //    reader_ops' bundled Caladea faces are registered, SERIF resolves to Caladea across
        //    all four weights/styles while Sans stays Inter.
        let mut isolated = rune::text::TextSystem::with_config(rune::text::FontConfig::new().system_fonts(false));
        assert_eq!(isolated.resolved_family(serif_body.family).as_deref(), Some("Inter"));
        let faces = reader_ops::edit::text::bundled_serif_faces();
        assert!(faces.iter().all(Option::is_some), "all four Caladea faces available on native");
        for bytes in faces.into_iter().flatten() {
            assert_eq!(isolated.add_font_bytes(bytes), vec!["Caladea"]);
        }
        assert_eq!(isolated.resolved_family(serif_body.family).as_deref(), Some("Caladea"));
        assert_eq!(isolated.resolved_family(sans_body.family).as_deref(), Some("Inter"));

        let sample = "Reading mode serif test.";
        for (weight, italic) in [(400.0, false), (650.0, false), (400.0, true), (650.0, true)] {
            let mut st = serif_body;
            st.weight = weight;
            st.italic = italic;
            let layout = isolated.layout_rich(sample, &[], st, 1.0, None);
            let shaped = rune::text::resolved_family_of(&rune::text::TextLayout::Single(layout));
            assert_eq!(shaped.as_deref(), Some("Caladea"), "weight={weight} italic={italic}");
        }

        // 2. Process-wide registration used by live windows: ensure_serif_fonts() registers all
        //    four faces into Rune so a real TextSystem resolves distinct serif vs sans families.
        ensure_serif_fonts();
        assert_eq!(serif_gen(), 4);
        let mut live = rune::text::TextSystem::default();
        live.follow_full_faces();
        let live_serif = live.resolved_family(serif_body.family).expect("live serif resolves");
        let live_sans = live.resolved_family(sans_body.family).expect("live sans resolves");
        assert_ne!(live_serif, live_sans, "serif ({live_serif}) must differ from sans ({live_sans})");
        assert_eq!(live_sans, "Inter");
    }
}
