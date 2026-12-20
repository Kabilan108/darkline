//! Optional GPU page drawing (cargo feature `gpu`; enabled unless `READER_GPU=0`), plus the
//! generic [`Overlays`] and [`PdfCompositor`] hooks shared by [`crate::PdfView`] and host apps.
//!
//! When `feature = "gpu"` is off (for example on `wasm32`) or when a host does not attach a GPU
//! compositor, pages render automatically via CPU tiles with no GPU overhead.

use reader_core::PageTheme;
use rune::render::EffectSite;
use rune::wgpu;
use std::ops::Range;
use std::path::PathBuf;

/// What a part of the frame besides GPU pages paints (for example 3D viewports in a host app).
pub trait Overlays<S> {
    /// A bounded page filter selected by the host, never a callback into a script.
    #[cfg(feature = "gpu")]
    fn page_lens(&self, _state: &S) -> u8 { 0 }

    /// Do offscreen work into `f.encoder` before Rune's own pass opens, and report whether any
    /// slot paints. Returning `None` lets the caller draw Rune's default frame.
    fn prepare(&mut self, f: &mut rune::Frame<'_, S>) -> Option<Overlay>;

    /// Paint slot `site` inside Rune's pass. Returns `true` when it painted.
    fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pass: &mut wgpu::RenderPass<'_>, site: &EffectSite<'_>) -> bool;
}

/// What [`Overlays::prepare`] found in the frame.
#[derive(Clone, Copy, Debug)]
pub struct Overlay {
    /// Some slot paints: the frame needs Rune's pass even when the pages draw nothing.
    pub draws: bool,
    /// A slot's picture is new or changed: the frame is not the last one.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub fresh: bool,
}

/// Empty overlay handler for hosts that only composite PDF pages.
#[derive(Default)]
pub struct NoOverlays;

impl<S> Overlays<S> for NoOverlays {
    fn prepare(&mut self, _f: &mut rune::Frame<'_, S>) -> Option<Overlay> {
        None
    }

    fn draw(&mut self, _device: &wgpu::Device, _queue: &wgpu::Queue, _pass: &mut wgpu::RenderPass<'_>, _site: &EffectSite<'_>) -> bool {
        false
    }
}

/// Rune's default frame with overlays in it, for frames where GPU pages draw nothing.
pub fn draw_ui<S>(f: &mut rune::Frame<'_, S>, overlays: &mut dyn Overlays<S>) {
    let Some(overlay) = overlays.prepare(f) else {
        f.draw_ui();
        return;
    };
    if !overlay.draws {
        f.draw_ui();
        return;
    }
    let clear = f.rt.clear_color();
    f.prepare_ui();
    let (device, queue) = (f.device, f.queue);
    f.ui.draw_with(f.encoder, f.target, clear, &mut |pass, site| {
        overlays.draw(device, queue, pass, site);
    });
}

/// How the GPU compositor handles initial pipeline compilation latency.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GpuHeadlessMode {
    /// Interactive window: never blocks on shaders; CPU tiles draw first until pipelines land.
    #[default]
    Window,
    /// Headless benchmark: waits briefly (`FIRST_WAIT`) for cached pipelines, else CPU tiles.
    Bench,
    /// Headless snapshot: waits for shaders to compile so the single captured frame uses the GPU.
    Snapshot,
}

/// Configuration for [`PageCompositor`].
#[derive(Clone, Debug, Default)]
pub struct GpuConfig {
    /// Optional directory where verified GPU pipeline caches and slow-adapter verdicts are stored.
    /// When `None`, pipelines compile in memory with no disk I/O.
    pub cache_dir: Option<PathBuf>,
    /// Print GPU render and timing diagnostics to stderr.
    pub trace: bool,
}

/// Host application state exposed to [`PageCompositor`].
pub trait GpuHost {
    fn gpu_scenes(&self) -> Option<&Scenes>;
    fn gpu_waker(&self) -> Option<rune::Waker>;
    fn gpu_has_documents(&self) -> bool;
    fn gpu_document(&self, doc_id: u64) -> Option<reader_core::Document>;

    /// Visible pages of the primary view, used to transition from CPU tiles to GPU once every
    /// visible page has its scene ready.
    fn gpu_settle_target(&self) -> Option<(reader_core::Document, Range<usize>)> {
        None
    }

    /// Page colours of the primary view, including while its new scenes are pending.
    fn gpu_page_theme(&self) -> PageTheme {
        PageTheme::Original
    }

    /// Called once visible pages settle onto the GPU so the host can release CPU tiles/lists.
    fn gpu_on_settled(&self, _doc: &reader_core::Document, _pages: Range<usize>) {}

    fn gpu_headless_mode(&self) -> GpuHeadlessMode {
        GpuHeadlessMode::Window
    }

    /// Document id of the active/focused pane, for sharpness reporting in split views.
    fn gpu_active_doc(&self) -> Option<u64> {
        None
    }

    /// Active `(zoom, display_scale)` for sharpness reporting.
    fn gpu_active_zoom_scale(&self) -> Option<(f32, f32)> {
        None
    }

    /// Called when every visible GPU page of the active pane matches the active zoom's scene scale.
    fn gpu_on_sharp(&mut self, _doc_id: u64, _scale_q: u32, _zoom: f32, _pages: usize) {}
}

/// Internal adapter so [`PageCompositor`] works both with `S: GpuHost` and with
/// [`PdfCompositor<S, F>`] (which only provides `Fn(&S) -> &PdfView`).
#[cfg(feature = "gpu")]
pub(crate) trait GpuHostAccess<S> {
    fn scenes<'a>(&self, s: &'a S) -> Option<&'a Scenes>;
    fn waker(&self, s: &S) -> Option<rune::Waker>;
    fn has_documents(&self, s: &S) -> bool;
    fn document(&self, s: &S, doc_id: u64) -> Option<reader_core::Document>;
    fn settle_target(&self, s: &S) -> Option<(reader_core::Document, Range<usize>)>;
    fn page_theme(&self, s: &S) -> PageTheme;
    fn on_settled(&self, s: &S, doc: &reader_core::Document, pages: Range<usize>);
    fn headless_mode(&self, s: &S) -> GpuHeadlessMode;
    fn active_doc(&self, s: &S) -> Option<u64>;
    fn active_zoom_scale(&self, s: &S) -> Option<(f32, f32)>;
    fn on_sharp(&self, s: &mut S, doc_id: u64, scale_q: u32, zoom: f32, pages: usize);
}

#[cfg(feature = "gpu")]
struct DirectHost;

#[cfg(feature = "gpu")]
impl<S: GpuHost> GpuHostAccess<S> for DirectHost {
    fn scenes<'a>(&self, s: &'a S) -> Option<&'a Scenes> { s.gpu_scenes() }
    fn waker(&self, s: &S) -> Option<rune::Waker> { s.gpu_waker() }
    fn has_documents(&self, s: &S) -> bool { s.gpu_has_documents() }
    fn document(&self, s: &S, doc_id: u64) -> Option<reader_core::Document> { s.gpu_document(doc_id) }
    fn settle_target(&self, s: &S) -> Option<(reader_core::Document, Range<usize>)> { s.gpu_settle_target() }
    fn page_theme(&self, s: &S) -> PageTheme { s.gpu_page_theme() }
    fn on_settled(&self, s: &S, doc: &reader_core::Document, pages: Range<usize>) { s.gpu_on_settled(doc, pages); }
    fn headless_mode(&self, s: &S) -> GpuHeadlessMode { s.gpu_headless_mode() }
    fn active_doc(&self, s: &S) -> Option<u64> { s.gpu_active_doc() }
    fn active_zoom_scale(&self, s: &S) -> Option<(f32, f32)> { s.gpu_active_zoom_scale() }
    fn on_sharp(&self, s: &mut S, doc_id: u64, scale_q: u32, zoom: f32, pages: usize) { s.gpu_on_sharp(doc_id, scale_q, zoom, pages); }
}

#[cfg(feature = "gpu")]
struct PdfViewHost<'a, F>(&'a F);

#[cfg(feature = "gpu")]
impl<S, F: Fn(&S) -> &crate::PdfView> GpuHostAccess<S> for PdfViewHost<'_, F> {
    fn scenes<'a>(&self, s: &'a S) -> Option<&'a Scenes> { (self.0)(s).gpu_scenes() }
    fn waker(&self, s: &S) -> Option<rune::Waker> { (self.0)(s).waker() }
    fn has_documents(&self, s: &S) -> bool { (self.0)(s).document().is_some() }
    fn document(&self, s: &S, doc_id: u64) -> Option<reader_core::Document> { (self.0)(s).document().filter(|d| d.id() == doc_id).cloned() }
    fn settle_target(&self, s: &S) -> Option<(reader_core::Document, Range<usize>)> { (self.0)(s).gpu_settle_target() }
    fn page_theme(&self, s: &S) -> PageTheme { (self.0)(s).page_theme() }
    fn on_settled(&self, s: &S, doc: &reader_core::Document, pages: Range<usize>) { (self.0)(s).gpu_on_settled(doc, pages); }
    fn headless_mode(&self, _s: &S) -> GpuHeadlessMode { GpuHeadlessMode::Window }
    fn active_doc(&self, s: &S) -> Option<u64> { (self.0)(s).document().map(reader_core::Document::id) }
    fn active_zoom_scale(&self, s: &S) -> Option<(f32, f32)> { let p = (self.0)(s); Some((p.zoom(), p.display_scale())) }
    fn on_sharp(&self, _s: &mut S, _doc_id: u64, _scale_q: u32, _zoom: f32, _pages: usize) {}
}

pub use imp::*;

impl Scenes {
    pub fn want(&self, doc: &reader_core::Document, pages: impl IntoIterator<Item = usize>, scale: f32) {
        self.want_themed(doc, pages, scale, PageTheme::Original);
    }

    pub fn want_more(&self, doc: &reader_core::Document, pages: impl IntoIterator<Item = usize>, scale: f32) {
        self.want_more_themed(doc, pages, scale, PageTheme::Original);
    }

    pub fn draws(&self, doc: u64, page: usize) -> bool {
        self.draws_themed(doc, page, PageTheme::Original)
    }

    pub fn has(&self, doc: u64, page: usize) -> bool {
        self.has_themed(doc, page, PageTheme::Original)
    }

    pub fn current(&self, doc: &reader_core::Document, page: usize) -> Option<bool> {
        self.current_themed(doc, page, PageTheme::Original)
    }
}

pub fn effect(doc: u64, page: usize) -> rune::El {
    effect_themed(doc, page, PageTheme::Original)
}

#[cfg(feature = "gpu")]
mod gate;

#[cfg(feature = "gpu")]
mod imp {
    use super::{DirectHost, GpuConfig, GpuHeadlessMode, GpuHost, GpuHostAccess, Overlays, draw_ui, gate};
    use reader_core::display::ListOptions;
    use reader_core::display::vello_cpu::kurbo::{Affine, Rect};
    use reader_core::display::vello_cpu::peniko::Color;
    use reader_core::{CancelToken, Document, PageTheme, PixelRect, RenderRequest, TileKey};
    use reader_render_gpu::{Clip, Gpu, PageScene, Placement, Presenter, Renderer, target_texture, wgpu};
    use rune::{El, Waker};
    use std::collections::{HashMap, HashSet};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Condvar, Mutex, OnceLock};

    /// Effect slot tag prefix: `MARK | page`.
    pub const MARK: u32 = 0x7000_0000;
    /// Scenes record at most at this scale: vectors stay sharp past it, images stop gaining
    /// detail (and a page past 65 k pixels can't be recorded).
    const MAX_SCALE: f32 = 8.0;
    /// Scenes kept, most recently wanted first.
    const KEEP: usize = 24;
    const WORKERS: usize = 2;

    /// The GPU path failed (no adapter, shaders that don't build): pages fall back to tiles.
    static FAILED: AtomicBool = AtomicBool::new(false);
    // A target can outlive a closed document. Heap addresses are recyclable, so every newly
    // installed scene gets a process-wide identity; copied cache entries keep that identity.
    static NEXT_SCENE_ID: AtomicUsize = AtomicUsize::new(1);

    fn trace_ms() -> f64 {
        static START: OnceLock<rune::time::Instant> = OnceLock::new();
        START.get_or_init(rune::time::now).elapsed().as_secs_f64() * 1e3
    }

    pub fn enabled() -> bool {
        std::env::var("READER_GPU").map_or(true, |v| v != "0")
    }

    /// The saved cache's first bytes: what it is and which build wrote it.
    const MAGIC: &[u8; 8] = b"DRGPUPC1";

    /// The build a cache belongs to: another version or architecture starts afresh.
    fn build_id() -> String {
        format!("{} {}", env!("CARGO_PKG_VERSION"), std::env::consts::ARCH)
    }

    /// The saved pipeline cache's bytes, for the device (`create_pipeline_cache` is unsafe:
    /// drivers don't promise to parse damaged data safely). Only a file this build wrote, intact:
    /// `MAGIC`, the build's id (length-prefixed), the BLAKE3 hash of both and the data, the data.
    /// Anything else is ignored, and the pipelines compiled afresh.
    pub fn load_cache(file: &Path) -> Option<Vec<u8>> {
        let b = std::fs::read(file).ok()?;
        let rest = b.strip_prefix(MAGIC.as_slice())?;
        let (len, rest) = rest.split_first_chunk::<2>()?;
        let (id, rest) = rest.split_at_checked(u16::from_le_bytes(*len) as usize)?;
        let (sum, data) = rest.split_first_chunk::<32>()?;
        if id != build_id().as_bytes() {
            return None;
        }
        let mut h = blake3::Hasher::new();
        h.update(&b[..MAGIC.len() + 2 + id.len()]);
        h.update(data);
        (h.finalize() == blake3::Hash::from(*sum)).then(|| data.to_vec())
    }

    /// Save a pipeline cache's bytes for the next run, as [`load_cache`] reads them: in a folder
    /// of this user's own, a new 0600 file renamed into place (`reader_core::private`).
    pub fn save_cache(file: &Path, data: &[u8]) {
        let id = build_id();
        let mut out = Vec::with_capacity(MAGIC.len() + 2 + id.len() + 32 + data.len());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(id.len() as u16).to_le_bytes());
        out.extend_from_slice(id.as_bytes());
        let mut h = blake3::Hasher::new();
        h.update(&out);
        h.update(data);
        out.extend_from_slice(h.finalize().as_bytes());
        out.extend_from_slice(data);
        if let Some(dir) = file.parent()
            && reader_core::private::dir(dir).is_ok()
        {
            let _ = reader_core::private::write(file, &out);
        }
    }

    fn now_secs() -> u64 {
        rune::time::system_now().duration_since(rune::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
    }

    fn remembered(p: &Path) -> Option<gate::Memory> {
        std::fs::read_to_string(p).ok().and_then(|s| gate::Memory::parse(&s))
    }

    fn remember(p: &Path, m: &gate::Memory) {
        if p.parent().is_some_and(|d| reader_core::private::dir(d).is_ok()) {
            let _ = reader_core::private::write(p, m.write().as_bytes());
        }
    }

    fn skip_at_launch(slow_file: Option<&Path>, id: &str) -> bool {
        let Some(p) = slow_file.filter(|_| gate::ENABLED) else { return false };
        let (skip, write) = gate::Memory::at_launch(remembered(p).as_ref(), id, now_secs());
        if let Some(m) = write {
            remember(p, &m);
        }
        skip
    }

    fn adapter_id<S>(f: &rune::Frame<'_, S>) -> Option<String> {
        let i = f.adapter()?.get_info();
        Some(format!("{} {:?} {} {}", i.name, i.backend, i.driver, i.driver_info).trim().to_string())
    }

    const FIRST_WAIT: std::time::Duration = std::time::Duration::from_millis(50);

    /// The scale a page's scene records at for render scale `rs`.
    pub fn scene_scale(rs: f32) -> f32 {
        TileKey::quantize(rs.min(MAX_SCALE)) as f32 / 256.0
    }

    const UNDECIDED: u8 = 0;
    const CPU_FOR_NOW: u8 = 1;
    const READY: u8 = 2;
    const RACING: u8 = 3;

    #[derive(Clone, Default)]
    struct Entry {
        scene: Option<Arc<PageScene>>,
        scene_id: usize,
        wanted: f32,
        layers: u64,
        cpu_only: bool,
        tick: u64,
        stale: bool,
    }

    // Layers and scale may reuse an older picture while recording. A change of paper
    // cannot: two views can be reading the same page in different colours at once.
    #[derive(Clone, Copy, PartialEq, Eq, Hash)]
    struct SceneKey {
        doc: u64,
        page: usize,
        theme: PageTheme,
    }

    struct Job {
        doc: Document,
        key: SceneKey,
        scale: f32,
        layers: u64,
    }

    #[derive(Default)]
    struct State {
        map: HashMap<SceneKey, Entry>,
        queue: Vec<Job>,
        building: HashSet<(SceneKey, u32)>,
        tick: u64,
        waker: Option<Waker>,
        failed: HashSet<(u64, PageTheme)>,
    }

    /// Page scenes for the GPU, built on background threads.
    ///
    /// Starts in `CPU_FOR_NOW` in interactive windows (and in embedded widgets without a GPU
    /// compositor), so pages render seamlessly via CPU tiles until a [`PageCompositor`] attaches
    /// and compiles pipelines.
    pub struct Scenes {
        shared: Arc<(Mutex<State>, Condvar)>,
        landed: Arc<AtomicBool>,
        trace: bool,
        ready: std::sync::atomic::AtomicU8,
        started: AtomicBool,
    }

    impl Scenes {
        /// `None` unless the GPU path is switched on.
        pub fn new(trace: bool) -> Option<Self> {
            Self::new_with_headless(trace, rune::is_headless())
        }

        /// Explicit headless control: embedded widgets that may not have a GPU compositor pass
        /// `headless_gpu = false` so they fall back to CPU tiles cleanly when headless.
        pub fn new_with_headless(trace: bool, headless_gpu: bool) -> Option<Self> {
            if !enabled() {
                return None;
            }
            let shared: Arc<(Mutex<State>, Condvar)> = Default::default();
            let landed = Arc::new(AtomicBool::new(false));
            let ready = if headless_gpu { UNDECIDED } else { CPU_FOR_NOW };
            Some(Self { shared, landed, trace, ready: std::sync::atomic::AtomicU8::new(ready), started: AtomicBool::new(false) })
        }

        fn start(&self) {
            if self.started.swap(true, Ordering::AcqRel) {
                return;
            }
            for n in 0..WORKERS {
                let (shared, landed, trace) = (self.shared.clone(), self.landed.clone(), self.trace);
                std::thread::Builder::new()
                    .name(format!("gpu-scenes-{n}"))
                    .spawn(move || worker(shared, landed, trace))
                    .expect("spawn gpu scene worker");
            }
        }

        fn clear(&self) {
            let (lock, cv) = &*self.shared;
            let mut st = lock.lock().unwrap();
            if st.map.is_empty() && st.queue.is_empty() {
                return;
            }
            st.map.clear();
            st.queue.clear();
            drop(st);
            cv.notify_all();
        }

        /// Pages draw on the GPU (a window has settled on it).
        pub fn on_gpu(&self) -> bool {
            self.ready.load(Ordering::Acquire) == READY
        }

        /// The compositor has installed pipelines (either racing with CPU tiles or settled).
        pub fn active(&self) -> bool {
            matches!(self.ready.load(Ordering::Acquire), RACING | READY | UNDECIDED)
        }

        fn has_all(&self, doc: u64, mut pages: std::ops::Range<usize>, theme: PageTheme) -> bool {
            let st = self.shared.0.lock().unwrap();
            st.failed.contains(&(doc, theme)) || pages.all(|page| st.map.get(&SceneKey { doc, page, theme }).is_some_and(|e| e.cpu_only || e.scene.is_some()))
        }

        fn set_ready(&self, state: u8) {
            self.ready.store(state, Ordering::Release);
            self.landed.store(true, Ordering::Release);
            if let Some(w) = self.shared.0.lock().unwrap().waker.clone() {
                w();
            }
        }

        pub fn set_waker(&self, w: Waker) {
            self.shared.0.lock().unwrap().waker = Some(w);
        }

        pub fn landed_waker(&self) -> Option<Waker> {
            let w = self.shared.0.lock().unwrap().waker.clone()?;
            let landed = self.landed.clone();
            Some(std::sync::Arc::new(move || {
                landed.store(true, Ordering::Release);
                w();
            }))
        }

        pub fn take_landed(&self) -> bool {
            let landed = self.landed.swap(false, Ordering::AcqRel);
            // Device loss is reported without the host state. Replan each active view
            // once on its next poll, even if its CPU tiles were already discarded.
            if FAILED.load(Ordering::Relaxed) && self.active() {
                self.ready.store(CPU_FOR_NOW, Ordering::Release);
                return true;
            }
            landed
        }

        pub fn want_themed(&self, doc: &Document, pages: impl IntoIterator<Item = usize>, scale: f32, theme: PageTheme) {
            self.want_in(doc, pages, scale, theme, true);
        }

        pub fn want_more_themed(&self, doc: &Document, pages: impl IntoIterator<Item = usize>, scale: f32, theme: PageTheme) {
            self.want_in(doc, pages, scale, theme, false);
        }

        /// Plan several `(doc, pages, scale, theme)` batches in priority order under a single
        /// lock and tick, pruning `st.map` to `KEEP` only after every batch has stamped its
        /// entries so a stationary split pane's visible scenes are never evicted by the focused
        /// pane's scroll.
        pub fn want_batches(&self, batches: &[(&Document, &[usize], f32, PageTheme)]) {
            if FAILED.load(Ordering::Relaxed) {
                self.clear();
                return;
            }
            self.start();
            let (lock, cv) = &*self.shared;
            let mut st = lock.lock().unwrap();
            st.tick += 1;
            let tick = st.tick;
            let mut planned = 0usize;
            let mut queue = Vec::new();
            for &(doc, pages, raw_scale, theme) in batches {
                if planned >= KEEP {
                    break;
                }
                let scale = scene_scale(raw_scale);
                let (id, layers) = (doc.id(), doc.layer_generation());
                for &page in pages {
                    if planned >= KEEP {
                        break;
                    }
                    let key = SceneKey { doc: id, page, theme };
                    let building = st.building.contains(&(key, scale.to_bits()));
                    let e = st.map.entry(key).or_default();
                    if e.tick == tick {
                        continue;
                    }
                    e.tick = tick;
                    planned += 1;
                    if e.cpu_only
                        || building
                        || (!e.stale && e.layers == layers && e.wanted == scale && e.scene.as_ref().is_some_and(|s| s.scale() == scale))
                    {
                        continue;
                    }
                    e.wanted = scale;
                    queue.push(Job { doc: doc.clone(), key, scale, layers });
                }
            }
            st.queue = queue;
            if st.map.len() > KEEP {
                let mut ticks: Vec<(SceneKey, u64)> = st.map.iter().map(|(k, e)| (*k, e.tick)).collect();
                ticks.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
                for (k, _) in ticks.into_iter().skip(KEEP) {
                    st.map.remove(&k);
                }
            }
            if self.trace && !st.queue.is_empty() {
                eprintln!("trace: gpu: want {} page scene(s)", st.queue.len());
            }
            cv.notify_all();
        }

        fn want_in(&self, doc: &Document, pages: impl IntoIterator<Item = usize>, scale: f32, theme: PageTheme, fresh: bool) {
            if FAILED.load(Ordering::Relaxed) {
                self.clear();
                return;
            }
            self.start();
            let scale = scene_scale(scale);
            let (lock, cv) = &*self.shared;
            let mut st = lock.lock().unwrap();
            if fresh {
                st.tick += 1;
            }
            let tick = st.tick;
            let (id, layers) = (doc.id(), doc.layer_generation());
            let mut planned = if fresh { 0 } else { st.map.values().filter(|e| e.tick == tick).count() };
            let mut queue = Vec::new();
            for page in pages {
                if planned >= KEEP {
                    break;
                }
                let key = SceneKey { doc: id, page, theme };
                let building = st.building.contains(&(key, scale.to_bits()));
                let e = st.map.entry(key).or_default();
                if e.tick == tick {
                    continue;
                }
                e.tick = tick;
                planned += 1;
                if e.cpu_only
                    || building
                    || (!e.stale && e.layers == layers && e.wanted == scale && e.scene.as_ref().is_some_and(|s| s.scale() == scale))
                {
                    continue;
                }
                e.wanted = scale;
                queue.push(Job { doc: doc.clone(), key, scale, layers });
            }
            if fresh {
                st.queue = queue;
            } else {
                st.queue.extend(queue);
            }
            if st.map.len() > KEEP {
                let mut ticks: Vec<(SceneKey, u64)> = st.map.iter().map(|(k, e)| (*k, e.tick)).collect();
                ticks.sort_by_key(|(_, t)| std::cmp::Reverse(*t));
                for (k, _) in ticks.into_iter().skip(KEEP) {
                    st.map.remove(&k);
                }
            }
            if self.trace && !st.queue.is_empty() {
                eprintln!("trace: gpu: want {} page scene(s) at {scale}", st.queue.len());
            }
            cv.notify_all();
        }

        pub fn replace_doc(&self, old: u64, new: u64, pairs: &[(usize, usize)], redrawn: &HashSet<usize>) {
            let (lock, cv) = &*self.shared;
            let mut st = lock.lock().unwrap();
            let olds: HashMap<_, _> = st.map.iter().filter(|(k, _)| k.doc == old).map(|(k, e)| ((k.page, k.theme), e.clone())).collect();
            for theme in [PageTheme::Original, PageTheme::Night] {
                for &(p, page) in pairs {
                    if let Some(e) = olds.get(&(p, theme)) {
                        st.map.insert(SceneKey { doc: new, page, theme }, e.clone());
                    }
                }
                for &page in redrawn {
                    let key = SceneKey { doc: new, page, theme };
                    match olds.get(&(page, theme)) {
                        Some(e) if e.cpu_only => {
                            st.map.entry(key).or_insert(Entry { scene: None, ..e.clone() });
                        }
                        Some(e) if e.scene.is_some() => {
                            st.map.entry(key).or_insert(Entry { stale: true, ..e.clone() });
                        }
                        _ => {}
                    }
                }
                if st.failed.remove(&(old, theme)) {
                    st.failed.insert((new, theme));
                }
            }
            st.queue.retain(|j| j.doc.id() != old);
            drop(st);
            cv.notify_all();
        }

        pub fn forget(&self, doc: u64) {
            let (lock, cv) = &*self.shared;
            let mut st = lock.lock().unwrap();
            st.map.retain(|k, _| k.doc != doc);
            st.failed.retain(|(d, _)| *d != doc);
            st.queue.retain(|j| j.doc.id() != doc);
            drop(st);
            cv.notify_all();
        }

        pub fn invalidate_doc_layers(&self, doc: u64) {
            let (lock, cv) = &*self.shared;
            let mut st = lock.lock().unwrap();
            for (k, e) in st.map.iter_mut() {
                if k.doc == doc && e.scene.is_some() {
                    e.stale = true;
                }
            }
            st.queue.retain(|j| j.doc.id() != doc);
            drop(st);
            cv.notify_all();
        }

        pub fn get(&self, doc: u64, page: usize) -> Option<Arc<PageScene>> {
            self.get_themed(doc, page, PageTheme::Original)
        }

        pub fn get_themed(&self, doc: u64, page: usize, theme: PageTheme) -> Option<Arc<PageScene>> {
            self.get_themed_with_id(doc, page, theme).map(|(scene, _)| scene)
        }

        fn get_themed_with_id(&self, doc: u64, page: usize, theme: PageTheme) -> Option<(Arc<PageScene>, usize)> {
            if FAILED.load(Ordering::Relaxed) || self.ready.load(Ordering::Acquire) == CPU_FOR_NOW {
                return None;
            }
            let st = self.shared.0.lock().unwrap();
            if st.failed.contains(&(doc, theme)) {
                return None;
            }
            st.map.get(&SceneKey { doc, page, theme }).and_then(|e| e.scene.clone().map(|scene| (scene, e.scene_id)))
        }

        pub fn draws_themed(&self, doc: u64, page: usize, theme: PageTheme) -> bool {
            if FAILED.load(Ordering::Relaxed) || matches!(self.ready.load(Ordering::Acquire), CPU_FOR_NOW | RACING) {
                return false;
            }
            let st = self.shared.0.lock().unwrap();
            !st.failed.contains(&(doc, theme)) && !st.map.get(&SceneKey { doc, page, theme }).is_some_and(|e| e.cpu_only)
        }

        pub fn fail(&self, docs: &[u64], why: &str) {
            self.fail_docs(docs.iter().map(|&doc| (doc, PageTheme::Original)), why);
        }

        fn fail_docs(&self, docs: impl ExactSizeIterator<Item = (u64, PageTheme)>, why: &str) {
            let count = docs.len();
            let waker = {
                let mut st = self.shared.0.lock().unwrap();
                st.failed.extend(docs);
                st.waker.clone()
            };
            tracing::warn!("GPU pages failed ({why}); drawing {count} document(s) with the CPU");
            self.landed.store(true, Ordering::Release);
            if let Some(w) = waker {
                w();
            }
        }

        pub fn fail_pages(&self, pages: &[(u64, usize)], why: &str) {
            self.fail_keys(pages.iter().map(|&(doc, page)| SceneKey { doc, page, theme: PageTheme::Original }), why);
        }

        fn fail_keys(&self, pages: impl ExactSizeIterator<Item = SceneKey>, why: &str) {
            let count = pages.len();
            let waker = {
                let mut st = self.shared.0.lock().unwrap();
                for p in pages {
                    let e = st.map.entry(p).or_default();
                    (e.cpu_only, e.scene) = (true, None);
                }
                st.waker.clone()
            };
            tracing::warn!("GPU pages failed ({why}); drawing {count} page(s) with the CPU");
            self.landed.store(true, Ordering::Release);
            if let Some(w) = waker {
                w();
            }
        }

        pub fn has_themed(&self, doc: u64, page: usize, theme: PageTheme) -> bool {
            self.get_themed(doc, page, theme).is_some()
        }

        pub fn current_themed(&self, doc: &Document, page: usize, theme: PageTheme) -> Option<bool> {
            if FAILED.load(Ordering::Relaxed) || self.ready.load(Ordering::Acquire) == CPU_FOR_NOW {
                return None;
            }
            let st = self.shared.0.lock().unwrap();
            if st.failed.contains(&(doc.id(), theme)) {
                return None;
            }
            match st.map.get(&SceneKey { doc: doc.id(), page, theme }) {
                Some(e) if e.cpu_only => None,
                Some(e) => Some(!e.stale && e.scene.is_some() && e.layers == doc.layer_generation()),
                None => Some(false),
            }
        }

        pub fn idle(&self) -> bool {
            let st = self.shared.0.lock().unwrap();
            st.queue.is_empty() && st.building.is_empty() && !self.landed.load(Ordering::Acquire)
        }

        pub fn wait_idle(&self, timeout: std::time::Duration) {
            let t = rune::time::now();
            while t.elapsed() < timeout {
                let st = self.shared.0.lock().unwrap();
                if st.queue.is_empty() && st.building.is_empty() {
                    return;
                }
                drop(st);
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
    }

    fn worker(shared: Arc<(Mutex<State>, Condvar)>, landed: Arc<AtomicBool>, trace: bool) {
        reader_core::memtag::set(reader_core::memtag::Tag::Scene);
        let (lock, cv) = &*shared;
        loop {
            let job = {
                let mut st = lock.lock().unwrap();
                loop {
                    if !st.queue.is_empty() {
                        let job = st.queue.remove(0);
                        st.building.insert((job.key, job.scale.to_bits()));
                        break job;
                    }
                    drop(st);
                    reader_core::trim_thread_caches();
                    st = lock.lock().unwrap();
                    if !st.queue.is_empty() {
                        continue;
                    }
                    st = cv.wait(st).unwrap();
                }
            };
            let key = (job.key, job.scale.to_bits());
            let t = rune::time::now();
            let size = job.doc.page_size(job.key.page).map(|s| (s.w, s.h)).unwrap_or((1.0, 1.0));
            let list = job.doc.display_list(job.key.page, job.scale, ListOptions { theme: job.key.theme, no_zoom: false, ..ListOptions::default() });
            let scene = list.as_ref().map(|l| Arc::new(PageScene::from_list(l, job.key.page, size)));
            drop(list);
            job.doc.forget_lists(job.key.page..job.key.page + 1, true);
            if trace {
                eprintln!(
                    "trace: gpu: page {} scene at {} in {:.1} ms{}",
                    job.key.page + 1,
                    job.scale,
                    t.elapsed().as_secs_f64() * 1e3,
                    if scene.is_none() { " (no display list: CPU tiles)" } else { "" }
                );
            }
            let waker = {
                let mut st = lock.lock().unwrap();
                st.building.remove(&key);
                if let Some(e) = st.map.get_mut(&job.key)
                    && job.layers >= e.layers
                {
                    match scene {
                        Some(s) => {
                            e.scene_id = NEXT_SCENE_ID.try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1)).expect("scene identities exhausted");
                            e.scene = Some(s);
                        }
                        None if e.stale => (e.cpu_only, e.scene) = (true, None),
                        None => e.cpu_only = true,
                    }
                    e.stale = job.layers != job.doc.layer_generation();
                    e.layers = job.layers;
                }
                st.waker.clone()
            };
            landed.store(true, Ordering::Release);
            if let Some(w) = waker {
                w();
            }
        }
    }

    /// The effect slot a page's GPU drawing goes in; size it to the page.
    pub fn effect_themed(doc: u64, page: usize, theme: PageTheme) -> El {
        rune::effect(MARK | page as u32).effect_data([doc as f32, page as f32, if theme == PageTheme::Night { 1.0 } else { 0.0 }, 0.0])
    }

    struct Site {
        index: u32,
        rect: [f32; 4],
        clip: [f32; 4],
        scene: Arc<PageScene>,
        scene_id: usize,
        key: SceneKey,
    }
    // The trailing bool records whether the site was actually visible in `eng.target`
    // (non-empty clipped intersection), so
    // a heavy scene scrolling in from clipped-out still runs `render_complete` + `presize`.
    type Drawn = ((usize, PageTheme), [f32; 4], [f32; 4], bool);

    struct Engine {
        gpu: Gpu,
        renderer: Renderer,
        presenter: Presenter,
        target: Option<(wgpu::Texture, wgpu::TextureView)>,
        /// What the target shows: `((scene_id, theme), device_rect, clip_rect, visible)` per slot.
        /// Including `clip_rect` ensures sub-rect widget moves or resizes re-render cleanly.
        drawn: Vec<Drawn>,
        unchecked: bool,
        stalls: u32,
        busy: bool,
    }

    type Check = (std::time::Duration, f64, std::sync::mpsc::Receiver<Option<(std::time::Duration, f64)>>);

    /// Rounded device-pixel bounds shared by `Placement::visible` and `Presenter`, or `None` when
    /// degenerate, inverted, non-finite, or completely outside the target.
    fn clipped_bounds(r: [f32; 4], c: [f32; 4], (w, h): (u32, u32)) -> Option<[f32; 4]> {
        if !r.iter().all(|v| v.is_finite()) || !c.iter().all(|v| v.is_finite()) || !(r[2] > 0.0 && r[3] > 0.0 && c[2] > c[0] && c[3] > c[1]) {
            return None;
        }
        let b = [
            r[0].max(c[0].round()).max(0.0),
            r[1].max(c[1].round()).max(0.0),
            (r[0] + r[2]).min(c[2].round()).min(w as f32),
            (r[1] + r[3]).min(c[3].round()).min(h as f32),
        ];
        (b[2] > b[0] && b[3] > b[1]).then_some(b)
    }

    fn moved_only(drawn: &[Drawn], now: &[Drawn], (w, h): (u32, u32)) -> Option<[f32; 2]> {
        const CLIP_EPS: f32 = 1e-3;
        const SHIFT_EPS: f32 = 0.05;
        if drawn.len() != now.len() {
            return None;
        }
        let (first_then, first_now) = (drawn.first()?.1, now.first()?.1);
        let d = [first_now[0] - first_then[0], first_now[1] - first_then[1]];
        if !(d[0].is_finite() && d[1].is_finite()) {
            return None;
        }
        for ((p, a, ca, _), (q, b, cb, _)) in drawn.iter().zip(now) {
            if p != q
                || !a.iter().all(|v| v.is_finite())
                || !b.iter().all(|v| v.is_finite())
                || (a[2] - b[2]).abs() > 0.5
                || (a[3] - b[3]).abs() > 0.5
                || (b[0] - a[0] - d[0]).abs() > SHIFT_EPS
                || (b[1] - a[1] - d[1]).abs() > SHIFT_EPS
                || (0..4).any(|i| !ca[i].is_finite() || !cb[i].is_finite() || (ca[i] - cb[i]).abs() > CLIP_EPS)
            {
                return None;
            }
            // Both Renderer and Presenter use the same rounded clip partition (`c.round()`).
            let Some(shown) = clipped_bounds(*b, *cb, (w, h)) else {
                continue;
            };
            let then = clipped_bounds(*a, *ca, (w, h))?;
            // Presenter samples `floor(pos.xy - d)`. Reject any shift that would step outside what
            // Renderer painted for this site, so a pan can never expose unrendered pixels or read
            // across a split divider into the neighbouring pane.
            if shown[0] - d[0] < then[0] - CLIP_EPS
                || shown[1] - d[1] < then[1] - CLIP_EPS
                || shown[2] - d[0] > then[2] + CLIP_EPS
                || shown[3] - d[1] > then[3] + CLIP_EPS
            {
                return None;
            }
        }
        Some(d)
    }

    fn reference<S, H: GpuHostAccess<S>>(host: &S, access: &H, sites: &[Site], w: u32, h: u32) -> std::sync::mpsc::Receiver<Option<(std::time::Duration, f64)>> {
        let jobs: Vec<(Document, SceneKey, f32, PixelRect)> = sites
            .iter()
            .filter_map(|s| {
                let d = access.document(host, s.key.doc)?;
                let (r, c) = (s.rect, s.clip);
                let [x0, y0, x1, y1] = clipped_bounds(r, c, (w, h))?;
                let scale = r[2] / d.page_size(s.key.page).ok()?.w;
                if !scale.is_finite() || scale <= 0.0 {
                    return None;
                }
                Some((d, s.key, scale, PixelRect::new((x0 - r[0]) as u32, (y0 - r[1]) as u32, (x1 - x0).ceil() as u32, (y1 - y0).ceil() as u32)))
            })
            .collect();
        let threads = std::thread::available_parallelism().map(|n| n.get().saturating_sub(2)).unwrap_or(4).clamp(2, 8) as u16;
        let waker = access.waker(host);
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new().name("gpu-reference".into()).spawn(move || {
            let c0 = gate::Clock::now();
            let t = rune::time::now();
            let ok = !jobs.is_empty()
                && jobs.iter().all(|(d, key, scale, region)| {
                    let mut req = RenderRequest::page(key.page, *scale).region(*region);
                    req.theme = key.theme;
                    req.threads = threads;
                    req.no_zoom = false;
                    d.render(&req, &CancelToken::new()).is_ok()
                });
            let took = t.elapsed();
            let others = c0.and_then(|c| Some(gate::Clock::now()?.since(&c).1));
            for (d, key, ..) in &jobs {
                d.forget_lists(key.page..key.page + 1, false);
            }
            let _ = tx.send(others.filter(|_| ok).map(|o| (took, o)));
            if let Some(w) = waker {
                w();
            }
        });
        rx
    }

    impl Engine {
        fn failed(&mut self, scenes: Option<&Scenes>, sites: &[Site], why: &str) {
            self.stalls += 1;
            let Some(scenes) = scenes else { return };
            if self.stalls == 1 {
                scenes.fail_keys(sites.iter().map(|s| s.key), why);
            } else {
                scenes.fail_docs(sites.iter().map(|s| (s.key.doc, s.key.theme)), why);
            }
        }
    }

    /// Draws GPU PDF pages into Rune's frame at their effect slots, clipped strictly to each
    /// widget's allocated Rune rect and rounded clip.
    #[derive(Default)]
    pub struct PageCompositor {
        config: GpuConfig,
        key: Option<rune::compose::DeviceKey>,
        eng: Option<Engine>,
        pending: Option<(wgpu::Device, Compiling)>,
        settle: bool,
        gate: gate::Gate,
        clock: Option<(rune::time::Instant, gate::Clock)>,
        check: Option<Check>,
        references: usize,
        frames: gate::Frames,
        slow: bool,
        drew: bool,
    }

    type Compiling = std::sync::mpsc::Receiver<reader_core::Result<(Renderer, Presenter)>>;

    static BUILDS: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());
    const SETTLE: std::time::Duration = std::time::Duration::from_secs(10);

    /// Wait for any in-flight GPU pipeline builds before process exit so driver exit handlers
    /// never tear down state while a build thread is inside the driver.
    pub fn settle() {
        settle_with(Vec::new());
    }

    /// Retire extra host pipelines under the same driver-shutdown deadline.
    pub fn settle_with(mut builds: Vec<std::thread::JoinHandle<()>>) {
        builds.append(&mut *BUILDS.lock().unwrap_or_else(|e| e.into_inner()));
        let t = rune::time::now();
        let n = builds.len();
        for b in builds {
            while !b.is_finished() && t.elapsed() < SETTLE {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            if !b.is_finished() {
                tracing::warn!("GPU pipelines still building after {SETTLE:?} at exit: leaving without exit handlers");
                use std::io::Write;
                let _ = std::io::stdout().flush();
                #[cfg(unix)]
                // SAFETY: _exit takes no pointers and ends the process at once.
                unsafe {
                    libc::_exit(0)
                };
            }
            let _ = b.join();
        }
        if n > 0 && std::env::var_os("READER_TRACE").is_some() {
            eprintln!("trace: {:>7.1} ms gpu: {n} pipeline builds settled before exit in {:.1} ms", trace_ms(), t.elapsed().as_secs_f64() * 1e3);
        }
    }

    fn build(handle: rune::compose::GpuHandle, cache_file: Option<PathBuf>, trace: bool, wake: Option<Waker>) -> Compiling {
        let (tx, rx) = std::sync::mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("gpu-pipelines".into())
            .spawn(move || {
                let bytes = cache_file.as_deref().and_then(load_cache);
                let t = rune::time::now();
                let Some((built, cache)) = handle.with(|device, _| {
                    let cache = reader_render_gpu::pipeline_cache(device, bytes.as_deref());
                    let errors = device.error_gen();
                    let built = Renderer::with_cache(device, cache.clone()).and_then(|r| {
                        let presenter = Presenter::new(device);
                        if device.error_gen() != errors {
                            return Err(reader_core::Error::new(reader_core::ErrorKind::Render, "GPU page pipeline rejected"));
                        }
                        Ok((r, presenter))
                    });
                    (built, cache)
                }) else {
                    return;
                };
                let ms = t.elapsed().as_secs_f64() * 1e3;
                let ok = built.is_ok();
                if trace {
                    eprintln!("trace: {:>7.1} ms gpu: pipelines built in {ms:.0} ms ({} cache)", trace_ms(), if bytes.is_some() { "saved" } else { "no" });
                }
                let built = built.map(|(mut renderer, presenter)| {
                    warm_up(&handle, &mut renderer, trace);
                    (renderer, presenter)
                });
                let _ = tx.send(built);
                if let Some(w) = wake {
                    w();
                }
                if ok
                    && (bytes.is_none() || ms > 50.0)
                    && let (Some(cache), Some(file)) = (cache, cache_file)
                    && !handle.is_lost()
                    && let Some(data) = cache.get_data()
                {
                    save_cache(&file, &data);
                }
            })
            .expect("spawn gpu pipelines");
        BUILDS.lock().unwrap_or_else(|e| e.into_inner()).push(thread);
        rx
    }

    fn warm_up(handle: &rune::compose::GpuHandle, renderer: &mut Renderer, trace: bool) {
        let t = rune::time::now();
        let done = handle.with(|device, queue| {
            let gpu = Gpu { device: device.clone(), queue: queue.clone(), adapter: String::new() };
            let target = reader_render_gpu::target_texture(device, 256, 256);
            let view = target.create_view(&Default::default());
            renderer.render_complete(&gpu, &view, 256, 256, Color::TRANSPARENT, &[])
        });
        if trace {
            eprintln!("trace: {:>7.1} ms gpu: warmed up in {:.0} ms ({})", trace_ms(), t.elapsed().as_secs_f64() * 1e3, match done {
                Some(Ok(())) => "ok".to_string(),
                Some(Err(e)) => e.to_string(),
                None => "device lost".to_string(),
            });
        }
    }

    impl PageCompositor {
        pub fn new(config: GpuConfig) -> Self {
            Self { config, ..Default::default() }
        }

        fn cache_file(&self) -> Option<PathBuf> {
            self.config.cache_dir.as_ref().map(|d| d.join("gpu-pipelines.bin"))
        }

        fn slow_file(&self) -> Option<PathBuf> {
            self.config.cache_dir.as_ref().map(|d| d.join("gpu-slow.txt"))
        }

        fn install(&mut self, gpu: Gpu, built: reader_core::Result<(Renderer, Presenter)>, scenes: Option<&Scenes>) {
            match built {
                Ok((renderer, presenter)) => {
                    tracing::info!("pages drawn on the GPU: {}", gpu.adapter);
                    self.eng = Some(Engine { gpu, renderer, presenter, target: None, drawn: Vec::new(), unchecked: false, stalls: 0, busy: false });
                    if let Some(s) = scenes {
                        if s.ready.load(Ordering::Acquire) != READY && !rune::is_headless() {
                            self.settle = true;
                            s.set_ready(RACING);
                        } else {
                            s.set_ready(READY);
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!("GPU page renderer unavailable, using the CPU: {e}");
                    FAILED.store(true, Ordering::Relaxed);
                    if let Some(s) = scenes {
                        s.landed.store(true, Ordering::Release);
                    }
                }
            }
        }

        /// Render one frame: GPU pages where available, plus host `overlays` in the same pass.
        pub fn render_frame<S: GpuHost>(&mut self, f: &mut rune::Frame<'_, S>, overlays: &mut dyn Overlays<S>) {
            self.render_frame_access(f, overlays, &DirectHost);
        }

        pub(crate) fn render_frame_access<S, H: GpuHostAccess<S>>(&mut self, f: &mut rune::Frame<'_, S>, overlays: &mut dyn Overlays<S>, host: &H) {
            self.drew = false;
            let trace = self.config.trace;
            let now = rune::time::now();
            if let Some((v, gpu, tiles)) = self.frames.begin(now).filter(|_| gate::ENABLED) {
                if trace {
                    eprintln!("trace: {:>7.1} ms gpu: moving frames {:.1} ms on the GPU, {:.1} ms on tiles: {v:?}", trace_ms(), gpu.as_secs_f64() * 1e3, tiles.as_secs_f64() * 1e3);
                }
                self.slow |= gate::ENABLED && self.gate.record(&v, now);
            }
            let gpu = || Gpu { device: f.device.clone(), queue: f.queue.clone(), adapter: f.adapter().map(|a| a.get_info().name).unwrap_or_default() };
            if self.key != Some(f.device_key()) && !FAILED.load(Ordering::Relaxed) && host.has_documents(&f.rt.state) {
                self.key = Some(f.device_key());
                self.eng = None;
                let slow_path = self.slow_file();
                if std::env::var_os("READER_GPU").is_none()
                    && let Some(id) = adapter_id(f)
                    && skip_at_launch(slow_path.as_deref(), &id)
                {
                    if trace {
                        eprintln!("trace: {:>7.1} ms gpu: slower than CPU tiles on this GPU before; CPU tiles", trace_ms());
                    }
                    FAILED.store(true, Ordering::Relaxed);
                    draw_ui(f, overlays);
                    return;
                }
                let cache_path = self.cache_file();
                let start = |f: &rune::Frame<'_, S>| {
                    if trace {
                        eprintln!("trace: {:>7.1} ms gpu: pipeline build starts in the frame", trace_ms());
                    }
                    let wake = host.scenes(&f.rt.state).and_then(|s| s.landed_waker()).or_else(|| host.waker(&f.rt.state));
                    f.gpu_handle().map(|h| build(h, cache_path.clone(), trace, wake))
                };
                let mut rx = start(f);
                let mode = host.headless_mode(&f.rt.state);
                let wait = match mode {
                    GpuHeadlessMode::Window => std::time::Duration::ZERO,
                    GpuHeadlessMode::Bench => FIRST_WAIT,
                    GpuHeadlessMode::Snapshot => std::time::Duration::from_secs(30),
                };
                let mut first = rx.as_ref().map(|rx| rx.recv_timeout(wait));
                if matches!(first, Some(Err(std::sync::mpsc::RecvTimeoutError::Disconnected))) {
                    rx = start(f);
                    first = rx.as_ref().map(|rx| rx.recv_timeout(wait));
                }
                match (rx, first) {
                    (Some(rx), Some(first)) => match first {
                        Ok(built) => self.install(gpu(), built, host.scenes(&f.rt.state)),
                        Err(_) => {
                            if trace && mode != GpuHeadlessMode::Window {
                                eprintln!("trace: {:>7.1} ms gpu: pipelines not ready; CPU tiles until they are", trace_ms());
                            }
                            if let Some(s) = host.scenes(&f.rt.state)
                                && mode != GpuHeadlessMode::Window
                            {
                                s.set_ready(CPU_FOR_NOW);
                            }
                            self.pending = Some((f.device.clone(), rx));
                        }
                    },
                    _ => self.install(gpu(), Err(reader_core::Error::new(reader_core::ErrorKind::Unsupported, "no GPU handle")), host.scenes(&f.rt.state)),
                }
                f.restore_device_callbacks();
            }
            if let Some((_, rx)) = &self.pending
                && let Ok(built) = rx.try_recv()
            {
                if trace {
                    eprintln!("trace: {:>7.1} ms gpu: pipelines in", trace_ms());
                }
                self.pending = None;
                self.install(gpu(), built, host.scenes(&f.rt.state));
            }
            if self.settle
                && let Some(s) = host.scenes(&f.rt.state)
            {
                let target = host.settle_target(&f.rt.state);
                if target.as_ref().is_none_or(|(doc, pages)| s.has_all(doc.id(), pages.clone(), host.page_theme(&f.rt.state))) {
                    if trace {
                        eprintln!("trace: {:>7.1} ms gpu: pages on screen have their scenes; the GPU draws them", trace_ms());
                    }
                    self.settle = false;
                    s.set_ready(READY);
                    if let Some((doc, pages)) = target {
                        host.on_settled(&f.rt.state, &doc, pages);
                    }
                }
            }
            let Some(eng) = self.eng.as_mut() else {
                draw_ui(f, overlays);
                return;
            };
            let mut sites: Vec<Site> = Vec::new();
            if let Some(scenes) = host.scenes(&f.rt.state) {
                for (i, inst) in f.rt.instances.iter().enumerate() {
                    if inst.params[1] != rune::render::KIND_EFFECT {
                        continue;
                    }
                    let mark = inst.border[0] as u32 | ((inst.border[1] as u32) << 16);
                    if mark & 0xFFFF_0000 != MARK {
                        continue;
                    }
                    let key = SceneKey { doc: inst.uv[0] as u64, page: inst.uv[1] as usize, theme: PageTheme::from_dark(inst.uv[2] != 0.0) };
                    if let Some((scene, scene_id)) = scenes.get_themed_with_id(key.doc, key.page, key.theme) {
                        sites.push(Site { index: i as u32, rect: inst.rect, clip: inst.clip, scene, scene_id, key });
                    }
                }
            }
            if sites.is_empty() {
                draw_ui(f, overlays);
                return;
            }
            let (w, h) = (f.size.0.max(1), f.size.1.max(1));
            if eng.target.as_ref().is_none_or(|(t, _)| t.width() != w || t.height() != h) {
                let t = target_texture(&eng.gpu.device, w, h);
                let v = t.create_view(&Default::default());
                eng.target = Some((t, v));
                eng.drawn.clear();
            }
            if eng.unchecked && eng.renderer.stalled() {
                eng.failed(host.scenes(&f.rt.state), &sites, "a frame didn't finish in time");
                eng.unchecked = false;
                eng.drawn.clear();
                draw_ui(f, overlays);
                return;
            }
            let mut again = false;
            if eng.unchecked
                && let Some(ok) = eng.renderer.last_frame_ok(&eng.gpu, false)
            {
                eng.unchecked = false;
                again = !ok;
            }
            let drawn: Vec<Drawn> = sites
                .iter()
                .map(|s| ((s.scene_id, s.key.theme), s.rect, s.clip, clipped_bounds(s.rect, s.clip, (w, h)).is_some()))
                .collect();
            let view = &eng.target.as_ref().unwrap().1;
            if self.clock.is_none_or(|(at, _)| at.elapsed() > std::time::Duration::from_millis(500)) {
                self.clock = gate::Clock::now().map(|c| (rune::time::now(), c));
            }
            self.frames.set(gate::Kind::Other);
            let shift = if again || drawn == eng.drawn { None } else { moved_only(&eng.drawn, &drawn, (w, h)) };
            let rendered = drawn != eng.drawn && shift.is_none() || again;
            if rendered {
                let t = rune::time::now();
                let placements: Vec<Placement<'_>> = sites
                    .iter()
                    .map(|s| Placement {
                        scene: &s.scene,
                        transform: Affine::translate((s.rect[0] as f64, s.rect[1] as f64)) * Affine::scale(s.rect[2] as f64 / s.scene.size().0 as f64),
                        clip: Some(Rect::new(s.clip[0] as f64, s.clip[1] as f64, s.clip[2] as f64, s.clip[3] as f64)),
                    })
                    .collect();
                let new_scene = drawn.iter().any(|(p, _, _, vis)| *vis && !eng.drawn.iter().any(|(q, _, _, was_vis)| *was_vis && q == p));
                let res = if new_scene {
                    eng.renderer.render_complete(&eng.gpu, view, w, h, Color::TRANSPARENT, &placements).map(|_| false)
                } else {
                    eng.renderer.render(&eng.gpu, view, w, h, Color::TRANSPARENT, &placements).map(|_| true)
                };
                match res {
                    Ok(unchecked) => {
                        eng.unchecked = unchecked;
                        if let Some((zoom, scale)) = host.active_zoom_scale(&f.rt.state) {
                            let rs = zoom * scale;
                            let scale_q = TileKey::quantize(rs);
                            let theme = host.page_theme(&f.rt.state);
                            let doc = host.active_doc(&f.rt.state).unwrap_or(sites[0].key.doc);
                            let mut active = 0usize;
                            let mut sharp = true;
                            for s in &sites {
                                if s.key.doc == doc && s.key.theme == theme {
                                    active += 1;
                                    sharp &= s.scene.scale() == scene_scale(rs);
                                }
                            }
                            if active > 0 && sharp {
                                host.on_sharp(&mut f.rt.state, doc, scale_q, zoom, active);
                            }
                        }
                    }
                    Err(e) => {
                        eng.failed(host.scenes(&f.rt.state), &sites, &e.to_string());
                        eng.unchecked = false;
                        eng.drawn.clear();
                        draw_ui(f, overlays);
                        return;
                    }
                }
                if trace {
                    eprintln!("trace: {:>7.1} ms gpu: {} page(s) at {}x{} in {:.1} ms{}", trace_ms(), sites.len(), w, h, t.elapsed().as_secs_f64() * 1e3, if new_scene { " (waited)" } else { "" });
                }
                eng.drawn = drawn;
                eng.busy = true;
                self.frames.set(if new_scene { gate::Kind::Other } else { gate::Kind::Moving });
                let took = t.elapsed();
                if gate::ENABLED && took > gate::WORTH_CHECKING {
                    let busy = self.clock.and_then(|(_, c)| Some(gate::Clock::now()?.since(&c).0)).unwrap_or(1.0);
                    if gate::stalled(took, busy) {
                        if trace {
                            eprintln!("trace: {:>7.1} ms gpu: a frame held the window {:.1} ms with the CPUs {:.0}% busy: slower", trace_ms(), took.as_secs_f64() * 1e3, busy * 100.0);
                        }
                        self.slow |= self.gate.record(&gate::Verdict::Slower, rune::time::now());
                    } else if !new_scene {
                    } else if self.check.is_none() && self.references < gate::REFERENCES && gate::candidate(took, busy) {
                        self.references += 1;
                        self.check = Some((took, busy, reference(&f.rt.state, host, &sites, w, h)));
                    } else if trace {
                        eprintln!("trace: {:>7.1} ms gpu: a new view in {:.1} ms with the CPUs {:.0}% busy: not counted", trace_ms(), took.as_secs_f64() * 1e3, busy * 100.0);
                    }
                }
            } else if eng.busy && !eng.unchecked && shift.is_none() {
                eng.renderer.free_work();
                eng.busy = false;
            }
            let mut too_slow = std::mem::take(&mut self.slow);
            if let Some((took, busy, rx)) = &self.check
                && let Ok(cpu) = rx.try_recv()
            {
                let v = match cpu {
                    Some((cpu, others)) => {
                        let v = gate::judge(*took, *busy, cpu, others);
                        if trace {
                            eprintln!(
                                "trace: {:>7.1} ms gpu: a new view in {:.1} ms (CPUs {:.0}% busy), the CPU {:.1} ms (others {:.0}%): {v:?}",
                                trace_ms(),
                                took.as_secs_f64() * 1e3,
                                busy * 100.0,
                                cpu.as_secs_f64() * 1e3,
                                others * 100.0
                            );
                        }
                        v
                    }
                    None => gate::Verdict::Unsure("no CPU reference"),
                };
                too_slow = self.gate.record(&v, rune::time::now());
                self.check = None;
            }
            if too_slow {
                tracing::info!("the GPU draws pages slower than the CPU here ({}): CPU tiles from now on", eng.gpu.adapter);
                if trace {
                    eprintln!("trace: {:>7.1} ms gpu: slower than CPU tiles; pages go to them", trace_ms());
                }
                FAILED.store(true, Ordering::Relaxed);
                self.eng = None;
                if let (Some(id), Some(p)) = (adapter_id(f), self.slow_file()) {
                    remember(&p, &gate::Memory::tripped(remembered(&p).as_ref(), &id, now_secs()));
                }
                if let Some(s) = host.scenes(&f.rt.state) {
                    s.landed.store(true, Ordering::Release);
                }
                if let Some(w) = host.waker(&f.rt.state) {
                    w();
                }
                draw_ui(f, overlays);
                return;
            }
            let rects: Vec<([f32; 4], Clip)> = sites
                .iter()
                .map(|s| {
                    let inst = &f.rt.instances[s.index as usize];
                    let radii = rune::render::unpack_clip_radii(inst.fade[3]);
                    // Match Placement::visible's rounded integer clip partition (and reject
                    // non-finite/empty rects or clips) so Presenter never samples across a
                    // fractional clip edge or draws stale texels from a degenerate rect.
                    let Some(quad) = clipped_bounds(s.rect, s.clip, (w, h)) else {
                        return ([0.0; 4], Clip { rect: [0.0; 4], radii: [0.0; 4] });
                    };
                    (quad, Clip { rect: s.clip.map(f32::round), radii })
                })
                .collect();
            let origin = shift.map_or([0.0, 0.0], |d| [-d[0], -d[1]]);
            let mode = overlays.page_lens(&f.rt.state);
            let lens = if (1..=4).contains(&mode) {
                // Rune tracks the cursor in window points. Page sites and the fragment
                // position are device pixels, including at fractional display scales.
                let scale = host.active_zoom_scale(&f.rt.state).map_or(1., |(_, scale)| scale).max(0.1);
                let (x, y) = f.rt.pointer.pos().unwrap_or((w as f32 * 0.5 / scale, h as f32 * 0.5 / scale));
                [mode as f32, x, y, scale]
            } else { [0.; 4] };
            let lens_changed = eng.presenter.set_lens(lens, sites.iter().map(|site| site.scene.photo_regions(site.rect)));
            eng.presenter.prepare(&eng.gpu.device, &eng.gpu.queue, view, &rects, (w, h), origin, !f.srgb_blend());
            let index: HashMap<u32, usize> = sites.iter().enumerate().map(|(n, s)| (s.index, n)).collect();
            let extra = overlays.prepare(f);
            let clear = f.rt.clear_color();
            f.prepare_ui();
            if !lens_changed && !rendered && shift.is_none() && extra.is_none_or(|e| !e.fresh) {
                f.effects_unchanged();
            }
            let device = &eng.gpu.device;
            let presenter = &mut eng.presenter;
            self.drew = true;
            f.ui.draw_with(f.encoder, f.target, clear, &mut |pass, site| {
                if let Some(&n) = index.get(&site.index) {
                    if !site.in_layer {
                        presenter.draw(device, pass, site.format, n);
                    }
                    return;
                }
                overlays.draw(device, &eng.gpu.queue, pass, site);
            });
        }

        pub fn drew(&self) -> bool {
            self.drew
        }

        pub fn release_gpu(&mut self) {
            // Rune also releases healthy devices on minimize. Only a real loss should
            // retire GPU pages: retrying the same scene can trigger another timeout.
            let lost = self.eng.as_ref().is_some_and(|e| e.gpu.device.is_lost())
                || self.pending.as_ref().is_some_and(|(device, _)| device.is_lost());
            self.eng = None;
            self.pending = None;
            self.key = None;
            self.settle = false;
            self.drew = false;
            if lost {
                tracing::warn!("GPU device lost: drawing pages with the CPU");
                FAILED.store(true, Ordering::Relaxed);
            }
        }

        pub fn animating(&self) -> bool {
            (self.pending.is_some() && rune::is_headless()) || self.eng.as_ref().is_some_and(|e| e.unchecked || e.busy)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{load_cache, save_cache};

        fn dir(name: &str) -> std::path::PathBuf {
            let d = std::env::temp_dir().join(format!("reader-rune-view-gpu-cache-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            d
        }

        fn a_damaged_or_foreign_pipeline_cache_is_never_used() {
            let d = dir("foreign");
            std::fs::create_dir_all(&d).unwrap();
            let file = d.join("gpu-pipelines.bin");
            std::fs::write(&file, b"not a pipeline cache this build wrote").unwrap();
            assert_eq!(load_cache(&file), None, "a foreign file would go to the driver");
            save_cache(&file, b"pipelines");
            assert_eq!(load_cache(&file).as_deref(), Some(b"pipelines".as_slice()));
            let mut b = std::fs::read(&file).unwrap();
            let last = b.len() - 1;
            b[last] ^= 1;
            std::fs::write(&file, &b).unwrap();
            assert_eq!(load_cache(&file), None, "a damaged file would go to the driver");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[cfg(unix)]
        fn the_pipeline_cache_is_this_users_only() {
            use std::os::unix::fs::PermissionsExt;
            let d = dir("private");
            let file = d.join("cache").join("gpu-pipelines.bin");
            save_cache(&file, b"pipelines");
            let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&file), 0o600, "the cache file");
            assert_eq!(mode(file.parent().unwrap()), 0o700, "the cache folder");
            let victim = d.join("victim");
            std::fs::write(&victim, b"the victim's file").unwrap();
            std::os::unix::fs::symlink(&victim, file.with_extension("tmp")).unwrap();
            save_cache(&file, b"pipelines again");
            assert!(std::fs::read(&victim).unwrap() == b"the victim's file", "wrote through a planted symlink");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn the_pipeline_cache_is_checked_and_private() {
            #[allow(unused_mut)]
            let mut cases: Vec<(&str, fn())> = vec![("a_damaged_or_foreign_pipeline_cache_is_never_used", a_damaged_or_foreign_pipeline_cache_is_never_used)];
            #[cfg(unix)]
            cases.push(("the_pipeline_cache_is_this_users_only", the_pipeline_cache_is_this_users_only));
            for (name, case) in cases {
                eprintln!("case: {name}");
                case();
            }
        }

        #[test]
        fn a_closed_documents_drawn_identity_is_not_reused() {
            use super::{Document, PageTheme, Scenes};
            use std::sync::{Arc, mpsc};
            use std::time::Duration;

            fn pdf(color: &str) -> Vec<u8> {
                let content = format!("{color} rg 0 0 200 200 re f\n");
                let objects = [
                    "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
                    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents 4 0 R >>".to_string(),
                    format!("<< /Length {} >>\nstream\n{content}endstream", content.len()),
                ];
                let mut bytes = String::from("%PDF-1.4\n");
                let mut offsets = Vec::new();
                for (i, object) in objects.iter().enumerate() {
                    offsets.push(bytes.len());
                    bytes.push_str(&format!("{} 0 obj\n{object}\nendobj\n", i + 1));
                }
                let xref = bytes.len();
                bytes.push_str("xref\n0 5\n0000000000 65535 f \n");
                for offset in offsets {
                    bytes.push_str(&format!("{offset:010} 00000 n \n"));
                }
                bytes.push_str(&format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"));
                bytes.into_bytes()
            }

            let scenes = Scenes::new_with_headless(false, true).expect("GPU scenes enabled");
            let (tx, rx) = mpsc::channel();
            scenes.set_waker(Arc::new(move || { let _ = tx.send(()); }));
            let files = [pdf("1 0 0"), pdf("0 0 1")];
            let mut drawn = None;
            for n in 0..64 {
                let doc = Document::from_bytes(files[n % 2].clone(), None).unwrap();
                scenes.want(&doc, [0], 1.0);
                let (scene, id) = loop {
                    if let Some(scene) = scenes.get_themed_with_id(doc.id(), 0, PageTheme::Original) {
                        break scene;
                    }
                    rx.recv_timeout(Duration::from_secs(5)).expect("page scene worker");
                };
                if let Some(previous) = drawn {
                    assert_ne!(id, previous, "a new document would reuse the previous target's pixels on open {n}");
                }
                drawn = Some(id);
                drop(scene);
                scenes.forget(doc.id());
            }
        }

        #[test]
        fn moved_only_guards_split_panes_and_clipped_edges() {
            use super::{Drawn, PageTheme, clipped_bounds, moved_only};
            let k0 = (1usize, PageTheme::Original);
            let k1 = (2usize, PageTheme::Original);
            let left_clip = [8.0, 120.0, 589.0, 852.0];
            let right_clip = [590.0, 120.0, 1172.0, 852.0];
            let target = (1180, 860);
            let entry = |k, r, c| -> Drawn { (k, r, c, clipped_bounds(r, c, target).is_some()) };

            // 1. Zoomed split panes panned in sync by even 1 px or sub-pixel must re-render,
            // never shift across a clip edge into the divider or neighbouring pane.
            let zoomed_then = vec![
                entry(k0, [-200.0, -300.0, 1200.0, 1600.0], left_clip),
                entry(k1, [380.0, -300.0, 1200.0, 1600.0], right_clip),
            ];
            for d in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [1.0, 1.0], [0.25, 0.0]] {
                let moved: Vec<Drawn> = zoomed_then
                    .iter()
                    .map(|&(k, r, c, _)| entry(k, [r[0] + d[0], r[1] + d[1], r[2], r[3]], c))
                    .collect();
                assert_eq!(moved_only(&zoomed_then, &moved, target), None, "clipped zoomed pan {d:?} must re-render");
            }

            // 2. Unsynced split scroll: only one pane moves -> must re-render.
            let unclipped_then = vec![
                entry(k0, [100.0, 200.0, 300.0, 400.0], left_clip),
                entry(k1, [700.0, 200.0, 300.0, 400.0], right_clip),
            ];
            let only_right_moved = vec![
                unclipped_then[0],
                entry(k1, [700.0, 201.0, 300.0, 400.0], right_clip),
            ];
            assert_eq!(moved_only(&unclipped_then, &only_right_moved, target), None);

            // 3. Synced split scroll with both pages inside their clips -> shift fast path works,
            // including pure vertical scroll when horizontally clipped at a fractional DPI edge.
            let both_moved = vec![
                entry(k0, [100.0, 185.0, 300.0, 400.0], left_clip),
                entry(k1, [700.0, 185.0, 300.0, 400.0], right_clip),
            ];
            assert_eq!(moved_only(&unclipped_then, &both_moved, target), Some([0.0, -15.0]));
            let frac_clip = [10.75, 120.0, 589.25, 852.0];
            let hclip_then = vec![entry(k0, [-50.0, 200.0, 800.0, 400.0], frac_clip)];
            let hclip_vscroll = vec![entry(k0, [-50.0, 185.0, 800.0, 400.0], frac_clip)];
            assert_eq!(moved_only(&hclip_then, &hclip_vscroll, target), Some([0.0, -15.0]));

            // 4. Split divider drag (clip changes even by 1 px) -> must re-render.
            let expanded = vec![
                entry(k0, [100.0, 200.0, 300.0, 400.0], [8.0, 120.0, 590.0, 852.0]),
                entry(k1, [700.0, 200.0, 300.0, 400.0], [591.0, 120.0, 1172.0, 852.0]),
            ];
            assert_eq!(moved_only(&unclipped_then, &expanded, target), None);

            // 5. Previously clipped-out site becoming visible -> must re-render.
            let hidden_then = vec![entry(k0, [600.0, 200.0, 300.0, 400.0], left_clip)];
            let visible_now = vec![entry(k0, [580.0, 200.0, 300.0, 400.0], left_clip)];
            assert_eq!(moved_only(&hidden_then, &visible_now, target), None);
        }
    }
}

#[cfg(not(feature = "gpu"))]
mod imp {
    use super::{GpuConfig, GpuHost, Overlays, draw_ui};
    use reader_core::{Document, PageTheme};
    use rune::{El, Waker};

    pub const MARK: u32 = 0x7000_0000;

    pub fn enabled() -> bool {
        false
    }

    pub fn scene_scale(rs: f32) -> f32 {
        rs
    }

    pub struct Scenes;

    impl Scenes {
        pub fn new(_trace: bool) -> Option<Self> {
            None
        }
        pub fn new_with_headless(_trace: bool, _headless_gpu: bool) -> Option<Self> {
            None
        }
        pub fn set_waker(&self, _w: Waker) {}
        pub fn take_landed(&self) -> bool {
            false
        }
        pub fn want_themed(&self, _doc: &Document, _pages: impl IntoIterator<Item = usize>, _scale: f32, _theme: PageTheme) {}
        pub fn want_more_themed(&self, _doc: &Document, _pages: impl IntoIterator<Item = usize>, _scale: f32, _theme: PageTheme) {}
        pub fn want_batches(&self, _batches: &[(&Document, &[usize], f32, PageTheme)]) {}
        pub fn forget(&self, _doc: u64) {}
        pub fn invalidate_doc_layers(&self, _doc: u64) {}
        pub fn replace_doc(&self, _old: u64, _new: u64, _pairs: &[(usize, usize)], _redrawn: &std::collections::HashSet<usize>) {}
        pub fn draws_themed(&self, _doc: u64, _page: usize, _theme: PageTheme) -> bool {
            false
        }
        pub fn has_themed(&self, _doc: u64, _page: usize, _theme: PageTheme) -> bool {
            false
        }
        pub fn active(&self) -> bool {
            false
        }
        pub fn current_themed(&self, _doc: &Document, _page: usize, _theme: PageTheme) -> Option<bool> {
            None
        }
        pub fn wait_idle(&self, _timeout: std::time::Duration) {}
        pub fn idle(&self) -> bool {
            true
        }
        pub fn on_gpu(&self) -> bool {
            false
        }
    }

    #[derive(Default)]
    pub struct PageCompositor;

    impl PageCompositor {
        pub fn new(_config: GpuConfig) -> Self {
            Self
        }
        pub fn render_frame<S: GpuHost>(&mut self, f: &mut rune::Frame<'_, S>, overlays: &mut dyn Overlays<S>) {
            draw_ui(f, overlays);
        }
        pub fn drew(&self) -> bool {
            false
        }
        pub fn release_gpu(&mut self) {}
        pub fn animating(&self) -> bool {
            false
        }
    }

    pub fn settle() {}

    pub fn effect_themed(_doc: u64, _page: usize, _theme: PageTheme) -> El {
        rune::el()
    }
}

/// Ready-to-attach `rune::Compositor<S>` for any Rune host app embedding a [`crate::PdfView`].
///
/// Attach with `rune::App::new(spec).compositor(PdfCompositor::new(|s: &MyApp| &s.pdf))`.
/// When the `gpu` feature is disabled or unavailable at runtime, this transparently delegates to
/// Rune's standard CPU-tile UI pass.
pub struct PdfCompositor<S, F> {
    get: F,
    pages: Option<PageCompositor>,
    _marker: std::marker::PhantomData<fn(&S)>,
}

impl<S, F> PdfCompositor<S, F>
where
    F: Fn(&S) -> &crate::PdfView + 'static,
{
    pub fn new(get: F) -> Self {
        Self::with_config(get, GpuConfig::default())
    }

    pub fn with_config(get: F, config: GpuConfig) -> Self {
        let pages = enabled().then(|| PageCompositor::new(config));
        Self { get, pages, _marker: std::marker::PhantomData }
    }
}

impl<S: 'static, F: Fn(&S) -> &crate::PdfView + 'static> rune::Compositor<S> for PdfCompositor<S, F> {
    fn supports_cpu(&self) -> bool {
        true
    }

    fn render(&mut self, f: &mut rune::Frame<'_, S>) {
        let Some(pages) = self.pages.as_mut() else {
            f.draw_ui();
            return;
        };
        pages.render_for_view(f, &self.get);
    }

    fn release_gpu(&mut self) {
        if let Some(pages) = self.pages.as_mut() {
            pages.release_gpu();
        }
    }

    fn draws_own(&self) -> bool {
        self.pages.as_ref().is_some_and(|p| p.drew())
    }

    fn animating(&self) -> bool {
        self.pages.as_ref().is_some_and(|p| p.animating())
    }

    fn partial_frames(&self) -> bool {
        true
    }
}

impl PageCompositor {
    /// Render GPU pages for a host state `S` that exposes a [`crate::PdfView`] via `get`, without
    /// requiring `S` to implement [`GpuHost`].
    pub fn render_for_view<S, F>(&mut self, f: &mut rune::Frame<'_, S>, get: &F)
    where
        F: Fn(&S) -> &crate::PdfView,
    {
        #[cfg(not(feature = "gpu"))]
        {
            let _ = get;
            f.draw_ui();
        }
        #[cfg(feature = "gpu")]
        {
            let mut none = NoOverlays;
            self.render_frame_access(f, &mut none, &PdfViewHost(get));
        }
    }
}