//! Camera, scroll, zoom, pinch, layout transitions, overlay scrollbars, and document search state
//! for a PDF viewport.

use crate::background::Lane;
use crate::layout::{Arrange, GAP, Layout, MAX_ZOOM, MIN_ZOOM, row_size};
use crate::nav::{Nav, Spot};
use reader_core::{CancelToken, Document, FindEvent, FindProgress, FindRequest, PageMatches, PageTheme, Point, Query, SearchHit, SearchOptions, Selection, Size};
use rune::time::Instant;
use rune::{GesturePhase, Live, Spring, Waker, WheelEvent};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// The spring a pull past the ends returns on (the view's offset binding).
pub const RETURN: Spring = Spring::new(0.4, 0.0);
/// Points of pull that show nothing, so stray motion doesn't start a stretch (WebKit's).
const SLACK: f32 = 10.0;
/// A coast that reaches an end overshoots by this many of its last deltas (before the rubber
/// band), held this long before it returns.
const BOUNCE: f32 = 6.0;
const BOUNCE_HOLD: Duration = Duration::from_millis(50);
/// A pause that ends a gesture from a device without phases (most trackpads off macOS).
const IDLE: Duration = Duration::from_millis(100);
/// The spring pages move on to their places in a new layout, zooming or changing pages per row:
/// no bounce, about .3 s.
pub const MOVE: Spring = Spring::new(0.3, 0.0);
/// The spring pages leaving the view move on: a fifth faster.
pub const EXIT: Spring = Spring::new(0.24, 0.0);

/// A page moving to its place in a new layout (`View::rearrange`): it's drawn at its new place,
/// its live offset and scale starting where it was and springing to `to`. A page coming into
/// view slides in at its new size from where it was in the old layout, one leaving it slides
/// out at the size it was toward its new place, either no further off the view than just past
/// its edge; only the pages that stay change size. Released a frame after the view that binds
/// them.
pub struct Flip {
    pub offset: Live<[f32; 2]>,
    pub scale: Live<f32>,
    pub opacity: Live<f32>,
    pub spring: Spring,
    /// Coming into the view or leaving it: drawn under the pages that stay.
    pub passing: bool,
    /// Leaving the view: drawn from its preview alone, on its way off.
    pub leaving: bool,
    /// Where it started and where it goes (offset, scale), and how fast it started (per
    /// second: a change picked up mid-flight keeps its pages' speed), for picking it up again.
    from: ([f32; 2], f32),
    to: ([f32; 2], f32),
    speed: ([f32; 2], f32),
    /// The offsets of what's drawn over the page at one size (notes' markers, `Flip::mark`).
    marks: std::sync::Mutex<Vec<Mark>>,
    /// Gone to rest (`View::release_flips`): a mark asked for after starts where it goes.
    released: std::sync::atomic::AtomicBool,
}

/// The view state a set of layout flips belongs to (`View::rearrange`). Checked in one place
/// (`View::flips_live`): any scroll, layout or viewport change invalidates the flips so a
/// `leaving` flip can never suppress or displace a page that is now in view.
#[derive(Clone, Copy, PartialEq, Eq)]
struct FlipKey {
    scroll: [u32; 2],
    zoom: u32,
    size: [u32; 2],
    arrange: Arrange,
    pages: usize,
    viewport: [u32; 2],
}

/// What's drawn over a moving page at one size (`Flip::mark`): its key, the page point it's held
/// at, its offset, and where that goes and how fast it starts.
struct Mark {
    key: usize,
    at: [f32; 2],
    live: Live<[f32; 2]>,
    to: [f32; 2],
    speed: [f32; 2],
}

impl Flip {
    /// The offset for something drawn over this page at one size whatever the page's scale (a
    /// note's marker), held at page point `at` (view points, in the new layout), placed at
    /// `at` beside the page rather than in it: the page's offset plus how far its scale moves
    /// that point. A spring is linear, so it moves exactly as that point of the page does.
    pub fn mark(&self, key: usize, at: [f32; 2]) -> Live<[f32; 2]> {
        let mut marks = self.marks.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = marks.iter().find(|m| m.key == key && m.at == at) {
            return m.live.clone();
        }
        let along = |(o, s): ([f32; 2], f32), d: f32| [o[0] + (s - d) * at[0], o[1] + (s - d) * at[1]];
        let (from, to, speed) = (along(self.from, 1.0), along(self.to, 1.0), along(self.speed, 0.0));
        let released = self.released.load(std::sync::atomic::Ordering::Relaxed);
        let live = Live::new(if released { to } else { from });
        marks.push(Mark { key, at, live: live.clone(), to, speed });
        live
    }
}

/// Where a trackpad gesture is (`View::wheel`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Gesture {
    #[default]
    Idle,
    /// The fingers are down: the axes the gesture moves (x, y), None until its first delta
    /// picks them, and for a device without phases when its last delta came.
    Fingers { axes: Option<[bool; 2]>, unphased: Option<Instant> },
    /// The coast after the fingers lifted, on their axes.
    Momentum { axes: Option<[bool; 2]> },
    /// A pull returning (`RETURN`) from the offset it was drawn at since `at`; what is left
    /// of the gesture's coast is dropped.
    Return { from: [f32; 2], at: Instant },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    #[default]
    Width,
    Page,
    None,
}

impl Fit {
    pub fn as_str(self) -> &'static str {
        match self {
            Fit::Width => "width",
            Fit::Page => "page",
            Fit::None => "none",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "page" => Fit::Page,
            "none" => Fit::None,
            _ => Fit::Width,
        }
    }
}

/// What search background workers send back to the view.
pub enum SearchMsg {
    /// A page with matches, in search order (from the current page on, then wrapping).
    Page(PageMatches),
    Progress(FindProgress),
    /// A page's hit rectangles, resolved on the worker.
    Resolved(usize, Vec<SearchHit>),
    Done,
}

/// Document search state. The core text index finds matches across pages; this struct holds
/// per-page match counts and resolved rectangles only for pages requested by the viewport.
#[derive(Default)]
pub struct Search {
    pub query: String,
    /// The query couldn't be compiled (a bad regular expression).
    pub error: Option<String>,
    /// Matches per page, for pages with any.
    pub pages: BTreeMap<usize, usize>,
    pub progress: FindProgress,
    /// The current hit: its page and its index on the page.
    pub current: Option<(usize, usize)>,
    /// The last jump went to the previous hit: the hit pages that way are prefetched.
    pub back: bool,
    /// Hit rectangles of the pages asked for (on screen, or the current hit's).
    pub resolved: HashMap<usize, Vec<SearchHit>>,
    pub asked: HashSet<usize>,
    pub cancel: Option<CancelToken>,
    pub rx: Option<Receiver<SearchMsg>>,
    pub resolve: Option<Lane<usize>>,
    pub done: bool,
    /// A new query's search, and when it started, while this one stays shown.
    pub next: Option<(Box<Search>, Instant)>,
    /// The document's layers changed since this search ran.
    pub stale: bool,
}

impl Search {
    pub fn new(query: String) -> Self {
        Self { query, ..Default::default() }
    }

    pub fn hits_on(&self, page: usize) -> &[SearchHit] {
        self.resolved.get(&page).map_or(&[], |v| v.as_slice())
    }

    /// Hits found so far.
    pub fn total(&self) -> usize {
        self.pages.values().sum()
    }

    /// The current hit's place among all hits (0-based).
    pub fn position(&self) -> Option<usize> {
        let (p, k) = self.current?;
        Some(self.pages.range(..p).map(|(_, c)| c).sum::<usize>() + k)
    }

    /// The next `n` pages with hits after the current hit's, the way the last jump went, wrapping
    /// around as jumps do.
    pub fn ahead(&self, n: usize) -> Vec<usize> {
        let Some((p, _)) = self.current else { return Vec::new() };
        if self.back {
            self.pages.range(..p).rev().chain(self.pages.range(p + 1..).rev()).map(|(p, _)| *p).take(n).collect()
        } else {
            self.pages.range(p + 1..).chain(self.pages.range(..p)).map(|(p, _)| *p).take(n).collect()
        }
    }

    /// Resolve a page's hit rectangles on the worker, once.
    pub fn want(&mut self, page: usize) {
        if self.pages.contains_key(&page)
            && self.asked.insert(page)
            && let Some(lane) = &self.resolve
        {
            lane.send(page);
        }
    }

    /// A page's rectangles resolved inline (e.g. the current hit's page before the worker finishes).
    pub fn put(&mut self, page: usize, hits: Vec<SearchHit>) {
        self.asked.insert(page);
        self.resolved.insert(page, hits);
    }

    /// Drop cached hit state for pages at or past `page_count` (e.g. after deleting trailing pages).
    pub fn retain_pages(&mut self, page_count: usize) {
        self.pages.retain(|&p, _| p < page_count);
        self.resolved.retain(|&p, _| p < page_count);
        self.asked.retain(|&p| p < page_count);
        if self.current.is_some_and(|(p, _)| p >= page_count) {
            self.current = None;
        }
        if let Some((next, _)) = &mut self.next {
            next.retain_pages(page_count);
        }
    }

    pub fn stop(&mut self) {
        if let Some(c) = self.cancel.take() {
            c.cancel();
        }
        self.rx = None;
        self.resolve = None;
        if let Some((mut next, _)) = self.next.take() {
            next.stop();
        }
    }

    /// Start searching `doc` for `query` starting from `from_page`, keeping the previous results
    /// visible until the new search yields its first page or finishes (150 ms hold).
    pub fn start(&mut self, doc: Option<&Document>, query: String, from_page: usize, waker: Option<Waker>) {
        self.stop();
        let mut shown = std::mem::replace(self, Search::new(query.clone()));
        shown.stale = false;
        let Some(doc) = doc.cloned() else { return };
        if query.trim().is_empty() {
            return;
        }
        let q = match Query::new(&query, SearchOptions::default()) {
            Ok(q) => q,
            Err(e) => {
                self.error = Some(e.to_string());
                self.done = true;
                return;
            }
        };
        let (tx, rx) = channel();
        let cancel = CancelToken::new();
        self.rx = Some(rx);
        self.cancel = Some(cancel.clone());
        let wake = move || {
            if let Some(w) = &waker {
                w();
            }
        };
        {
            let (doc, q, tx, cancel, wake) = (doc.clone(), q.clone(), tx.clone(), cancel.clone(), wake.clone());
            if let Ok(lane) = Lane::new("search-resolve", move |page: usize| {
                reader_core::memtag::set(reader_core::memtag::Tag::Index);
                if cancel.is_cancelled() {
                    return false;
                }
                let hits = doc.find_on_page(page, &q, usize::MAX).and_then(|(_, m)| doc.resolve_matches(page, &m)).unwrap_or_default();
                if tx.send(SearchMsg::Resolved(page, hits)).is_err() {
                    return false;
                }
                wake();
                true
            }) {
                self.resolve = Some(lane);
            }
        }
        let next = std::mem::replace(self, shown);
        self.next = Some((Box::new(next), Instant::now()));
        let _ = crate::background::spawn("search", move || {
            reader_core::memtag::set(reader_core::memtag::Tag::Index);
            let req = FindRequest { start: from_page, ..FindRequest::new(q) };
            let _ = doc.find(&req, &cancel, |e| {
                let msg = match e {
                    FindEvent::Page(p) => SearchMsg::Page(p),
                    FindEvent::Progress(p) => SearchMsg::Progress(p),
                };
                let ok = tx.send(msg).is_ok();
                wake();
                ok
            });
            let _ = tx.send(SearchMsg::Done);
            wake();
        });
    }

    /// Drain pending search messages. Returns `(changed, should_jump_to_first_hit)`.
    pub fn drain(&mut self, vis: std::ops::RangeInclusive<usize>, page_count: usize) -> (bool, bool) {
        let search = self.next.as_ref().map_or(&*self, |(next, _)| &**next);
        let Some(rx) = &search.rx else { return (false, false) };
        let mut msgs = Vec::new();
        while let Ok(m) = rx.try_recv() {
            msgs.push(m);
        }
        if msgs.is_empty() {
            return (false, false);
        }
        if let Some((_, at)) = &self.next
            && at.elapsed() < Duration::from_millis(150)
            && !msgs.iter().any(|m| matches!(m, SearchMsg::Page(_) | SearchMsg::Done))
        {
            return (false, false);
        }
        if let Some((next, _)) = self.next.take() {
            *self = *next;
        }
        let mut first_page = false;
        for m in msgs {
            match m {
                SearchMsg::Page(p) => {
                    if p.page >= page_count {
                        continue;
                    }
                    first_page |= self.pages.is_empty();
                    self.pages.insert(p.page, p.count);
                    if vis.contains(&p.page) {
                        self.want(p.page);
                    }
                }
                SearchMsg::Progress(p) => self.progress = p,
                SearchMsg::Resolved(page, hits) => {
                    if page < page_count {
                        self.resolved.insert(page, hits);
                    }
                }
                SearchMsg::Done => self.done = true,
            }
        }
        (true, first_page && self.current.is_none())
    }

    /// Step to the next or previous match relative to `current_page`, resolving its hit rectangles
    /// inline if not yet cached. Returns the target `(page, hit_index, top_y)` when a match exists.
    pub fn step(&mut self, doc: Option<&Document>, current_page: usize, forward: bool) -> Option<(usize, usize, Option<f32>)> {
        let (first, last, last_n) = {
            let (&first, _) = self.pages.first_key_value()?;
            let (&last, &last_n) = self.pages.last_key_value()?;
            (first, last, last_n)
        };
        let next = match self.current {
            None => (self.pages.range(current_page..).next().map_or(first, |(p, _)| *p), 0),
            Some((p, k)) if forward => match self.pages.get(&p) {
                Some(&n) if k + 1 < n => (p, k + 1),
                _ => (self.pages.range(p + 1..).next().map_or(first, |(p, _)| *p), 0),
            },
            Some((p, k)) => match k.checked_sub(1) {
                Some(k) if self.pages.contains_key(&p) => (p, k),
                _ => self.pages.range(..p).next_back().map_or((last, last_n.saturating_sub(1)), |(p, n)| (*p, n.saturating_sub(1))),
            },
        };
        self.current = Some(next);
        self.back = !forward;
        let (p, k) = next;
        if !self.resolved.contains_key(&p)
            && let (Some(doc), Ok(q)) = (doc, Query::new(&self.query, SearchOptions::default()))
        {
            let hits = doc.find_on_page(p, &q, usize::MAX).and_then(|(_, m)| doc.resolve_matches(p, &m)).unwrap_or_default();
            self.put(p, hits);
        }
        let top = self.hits_on(p).get(k).and_then(|h| h.rects.first()).map(|r| r.y0);
        Some((p, k, top))
    }
}

/// Where to put the view once a document is open (from a saved session).
#[derive(Clone, Copy, Debug)]
pub struct Restore {
    pub page: usize,
    pub page_offset: f32,
    pub zoom: f32,
    /// Pages per row, whether the reader locked it, and the spread options the reader chose
    /// (unset: as the file asks).
    pub per_row: u8,
    pub per_row_locked: bool,
    pub cover: Option<bool>,
    pub r2l: Option<bool>,
}

/// The parts of the view that, when they change, need the view rebuilt (rather than only the
/// live camera values moved).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VisKey {
    pub first: usize,
    pub last: usize,
    pub current: usize,
    pub cell: (i32, i32),
}

/// The zoom a fit mode gives page `page` arranged as `a` (none in the grid, whose zoom is its
/// own): that page, or its row in a spread, fills the view rather than the document's widest
/// page, so one oversized page leaves the rest at their fit, and a page cropped small fits as a
/// close-up.
pub fn fit_zoom_of(sizes: &[Size], page: usize, a: Arrange, fit: Fit, viewport: [f32; 2]) -> Option<f32> {
    let m = row_size(sizes, a, page);
    if m.w <= 0.0 || viewport[0] <= 0.0 || a.grid() {
        return None;
    }
    let cols = if a.per_row == 2 { 2.0 } else { 1.0 };
    let zw = (viewport[0] - (cols + 1.0) * GAP) / (cols * m.w);
    let zh = (viewport[1] - 2.0 * GAP) / m.h.max(1.0);
    let zoom = match fit {
        Fit::Width => zw.min(zh.max(4.0)),
        Fit::Page => zw.min(zh),
        Fit::None => return None,
    };
    Some(zoom.clamp(MIN_ZOOM, MAX_ZOOM))
}

/// The layout and scroll a freshly opened document starts at: a saved position, or the top at
/// the fit zoom of the page it opens at.
pub fn initial_view(sizes: std::sync::Arc<Vec<Size>>, fit: Fit, restore: Option<Restore>, arrange: Arrange, viewport: [f32; 2], scale: f32) -> (Layout, [f32; 2]) {
    let page = restore.map_or(0, |r| r.page);
    let zoom = match restore {
        Some(r) if fit == Fit::None => r.zoom,
        _ => fit_zoom_of(&sizes, page, arrange, if fit == Fit::Page { Fit::Page } else { Fit::Width }, viewport).unwrap_or(1.0),
    };
    let layout = Layout::arranged(sizes, zoom.clamp(MIN_ZOOM, MAX_ZOOM), viewport, scale, arrange);
    let mut scroll = [(layout.width - viewport[0]).max(0.0) * 0.5, 0.0];
    if let Some(r) = restore
        && r.page < layout.len()
    {
        let h = layout.sizes[r.page].h * layout.zoom;
        scroll[1] = layout.tops[r.page] - GAP + r.page_offset * (h + GAP);
    }
    let maxy = (layout.height - viewport[1]).max(0.0);
    scroll[1] = ((scroll[1].clamp(0.0, maxy)) * scale).round() / scale;
    scroll[0] = (scroll[0] * scale).round() / scale;
    (layout, scroll)
}

/// How far a pull of `over` points past an end shows: UIScrollView's curve, giving less the
/// further it's pulled and never past `size`, after `SLACK`.
fn band(over: f32, size: f32) -> f32 {
    let o = (over.abs() - SLACK).max(0.0);
    if o == 0.0 || size <= 0.0 { 0.0 } else { over.signum() * (1.0 - 1.0 / (o * 0.55 / size + 1.0)) * size }
}

/// The pull that shows as `b` (`band`'s inverse).
fn unband(b: f32, size: f32) -> f32 {
    if b.abs() < 0.1 || size <= 0.0 {
        return 0.0;
    }
    let s = b.abs().min(size * 0.99);
    b.signum() * (s * size / ((size - s) * 0.55) + SLACK)
}

/// Overlay scroll bar geometry constants. Hovered or held, the thumb grows a third and takes
/// `scrollbar_hot`: at 10 it read as a heavy capsule beside the slim resting one (#570). The
/// pointer finds it by `BAR_STRIP`, not by its width.
pub const BAR_W: f32 = 6.0;
pub const BAR_W_HOT: f32 = 8.0;
const BAR_INSET: f32 = 2.0;
pub const BAR_STRIP: f32 = 14.0;
pub const BAR_REVEAL: f32 = 20.0;
const BARS_HOLD: Duration = Duration::from_millis(800);

/// Where a scroll bar's thumb runs along its edge: the track's start and length, the thumb's
/// place on it and its length, and how far the view scrolls on that axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarTrack {
    pub start: f32,
    pub len: f32,
    pub at: f32,
    pub thumb: f32,
    pub max: f32,
}

impl BarTrack {
    /// The scroll that puts the thumb's top at `top` along the track, ends included: the pages
    /// follow the thumb 1:1 in proportion.
    pub fn scroll_at(&self, top: f32) -> f32 {
        let travel = self.len - self.thumb;
        if travel <= 0.0 {
            return 0.0;
        }
        ((top - self.start) / travel).clamp(0.0, 1.0) * self.max
    }
}

/// Where a view is: its layout, zoom, fit, scroll and the grid's current page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub arrange: Arrange,
    pub zoom: f32,
    pub fit: Fit,
    pub scroll: [f32; 2],
    pub current: Option<usize>,
}

/// How long a notched mouse wheel's step glides (`View::notch`): Rune's own scroll views' and
/// Chromium's fast-start curve.
const NOTCH_GLIDE: f64 = 0.24;

/// A notched mouse wheel's step on its way: from `from` at `start` (the frame clock, seconds)
/// to `to`, last put at `last`, in a layout `size` points across and down.
struct Notch {
    start: f64,
    from: [f32; 2],
    last: [f32; 2],
    to: [f32; 2],
    size: [f32; 2],
}

/// A view of a document (a pane's camera): its zoom, fit, layout, scroll, pinch and rubber band,
/// selection and Back/Forward.
pub struct View {
    /// Page colours, independent of the surrounding interface.
    pub page_theme: PageTheme,
    pub layout: Layout,
    pub fit: Fit,
    /// The view's top-left in content points (at `layout.zoom`).
    pub scroll: [f32; 2],
    /// Content y the world element is placed from, so coordinates stay small in long files.
    pub origin_y: f32,
    /// Extra scale while a pinch is in progress (1 at rest), and when it last moved and where
    /// the fingers were.
    pub pinch: f32,
    pub pinch_at: Option<(Instant, [f32; 2])>,
    pub offset: Live<[f32; 2]>,
    pub scale: Live<f32>,
    /// One over `scale`: what's drawn at one size over the pages (notes' markers) undoes the
    /// pinch with it, set with it.
    pub unscale: Live<f32>,
    /// How far a trackpad has pulled the view past the content's ends, in points before the
    /// rubber band's resistance: positive past the end, negative before the start. Only the
    /// live offset shows it; `scroll` stays inside the content.
    pub over: [f32; 2],
    pub gesture: Gesture,
    /// The spread options the reader chose, unset while they follow the file's `/PageLayout`
    /// and `/Direction`.
    pub cover: Option<bool>,
    pub r2l: Option<bool>,
    /// The grid's current page (ringed), while it's on screen; otherwise the one in view is.
    pub current: Option<usize>,
    /// Pages per row the reader locked (unset: Auto, zooming steps between counts).
    pub per_row_locked: bool,
    /// The layout before the grid (with its zoom, fit and locked count), where opening a page
    /// goes back to.
    pub back: Option<(Arrange, f32, Fit, bool)>,
    /// Where a zoom out began, and where it has left the view since.
    pub zoomed_from: Option<(Place, Place)>,
    /// Pages moving to a new layout, `flip_first` onwards; released after `flip_arm` polls,
    /// at `flip_at`, and valid only while the view still matches `flip_for`.
    pub flips: Vec<Flip>,
    pub flip_first: usize,
    pub flip_arm: u8,
    pub flip_at: Option<Instant>,
    flip_for: Option<FlipKey>,
    /// When the last trackpad or wheel scroll came.
    pub wheel_at: Option<Instant>,
    // Pixel wheel deltas can be smaller than one device pixel. Snap the
    // displayed position, carrying the fractional remainder into the next event.
    #[cfg(target_arch = "wasm32")]
    wheel_fraction: [f32; 2],
    notch: Option<Notch>,
    /// The overlay scroll bars' thumbs (vertical, horizontal) in the viewer's points, and how
    /// much they show.
    pub bars: [Live<[f32; 4]>; 2],
    pub bars_shown: Live<f32>,
    /// The pointer near a scroll bar's edge (it holds an overlay bar up), on a bar's strip (its
    /// axis: 0 across, 1 down), and a press holding a bar: its axis and how far down its thumb
    /// it caught it.
    pub bar_near: bool,
    pub bar_hover: Option<usize>,
    pub bar_press: Option<(usize, f32)>,
    /// Bitmask of scroll-bar pointer regions currently hovered: 1 pane, 2 right gutter, 4 bottom gutter.
    pub bar_in: u8,
    pub selection: Option<Selection>,
    pub restore: Option<Restore>,
    pub vis: VisKey,
    /// Laid out for a real viewport (not yet when the document beat the first layout).
    pub placed: bool,
    /// Back and Forward history and per-page link cache.
    pub nav: Nav,
    /// The size of the pane showing it, in points.
    pub viewport: [f32; 2],
}

impl Default for View {
    fn default() -> Self {
        Self::new()
    }
}

impl View {
    pub fn new() -> Self {
        Self {
            page_theme: PageTheme::Original,
            layout: Layout::default(),
            fit: Fit::Width,
            scroll: [0.0, 0.0],
            origin_y: 0.0,
            pinch: 1.0,
            pinch_at: None,
            offset: Live::new([0.0, 0.0]),
            scale: Live::new(1.0),
            unscale: Live::new(1.0),
            over: [0.0, 0.0],
            gesture: Gesture::Idle,
            cover: None,
            r2l: None,
            current: None,
            per_row_locked: false,
            back: None,
            zoomed_from: None,
            flips: Vec::new(),
            flip_first: 0,
            flip_arm: 0,
            flip_at: None,
            flip_for: None,
            wheel_at: None,
            #[cfg(target_arch = "wasm32")]
            wheel_fraction: [0.; 2],
            notch: None,
            bars: [Live::new([0.0; 4]), Live::new([0.0; 4])],
            bars_shown: Live::new(0.0),
            bar_near: false,
            bar_hover: None,
            bar_press: None,
            bar_in: 0,
            selection: None,
            restore: None,
            vis: VisKey::default(),
            placed: false,
            nav: Nav::default(),
            viewport: [0.0, 0.0],
        }
    }

    pub fn zoom(&self) -> f32 {
        self.layout.zoom
    }

    pub fn place(&self) -> Place {
        Place { arrange: self.layout.arrange, zoom: self.layout.zoom, fit: self.fit, scroll: self.scroll, current: self.current }
    }

    /// Snapshot of the current position for Back/Forward navigation history.
    pub fn spot(&self) -> Option<Spot> {
        let l = &self.layout;
        if l.is_empty() {
            return None;
        }
        let page = l.page_at(self.scroll[1]);
        Some(Spot {
            page,
            at: [(self.scroll[0] - l.lefts[page]) / l.zoom, (self.scroll[1] - l.tops[page]) / l.zoom],
            zoom: l.zoom,
            fit: self.fit,
            arrange: l.arrange,
            per_row_locked: self.per_row_locked,
            current: self.current.filter(|_| l.arrange.grid()),
        })
    }

    /// Restore a saved [`Spot`] (Back/Forward navigation).
    pub fn restore_spot(&mut self, to: Spot, viewport: [f32; 2], scale: f32) {
        if self.layout.is_empty() {
            return;
        }
        self.stop_notch();
        let page = to.page.min(self.layout.len() - 1);
        let zoom = match to.fit {
            Fit::None => to.zoom,
            f => fit_zoom_of(&self.layout.sizes, page, to.arrange, f, viewport).unwrap_or(to.zoom),
        };
        self.fit = to.fit;
        let from = self.layout.arrange;
        if to.arrange.grid() && !from.grid() {
            self.back = Some((from, self.layout.zoom, self.fit, self.per_row_locked));
        }
        self.per_row_locked = to.per_row_locked;
        if (zoom - self.layout.zoom).abs() > 1e-4 || to.arrange != from {
            self.layout = Layout::arranged(self.layout.sizes.clone(), zoom, viewport, scale, to.arrange);
        }
        self.current = to.current.filter(|_| to.arrange.grid());
        let l = &self.layout;
        self.scroll = [l.lefts[page] + to.at[0] * l.zoom, l.tops[page] + to.at[1] * l.zoom];
        self.apply_scroll(viewport, scale);
    }

    /// The zoom a fit mode gives for a viewport.
    pub fn fit_zoom(&self, fit: Fit, viewport: [f32; 2]) -> Option<f32> {
        self.fit_zoom_in(self.layout.arrange, fit, viewport)
    }

    /// The zoom a fit mode gives arranged as `a`, for the page in view (`fit_zoom_of`).
    pub fn fit_zoom_in(&self, a: Arrange, fit: Fit, viewport: [f32; 2]) -> Option<f32> {
        fit_zoom_of(&self.layout.sizes, self.current_page(viewport), a, fit, viewport)
    }

    /// Puts the pages' middle across in the view's.
    pub fn centre_across(&mut self, viewport: [f32; 2]) {
        self.scroll[0] = (self.layout.width - viewport[0]).max(0.0) * 0.5;
    }

    /// The document's exact page sizes replace provisional ones: re-lay out, keeping the page
    /// at the top of the view where it is.
    pub fn set_sizes(&mut self, sizes: std::sync::Arc<Vec<Size>>, viewport: [f32; 2], scale: f32) {
        if sizes.len() != self.layout.len() && !self.layout.is_empty() {
            let width = self.layout.width;
            self.layout = Layout::arranged(sizes, self.layout.zoom.max(MIN_ZOOM), [viewport[0].max(1.0), viewport[1]], scale, self.layout.arrange);
            self.scroll[0] += (self.layout.width - width) * 0.5;
            self.apply_scroll(viewport, scale);
            return;
        }
        if !self.placed {
            self.layout = Layout::arranged(sizes, 1.0, [viewport[0].max(1.0), viewport[1]], scale, self.layout.arrange);
            return;
        }
        self.relay(sizes, |p| p, viewport, scale);
    }

    /// New page sizes, page `p` now `moved(p)`: re-lay out, keeping the page at the top of the
    /// view where it is, and the pages' middle where it is across.
    pub fn relay(&mut self, sizes: std::sync::Arc<Vec<Size>>, moved: impl Fn(usize) -> usize, viewport: [f32; 2], scale: f32) {
        let l = &self.layout;
        let top = if !l.is_empty() { l.page_at(self.scroll[1]) } else { 0 };
        let frac = if !l.is_empty() { (self.scroll[1] - l.tops[top]) / (l.sizes[top].h * l.zoom + GAP) } else { 0.0 };
        let focus = self.current_page(viewport);
        let (a, zoom, width, was) = (l.arrange, l.zoom, l.width, row_size(&l.sizes, l.arrange, focus));
        let (top, focus) = (moved(top), moved(focus));
        let vp = [viewport[0].max(1.0), viewport[1]];
        self.layout = Layout::arranged(sizes, zoom, vp, scale, a);
        let refit = if row_size(&self.layout.sizes, a, focus) != was { fit_zoom_of(&self.layout.sizes, focus, a, self.fit, viewport) } else { None };
        if let Some(z) = refit.filter(|z| (z - zoom).abs() > 1e-4) {
            self.layout = Layout::arranged(self.layout.sizes.clone(), z, vp, scale, a);
            self.centre_across(viewport);
            self.go_to(focus, None, viewport, scale);
            return;
        }
        let l = &self.layout;
        if top < l.len() {
            self.scroll[1] = l.tops[top] + frac * (l.sizes[top].h * l.zoom + GAP);
        }
        self.scroll[0] += (l.width - width) * 0.5;
        self.apply_scroll(viewport, scale);
    }

    /// Clamp the scroll to the content and push it to the live offset, on whole device pixels.
    pub fn apply_scroll(&mut self, viewport: [f32; 2], scale: f32) {
        #[cfg(target_arch = "wasm32")]
        { self.wheel_fraction = [0.; 2]; }
        let scale = scale.max(0.1);
        let maxx = (self.layout.width - viewport[0]).max(0.0);
        let maxy = (self.layout.height - viewport[1]).max(0.0);
        let snap = |v: f32| (v * scale).round() / scale;
        self.scroll = [snap(self.scroll[0].clamp(0.0, maxx)), snap(self.scroll[1].clamp(0.0, maxy))];
        if self.layout.width <= viewport[0] {
            self.scroll[0] = 0.0;
        }
        let to = self.shown_offset(viewport);
        if self.offset.get() != to {
            self.offset.snap(to);
        }
        self.scale.set(1.0);
        self.unscale.set(1.0);
        self.pinch = 1.0;
        self.place_bars(viewport);
    }

    /// The world's offset: the scroll, and any pull past the ends through the rubber band.
    fn shown_offset(&self, viewport: [f32; 2]) -> [f32; 2] {
        [-self.scroll[0] - band(self.over[0], viewport[0]), -(self.scroll[1] - self.origin_y) - band(self.over[1], viewport[1])]
    }

    /// Whether a wheel event is a notched mouse wheel's step, which glides (`Self::notch`) as
    /// browsers and Rune's own scroll views have it: Rune marks whole-line deltas on Windows and
    /// Linux, a macOS mouse wheel's line deltas and the browser's notches; a precision touchpad,
    /// a trackpad, a touch pan and momentum never are.
    pub fn glides(e: &WheelEvent) -> bool {
        e.notch && !e.precise && !e.touch && !e.momentum
    }

    /// A notched mouse wheel's step by `d` content points at `now` (the frame clock, seconds):
    /// a quarter of the way on this frame, the rest gliding (`Self::step_notch`), or, without
    /// `glide` (Reduce Motion), all of it at once. A step that comes on the way goes on from where
    /// the last was going, or turns back from where it is. An exception to direct input landing
    /// 1:1, approved by the owner (DESIGN.md, #491).
    pub fn notch(&mut self, d: [f32; 2], viewport: [f32; 2], scale: f32, now: f64, glide: bool) {
        self.wheel_at = Some(Instant::now());
        let size = [self.layout.width, self.layout.height];
        let mut to = self.scroll;
        if let Some(n) = self.notch.take().filter(|n| n.last == self.scroll && n.size == size) {
            for i in 0..2 {
                if (n.to[i] - self.scroll[i]) * d[i] >= 0. {
                    to[i] = n.to[i];
                }
            }
        }
        for (i, len) in size.into_iter().enumerate() {
            to[i] = (to[i] + d[i]).clamp(0., (len - viewport[i]).max(0.));
        }
        if !glide {
            self.pan([to[0] - self.scroll[0], to[1] - self.scroll[1]], false, viewport, scale);
            return;
        }
        // Begin on the input frame. Only the remaining distance eases.
        self.pan([(to[0] - self.scroll[0]) * 0.25, (to[1] - self.scroll[1]) * 0.25], false, viewport, scale);
        self.notch = Some(Notch { start: now, from: self.scroll, last: self.scroll, to, size });
    }

    /// One frame of a notch's glide at `now` (the frame clock, seconds), in the actual camera so
    /// hit tests and what's drawn agree even when a press stops it: true when the scroll moved.
    /// Anything else that moved the view, a pinch or a new layout ends it where it is.
    pub fn step_notch(&mut self, now: f64, viewport: [f32; 2], scale: f32) -> bool {
        let Some(mut n) = self.notch.take() else { return false };
        if n.last != self.scroll || self.pinch != 1. || n.size != [self.layout.width, self.layout.height] {
            return false;
        }
        let elapsed = now - n.start;
        let curve = rune::WheelCurve::FAST_START_SPRING;
        for i in 0..2 {
            self.scroll[i] = if elapsed >= NOTCH_GLIDE { n.to[i] } else { curve.sample(n.from[i], 0., n.to[i], elapsed.max(0.) as f32).0 };
        }
        self.apply_scroll(viewport, scale);
        let changed = n.last != self.scroll;
        if elapsed < NOTCH_GLIDE && (0..2).any(|i| (n.to[i] - self.scroll[i]).abs() * scale > 0.5) {
            n.last = self.scroll;
            self.notch = Some(n);
        }
        changed
    }

    /// A notch still gliding: the next frame steps it (`Self::step_notch`).
    pub fn notching(&self) -> bool {
        self.notch.is_some()
    }

    /// Where a notch's glide is going.
    pub fn notch_to(&self) -> Option<[f32; 2]> {
        self.notch.as_ref().map(|n| n.to)
    }

    pub fn stop_notch(&mut self) {
        self.notch = None;
    }

    /// A trackpad's scroll by `d` content points.
    pub fn wheel(&mut self, e: &WheelEvent, d: [f32; 2], viewport: [f32; 2], scale: f32) {
        let now = Instant::now();
        self.wheel_at = Some(now);
        // A trackpad takes over from a notch's glide where it is.
        self.stop_notch();
        #[cfg(target_arch = "wasm32")]
        if e.precise && !e.notch {
            // DOM pixel deltas already include the OS's acceleration and
            // momentum. Do not latch an axis or run another gesture curve.
            let wanted: [f32; 2] = std::array::from_fn(|i| self.scroll[i] + self.wheel_fraction[i] + d[i]);
            self.pan([wanted[0] - self.scroll[0], wanted[1] - self.scroll[1]], false, viewport, scale);
            for (i, len) in [self.layout.width, self.layout.height].into_iter().enumerate() {
                self.wheel_fraction[i] = wanted[i].clamp(0., (len - viewport[i]).max(0.)) - self.scroll[i];
            }
            return;
        }
        if e.momentum {
            match self.gesture {
                Gesture::Return { .. } => return,
                Gesture::Fingers { axes, .. } | Gesture::Momentum { axes } => self.gesture = Gesture::Momentum { axes },
                Gesture::Idle => self.gesture = Gesture::Momentum { axes: None },
            }
        } else if e.phase == GesturePhase::Began {
            self.catch(viewport, now);
            self.gesture = Gesture::Fingers { axes: None, unphased: None };
        } else if match self.gesture {
            Gesture::Fingers { unphased: Some(at), .. } => now - at > IDLE,
            Gesture::Fingers { unphased: None, .. } => false,
            _ => e.phase == GesturePhase::Moved,
        } {
            self.gesture = Gesture::Fingers { axes: None, unphased: Some(now) };
        }
        let (axes, fingers) = match &mut self.gesture {
            Gesture::Fingers { axes, unphased } => {
                let phased = unphased.is_none();
                if let Some(at) = unphased {
                    *at = now;
                }
                (axes, phased)
            }
            Gesture::Momentum { axes } => (axes, false),
            _ => return,
        };
        let max = [(self.layout.width - viewport[0]).max(0.0), (self.layout.height - viewport[1]).max(0.0)];
        if axes.is_none() && d != [0.0, 0.0] {
            let [ax, ay] = [d[0].abs(), d[1].abs()];
            *axes = Some(match [max[0] > 0.0, max[1] > 0.0] {
                [true, true] => [ax * 2.0 >= ay, ay * 2.0 >= ax],
                [false, false] => [ax > ay, ay >= ax],
                scrolls => scrolls,
            });
        }
        let axes = *axes;
        let [x, y] = axes.unwrap_or([true, true]);
        let d = [if x { d[0] } else { 0.0 }, if y { d[1] } else { 0.0 }];
        let mac = cfg!(target_os = "macos");
        let from = self.scroll;
        self.pan(d, mac && fingers, viewport, scale);
        if e.momentum
            && mac
            && let Some(a) = (0..2).find(|&a| max[a] > 0.0 && d[a] != 0.0 && from[a] + d[a] != (from[a] + d[a]).clamp(0.0, max[a]))
        {
            self.bounce(a, d[a], viewport, now);
        }
        if e.phase == GesturePhase::Ended && e.momentum && matches!(self.gesture, Gesture::Momentum { .. }) {
            self.gesture = Gesture::Idle;
        } else if e.phase == GesturePhase::Ended && fingers {
            if self.over != [0.0, 0.0] {
                let from = self.shown_offset(viewport);
                self.settle(viewport);
                self.gesture = Gesture::Return { from, at: now };
            } else {
                self.gesture = Gesture::Momentum { axes };
            }
        }
    }

    fn catch(&mut self, viewport: [f32; 2], now: Instant) {
        if let Gesture::Return { from, at } = self.gesture {
            let t = now.saturating_duration_since(at).as_secs_f32();
            self.over = [0.0, 0.0];
            let rest = self.shown_offset(viewport);
            for a in 0..2 {
                self.over[a] = unband(rest[a] - RETURN.sample(from[a], 0.0, rest[a], t).0, viewport[a]);
            }
        }
    }

    fn bounce(&mut self, a: usize, d: f32, viewport: [f32; 2], now: Instant) {
        let rest = self.shown_offset(viewport);
        let mut peak = rest;
        peak[a] -= band(d.signum() * (SLACK + d.abs() * BOUNCE), viewport[a]);
        self.offset.pulse(peak, rest, BOUNCE_HOLD);
        let top = RETURN.sample(rest[a], 0.0, peak[a], BOUNCE_HOLD.as_secs_f32()).0;
        let mut from = rest;
        from[a] = top;
        self.gesture = Gesture::Return { from, at: now + BOUNCE_HOLD };
    }

    /// Where a pinch by `f`, drawn at offset `off`, lands when it ends.
    pub fn pinched(&self, f: f32, off: [f32; 2], anchor: [f32; 2], viewport: [f32; 2], scale: f32) -> (Layout, [f32; 2], [f32; 2]) {
        let w = Point::new((anchor[0] - off[0]) / f, (anchor[1] - off[1]) / f + self.origin_y);
        let (page, pt) = self.layout.to_page(w);
        let layout = Layout::arranged(self.layout.sizes.clone(), (self.layout.zoom * f).clamp(MIN_ZOOM, MAX_ZOOM), viewport, scale, self.layout.arrange);
        let nw = layout.to_view(page, pt);
        let max = [(layout.width - viewport[0]).max(0.0), (layout.height - viewport[1]).max(0.0)];
        let scroll = [(nw.x - anchor[0]).clamp(0.0, max[0]), (nw.y - anchor[1]).clamp(0.0, max[1])];
        (layout, scroll, [nw.x - scroll[0], nw.y - scroll[1]])
    }

    /// Scroll by `d` content points on both axes.
    pub fn pan(&mut self, d: [f32; 2], elastic: bool, viewport: [f32; 2], scale: f32) {
        let max = [(self.layout.width - viewport[0]).max(0.0), (self.layout.height - viewport[1]).max(0.0)];
        for a in 0..2 {
            let mut d = d[a];
            if self.over[a] != 0.0 && d != 0.0 && d.signum() != self.over[a].signum() {
                let back = d.abs().min(self.over[a].abs()) * d.signum();
                self.over[a] += back;
                d -= back;
            }
            let to = self.scroll[a] + d;
            self.scroll[a] = to.clamp(0.0, max[a]);
            if elastic && !(a == 0 && max[0] == 0.0) {
                self.over[a] += to - self.scroll[a];
            } else {
                self.over[a] = 0.0;
            }
        }
        self.apply_scroll(viewport, scale);
    }

    fn settle(&mut self, viewport: [f32; 2]) {
        if self.over != [0.0, 0.0] {
            self.over = [0.0, 0.0];
            self.offset.set(self.shown_offset(viewport));
        }
    }

    /// Where the scroll bar on axis `a` (0 across, 1 down) runs for the current scroll: its
    /// thumb as long as the view is of the content, at least 24 pt, on a track inset 2 pt from
    /// the edges and clear of the perpendicular bar's hot corner when both axes overflow; none
    /// on an axis the content fits.
    pub fn bar_track(&self, a: usize, viewport: [f32; 2]) -> Option<BarTrack> {
        let (content, other) = if a == 0 { (self.layout.width, self.layout.height) } else { (self.layout.height, self.layout.width) };
        let corner = if other > viewport[1 - a] { BAR_W_HOT + BAR_INSET } else { 0.0 };
        let (view, len) = (viewport[a], viewport[a] - 2.0 * BAR_INSET - corner);
        if self.layout.is_empty() || content <= view || len <= 0.0 {
            return None;
        }
        let thumb = (view / content * len).clamp(24.0_f32.min(len), len);
        let max = content - view;
        let at = (self.scroll[a] / max).clamp(0.0, 1.0) * (len - thumb);
        Some(BarTrack { start: BAR_INSET, len, at, thumb, max })
    }

    /// The scroll bar whose edge the view point `(x, y)` is within `reach` of: the vertical one's
    /// (`Some(1)`), along the right, before the horizontal one's (`Some(0)`), along the bottom.
    pub fn bar_at(&self, viewport: [f32; 2], x: f32, y: f32, reach: f32) -> Option<usize> {
        let [vw, vh] = viewport;
        if self.pinch != 1.0 || !(0.0..=vw).contains(&x) || !(0.0..=vh).contains(&y) {
            return None;
        }
        if x >= vw - reach && self.bar_track(1, viewport).is_some() {
            return Some(1);
        }
        (y >= vh - reach && self.bar_track(0, viewport).is_some()).then_some(0)
    }

    /// The thumbs for the current scroll (`bar_track`), wider while the pointer is on their
    /// strip or holds them.
    pub fn place_bars(&self, viewport: [f32; 2]) {
        let [vw, vh] = viewport;
        let w = |a: usize| if self.bar_hover == Some(a) || self.bar_press.is_some_and(|(p, _)| p == a) { BAR_W_HOT } else { BAR_W };
        let v = self.bar_track(1, viewport).map_or([0.0; 4], |t| [vw - w(1) - BAR_INSET, t.start + t.at, w(1), t.thumb]);
        let h = self.bar_track(0, viewport).map_or([0.0; 4], |t| [t.start + t.at, vh - w(0) - BAR_INSET, t.thumb, w(0)]);
        self.bars[0].set(v);
        self.bars[1].set(h);
    }

    /// An overlay scroll bar shows after a scroll, and fades after a moment as the system's do,
    /// unless the pointer is near its edge or holds it.
    pub fn show_bars(&self) {
        if !rune::system_scroll_bars().is_overlay(rune::system_scroller_overlay()) {
            // Keep `bars_shown` primed while hovered or held so toggling the system setting
            // from "always" to overlay mid-interaction never hides an active bar.
            if self.bar_near || self.bar_press.is_some() {
                self.bars_shown.set(1.0);
            }
            return;
        }
        if self.bar_near || self.bar_press.is_some() {
            self.bars_shown.set(1.0);
        } else {
            self.bars_shown.pulse(1.0, 0.0, BARS_HOLD);
        }
    }

    /// Drop any held or hovered scroll-bar state so a tab switch, focus loss or cancelled drag
    /// never leaves a bar stuck wide or capturing presses.
    pub fn clear_bar(&mut self, viewport: [f32; 2]) {
        self.bar_in = 0;
        if !self.bar_near && self.bar_hover.is_none() && self.bar_press.is_none() {
            return;
        }
        self.bar_near = false;
        self.bar_hover = None;
        self.bar_press = None;
        self.place_bars(viewport);
        self.show_bars();
    }

    /// Re-lay out at `zoom`, keeping the content point under `anchor` (view points) still.
    pub fn zoom_to(&mut self, zoom: f32, anchor: [f32; 2], viewport: [f32; 2], scale: f32) {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        if self.layout.is_empty() {
            return;
        }
        let w = Point::new(self.scroll[0] + anchor[0], self.scroll[1] + anchor[1]);
        let (page, pt) = self.layout.to_page(w);
        self.layout = Layout::arranged(self.layout.sizes.clone(), zoom, viewport, scale, self.layout.arrange);
        let nw = self.layout.to_view(page, pt);
        self.scroll = [nw.x - anchor[0], nw.y - anchor[1]];
        self.apply_scroll(viewport, scale);
    }

    /// The page most of the view's upper part shows (the first of its row); in the grid, the
    /// current page while it's on screen.
    pub fn current_page(&self, viewport: [f32; 2]) -> usize {
        let l = &self.layout;
        if l.is_empty() {
            return 0;
        }
        if let Some(c) = self.current.filter(|c| *c < l.len() && l.arrange.grid() && l.range(self.scroll[1], self.scroll[1] + viewport[1]).contains(c)) {
            return c;
        }
        let top_row = l.row_of(l.page_at(self.scroll[1]));
        let row_h = (l.row_bottoms[top_row.start] - l.row_tops[top_row.start]).max(0.0);
        let probe = self.scroll[1] + (viewport[1] * 0.3).min(row_h * 0.5);
        l.row_of(l.page_at(probe)).start
    }

    pub fn go_to(&mut self, page: usize, top: Option<f32>, viewport: [f32; 2], scale: f32) {
        if page >= self.layout.len() {
            return;
        }
        // A jump lands where it goes: a notch on its way doesn't carry on from there.
        self.stop_notch();
        let l = &self.layout;
        if l.arrange.grid() {
            self.current = Some(page);
            let (t, b) = (l.row_tops[page] - GAP, l.row_bottoms[page] + GAP);
            self.scroll[1] = self.scroll[1].min(t).max(b - viewport[1]);
        } else {
            self.scroll[1] = l.tops[page] + top.unwrap_or(0.0) * l.zoom - if top.is_some() { 24.0 } else { GAP };
        }
        self.apply_scroll(viewport, scale);
    }

    /// Map a viewport-local point `(x, y)` to `(page_index, page_space_point)`.
    pub fn hit_page(&self, x: f32, y: f32) -> Option<(usize, Point)> {
        if self.layout.is_empty() {
            return None;
        }
        Some(self.layout.to_page(Point::new(self.scroll[0] + x, self.scroll[1] + y)))
    }

    /// The link at viewport-local `(x, y)` in `doc`, if any.
    pub fn link_at(&mut self, doc: &Document, x: f32, y: f32) -> Option<reader_core::PageLink> {
        if self.layout.is_empty() || self.pinch != 1.0 {
            return None;
        }
        let (page, pt) = self.layout.to_page(Point::new(self.scroll[0] + x, self.scroll[1] + y));
        self.nav.link_at_point(doc, page, [pt.x as f64, pt.y as f64])
    }

    fn drawn(&self, l: &Layout, (off, f): ([f32; 2], f32), i: usize, had_flips: bool, now: Instant) -> (reader_core::Rect, [f32; 2], f32) {
        let r = l.page_rect(i);
        let (mut d, mut s, mut vd, mut vs) = ([0.0, 0.0], 1.0, [0.0, 0.0], 0.0);
        if let (Some(fl), Some(at)) = (had_flips.then(|| self.flip_raw(i)).flatten(), self.flip_at) {
            let t = now.saturating_duration_since(at).as_secs_f32();
            let (x, y) = (fl.spring.sample(fl.from.0[0], fl.speed.0[0], fl.to.0[0], t), fl.spring.sample(fl.from.0[1], fl.speed.0[1], fl.to.0[1], t));
            (d, vd) = ([x.0, y.0], [x.1, y.1]);
            (s, vs) = fl.spring.sample(fl.from.1, fl.speed.1, fl.to.1, t);
        }
        let (x, y) = (off[0] + f * (r.x0 + d[0]), off[1] + f * (r.y0 - self.origin_y + d[1]));
        (reader_core::Rect::from_xywh(x, y, r.width() * f * s, r.height() * f * s), [f * vd[0], f * vd[1]], r.width() * f * vs)
    }

    /// Lay the pages out as `a` at `zoom`, keeping the content point drawn at `anchor` (view
    /// points) where it is, or at `scroll`, or with `page`'s top at the view's when given.
    #[allow(clippy::too_many_arguments)]
    pub fn rearrange(&mut self, a: Arrange, zoom: f32, anchor: [f32; 2], page: Option<usize>, scroll: Option<[f32; 2]>, centre: bool, viewport: [f32; 2], scale: f32) {
        if self.layout.is_empty() {
            return;
        }
        let now = Instant::now();
        let had_flips = self.flips_live();
        let vh = viewport[1] / self.pinch.min(1.0);
        let was = self.layout.range(self.scroll[1] - 1.0, self.scroll[1] + vh + 1.0);
        let camera = (self.offset.get(), self.pinch);
        let (off, f) = camera;
        let w = Point::new((anchor[0] - off[0]) / f, (anchor[1] - off[1]) / f + self.origin_y);
        let (at, pt) = self.layout.to_page(w);
        let next = Layout::arranged(self.layout.sizes.clone(), zoom.clamp(MIN_ZOOM, MAX_ZOOM), viewport, scale, a);
        let before = std::mem::replace(&mut self.layout, next);
        let nw = self.layout.to_view(at, pt);
        self.scroll = scroll.unwrap_or([nw.x - anchor[0], nw.y - anchor[1]]);
        if centre && scroll.is_none() {
            self.centre_across(viewport);
        }
        self.pinch_at = None;
        self.over = [0.0, 0.0];
        self.gesture = Gesture::Idle;
        if !a.grid() {
            self.current = None;
        }
        match page {
            Some(p) => self.go_to(p, None, viewport, scale),
            None => self.apply_scroll(viewport, scale),
        }
        let vis = self.layout.range(self.scroll[1], self.scroll[1] + viewport[1]);
        let span = if was.start <= vis.end && vis.start <= was.end { was.start.min(vis.start)..was.end.max(vis.end) } else { vis.clone() };
        let flips: Vec<Flip> = span
            .clone()
            .map(|i| {
                let r = self.layout.page_rect(i);
                let place = [r.x0 - self.scroll[0], r.y0 - self.scroll[1]];
                let (o, v, vw) = self.drawn(&before, camera, i, had_flips, now);
                let s = if r.width() > 0.0 { o.width() / r.width() } else { 1.0 };
                let leaving = !vis.contains(&i);
                let ((start, s0), (end, s1)) = match (was.contains(&i), leaving) {
                    (false, _) => ((just_off([o.x0, o.y0], [r.width(), r.height()], viewport), 1.0), (place, 1.0)),
                    (true, true) => (([o.x0, o.y0], s), (just_off(place, [o.width(), o.height()], viewport), s)),
                    (true, false) => (([o.x0, o.y0], s), (place, 1.0)),
                };
                let from = ([start[0] - place[0], start[1] - place[1]], s0);
                let to = ([end[0] - place[0], end[1] - place[1]], s1);
                let speed = if was.contains(&i) && r.width() > 0.0 { (v, vw / r.width()) } else { ([0.0, 0.0], 0.0) };
                let passing = leaving || !was.contains(&i);
                Flip { offset: Live::new(from.0), scale: Live::new(from.1), opacity: Live::new(1.0), spring: if leaving { EXIT } else { MOVE }, passing, leaving, from, to, speed, marks: Default::default(), released: Default::default() }
            })
            .collect();
        self.viewport = viewport;
        self.flips = flips;
        self.flip_first = span.start;
        self.flip_arm = 2;
        self.flip_at = None;
        self.flip_for = Some(self.flip_key());
    }

    fn flip_key(&self) -> FlipKey {
        FlipKey {
            scroll: [self.scroll[0].to_bits(), self.scroll[1].to_bits()],
            zoom: self.layout.zoom.to_bits(),
            size: [self.layout.width.to_bits(), self.layout.height.to_bits()],
            arrange: self.layout.arrange,
            pages: self.layout.len(),
            viewport: [self.viewport[0].to_bits(), self.viewport[1].to_bits()],
        }
    }

    fn flips_live(&self) -> bool {
        !self.flips.is_empty() && self.flip_for == Some(self.flip_key())
    }

    fn flip_raw(&self, i: usize) -> Option<&Flip> {
        i.checked_sub(self.flip_first).and_then(|k| self.flips.get(k))
    }

    /// One poll after the view bound the flips: they go to rest. True while there's more to do.
    pub fn release_flips(&mut self) -> bool {
        if !self.flips_live() {
            if !self.flips.is_empty() {
                self.flips.clear();
                self.flip_for = None;
                self.flip_arm = 0;
                self.flip_at = None;
            }
            return false;
        }
        match self.flip_arm {
            0 => false,
            1 => {
                self.flip_arm = 0;
                self.flip_at = Some(Instant::now());
                for fl in &self.flips {
                    fl.offset.set_with_velocity(fl.to.0, fl.speed.0);
                    fl.scale.set_with_velocity(fl.to.1, fl.speed.1);
                    fl.opacity.set(1.0);
                    fl.released.store(true, std::sync::atomic::Ordering::Relaxed);
                    for m in fl.marks.lock().unwrap_or_else(|e| e.into_inner()).iter() {
                        m.live.set_with_velocity(m.to, m.speed);
                    }
                }
                false
            }
            _ => {
                self.flip_arm -= 1;
                true
            }
        }
    }

    /// The flip binding page `i`, while it still belongs to the current view.
    pub fn flip(&self, i: usize) -> Option<&Flip> {
        self.flips_live().then(|| self.flip_raw(i)).flatten()
    }

    /// The pages to draw over `vis`: with those still moving off it, while they're beside it.
    pub fn with_flips(&self, vis: std::ops::Range<usize>) -> std::ops::Range<usize> {
        if !self.flips_live() {
            return vis;
        }
        let end = self.flip_first + self.flips.len();
        if end < vis.start || vis.end < self.flip_first {
            return vis;
        }
        vis.start.min(self.flip_first)..vis.end.max(end)
    }
}

fn just_off(at: [f32; 2], size: [f32; 2], viewport: [f32; 2]) -> [f32; 2] {
    [at[0].clamp(-size[0] - GAP, viewport[0] + GAP), at[1].clamp(-size[1] - GAP, viewport[1] + GAP)]
}

#[cfg(test)]
mod tests {
    use super::*;

    const VP: [f32; 2] = [960.0, 760.0];
    const FRAME: f64 = 1.0 / 60.0;

    /// Ten 600 × 800 pages in a column, at the top.
    fn column() -> View {
        let mut v = View::new();
        v.layout = Layout::arranged(std::sync::Arc::new(vec![Size::new(600.0, 800.0); 10]), 1.0, VP, 1.0, Arrange::default());
        (v.placed, v.viewport) = (true, VP);
        v
    }

    /// Frames from `t` until the glide lands: the scroll down after each.
    fn glide(v: &mut View, mut t: f64) -> Vec<f32> {
        let mut ys = Vec::new();
        while v.notching() {
            t += FRAME;
            v.step_notch(t, VP, 1.0);
            ys.push(v.scroll[1]);
            assert!(ys.len() < 60, "the glide never landed: {ys:?}");
        }
        ys
    }

    /// A notch moves a quarter of the way on its own frame, then glides on, every frame further
    /// and never past it, landing exactly there within its 0.24 s.
    #[test]
    fn a_notch_starts_on_its_frame_and_lands_exactly_without_overshoot() {
        let mut v = column();
        v.notch([0.0, 100.0], VP, 1.0, 10.0, true);
        assert_eq!(v.scroll[1], 25.0);
        let ys = glide(&mut v, 10.0);
        assert!(ys.windows(2).all(|w| w[0] <= w[1]) && ys.iter().all(|y| *y <= 100.0), "{ys:?}");
        assert_eq!(v.scroll[1], 100.0);
        assert!(ys.len() as f64 <= (NOTCH_GLIDE / FRAME).ceil(), "{} frames", ys.len());
    }

    /// Under Reduce Motion a notch lands at once, where it goes: on from a glide on its way.
    #[test]
    fn under_reduce_motion_a_notch_lands_at_once() {
        let mut v = column();
        v.notch([0.0, 100.0], VP, 1.0, 0.0, false);
        assert!(!v.notching());
        assert_eq!(v.scroll[1], 100.0);
        v.notch([0.0, 100.0], VP, 1.0, 1.0, true);
        v.notch([0.0, 100.0], VP, 1.0, 1.0 + FRAME, false);
        assert!(!v.notching());
        assert_eq!(v.scroll[1], 300.0);
    }

    /// Notches in a row add up without a stall or a step back; one the other way turns back from
    /// where the view is.
    #[test]
    fn notches_in_a_row_add_up_and_a_turn_goes_back_from_where_it_is() {
        let mut v = column();
        v.notch([0.0, 100.0], VP, 1.0, 0.0, true);
        v.step_notch(FRAME, VP, 1.0);
        let mid = v.scroll[1];
        v.notch([0.0, 100.0], VP, 1.0, 2.0 * FRAME, true);
        assert!(v.scroll[1] > mid, "the second notch stalled at {}", v.scroll[1]);
        let ys = glide(&mut v, 2.0 * FRAME);
        assert!(ys.windows(2).all(|w| w[0] <= w[1]), "{ys:?}");
        assert_eq!(v.scroll[1], 200.0);
        v.notch([0.0, 100.0], VP, 1.0, 1.0, true);
        v.step_notch(1.0 + FRAME, VP, 1.0);
        let at = v.scroll[1];
        v.notch([0.0, -100.0], VP, 1.0, 1.0 + 2.0 * FRAME, true);
        assert!(v.scroll[1] < at, "the turn didn't start back: {} from {at}", v.scroll[1]);
        glide(&mut v, 1.0 + 2.0 * FRAME);
        assert_eq!(v.scroll[1], at - 100.0);
    }

    /// A jump, a trackpad, a zoom or a scroll by other means ends a glide where they put the view:
    /// it never carries on from there.
    #[test]
    fn a_jump_a_trackpad_a_zoom_or_a_drag_ends_a_glide_where_it_is() {
        type End = fn(&mut View);
        let ends: [(&str, End); 5] = [
            ("go to", |v| v.go_to(5, None, VP, 1.0)),
            ("trackpad", |v| v.wheel(&WheelEvent::new(0.0, -10.0).precise(true), [0.0, 10.0], VP, 1.0)),
            ("zoom", |v| v.zoom_to(1.5, [0.0, 0.0], VP, 1.0)),
            ("drag", |v| {
                v.scroll[1] = 3000.0;
                v.apply_scroll(VP, 1.0);
            }),
            ("press", View::stop_notch),
        ];
        for (what, end) in ends {
            let mut v = column();
            v.notch([0.0, 100.0], VP, 1.0, 0.0, true);
            end(&mut v);
            let (at, zoom) = (v.scroll, v.zoom());
            v.step_notch(FRAME, VP, 1.0);
            v.step_notch(1.0, VP, 1.0);
            assert!(!v.notching() && v.scroll == at && v.zoom() == zoom, "{what}: {:?} became {:?}", at, v.scroll);
        }
    }

    /// Only a notched mouse wheel glides: never a precision touchpad, a trackpad's momentum or a
    /// touch pan.
    #[test]
    fn only_a_notched_wheel_glides() {
        let e = WheelEvent::new(0.0, -100.0);
        assert!(View::glides(&e.notch(true)));
        for other in [e, e.notch(true).precise(true), e.notch(true).momentum(true), e.notch(true).touch(true), e.precise(true)] {
            assert!(!View::glides(&other), "{other:?}");
        }
    }
}
