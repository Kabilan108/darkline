//! CPU rasterisation: whole pages directly, tiles from per-page display lists.

use super::HayroBackend;
use super::render::canvas::{Canvas, Tracked};
use super::render::record::{DisplayList, Recorder};
use super::render::{Guard, RenderCache, RenderSettings, StopRender, render_into};
use crate::error::{Error, ErrorKind, Result};
use crate::geom::Transform;
use crate::render::{Bitmap, CancelToken, RenderRequest};
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::util::TransformExt;
use kurbo::{Affine, Rect};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use vello_cpu::color::AlphaColor;
use vello_cpu::peniko::ImageAlphaType;
use vello_cpu::{Pixmap, PixmapMut, RasterizerSettings, RenderContext, Resources, TargetInit};

type Cache<'a> = RenderCache<'a>;

self_cell::self_cell!(
    /// A document and the render cache (fonts, glyph outlines) that borrows from it.
    struct Cached {
        owner: Arc<Pdf>,
        #[not_covariant]
        dependent: Cache,
    }
);

struct Slot {
    id: u64,
    /// Dead once the document is closed (`HayroBackend::alive`). Not the `Pdf`'s own count:
    /// every thread's slot holds the `Pdf`, so it never fell to one while others had slots.
    alive: Weak<()>,
    renders: u32,
    cached: Cached,
}

/// Renders before a cache is dropped and rebuilt, bounding its glyph caches.
const RENDERS_PER_CACHE: u32 = 400;
/// Documents a thread keeps caches for.
const SLOTS: usize = 3;
/// Drawing budget per render, in the guard's units (about one per path segment; glyphs and
/// image pixels are weighted). The heaviest real page we have (the USGS map at 2x) uses 660 k
/// units and 41 k calls; a page past twelve times that stops drawing instead of growing
/// without bound (a 400 KB flate bomb otherwise took 3 GB and 10 s).
pub(crate) const DRAW_BUDGET: u64 = 8_000_000;
/// Drawing calls per render (paths, glyph runs, images).
pub(crate) const MAX_CALLS: u64 = 500_000;

/// Run an interpretation that may stop early (see `Guard`). A stop, or a panic going on to
/// `Document::render`, leaves the thread's render cache in an unknown state, so it is dropped.
pub(super) fn guarded(b: &HayroBackend, f: impl FnOnce()) -> bool {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(()) => true,
        Err(payload) => {
            CACHES.with(|c| c.slots().retain(|s| s.id != b.id));
            if !payload.is::<StopRender>() {
                std::panic::resume_unwind(payload);
            }
            false
        }
    }
}

/// Pages a render cache keeps decoded (`page`).
const RECENT_PAGES: usize = 2;

/// Page `i` to interpret: a detached copy, as text extraction uses, since the shared page keeps
/// its decoded content stream for good (a grid flung through 17,000 pages held them all). The
/// cache keeps the last few, so one page's renders on a thread (its preview, its display list,
/// direct tiles) decode it once; the cache itself goes every `RENDERS_PER_CACHE` renders. A page
/// decoded anew starts a generation of fonts: the cache keeps those of the pages it drew last,
/// not of every page (500 distinct Type 3 fonts a page held 590 MB a thread after 16 pages).
fn page<'a>(pdf: &'a Pdf, cache: &RenderCache<'a>, i: usize) -> Option<std::rc::Rc<hayro_interpret::hayro_syntax::page::Page<'a>>> {
    let mut recent = cache.pages.borrow_mut();
    if let Some(k) = recent.iter().position(|(p, _)| *p == i) {
        let hit = recent.remove(k);
        let page = hit.1.clone();
        recent.push(hit);
        return Some(page);
    }
    let page = std::rc::Rc::new(pdf.pages().get(i)?.detached());
    cache.interpreter_cache.age_fonts();
    if recent.len() >= RECENT_PAGES {
        recent.remove(0);
    }
    recent.push((i, page.clone()));
    Some(page)
}

/// Largest display list kept for one page at one scale.
const LIST_MAX_BYTES: usize = 192 << 20;

/// A thread's render caches, behind a lock so `trim_caches` can drop an idle thread's from another.
struct ThreadCaches {
    slots: Mutex<Vec<Slot>>,
    /// The `TRIMS` these were last trimmed at: a thread rendering through a trim drops its own as
    /// its next render starts.
    trimmed: AtomicU64,
}

// SAFETY: a render cache holds `Rc`s (fonts, glyph and outline caches, pages), which is why it's
// not `Send`: their counts aren't atomic. Every clone of them is made and dropped inside one
// `with_cache` call (whose callbacks return nothing of the cache: their result can't name its
// lifetime, and they all return `()`), and every use, drop included, is under `slots`'s lock, so
// no two threads ever touch one cache's counts at once, which is all `Rc` needs. Nothing in one
// is tied to the thread that made it.
#[allow(unsafe_code)]
unsafe impl Send for ThreadCaches {}
#[allow(unsafe_code)]
unsafe impl Sync for ThreadCaches {}

impl ThreadCaches {
    fn slots(&self) -> std::sync::MutexGuard<'_, Vec<Slot>> {
        // A render that panicked has had its slot dropped (`guarded`); the rest are sound.
        self.slots.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The slots unless their thread is rendering now. Poisoned as `slots` is, sound: a render
    /// that stopped (`StopRender`, a cancel or the drawing budget) unwinds out of `with_cache`
    /// holding the lock, and every trim then skipped that thread for good, with what it cached.
    fn try_slots(&self) -> Option<std::sync::MutexGuard<'_, Vec<Slot>>> {
        match self.slots.try_lock() {
            Ok(g) => Some(g),
            Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    }
}

/// Trims so far (`trim_caches`).
static TRIMS: AtomicU64 = AtomicU64::new(0);

/// Every thread's render caches, for `trim_caches` (a thread's go when it ends).
fn threads() -> &'static Mutex<Vec<Weak<ThreadCaches>>> {
    static THREADS: Mutex<Vec<Weak<ThreadCaches>>> = Mutex::new(Vec::new());
    &THREADS
}

thread_local! {
    static CACHES: Arc<ThreadCaches> = {
        let c = Arc::new(ThreadCaches { slots: Mutex::new(Vec::new()), trimmed: AtomicU64::new(TRIMS.load(Ordering::Relaxed)) });
        let mut all = threads().lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|t| t.strong_count() > 0);
        all.push(Arc::downgrade(&c));
        c
    };
}

/// Drop this thread's render caches of documents that have been closed: each holds the whole
/// parsed document (page tree, decoded content streams, fonts, glyph bitmaps). And the open
/// ones' pages decoded last (`page`, ~20 MB of content streams on a map, on every thread): tiles
/// replay display lists, so a page is decoded again only for a new one. Their fonts with them,
/// as they're built again from the font programs kept: every idle worker held the fonts of the
/// pages it drew last, 386 MB across the list recorders after a pass over 500 distinct Type 3
/// fonts a page. Threads that render call it when they go idle; a closed document is otherwise
/// kept until the thread renders again.
pub fn trim_thread_caches() {
    super::render::trim_replayed_glyphs();
    let _ = CACHES.try_with(|c| {
        if let Some(mut slots) = c.try_slots() {
            slots.retain(|s| s.alive.strong_count() > 0);
            for s in slots.iter() {
                s.cached.with_dependent(|_, cache| {
                    cache.pages.borrow_mut().clear();
                    cache.interpreter_cache.clear_fonts();
                });
            }
        }
    });
}

/// Drop every thread's render cache of document `id`, whose backend is going: each holds the whole
/// parsed document (and its file's mapping) and what its pages decoded. A thread rendering now
/// drops it as its next render starts or when it goes idle. Threads trimmed only for themselves,
/// so the tile workers, woken by the closed tab while the tab still held the document, slept on
/// with it until the next render, and the recent files' thumbnailer never let go: 1.2 GB of a
/// closed tab's caches stayed.
pub(super) fn forget_caches(id: u64) {
    let threads: Vec<Arc<ThreadCaches>> = threads().lock().unwrap_or_else(|e| e.into_inner()).iter().filter_map(Weak::upgrade).collect();
    for t in threads {
        if let Some(mut slots) = t.try_slots() {
            slots.retain(|s| s.id != id);
        }
    }
}

/// Let go of what rendering keeps between renders, for memory pressure (the mobile apps' trim),
/// on every thread, not only this one: glyphs drawn for lists replayed at other scales, closed
/// documents' caches, and display lists past the quarter of their budget used last. With `all`,
/// every display list and every thread's render caches too (parsed fonts, glyph and image caches,
/// the pages each drew last): an idle thread's go now, a busy one's as its next render starts.
/// All are made again as pages are drawn. Then the freed memory goes back to the system.
pub fn trim_caches(all: bool) {
    if all {
        TRIMS.fetch_add(1, Ordering::Relaxed);
    }
    let trims = TRIMS.load(Ordering::Relaxed);
    let threads: Vec<Arc<ThreadCaches>> = threads().lock().unwrap_or_else(|e| e.into_inner()).iter().filter_map(Weak::upgrade).collect();
    for t in threads {
        // A thread rendering now holds its lock; it catches up as its next render starts.
        if let Some(mut slots) = t.try_slots() {
            if all {
                slots.clear();
                t.trimmed.store(trims, Ordering::Relaxed);
            } else {
                slots.retain(|s| s.alive.strong_count() > 0);
            }
        }
    }
    super::render::trim_all_replayed_glyphs();
    if all {
        super::pdf3d::trim_scenes();
        super::pdf3d::trim_posters(true);
    }
    evict(None, if all { 0 } else { LIST_BUDGET.load(Ordering::Relaxed) / 4 });
    crate::text_index::release_memory();
}

pub(super) fn with_cache<R>(b: &HayroBackend, f: impl for<'q> FnOnce(&'q Pdf, &RenderCache<'q>) -> R) -> R {
    CACHES.with(|c| {
        let mut slots = c.slots();
        // Trimmed while this thread was busy: start afresh.
        let trims = TRIMS.load(Ordering::Relaxed);
        if c.trimmed.swap(trims, Ordering::Relaxed) != trims {
            slots.clear();
        }
        // Forget closed documents and stale caches.
        slots.retain(|s| s.alive.strong_count() > 0 && s.renders < RENDERS_PER_CACHE);
        let i = match slots.iter().position(|s| s.id == b.id) {
            Some(i) => i,
            None => {
                if slots.len() >= SLOTS {
                    slots.remove(0);
                }
                slots.push(Slot { id: b.id, alive: Arc::downgrade(&b.alive), renders: 0, cached: Cached::new(b.pdf.clone(), |_| RenderCache::new()) });
                slots.len() - 1
            }
        };
        let slot = &mut slots[i];
        slot.renders += 1;
        slot.cached.with_dependent(|pdf, cache| f(pdf, cache))
    })
}

// ---- Display list cache: shared by all documents, bounded in bytes. ----

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct ListKey {
    theme: crate::PageTheme,
    doc: u64,
    page: usize,
    scale: u32,
    annotations: bool,
    no_zoom: bool,
    /// Glyphs as outlines (lists for other rasterisers, `crate::display`).
    vector: bool,
    /// The layer state's fingerprint: a list recorded with one set of layers on is never drawn
    /// with another (`0` for a document without any).
    layers: u64,
}

type ListCell = Arc<OnceLock<Option<Arc<DisplayList>>>>;

struct ListEntry {
    cell: ListCell,
    tick: u64,
    bytes: usize,
    /// Given up for its size or drawing budget (not for a feature lists don't have): its tiles
    /// interpret the whole page, each as costly as a recording, so few run at once.
    heavy: bool,
}

#[derive(Default)]
struct Lists {
    map: HashMap<ListKey, ListEntry>,
    bytes: usize,
    tick: u64,
}

/// What a tile draws from.
enum Source {
    /// The page's list at the tile's scale.
    Exact(Arc<DisplayList>),
    /// A list at another scale (`f32`), while the exact one records.
    Nearest(Arc<DisplayList>, f32),
    /// A list recorded at a smaller scale (`f32`) that draws this one exactly (`DisplayList::serves`).
    Scaled(Arc<DisplayList>, f32),
    /// No list (the page can't be recorded): draw directly. `heavy`: it was too big to record.
    None { heavy: bool },
}

static LIST_BUDGET: AtomicUsize = AtomicUsize::new(320 << 20);

fn lists() -> &'static Mutex<Lists> {
    static LISTS: OnceLock<Mutex<Lists>> = OnceLock::new();
    LISTS.get_or_init(Default::default)
}

/// Bytes of display lists kept across all documents (default 320 MB).
pub fn set_display_list_budget(bytes: usize) {
    LIST_BUDGET.store(bytes, Ordering::Relaxed);
    evict(None, bytes);
}

/// Bytes of display lists held now, and how many.
pub fn display_list_usage() -> (usize, usize) {
    let l = lists().lock().unwrap();
    (l.bytes, l.map.len())
}

/// Drop the least recently used lists (not `keep`) until they hold `budget` bytes or fewer.
fn evict(keep: Option<ListKey>, budget: usize) {
    let mut l = lists().lock().unwrap();
    while l.bytes > budget {
        let Some(k) = l.map.iter().filter(|(k, _)| Some(**k) != keep).min_by_key(|(_, e)| e.tick).map(|(k, _)| *k) else { break };
        if let Some(e) = l.map.remove(&k) {
            l.bytes -= e.bytes;
        }
    }
}

/// Forget a document's lists (it was closed).
pub(crate) fn forget_lists(doc: u64) {
    let mut l = lists().lock().unwrap();
    let keys: Vec<ListKey> = l.map.keys().filter(|k| k.doc == doc).copied().collect();
    for k in keys {
        if let Some(e) = l.map.remove(&k) {
            l.bytes -= e.bytes;
        }
    }
}

/// Forget the lists of `pages` of `doc` with glyphs as outlines (`vector`, a GPU scene's) or
/// as bitmaps (CPU tiles').
pub(crate) fn forget_page_lists(doc: u64, pages: std::ops::Range<usize>, vector: bool) {
    let mut l = lists().lock().unwrap();
    let keys: Vec<ListKey> = l.map.keys().filter(|k| k.doc == doc && k.vector == vector && pages.contains(&k.page)).copied().collect();
    for k in keys {
        if let Some(e) = l.map.remove(&k) {
            l.bytes -= e.bytes;
        }
    }
}

fn display_list(b: &HayroBackend, req: &RenderRequest, settings: &hayro_interpret::InterpreterSettings) -> Source {
    list_source(b, req, settings, false)
}

/// A page's list for another rasteriser (`crate::display`), from the same cache. Exact
/// scale only: the caller decides what to draw meanwhile.
pub(crate) fn page_list(b: &HayroBackend, page: usize, scale: f32, opts: crate::display::ListOptions, layers: Arc<hayro_interpret::OcgVisibility>) -> Option<Arc<DisplayList>> {
    let mut settings = b.settings.clone();
    settings.ocg_visibility = Some(layers);
    if !opts.annotations {
        settings.render_content.remove(hayro_interpret::RenderContent::ANNOTATIONS);
    }
    if !opts.no_zoom {
        settings.render_content.remove(hayro_interpret::RenderContent::NO_ZOOM);
    }
    let mut req = RenderRequest::page(page, scale);
    req.theme = opts.theme;
    req.annotations = opts.annotations;
    req.no_zoom = opts.no_zoom;
    req.provisional_ok = false;
    match list_source(b, &req, &settings, opts.vector_glyphs) {
        Source::Exact(l) => Some(l),
        _ => None,
    }
}

/// The list recorded at the largest scale below `scale` that draws the page at `scale` exactly
/// (`DisplayList::serves`), marked used.
fn serving(l: &mut Lists, key: ListKey, scale: f32) -> Option<(f32, Arc<DisplayList>)> {
    let (k, from, list) = l
        .map
        .iter()
        .filter(|(k, _)| **k == ListKey { scale: k.scale, ..key })
        .filter_map(|(k, e)| Some((*k, f32::from_bits(k.scale), e.cell.get()?.clone()?)))
        .filter(|(_, from, list)| list.serves(*from, scale))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    l.tick += 1;
    let tick = l.tick;
    if let Some(e) = l.map.get_mut(&k) {
        e.tick = tick;
    }
    Some((from, list))
}

fn list_source(b: &HayroBackend, req: &RenderRequest, settings: &hayro_interpret::InterpreterSettings, vector: bool) -> Source {
    let _tag = crate::memtag::scope(crate::memtag::Tag::Record);
    let layers = settings.ocg_visibility.as_ref().map_or(0, |v| v.fingerprint());
    let key = ListKey { theme: req.theme, doc: b.id, page: req.page, scale: req.scale.to_bits(), annotations: req.annotations, no_zoom: req.no_zoom, vector, layers };
    let cell = {
        let mut l = lists().lock().unwrap();
        // Zoomed in on a page whose list doesn't depend on its scale: that list, no new one.
        if !vector
            && !l.map.get(&key).is_some_and(|e| e.cell.get().is_some())
            && let Some((from, list)) = serving(&mut l, key, req.scale)
        {
            if l.map.get(&key).is_some_and(|e| Arc::strong_count(&e.cell) == 1) {
                l.map.remove(&key);
            }
            return Source::Scaled(list, from);
        }
        l.tick += 1;
        let tick = l.tick;
        let e = l.map.entry(key).or_insert_with(|| ListEntry { cell: Arc::new(OnceLock::new()), tick, bytes: 0, heavy: false });
        e.tick = tick;
        let cell = e.cell.clone();
        if cell.get().is_none() && req.provisional_ok {
            // Not recorded at this scale yet: draw from the nearest recorded scale meanwhile
            // (the caller asks again for the exact tile, which records).
            let nearest = l
                .map
                .iter()
                .filter(|(k, _)| k.scale != key.scale && **k == ListKey { scale: k.scale, ..key })
                .filter_map(|(k, e)| e.cell.get().and_then(|v| v.clone()).map(|list| (f32::from_bits(k.scale), list)))
                .min_by(|a, b| (a.0 / req.scale).ln().abs().total_cmp(&(b.0 / req.scale).ln().abs()));
            if let Some((scale, list)) = nearest {
                return Source::Nearest(list, scale);
            }
        }
        cell
    };
    let (mut built, mut heavy) = (false, false);
    // One worker records; others asking for the same page and scale wait for it.
    let list = cell
        .get_or_init(|| {
            built = true;
            crate::memtag::watch();
            let (l, too_big) = record(b, req, settings, vector);
            heavy = too_big;
            // Before the cell is set: the workers waiting on it read this as soon as they wake.
            if too_big && let Some(e) = lists().lock().unwrap().map.get_mut(&key) {
                e.heavy = true;
            }
            heavy_note("record", b, req);
            l.map(Arc::new)
        })
        .clone();
    if built {
        let bytes = list.as_ref().map_or(0, |l| l.bytes);
        {
            let mut l = lists().lock().unwrap();
            if let Some(e) = l.map.get_mut(&key) {
                e.bytes = bytes;
                l.bytes += bytes;
            }
        }
        evict(Some(key), LIST_BUDGET.load(Ordering::Relaxed));
    } else if list.is_none() {
        heavy = lists().lock().unwrap().map.get(&key).is_some_and(|e| e.heavy);
    }
    match list {
        Some(l) => Source::Exact(l),
        None => Source::None { heavy },
    }
}

fn page_transform(page: &hayro_interpret::hayro_syntax::page::Page<'_>, scale: f64) -> Affine {
    Affine::scale(scale) * page.initial_transform(true).to_kurbo()
}

/// The page's list at `req.scale`, or none; and whether it was given up for being too big (its
/// size or drawing budget) rather than for a feature lists don't have.
fn record(b: &HayroBackend, req: &RenderRequest, settings: &hayro_interpret::InterpreterSettings, vector: bool) -> (Option<DisplayList>, bool) {
    let Ok(size) = crate::backend::Backend::page_size(b, req.page) else { return (None, false) };
    let (w, h) = RenderRequest::full_pixels(size, req.scale);
    if w > u16::MAX as u32 || h > u16::MAX as u32 {
        return (None, false);
    }
    if b.pdf.pages().get(req.page).is_none() {
        return (None, false);
    }
    let mut rec = Recorder::new(w as u16, h as u16, LIST_MAX_BYTES);
    let guard = Guard::new(None, DRAW_BUDGET, MAX_CALLS);
    let done = guarded(b, || {
        with_cache(b, |pdf, cache| {
            let Some(page) = page(pdf, cache, req.page) else { return };
            let render_settings = RenderSettings { theme: req.theme, glyph_caching: !vector, ..RenderSettings::default() };
            render_into(&page, cache, settings, &render_settings, &mut rec, page_transform(&page, req.scale as f64), guard.clone());
        })
    });
    let too_big = !done || rec.truncated;
    if !done {
        return (None, too_big);
    }
    (rec.finish(), too_big)
}

/// Tiles of heavy pages (`ListEntry::heavy`) drawing at once. Each interprets the whole page, as
/// costly as the recording that was given up (the USGS map at 9x: over 1 GB each); eight workers
/// at once took the zoomed map to 10-14 GB.
const HEAVY_AT_ONCE: usize = 2;
static HEAVY: (Mutex<usize>, std::sync::Condvar) = (Mutex::new(0), std::sync::Condvar::new());

struct HeavySlot;

impl Drop for HeavySlot {
    fn drop(&mut self) {
        *HEAVY.0.lock().unwrap() -= 1;
        HEAVY.1.notify_one();
    }
}

/// A slot for a heavy tile, or `None` once `cancel` fires while it waits.
fn heavy_slot(cancel: &CancelToken) -> Option<HeavySlot> {
    let mut n = HEAVY.0.lock().unwrap();
    while *n >= HEAVY_AT_ONCE {
        if cancel.is_cancelled() {
            return None;
        }
        n = HEAVY.1.wait_timeout(n, std::time::Duration::from_millis(20)).unwrap().0;
    }
    *n += 1;
    Some(HeavySlot)
}

/// With the counting allocator: a record or render that took over 50 MB, and where.
fn heavy_note(what: &str, b: &HayroBackend, req: &RenderRequest) {
    let high = crate::memtag::watched_high();
    if crate::memtag::installed() && high > 50 << 20 {
        eprintln!("heavy: {what} doc {} page {} at {:.2}: {:.0} MB net", b.id, req.page + 1, req.scale, high as f64 / 1048576.0);
    }
}

// ---- Rendering ----

fn raster_settings(threads: u16) -> vello_cpu::RenderSettings {
    vello_cpu::RenderSettings { num_threads: threads, ..vello_cpu::RenderSettings::default() }
}

/// Paths (in pixels) filled in one colour over a background by the rasteriser the CPU tiles use,
/// so shapes drawn beside a page (a line being edited) look as the page's own would: `w` x `h`
/// RGBA8 pixels.
pub fn fill_paths(paths: &[kurbo::BezPath], color: [u8; 4], background: [u8; 4], w: u16, h: u16) -> Vec<u8> {
    let mut ctx = RenderContext::new_with(w, h, raster_settings(1));
    let [r, g, b, a] = color;
    ctx.set_paint(AlphaColor::from_rgba8(r, g, b, a));
    for p in paths {
        ctx.fill_path(p);
    }
    finish(ctx, w, h, background, None)
}

/// [`fill_paths`] with each path in its own colour (a paragraph's words in theirs), in order.
pub fn fill_paths_each(paths: &[(kurbo::BezPath, [u8; 4])], background: [u8; 4], w: u16, h: u16) -> Vec<u8> {
    let mut ctx = RenderContext::new_with(w, h, raster_settings(1));
    for (p, [r, g, b, a]) in paths {
        ctx.set_paint(AlphaColor::from_rgba8(*r, *g, *b, *a));
        ctx.fill_path(p);
    }
    finish(ctx, w, h, background, None)
}

/// The caller's pixels a render draws straight into (`Document::render_into`): premultiplied
/// RGBA8, rows `.1` pixels apart, holding at least the region's rows.
pub(crate) type Dest<'a> = Option<(&'a mut [u8], u32)>;

// A single spare buffer on the browser thread. Most text pages alternate solid
// paper and content tiles. Vello clears every pixel, including untouched paper,
// so the next full tile can skip both allocation and zero-fill.
#[cfg(target_arch = "wasm32")]
thread_local! {
    static SPARE: std::cell::Cell<Vec<u8>> = const { std::cell::Cell::new(Vec::new()) };
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn recycle(data: Vec<u8>) {
    let bytes = (crate::TILE * crate::TILE * 4) as usize;
    if data.len() == bytes && data.capacity() == bytes {
        SPARE.set(data);
    }
}

/// Rasterise `ctx` over `background`: into the caller's pixels (`dest`; nothing is returned), or
/// a new bitmap's, straight alpha.
fn finish(mut ctx: RenderContext, w: u16, h: u16, background: [u8; 4], dest: Dest<'_>) -> Vec<u8> {
    ctx.flush();
    let [r, g, b, a] = background;
    let settings = RasterizerSettings { target_init: TargetInit::Clear(AlphaColor::from_rgba8(r, g, b, a)), ..Default::default() };
    if let Some((px, stride)) = dest {
        // Checked by `render`: a stride of at least `w` and room for `h` such rows. The columns
        // past `w` are padding vello clears with the background.
        let n = stride as usize * h as usize * 4;
        if let Some(target) = PixmapMut::new(stride as u16, h, &mut px[..n]) {
            ctx.render_with(target, &mut Resources::default(), settings);
        }
        return Vec::new();
    }
    #[cfg(target_arch = "wasm32")]
    if a == 255 && w as u32 == crate::TILE && h as u32 == crate::TILE {
        let mut data = SPARE.take();
        if let Some(target) = PixmapMut::new(w, h, &mut data) {
            ctx.render_with(target, &mut Resources::default(), settings);
            return data;
        }
    }
    let mut pixmap = {
        let _tag = crate::memtag::scope(crate::memtag::Tag::Pixels);
        Pixmap::new(w, h)
    };
    ctx.render_with(&mut pixmap, &mut Resources::default(), settings);
    // The pixmap's own buffer, not a copy of it.
    let mut data = pixmap.take_rgba8(ImageAlphaType::AlphaPremultiplied);
    // Over an opaque background premultiplied equals straight alpha; otherwise unpremultiply.
    if a < 255 {
        for px in data.as_chunks_mut::<4>().0 {
            let a = px[3] as u32;
            if a > 0 && a < 255 {
                for c in &mut px[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }
    data
}

pub(crate) fn render(b: &HayroBackend, req: &RenderRequest, cancel: &CancelToken, mut dest: Dest<'_>, layer_override: Option<Arc<hayro_interpret::OcgVisibility>>) -> Result<Bitmap> {
    if cancel.is_cancelled() {
        return Err(Error::cancelled());
    }
    let size = crate::backend::Backend::page_size(b, req.page)?;
    let region = req.resolved_region(size);
    let paper = if req.background == [255; 4] { req.theme.paper() } else { req.background };
    if region.w == 0 || region.h == 0 || !RenderRequest::fits(region.w, region.h) {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("region {}x{} is empty or too large; lower the scale", region.w, region.h)));
    }
    if let Some((px, stride)) = &dest
        && (*stride < region.w || *stride > u16::MAX as u32 || px.len() < *stride as usize * region.h as usize * 4)
    {
        return Err(Error::new(ErrorKind::InvalidArgument, format!("{} bytes at a stride of {stride} pixels can't hold {}x{}", px.len(), region.w, region.h)));
    }
    let visibility = layer_override.unwrap_or_else(|| b.current_visibility());
    let layer_key = visibility.fingerprint();
    let mut settings = b.settings.clone();
    settings.ocg_visibility = Some(visibility);
    if !req.annotations {
        settings.render_content.remove(hayro_interpret::RenderContent::ANNOTATIONS);
    }
    if !req.no_zoom {
        settings.render_content.remove(hayro_interpret::RenderContent::NO_ZOOM);
    }
    settings.hidden_annotations.extend(req.hidden_annot);
    let (w, h) = (region.w as u16, region.h as u16);
    let (fw, fh) = RenderRequest::full_pixels(size, req.scale);
    let whole = region.x == 0 && region.y == 0 && region.w == fw && region.h == fh;
    let page_to_pixel = Transform::scale(req.scale).then(&Transform::translate(-(region.x as f32), -(region.y as f32)));
    let mut heavy_tile = false;

    // A tile: replay the page's display list, built once per page and scale (or from a smaller
    // scale's that draws this one exactly; or, while one records, the nearest scale's as a sharp
    // placeholder). A whole page uses a list only if one is there already.
    let reuse = whole && req.display_list && {
        let mut l = lists().lock().unwrap();
        let key = ListKey { theme: req.theme, doc: b.id, page: req.page, scale: req.scale.to_bits(), annotations: req.annotations, no_zoom: req.no_zoom, vector: false, layers: layer_key };
        l.map.get(&key).is_some_and(|e| e.cell.get().is_some_and(Option::is_some)) || serving(&mut l, key, req.scale).is_some()
    };
    if (!whole || reuse) && req.display_list && req.hidden_annot.is_none() {
        let (list, ratio, provisional) = match display_list(b, req, &settings) {
            Source::Exact(l) => (Some(l), None, false),
            Source::Scaled(l, s) => (Some(l), Some(req.scale as f64 / s as f64), false),
            Source::Nearest(l, s) => (Some(l), Some(req.scale as f64 / s as f64), true),
            Source::None { heavy } => {
                heavy_tile = heavy;
                (None, None, false)
            }
        };
        if let Some(list) = list {
            if cancel.is_cancelled() {
                return Err(Error::cancelled());
            }
            let mut ctx = RenderContext::new_with(w, h, raster_settings(req.threads));
            let tile = Rect::new(region.x as f64, region.y as f64, (region.x + region.w) as f64, (region.y + region.h) as f64);
            list.replay_scaled(&mut ctx as &mut dyn Canvas, tile, ratio.unwrap_or(1.0));
            // Rasterising is the rest of the work: not for a tile no longer wanted.
            if cancel.is_cancelled() {
                return Err(Error::cancelled());
            }
            let mut data = finish(ctx, w, h, paper, dest.take());
            super::pdf3d::composite_posters(b, req, region, &mut data, page_to_pixel, cancel)?;
            return Ok(Bitmap { width: region.w, height: region.h, data, page_to_pixel, truncated: false, provisional });
        }
    }

    // A whole page (or a page that can't be recorded): interpret and draw directly.
    if b.pdf.pages().get(req.page).is_none() {
        return Err(Error::page(req.page, b.pdf.pages().len()));
    }
    crate::memtag::watch();
    // A tile of a page too big to record costs as much as recording it: a few at once.
    let _slot = if heavy_tile {
        match heavy_slot(cancel) {
            Some(s) => Some(s),
            None => return Err(Error::cancelled()),
        }
    } else {
        None
    };
    let mut ctx = RenderContext::new_with(w, h, raster_settings(req.threads));
    let guard = Guard::new(Some(cancel.clone()), DRAW_BUDGET, MAX_CALLS);
    {
        let mut tracked = Tracked::new(&mut ctx);
        let finished = guarded(b, || {
            with_cache(b, |pdf, cache| {
                let Some(page) = page(pdf, cache, req.page) else { return };
                let transform = Affine::translate((-(region.x as f64), -(region.y as f64))) * page_transform(&page, req.scale as f64);
                render_into(&page, cache, &settings, &RenderSettings { theme: req.theme, paper, ..RenderSettings::default() }, &mut tracked, transform, guard.clone());
            })
        });
        if !finished {
            tracked.close_all();
        }
    }
    heavy_note("render", b, req);
    // Also a cancel that came after the last drawing call: rasterising can take longer than
    // interpreting did.
    if guard.cancelled.get() || cancel.is_cancelled() {
        return Err(Error::cancelled());
    }
    let mut data = finish(ctx, w, h, paper, dest.take());
    super::pdf3d::composite_posters(b, req, region, &mut data, page_to_pixel, cancel)?;
    Ok(Bitmap { width: region.w, height: region.h, data, page_to_pixel, truncated: guard.exceeded.get(), provisional: false })
}
// ---- Exact coverage of dense fills ----

/// Subscanlines per pixel row where [`ExactFill`] samples a union, each with exact horizontal
/// coverage. Only pixels with overlapping parts take it (elsewhere coverage is analytic). Two
/// took half the time of four, for a mean error of 6.54 against 6.47 on 333,334 crossing
/// triangles; one, 6.64 and a quarter less time again, but a horizontal edge in such a pixel
/// could then be off by half its coverage.
const SUBSCANLINES: u32 = 2;
/// Fraction bits of the crossing positions [`ExactFill`] sorts (1/1024 px).
const CROSSING_FRACTION: u32 = 10;

/// An edge as the subscanlines it crosses, from `first` to before `end`: at `x` on the first,
/// `step` further on each next; `up` its winding (1 up, 0 down).
#[derive(Clone, Copy)]
struct Edge {
    x: f64,
    step: f64,
    first: u32,
    end: u32,
    up: u32,
}

/// An edge inside the target from `y0` down to `y1` for analytic coverage, at `x0` on top, `dxdy`
/// across a unit down; `dir` its winding.
#[derive(Clone, Copy)]
struct Segment {
    x0: f32,
    y0: f32,
    y1: f32,
    dxdy: f32,
    dir: f32,
}

/// The pieces of the edge from `(tx, ty)` down to `(bx, by)` inside a `width` x `height` target, for
/// analytic coverage: what's left of it counts as on its left side, what's right of it is dropped
/// (it covers nothing in it). Clipped in double precision, so a line far off the page leaves
/// coordinates single precision holds.
fn clip_segment(out: &mut Vec<Segment>, (tx, ty, bx, by): (f64, f64, f64, f64), dir: f32, width: f64, height: f64) {
    let dxdy = (bx - tx) / (by - ty);
    let x = |y: f64| tx + (y - ty) * dxdy;
    let (y0, y1) = (ty.max(0.0), by.min(height));
    if y1 <= y0 {
        return;
    }
    let mut cuts = [y0, y0, y0, y1];
    for (i, side) in [0.0, width].into_iter().enumerate() {
        let y = ty + (side - tx) / dxdy;
        if dxdy != 0.0 && y > y0 && y < y1 {
            cuts[i + 1] = y;
        }
    }
    cuts[1..3].sort_by(f64::total_cmp);
    for p in cuts.windows(2) {
        let (ya, yb) = (p[0], p[1]);
        if yb <= ya {
            continue;
        }
        let mid = x(0.5 * (ya + yb));
        if mid > width {
            continue;
        }
        let (xa, xb) = if mid < 0.0 { (0.0, 0.0) } else { (x(ya).clamp(0.0, width), x(yb).clamp(0.0, width)) };
        let (ya, yb) = (ya as f32, yb as f32);
        if yb > ya {
            out.push(Segment { x0: xa as f32, y0: ya, y1: yb, dxdy: ((xb - xa) / f64::from(yb - ya)) as f32, dir });
        }
    }
}

/// A fill whose coverage is the area where its winding number is nonzero (or odd) in each pixel.
/// Analytic accumulation, the rasteriser's way, adds the parts' signed areas in a pixel and
/// clamps the sum: exact while they don't overlap there, too dark (up to the number of parts)
/// where they do, and too light where parts winding opposite ways sit side by side. Here a sweep
/// along [`SUBSCANLINES`] subscanlines a row, with exact horizontal extent, finds those pixels and
/// gives them the union's coverage; the others keep the analytic one, so edges antialias as
/// finely as before. 333,334 thin triangles crossing a page in one path came out with coverage
/// `min(1, area)` where their union is nearer `1 - e^-area`: a mean error of 14.2 of 255 a channel
/// against that statistical model of the union, 6.54 this way (6.37 with sixteen subscanlines
/// everywhere; the rest is the model's, as the triangles aren't independent).
pub(crate) struct ExactFill {
    /// Sorted by `first`; those starting on subscanline `k` are `starts[k]..starts[k + 1]`.
    edges: Vec<Edge>,
    starts: Vec<u32>,
    /// Sorted by first row; those starting in row `r` are `segment_rows[r]..segment_rows[r + 1]`.
    segments: Vec<Segment>,
    segment_rows: Vec<u32>,
    width: u16,
    even_odd: bool,
    /// Bits of a sort key: the crossing's fixed-point position, then its direction.
    bits: u32,
    /// Subscanline crossings in all, for sizing the work.
    pub(crate) crossings: u64,
}

/// `items` sorted by `key` (below `n`), and where each key's start: a counting sort.
fn by_key<T: Copy>(items: Vec<T>, n: usize, key: impl Fn(&T) -> usize) -> (Vec<T>, Vec<u32>) {
    let mut starts = vec![0u32; n + 1];
    for i in &items {
        starts[key(i) + 1] += 1;
    }
    for k in 0..n {
        starts[k + 1] += starts[k];
    }
    let mut at = starts.clone();
    let mut sorted = items.clone();
    for i in items {
        let k = key(&i);
        sorted[at[k] as usize] = i;
        at[k] += 1;
    }
    (sorted, starts)
}

impl ExactFill {
    /// Whether a fill of `lines` (device pixels) touching `bounds` has two or more edges a pixel
    /// there, as parts overlapping in many pixels need. With fewer, overlaps are few and the
    /// sweep isn't worth its time.
    pub(crate) fn overlaps_in_pixels(lines: &[vello_common::flatten::Line], bounds: Rect) -> bool {
        let length: f64 = lines.iter().map(|l| f64::from((l.p1.x - l.p0.x).abs() + (l.p1.y - l.p0.y).abs())).sum();
        let area = bounds.area();
        area > 0.0 && length >= 2.0 * area
    }

    /// The pixels `lines` touch inside a `width` x `height` target, whole pixels out.
    pub(crate) fn bounds(lines: &[vello_common::flatten::Line], width: u16, height: u16) -> Rect {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for l in lines {
            x0 = x0.min(l.p0.x).min(l.p1.x);
            y0 = y0.min(l.p0.y).min(l.p1.y);
            x1 = x1.max(l.p0.x).max(l.p1.x);
            y1 = y1.max(l.p0.y).max(l.p1.y);
        }
        let r = Rect::new(f64::from(x0).floor(), f64::from(y0).floor(), f64::from(x1).ceil(), f64::from(y1).ceil());
        let r = r.intersect(Rect::new(0.0, 0.0, f64::from(width), f64::from(height)));
        if r.is_finite() { r } else { Rect::ZERO }
    }

    pub(crate) fn new(lines: &[vello_common::flatten::Line], even_odd: bool, width: u16, height: u16) -> Self {
        let s = f64::from(SUBSCANLINES);
        let last = u32::from(height) * SUBSCANLINES;
        let mut edges = Vec::with_capacity(lines.len());
        let mut segments = Vec::with_capacity(lines.len());
        let mut crossings = 0u64;
        for l in lines {
            let (top, bottom, up) = if l.p0.y < l.p1.y { (l.p0, l.p1, 1) } else { (l.p1, l.p0, 0) };
            let finite = top.x.is_finite() && top.y.is_finite() && bottom.x.is_finite() && bottom.y.is_finite();
            if !finite || top.y >= bottom.y || bottom.y <= 0.0 || top.y >= f32::from(height) {
                continue;
            }
            let (tx, ty, bx, by) = (f64::from(top.x), f64::from(top.y), f64::from(bottom.x), f64::from(bottom.y));
            let dir = if up == 1 { 1.0 } else { -1.0 };
            clip_segment(&mut segments, (tx, ty, bx, by), dir, f64::from(width), f64::from(height));
            // Subscanline k samples y = (k + 0.5) / SUBSCANLINES: those in [top, bottom).
            let first = (ty * s - 0.5).ceil().clamp(0.0, f64::from(last)) as u32;
            let end = (by * s - 0.5).ceil().clamp(0.0, f64::from(last)) as u32;
            if first >= end {
                continue;
            }
            let slope = (bx - tx) / (by - ty);
            crossings += u64::from(end - first);
            edges.push(Edge { x: tx + ((f64::from(first) + 0.5) / s - ty) * slope, step: slope / s, first, end, up });
        }
        let (edges, starts) = by_key(edges, last as usize, |e| e.first as usize);
        let rows = usize::from(height);
        let (segments, segment_rows) = by_key(segments, rows, |g| (g.y0.max(0.0) as usize).min(rows - 1));
        let bits = 33 - ((u32::from(width) + 1) << CROSSING_FRACTION).leading_zeros();
        Self { edges, starts, segments, segment_rows, width, even_odd, bits, crossings }
    }

    /// Row ranges splitting the fill into `n` bands of about equal work (crossings and segments).
    pub(crate) fn bands(&self, n: usize) -> Vec<std::ops::Range<usize>> {
        let rows = self.segment_rows.len() - 1;
        let mut work = vec![0i64; rows + 1];
        for e in &self.edges {
            work[(e.first / SUBSCANLINES) as usize] += 1;
            work[(e.end.div_ceil(SUBSCANLINES) as usize).min(rows)] -= 1;
        }
        for g in &self.segments {
            work[(g.y0.max(0.0) as usize).min(rows - 1)] += 1;
            work[(g.y1.ceil() as usize).min(rows)] -= 1;
        }
        // Active edges and segments a row, plus a little for the row itself.
        let mut active = 0i64;
        let per_row: Vec<u64> = work[..rows]
            .iter()
            .map(|d| {
                active += d;
                active.max(0) as u64 + 16
            })
            .collect();
        let total: u64 = per_row.iter().sum();
        let mut bands = Vec::with_capacity(n);
        let (mut start, mut sum) = (0, 0);
        for (r, w) in per_row.iter().enumerate() {
            sum += w;
            if sum * n as u64 >= total * (bands.len() as u64 + 1) && r + 1 < rows {
                bands.push(start..r + 1);
                start = r + 1;
            }
        }
        bands.push(start..rows);
        bands
    }

    /// Coverage of rows `rows`, each handed to `row` (its index and a coverage a pixel, 0 to 1),
    /// until `cancel` fires.
    pub(crate) fn rows(&self, rows: std::ops::Range<usize>, cancel: Option<&CancelToken>, mut row: impl FnMut(usize, &[f32])) {
        /// An edge crossing the current subscanline at `x`, `step` further on the next, until
        /// subscanline `end` (the low 31 bits; the top bit its winding, set going up). Sixteen
        /// bytes: a dense fill sweeps hundreds of thousands of these a subscanline. The step's
        /// single precision drifts `x` by at most `6e-8` of the edge's horizontal extent.
        struct Active {
            x: f64,
            step: f32,
            end: u32,
        }
        const UP: u32 = 1 << 31;
        let w = usize::from(self.width);
        let weight = 1.0 / SUBSCANLINES as f32;
        let scale = f64::from(1u32 << CROSSING_FRACTION);
        let right = f64::from(self.width);
        // Edges begun above the first row that cross it, moved down to it.
        let top = rows.start as u32 * SUBSCANLINES;
        let mut active: Vec<Active> = self.edges[..self.starts[top as usize] as usize]
            .iter()
            .filter(|e| e.end > top)
            .map(|e| Active { x: e.x + f64::from(top - e.first) * e.step, step: e.step as f32, end: e.end | e.up << 31 })
            .collect();
        let mut segments: Vec<Segment> =
            self.segments[..self.segment_rows[rows.start] as usize].iter().filter(|g| g.y1 > rows.start as f32).copied().collect();
        let mut sorter = RadixSort::new(self.bits);
        // A row's union coverage: partial pixels in `part`, whole runs as steps in `run`. And as
        // steps too, the stretches over each pixel winding twice or more, positive and negative,
        // counted in 42-bit fields of one `kinds` (more than any row can have crossings).
        let (mut part, mut run) = (vec![0f32; w + 2], vec![0f32; w + 2]);
        const FIELD: u32 = 42;
        let (high, pos, neg, field) = (1u128, 1u128 << FIELD, 1u128 << (2 * FIELD), (1u128 << FIELD) - 1);
        let mut kinds = vec![0u128; w + 2];
        // Its analytic coverage, accumulated.
        let mut area = vec![0f32; w + 2];
        let mut unions = vec![0u32; w + 1];
        let mut cover = vec![0f32; w];
        for r in rows {
            if cancel.is_some_and(|c| c.is_cancelled()) {
                return;
            }
            segments.extend_from_slice(&self.segments[self.segment_rows[r] as usize..self.segment_rows[r + 1] as usize]);
            let (k0, k1) = (r * SUBSCANLINES as usize, (r + 1) * SUBSCANLINES as usize);
            if segments.is_empty() && active.is_empty() && self.starts[k0] == self.starts[k1] {
                continue;
            }
            for k in r as u32 * SUBSCANLINES..(r as u32 + 1) * SUBSCANLINES {
                let new = &self.edges[self.starts[k as usize] as usize..self.starts[k as usize + 1] as usize];
                active.extend(new.iter().map(|e| Active { x: e.x, step: e.step as f32, end: e.end | e.up << 31 }));
                if active.is_empty() {
                    continue;
                }
                let keys = sorter.keys();
                active.retain_mut(|e| {
                    keys.push(((e.x.clamp(0.0, right) * scale) as u32) << 1 | e.end >> 31);
                    e.x += f64::from(e.step);
                    e.end & !UP > k + 1
                });
                // Each stretch between neighbouring crossings, and the last to the right edge (the
                // edges past it are culled), counts where its winding fills: without a branch on
                // that, as likely as not in a dense fill.
                let mask = if self.even_odd { 1 } else { -1 };
                let (mut winding, mut from) = (0i32, 0f32);
                let keys = sorter.sort();
                // One stretch past the last crossing, to the right edge: the crossing there was
                // culled (key 0 adds nothing: it's at the left edge, after the others).
                for (i, &key) in keys.iter().chain([&0]).enumerate() {
                    let last = i == keys.len();
                    let x = if last { right as f32 } else { (key >> 1) as f32 / scale as f32 };
                    let filled = if winding & mask != 0 { weight } else { 0.0 };
                    let (ia, ib) = (from as usize, (x as usize).min(w));
                    if ia == ib {
                        part[ia] += (x - from) * filled;
                    } else {
                        part[ia] += (ia as f32 + 1.0 - from) * filled;
                        run[ia + 1] += filled;
                        run[ib] -= filled;
                        part[ib] += (x - ib as f32) * filled;
                    }
                    // Through pixel `ib` only if the stretch enters it.
                    let end = ib + usize::from(x > ib as f32);
                    let kind = if x > from {
                        (if winding.abs() >= 2 { high } else { 0 }) | if winding > 0 { pos } else if winding < 0 { neg } else { 0 }
                    } else {
                        0
                    };
                    kinds[ia] = kinds[ia].wrapping_add(kind);
                    kinds[end] = kinds[end].wrapping_sub(kind);
                    winding += (key & 1) as i32 * 2 - 1;
                    from = x;
                }
            }
            // Pixels with overlapping parts take the union's coverage; `unions[x]` counts those
            // before pixel `x`.
            let (mut level, mut over) = (0f32, 0u128);
            unions[0] = 0;
            for x in 0..w {
                level += run[x];
                over = over.wrapping_add(kinds[x]);
                let union = over & field != 0 || ((over >> FIELD) & field != 0 && over >> (2 * FIELD) != 0);
                cover[x] = if union { level + part[x] } else { -1.0 };
                unions[x + 1] = unions[x] + u32::from(union);
            }
            // The others the analytic coverage. An edge crossing only union pixels in this row
            // just carries its winding on to the right.
            let (y, below) = (r as f32, r as f32 + 1.0);
            segments.retain(|g| {
                accumulate(&mut area, &unions, g, y, right as f32);
                g.y1 > below
            });
            let mut sum = 0f32;
            for x in 0..w {
                sum += area[x];
                if cover[x] < 0.0 {
                    cover[x] = if self.even_odd { (sum - 2.0 * (sum * 0.5).round()).abs() } else { sum.abs() };
                }
                cover[x] = cover[x].clamp(0.0, 1.0);
            }
            for v in [&mut part, &mut run, &mut area] {
                v.fill(0.0);
            }
            kinds.fill(0);
            row(r, &cover);
        }
    }
}

/// Add the part of `g` in the row from `y` to `y + 1` to its analytic coverage `area`: each
/// pixel's signed area right of the edge, the rest carried to the next (a running sum gives a
/// pixel's coverage. `g` is inside the target (`clip_segment`); clamping only absorbs rounding.
#[inline]
fn accumulate(area: &mut [f32], unions: &[u32], g: &Segment, y: f32, right: f32) {
    let (ya, yb) = (g.y0.max(y), g.y1.min(y + 1.0));
    if yb <= ya {
        return;
    }
    let xa = (g.x0 + (ya - g.y0) * g.dxdy).clamp(0.0, right);
    let xb = (g.x0 + (yb - g.y0) * g.dxdy).clamp(0.0, right);
    chord(area, unions, xa, xb, (yb - ya) * g.dir);
}

/// Add a chord from `xa` to `xb` (both in the target), winding `d` across the row, to `area`.
/// Where every pixel it crosses takes the union's coverage (`unions` counts those before each
/// pixel), only what it carries.
#[inline]
fn chord(area: &mut [f32], unions: &[u32], xa: f32, xb: f32, d: f32) {
    let (x0, x1) = if xa < xb { (xa, xb) } else { (xb, xa) };
    // Both are at least 0: truncation floors them, without a library call where the target
    // has no rounding instruction (x86-64's baseline).
    let x0i = x0 as usize;
    let x0floor = x0i as f32;
    let x1i = x1 as usize + usize::from(x1 > (x1 as usize) as f32);
    let x1ceil = x1i as f32;
    let last = (x1i.max(x0i + 1)).min(unions.len() - 1);
    if unions[last] - unions[x0i.min(last)] == (last - x0i.min(last)) as u32 {
        area[x0i] += d;
        return;
    }
    if x1i <= x0i + 1 {
        let xmf = 0.5 * (xa + xb) - x0floor;
        area[x0i] += d - d * xmf;
        area[x0i + 1] += d * xmf;
    } else {
        let s = (x1 - x0).recip();
        let x0f = x0 - x0floor;
        let a0 = 0.5 * s * (1.0 - x0f) * (1.0 - x0f);
        let x1f = x1 - x1ceil + 1.0;
        let am = 0.5 * s * x1f * x1f;
        area[x0i] += d * a0;
        if x1i == x0i + 2 {
            area[x0i + 1] += d * (1.0 - a0 - am);
        } else {
            let a1 = s * (1.5 - x0f);
            area[x0i + 1] += d * (a1 - a0);
            for a in &mut area[x0i + 2..x1i - 1] {
                *a += d * s;
            }
            let a2 = a1 + (x1i - x0i - 3) as f32 * s;
            area[x1i - 1] += d * (1.0 - a2 - am);
        }
        area[x1i] += d * am;
    }
}

/// Sorts keys of a fixed number of bits (least significant digit first), keeping its buffers.
struct RadixSort {
    keys: Vec<u32>,
    spare: Vec<u32>,
    counts: Vec<u32>,
    digit: u32,
    passes: u32,
}

impl RadixSort {
    fn new(bits: u32) -> Self {
        // Two passes where keys allow (up to 13 bits, a 32 KB count table), else 11-bit ones.
        let passes = if bits <= 26 { 2 } else { bits.div_ceil(11) };
        let digit = bits.div_ceil(passes);
        Self { keys: Vec::new(), spare: Vec::new(), counts: vec![0; (passes << digit) as usize], digit, passes }
    }

    /// The (emptied) keys to sort next.
    fn keys(&mut self) -> &mut Vec<u32> {
        self.keys.clear();
        &mut self.keys
    }

    fn sort(&mut self) -> &[u32] {
        let n = self.keys.len();
        if n < 256 {
            self.keys.sort_unstable();
            return &self.keys;
        }
        let size = 1usize << self.digit;
        let mask = (1u32 << self.digit) - 1;
        self.counts.fill(0);
        for &k in &self.keys {
            for p in 0..self.passes {
                self.counts[p as usize * size + ((k >> (p * self.digit)) & mask) as usize] += 1;
            }
        }
        self.spare.resize(n, 0);
        for p in 0..self.passes {
            let counts = &mut self.counts[p as usize * size..(p as usize + 1) * size];
            if counts.iter().any(|&c| c as usize == n) {
                continue;
            }
            let mut sum = 0;
            for c in counts.iter_mut() {
                (*c, sum) = (sum, sum + *c);
            }
            let shift = p * self.digit;
            for &k in &self.keys {
                let d = ((k >> shift) & mask) as usize;
                self.spare[counts[d] as usize] = k;
                counts[d] += 1;
            }
            std::mem::swap(&mut self.keys, &mut self.spare);
        }
        &self.keys
    }
}
/// Composite `fill`'s coverage into `pixels` (rows of the fill's width) with `paint`, a row at a
/// time, on up to `workers` threads taking bands of rows of about equal work in turn.
pub(crate) fn paint_exact<P: Send>(fill: &ExactFill, pixels: &mut [P], workers: usize, cancel: Option<&CancelToken>, paint: impl Fn(&mut [P], &[f32]) + Sync) {
    let w = usize::from(fill.width);
    if pixels.len() < w || w == 0 {
        return;
    }
    // Single-threaded under a few million crossings: a thread costs more than it saves.
    let workers = if fill.crossings < 1 << 22 { 1 } else { workers.max(1) };
    // Twice as many bands as threads, for threads slowed by other work; each band seeds its
    // edges with a pass over those begun above it, so not many more.
    let mut parts = Vec::new();
    let mut rest = pixels;
    for band in fill.bands(workers * 2) {
        let n = (band.len() * w).min(rest.len());
        let (part, tail) = std::mem::take(&mut rest).split_at_mut(n);
        rest = tail;
        parts.push((band.start, part));
    }
    let parts = std::sync::Mutex::new(parts.into_iter());
    let work = || {
        loop {
            let Some((start, part)) = parts.lock().unwrap_or_else(|e| e.into_inner()).next() else { return };
            fill.rows(start..start + part.len() / w, cancel, |r, cover| paint(&mut part[(r - start) * w..(r - start + 1) * w], cover));
        }
    };
    if workers == 1 {
        work();
        return;
    }
    crate::par::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(work);
        }
    });
}

/// Threads a render's rasteriser may use (`num_threads`; none on a recorder's).
pub(crate) fn exact_workers(settings: &vello_cpu::RenderSettings) -> usize {
    #[cfg(feature = "threads")]
    {
        usize::from(settings.num_threads.max(1)).min(std::thread::available_parallelism().map_or(1, usize::from))
    }
    #[cfg(not(feature = "threads"))]
    {
        let _ = settings;
        1
    }
}