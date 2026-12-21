//! Standalone, embeddable Rune PDF viewer widget ([`PdfView`]).
//!
//! Embedders own a [`PdfView`] inside their Rune application state, call [`PdfView::setup`] from
//! `AppSpec::setup`, [`PdfView::poll`] from `AppSpec::poll`, and mount the widget inside their
//! Rune view tree with [`view`].
//!
//! Works identically on native desktop (macOS/Linux/Windows) and `wasm32-unknown-unknown`.
//! When compiled with the `gpu` feature and paired with [`crate::PdfCompositor`], visible pages
//! render through the GPU compositor clipped strictly to the widget's allocated Rune rect;
//! without a GPU compositor, it automatically falls back to CPU tiles.

use crate::background;
use crate::gpu::Scenes;
use crate::layout::{Arrange, Layout, MAX_ZOOM, MIN_ZOOM};
use crate::render::{PageLayer, apply_theme_elevation, grid_marks_el, page_el, scroll_bars_el, viewport_bg};
use crate::theme::PdfViewTheme;
use crate::tiles::{Plan, Shown, plan_themed, preview_key, show_landed, vis_key};
use crate::view::{BAR_REVEAL, BAR_STRIP, Fit, RETURN, Search, View, initial_view};
use reader_core::{Document, Granularity, LinkTarget, PageRenderer, PageTheme, Point, Rect, Selection, TextPos, TileKey, TileKind};
use rune::{Cursor, Drag, El, GesturePhase, Key, KeyEvent, MagnifyEvent, Phase, PointerButton, PointerEvent, Tx, Waker, WheelEvent, col, el};
use std::collections::{HashMap, HashSet};
#[cfg(feature = "gpu")]
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// Default CPU tile cache budget per embedded [`PdfView`] instance (64 MiB).
pub const DEFAULT_RENDER_BUDGET: usize = 64 << 20;
const ZOOM_STEPS: [f32; 15] = [0.25, 0.33, 0.5, 0.67, 0.75, 0.9, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 16.0];
const SCROLL_STEP: f32 = 48.0;

/// Host-observable events emitted by [`PdfView`].
#[derive(Clone, Debug, PartialEq)]
pub enum PdfViewEvent {
    /// Visible current page changed (0-based `page`, total `page_count`).
    PageChanged { page: usize, page_count: usize },
    /// Zoom factor or fit mode changed.
    ZoomChanged { zoom: f32, fit: Fit },
    /// Text selection changed (`None` when cleared).
    SelectionChanged { selection: Option<Selection> },
    /// A link in the document was clicked. Internal `/GoTo` page links are navigated automatically
    /// unless intercepted; external URIs, `/GoToR`, and other targets are always reported here.
    LinkClicked { page: usize, target: LinkTarget },
    /// Secondary (right-click) press inside the widget, with local widget coordinates, window
    /// coordinates, and the hit page/page-space point when over a document.
    ContextMenu {
        local: [f32; 2],
        window: [f32; 2],
        page: Option<usize>,
        page_point: Option<Point>,
    },
    /// Dirty state toggled by [`PdfView::set_dirty`].
    DirtyChanged { dirty: bool },
    /// Keyboard focus entered or left this widget.
    FocusChanged { focused: bool },
}

/// GPU placement description for a visible page inside [`PdfView`], clipped to the widget's
/// allocated Rune sub-rect. Exposed for hosts that drive a custom GPU compositor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpuPagePlacement {
    pub doc_id: u64,
    pub page: usize,
    /// Page rectangle in window logical points.
    pub rect: [f32; 4],
    /// Widget clip rectangle in window logical points (`PdfView::bounds`).
    pub clip: [f32; 4],
    /// Page render scale (`zoom * display_scale`).
    pub scale: f32,
}

/// Standalone, embeddable Rune PDF viewer state.
pub struct PdfView {
    doc: Option<Document>,
    view: View,
    search: Search,
    renderer: Arc<PageRenderer>,
    tiles: HashMap<TileKey, Shown>,
    gpu: Option<Scenes>,
    waker: Option<Waker>,
    landed: Arc<AtomicBool>,
    /// Widget bounds `[x, y, width, height]` in window logical points from Rune's layout pass.
    bounds: [f32; 4],
    scale: f32,
    theme: PdfViewTheme,
    focused: bool,
    dirty: bool,
    panning: Option<[f32; 2]>,
    space_pan: bool,
    copy_rx: Option<Receiver<String>>,
    last_page: Option<(usize, usize)>,
    last_zoom: Option<(u32, Fit)>,
    events: Vec<PdfViewEvent>,
}

impl Default for PdfView {
    fn default() -> Self {
        Self::new()
    }
}

impl PdfView {
    /// Create an empty PDF viewer with default CPU tile budget (64 MiB) and light theme.
    pub fn new() -> Self {
        Self::with_budget(DEFAULT_RENDER_BUDGET)
    }

    /// Create an empty PDF viewer with a custom CPU tile cache budget in bytes.
    pub fn with_budget(render_budget: usize) -> Self {
        let renderer = Arc::new(background::page_renderer(render_budget));
        // Never assume headless GPU for standalone widgets: they stay on CPU tiles unless a
        // compositor actually installs GPU pipelines on this widget's `Scenes`.
        let gpu = Scenes::new_with_headless(false, false);
        Self {
            doc: None,
            view: View::new(),
            search: Search::default(),
            renderer,
            tiles: HashMap::new(),
            gpu,
            waker: None,
            landed: Arc::new(AtomicBool::new(false)),
            bounds: [0.0; 4],
            scale: 1.0,
            theme: PdfViewTheme::light(),
            focused: false,
            dirty: false,
            panning: None,
            space_pan: false,
            copy_rx: None,
            last_page: None,
            last_zoom: None,
            events: Vec::new(),
        }
    }

    /// Create a viewer already displaying an open [`Document`].
    pub fn with_document(doc: Document) -> Self {
        let mut s = Self::new();
        s.set_document(doc);
        s
    }

    /// Open a PDF from an in-memory byte buffer (`Arc<[u8]>`, `Vec<u8>`, or `&[u8]`).
    /// Works identically on native desktop and `wasm32`.
    pub fn from_bytes(bytes: impl AsRef<[u8]>, password: Option<&str>) -> reader_core::Result<Self> {
        let doc = Document::from_bytes(bytes.as_ref().to_vec(), password)?;
        Ok(Self::with_document(doc))
    }

    /// Open a PDF from an `Arc<[u8]>` byte slice.
    pub fn from_arc_bytes(bytes: Arc<[u8]>, password: Option<&str>) -> reader_core::Result<Self> {
        Self::from_bytes(&*bytes, password)
    }

    /// Open a PDF from a filesystem path (native targets only).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_path(path: impl AsRef<std::path::Path>, password: Option<&str>) -> reader_core::Result<Self> {
        let doc = Document::open_with_password(path, password)?;
        Ok(Self::with_document(doc))
    }

    /// Replace the currently displayed document, resetting scroll, selection, search, and history.
    pub fn set_document(&mut self, doc: Document) {
        self.clear_tiles_and_gpu();
        self.search.stop();
        self.search = Search::default();
        self.panning = None;
        self.space_pan = false;
        let sizes = Arc::new(doc.page_sizes());
        let fit = self.view.fit;
        let arrange = self.view.layout.arrange;
        let page_theme = self.view.page_theme;
        self.view = View::new();
        self.view.page_theme = page_theme;
        self.view.fit = fit;
        self.doc = Some(doc);
        let vp = self.viewport();
        if vp[0] > 0.5 && vp[1] > 0.5 {
            let (layout, scroll) = initial_view(sizes, fit, None, arrange, vp, self.scale);
            self.view.layout = layout;
            self.view.scroll = scroll;
            self.view.placed = true;
            self.view.viewport = vp;
            self.view.apply_scroll(vp, self.scale);
        } else {
            self.view.layout = Layout::arranged(sizes, 1.0, [800.0, 600.0], self.scale, arrange);
            self.view.placed = false;
        }
        self.last_page = None;
        self.last_zoom = None;
        self.sync();
        self.emit_camera_changes();
    }

    /// Open a PDF from bytes into this viewer.
    pub fn open_bytes(&mut self, bytes: impl AsRef<[u8]>, password: Option<&str>) -> reader_core::Result<()> {
        let doc = Document::from_bytes(bytes.as_ref().to_vec(), password)?;
        self.set_document(doc);
        Ok(())
    }

    /// Open a PDF from an `Arc<[u8]>` into this viewer.
    pub fn open_arc_bytes(&mut self, bytes: Arc<[u8]>, password: Option<&str>) -> reader_core::Result<()> {
        self.open_bytes(&*bytes, password)
    }

    /// Open a PDF from a filesystem path into this viewer (native targets only).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_path(&mut self, path: impl AsRef<std::path::Path>, password: Option<&str>) -> reader_core::Result<()> {
        let doc = Document::open_with_password(path, password)?;
        self.set_document(doc);
        Ok(())
    }

    /// Close the current document and release its cached tiles and GPU scenes.
    pub fn clear(&mut self) {
        self.clear_tiles_and_gpu();
        self.search.stop();
        self.search = Search::default();
        self.doc = None;
        let fit = self.view.fit;
        let page_theme = self.view.page_theme;
        self.view = View::new();
        self.view.page_theme = page_theme;
        self.view.fit = fit;
        self.panning = None;
        self.space_pan = false;
        self.last_page = None;
        self.last_zoom = None;
    }

    fn clear_tiles_and_gpu(&mut self) {
        if let Some(doc) = &self.doc {
            let id = doc.id();
            if let Some(g) = &self.gpu {
                g.forget(id);
            }
            self.renderer.forget(id);
        }
        self.tiles.clear();
    }

    /// Connect Rune's waker so background tile renders, search results, and GPU scenes wake the
    /// host event loop. Call once from `AppSpec::setup`.
    pub fn setup(&mut self, waker: Waker) {
        let landed = self.landed.clone();
        let w = waker.clone();
        self.renderer.set_notify(move || {
            landed.store(true, Ordering::Release);
            w();
        });
        if let Some(g) = &self.gpu {
            g.set_waker(waker.clone());
        }
        self.waker = Some(waker);
    }

    /// Advance background tile uploads, search results, clipboard copies, layout flips, and pinch
    /// commits. Call from `AppSpec::poll`; returns `true` when the Rune view should rebuild.
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let mut changed = false;
        if self.view.step_notch(tx.clock(), self.effective_viewport(), self.scale) {
            changed |= self.after_pan();
        }
        if self.view.notching() {
            tx.wake_after(Duration::ZERO);
        }
        let scale = tx.scale();
        if scale > 0.0 && (scale - self.scale).abs() > 1e-3 {
            self.scale = scale;
            self.relayout();
            changed = true;
        }
        if let Some(rx) = &self.copy_rx
            && let Ok(text) = rx.try_recv()
        {
            tx.copy(text);
            self.copy_rx = None;
        }
        let vis = self.view.vis.first..=self.view.vis.last;
        let page_count = self.view.layout.len();
        let (search_changed, jump_first) = self.search.drain(vis, page_count);
        if search_changed {
            changed = true;
            if jump_first {
                self.next_match();
            }
        }
        if let Some((at, _)) = self.view.pinch_at
            && at.elapsed() >= Duration::from_millis(60)
        {
            self.commit_pinch();
            changed = true;
        }
        if self.view.release_flips() {
            tx.wake_after(Duration::from_millis(16));
        }
        let gpu_landed = self.gpu.as_ref().is_some_and(Scenes::take_landed);
        if self.landed.swap(false, Ordering::AcqRel) || gpu_landed {
            changed |= self.sync() || gpu_landed;
        }
        changed
    }

    /// Synchronously wait for currently queued CPU tile renders (useful in headless tests).
    pub fn wait_idle(&mut self, timeout: Duration) -> bool {
        let ok = self.renderer.wait_idle(timeout);
        self.sync();
        ok
    }

    // ---- Inspectable state ----

    pub fn document(&self) -> Option<&Document> {
        self.doc.as_ref()
    }

    pub fn page_count(&self) -> usize {
        self.view.layout.len()
    }

    /// Current visible 0-based page index.
    pub fn current_page(&self) -> usize {
        self.view.current_page(self.effective_viewport())
    }

    pub fn zoom(&self) -> f32 {
        self.view.zoom()
    }

    pub fn fit(&self) -> Fit {
        self.view.fit
    }

    pub fn arrange(&self) -> Arrange {
        self.view.layout.arrange
    }

    pub fn scroll(&self) -> [f32; 2] {
        self.view.scroll
    }

    /// Widget viewport size `[width, height]` in logical points.
    pub fn viewport(&self) -> [f32; 2] {
        [self.bounds[2], self.bounds[3]]
    }

    /// Widget allocated Rune rectangle `[x, y, width, height]` in window logical points.
    pub fn bounds(&self) -> [f32; 4] {
        self.bounds
    }

    pub fn display_scale(&self) -> f32 {
        self.scale
    }

    pub fn selection(&self) -> Option<Selection> {
        self.view.selection
    }

    /// Extract the currently selected text synchronously, if any.
    pub fn selected_text(&self) -> Option<String> {
        let doc = self.doc.as_ref()?;
        let sel = self.view.selection.filter(|s| !s.is_empty())?;
        doc.selection_text(&sel).ok()
    }

    pub fn search_query(&self) -> &str {
        self.search.next.as_ref().map_or(self.search.query.as_str(), |(next, _)| next.query.as_str())
    }

    pub fn search_matches(&self) -> usize {
        self.search.total()
    }

    pub fn search_current(&self) -> Option<(usize, usize)> {
        self.search.current
    }

    pub fn search_position(&self) -> Option<usize> {
        self.search.position()
    }

    pub fn search_done(&self) -> bool {
        self.search.done && self.search.next.is_none()
    }

    pub fn search_error(&self) -> Option<&str> {
        self.search.error.as_deref()
    }

    pub fn can_back(&self) -> bool {
        self.view.nav.history.can_back()
    }

    pub fn can_forward(&self) -> bool {
        self.view.nav.history.can_forward()
    }

    pub fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn set_dirty(&mut self, dirty: bool) {
        if self.dirty != dirty {
            self.dirty = dirty;
            self.events.push(PdfViewEvent::DirtyChanged { dirty });
        }
    }

    pub fn theme(&self) -> &PdfViewTheme {
        &self.theme
    }

    pub fn set_theme(&mut self, theme: PdfViewTheme) {
        self.theme = theme;
    }

    /// The colours used to render the document, independent of the widget theme.
    pub fn page_theme(&self) -> PageTheme {
        self.view.page_theme
    }

    pub fn set_page_theme(&mut self, theme: PageTheme) {
        if self.view.page_theme != theme {
            self.view.page_theme = theme;
            self.sync();
        }
    }

    /// Drain all queued [`PdfViewEvent`]s emitted since the last call.
    pub fn take_events(&mut self) -> Vec<PdfViewEvent> {
        std::mem::take(&mut self.events)
    }

    /// Low-level accessors for advanced hosts and custom compositors.
    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn view_mut(&mut self) -> &mut View {
        &mut self.view
    }

    pub fn layout(&self) -> &Layout {
        &self.view.layout
    }

    pub fn renderer(&self) -> &PageRenderer {
        &self.renderer
    }

    pub fn tiles(&self) -> &HashMap<TileKey, Shown> {
        &self.tiles
    }

    pub fn gpu_scenes(&self) -> Option<&Scenes> {
        self.gpu.as_ref()
    }

    #[cfg(feature = "gpu")]
    pub(crate) fn waker(&self) -> Option<Waker> {
        self.waker.clone()
    }

    #[cfg(feature = "gpu")]
    pub(crate) fn gpu_settle_target(&self) -> Option<(Document, Range<usize>)> {
        let doc = self.doc.as_ref()?;
        if self.view.layout.arrange.grid() {
            return None;
        }
        let vp = self.effective_viewport();
        let y = self.view.scroll[1];
        Some((doc.clone(), self.view.layout.range(y, y + vp[1])))
    }

    #[cfg(feature = "gpu")]
    pub(crate) fn gpu_on_settled(&self, doc: &Document, pages: Range<usize>) {
        self.renderer.forget_tiles(doc.id(), pages.clone());
        doc.forget_lists(pages, false);
    }

    /// Returns the window-space rectangles and widget clip rect for every visible page, for hosts
    /// that drive a custom GPU compositor outside [`crate::PdfCompositor`]. Look up the
    /// scenes with [`Self::page_theme`] to match the colours of the previews.
    pub fn visible_gpu_placements(&self) -> Vec<GpuPagePlacement> {
        let Some(doc) = &self.doc else { return Vec::new() };
        let l = &self.view.layout;
        if l.is_empty() || l.arrange.grid() {
            return Vec::new();
        }
        let vp = self.viewport();
        if vp[0] <= 0.0 || vp[1] <= 0.0 {
            return Vec::new();
        }
        let clip = self.bounds;
        let off = self.view.offset.get();
        let f = self.view.pinch;
        let vis = l.range(self.view.scroll[1] - 1.0, self.view.scroll[1] + vp[1] / f.min(1.0) + 1.0);
        vis.map(|i| {
            let r = l.page_rect(i);
            let x = self.bounds[0] + off[0] + f * r.x0;
            let y = self.bounds[1] + off[1] + f * (r.y0 - self.view.origin_y);
            GpuPagePlacement {
                doc_id: doc.id(),
                page: i,
                rect: [x, y, r.width() * f, r.height() * f],
                clip,
                scale: l.zoom * f * self.scale,
            }
        })
        .collect()
    }

    // ---- Controlled camera, search & selection API ----

    fn effective_viewport(&self) -> [f32; 2] {
        let vp = self.viewport();
        if vp[0] > 0.5 && vp[1] > 0.5 { vp } else { [800.0, 600.0] }
    }

    /// Re-lay out after the widget's allocated Rune rect or display scale changed.
    pub fn set_bounds(&mut self, rect: [f32; 4]) -> bool {
        let resized = (rect[2] - self.bounds[2]).abs() > 0.5 || (rect[3] - self.bounds[3]).abs() > 0.5;
        self.bounds = rect;
        if resized {
            self.relayout();
            true
        } else {
            false
        }
    }

    fn relayout(&mut self) {
        let vp = self.viewport();
        if vp[0] <= 0.5 || vp[1] <= 0.5 || self.view.layout.is_empty() {
            return;
        }
        let sizes = self.view.layout.sizes.clone();
        if !self.view.placed {
            let (layout, scroll) = initial_view(sizes, self.view.fit, None, self.view.layout.arrange, vp, self.scale);
            self.view.layout = layout;
            self.view.scroll = scroll;
            self.view.placed = true;
            self.view.viewport = vp;
            self.view.apply_scroll(vp, self.scale);
        } else {
            self.view.viewport = vp;
            let zoom = self.view.fit_zoom(self.view.fit, vp).unwrap_or(self.view.layout.zoom);
            let page = self.view.current_page(vp);
            let top = self.view.layout.page_at(self.view.scroll[1]);
            let frac = (self.view.scroll[1] - self.view.layout.tops[top]) / (self.view.layout.sizes[top].h * self.view.layout.zoom + crate::layout::GAP).max(1.0);
            self.view.layout = Layout::arranged(sizes, zoom, vp, self.scale, self.view.layout.arrange);
            if self.view.fit == Fit::Page {
                self.view.centre_across(vp);
                self.view.go_to(page, None, vp, self.scale);
            } else {
                let l = &self.view.layout;
                if top < l.len() {
                    self.view.scroll[1] = l.tops[top] + frac * (l.sizes[top].h * l.zoom + crate::layout::GAP);
                }
                if self.view.fit == Fit::Width {
                    self.view.centre_across(vp);
                }
                self.view.apply_scroll(vp, self.scale);
            }
        }
        self.sync();
        self.emit_camera_changes();
    }

    pub fn go_to_page(&mut self, page: usize) {
        self.go_to_page_top(page, None);
    }

    pub fn go_to_page_top(&mut self, page: usize, top: Option<f32>) {
        if self.view.layout.is_empty() {
            return;
        }
        let target = page.min(self.view.layout.len().saturating_sub(1));
        let here = self.view.spot();
        let vp = self.effective_viewport();
        self.view.go_to(target, top, vp, self.scale);
        if let (Some(here), Some(now)) = (here, self.view.spot())
            && !here.near(&now)
        {
            self.view.nav.history.push(here);
        }
        self.sync();
        self.emit_camera_changes();
    }

    pub fn set_zoom(&mut self, zoom: f32) {
        self.set_zoom_at(zoom, None);
    }

    pub fn set_zoom_at(&mut self, zoom: f32, anchor: Option<[f32; 2]>) {
        if self.view.layout.is_empty() {
            return;
        }
        let vp = self.effective_viewport();
        if self.view.layout.arrange.grid() {
            let a = Arrange::default();
            self.view.layout.arrange = a;
        }
        self.view.fit = Fit::None;
        let anchor = anchor.unwrap_or([vp[0] * 0.5, vp[1] * 0.5]);
        self.view.zoom_to(zoom, anchor, vp, self.scale);
        self.sync();
        self.emit_camera_changes();
    }

    pub fn zoom_in(&mut self) {
        let z = self.zoom();
        if let Some(next) = ZOOM_STEPS.iter().copied().find(|s| *s > z * 1.01) {
            self.set_zoom(next);
        }
    }

    pub fn zoom_out(&mut self) {
        let z = self.zoom();
        if let Some(next) = ZOOM_STEPS.iter().rev().copied().find(|s| *s < z * 0.99) {
            self.set_zoom(next);
        }
    }

    pub fn set_fit(&mut self, fit: Fit) {
        self.view.fit = fit;
        if self.view.layout.is_empty() {
            self.emit_camera_changes();
            return;
        }
        let vp = self.effective_viewport();
        if self.view.layout.arrange.grid() {
            self.view.layout.arrange = Arrange::default();
        }
        if let Some(z) = self.view.fit_zoom(fit, vp) {
            let page = self.view.current_page(vp);
            self.view.zoom_to(z, [vp[0] * 0.5, 0.0], vp, self.scale);
            self.view.centre_across(vp);
            if fit == Fit::Page {
                self.view.go_to(page, None, vp, self.scale);
            } else {
                self.view.apply_scroll(vp, self.scale);
            }
        }
        self.sync();
        self.emit_camera_changes();
    }

    pub fn set_arrange(&mut self, arrange: Arrange) {
        if self.view.layout.is_empty() {
            self.view.layout.arrange = arrange;
            return;
        }
        let vp = self.effective_viewport();
        let zoom = self.view.fit_zoom_in(arrange, self.view.fit, vp).unwrap_or(self.view.layout.zoom);
        let page = self.view.current_page(vp);
        self.view.rearrange(arrange, zoom, [vp[0] * 0.5, vp[1] * 0.5], Some(page), None, true, vp, self.scale);
        self.sync();
        self.emit_camera_changes();
    }

    pub fn scroll_to(&mut self, scroll: [f32; 2]) {
        if self.view.layout.is_empty() {
            return;
        }
        let vp = self.effective_viewport();
        self.view.stop_notch();
        self.view.scroll = scroll;
        self.view.apply_scroll(vp, self.scale);
        self.view.show_bars();
        self.sync();
        self.emit_camera_changes();
    }

    /// Scroll by `(dx, dy)` logical points. Returns `true` when visible pages or tiles changed.
    pub fn scroll_by(&mut self, dx: f32, dy: f32) -> bool {
        if self.view.layout.is_empty() {
            return false;
        }
        let vp = self.effective_viewport();
        self.view.stop_notch();
        self.view.pan([dx, dy], false, vp, self.scale);
        self.after_pan()
    }

    fn wheel(&mut self, e: &WheelEvent, dx: f32, dy: f32) -> bool {
        if self.view.layout.is_empty() {
            return false;
        }
        let vp = self.effective_viewport();
        self.view.wheel(e, [dx, dy], vp, self.scale);
        self.after_pan()
    }

    /// A notched mouse wheel's step at `now` (`View::notch`).
    fn notch(&mut self, dx: f32, dy: f32, now: f64, glide: bool) -> bool {
        if self.view.layout.is_empty() {
            return false;
        }
        let vp = self.effective_viewport();
        self.view.notch([dx, dy], vp, self.scale, now, glide);
        self.after_pan()
    }

    fn after_pan(&mut self) -> bool {
        let vp = self.effective_viewport();
        self.view.show_bars();
        let changed = vis_key(&self.view, vp, self.scale) != self.view.vis;
        if changed {
            self.sync();
        }
        self.emit_camera_changes();
        changed
    }

    fn pinch(&mut self, delta: f32, p: [f32; 2]) {
        if self.view.layout.is_empty() {
            return;
        }
        let vp = self.effective_viewport();
        let z = self.view.layout.zoom;
        let f0 = self.view.pinch;
        let grid = self.view.layout.arrange.grid();
        let low = if grid { 0.5 } else { MIN_ZOOM / z };
        let f1 = (f0 * (1.0 + delta)).clamp(low, MAX_ZOOM / z);
        let off = self.view.offset.get();
        let w = [(p[0] - off[0]) / f0, (p[1] - off[1]) / f0];
        self.view.pinch = f1;
        let free = [p[0] - f1 * w[0], p[1] - f1 * w[1]];
        if grid {
            self.view.offset.snap(free);
        } else {
            let (_, _, at) = self.view.pinched(f1, free, p, vp, self.scale);
            self.view.offset.snap([free[0] + at[0] - p[0], free[1] + at[1] - p[1]]);
        }
        self.view.scale.set(f1);
        self.view.unscale.set(1.0 / f1);
        self.view.pinch_at = Some((rune::time::Instant::now(), p));
    }

    fn commit_pinch(&mut self) {
        let vp = self.effective_viewport();
        let anchor = self.view.pinch_at.take().map_or([vp[0] * 0.5, vp[1] * 0.5], |(_, p)| p);
        if (self.view.pinch - 1.0).abs() < 1e-4 {
            return;
        }
        let (layout, scroll, _) = self.view.pinched(self.view.pinch, self.view.offset.get(), anchor, vp, self.scale);
        self.view.layout = layout;
        self.view.scroll = scroll;
        self.view.fit = Fit::None;
        self.view.apply_scroll(vp, self.scale);
        self.sync();
        self.emit_camera_changes();
    }

    pub fn back(&mut self) -> bool {
        let Some(here) = self.view.spot() else { return false };
        let Some(to) = self.view.nav.history.back(here) else { return false };
        let vp = self.effective_viewport();
        self.view.restore_spot(to, vp, self.scale);
        self.sync();
        self.emit_camera_changes();
        true
    }

    pub fn forward(&mut self) -> bool {
        let Some(here) = self.view.spot() else { return false };
        let Some(to) = self.view.nav.history.forward(here) else { return false };
        let vp = self.effective_viewport();
        self.view.restore_spot(to, vp, self.scale);
        self.sync();
        self.emit_camera_changes();
        true
    }

    pub fn select_all(&mut self) {
        let n = self.view.layout.len();
        if n == 0 {
            return;
        }
        let end = TextPos::new(n - 1, usize::MAX);
        self.set_selection(Some(Selection {
            anchor_start: TextPos::new(0, 0),
            anchor_end: end,
            focus: end,
            granularity: Granularity::Char,
        }));
    }

    pub fn clear_selection(&mut self) {
        self.set_selection(None);
    }

    fn set_selection(&mut self, sel: Option<Selection>) {
        if self.view.selection != sel {
            self.view.selection = sel;
            self.events.push(PdfViewEvent::SelectionChanged { selection: sel });
        }
    }

    /// Copy the current text selection asynchronously into the host clipboard on next [`Self::poll`].
    pub fn copy_selection(&mut self) {
        let (Some(doc), Some(sel)) = (self.doc.clone(), self.view.selection) else { return };
        if sel.is_empty() {
            return;
        }
        let (tx, rx) = channel();
        self.copy_rx = Some(rx);
        let waker = self.waker.clone();
        let _ = background::spawn("pdf-copy", move || {
            if let Ok(text) = doc.selection_text(&sel) {
                let _ = tx.send(text);
                if let Some(w) = waker {
                    w();
                }
            }
        });
    }

    /// Start searching the open document for `query` from the current page.
    pub fn search(&mut self, query: impl Into<String>) {
        let from = self.current_page();
        self.search.start(self.doc.as_ref(), query.into(), from, self.waker.clone());
    }

    pub fn clear_search(&mut self) {
        self.search.stop();
        self.search = Search::default();
    }

    pub fn next_match(&mut self) {
        self.step_match(true);
    }

    pub fn prev_match(&mut self) {
        self.step_match(false);
    }

    fn step_match(&mut self, forward: bool) {
        let vp = self.effective_viewport();
        let here = self.view.spot();
        let cur = self.view.current_page(vp);
        let Some((page, _, top)) = self.search.step(self.doc.as_ref(), cur, forward) else { return };
        self.view.go_to(page, top, vp, self.scale);
        if let (Some(here), Some(now)) = (here, self.view.spot())
            && !here.near(&now)
        {
            self.view.nav.history.searched(here, now);
        }
        self.sync();
        self.emit_camera_changes();
    }

    /// Synchronize tile/preview jobs and GPU scenes with the current camera.
    pub fn sync(&mut self) -> bool {
        let Some(doc) = self.doc.clone() else { return false };
        let vp = self.effective_viewport();
        if vp[0] <= 0.0 || self.view.layout.is_empty() {
            return false;
        }
        let id = doc.id();
        let generation = doc.layer_generation();
        let theme = self.view.page_theme;
        let scale = self.scale;
        let rs = self.view.layout.zoom * scale;
        let grid = self.view.layout.arrange.grid();
        let near = self.view.layout.range(self.view.scroll[1] - vp[1], self.view.scroll[1] + vp[1] * 2.0);
        if !grid && let Some(g) = &self.gpu && g.active() {
            let on = self.view.layout.range(self.view.scroll[1], self.view.scroll[1] + vp[1]);
            g.want_themed(&doc, on.clone().chain(near.filter(|i| !on.contains(i))), rs, theme);
        }
        let gpu = |i| self.gpu.as_ref().is_some_and(|g| g.draws_themed(id, i, theme));
        let Plan { mut jobs, show, tiles, vis } = plan_themed(&doc, &self.view.layout, self.view.scroll, vp, scale, theme, &gpu);
        jobs.retain(|j| !self.tiles.get(&j.key).is_some_and(|sh| sh.lent.is_some()));
        self.renderer.want(jobs);

        let view_rect = Rect::from_xywh(self.view.scroll[0], self.view.scroll[1], vp[0], vp[1]);
        let on_screen = |k: &TileKey| -> bool {
            let r = self.view.layout.page_rect(k.page as usize);
            crate::tiles::meets(k, r, &view_rect, scale)
        };
        let missing: HashSet<u32> = tiles.iter().filter(|k| on_screen(k) && !self.tiles.contains_key(k)).map(|k| k.page).collect();
        let resident = crate::tiles::resident(&self.view.layout, scale);
        let wanted = |k: &TileKey| -> bool {
            (on_screen(k) || (resident && k.kind != TileKind::Preview))
                && match k.kind {
                    TileKind::Preview => grid || missing.contains(&k.page) || self.gpu.as_ref().is_some_and(|g| g.draws_themed(id, k.page as usize, theme) && !g.has_themed(id, k.page as usize, theme)),
                    TileKind::Tile { .. } => true,
                }
        };
        let mut budget = 16usize;
        let mut more = false;
        let mut changed = show_landed(&mut self.tiles, &self.renderer, &show, &wanted, &mut budget, &mut more, None);
        if more {
            self.landed.store(true, Ordering::Release);
            if let Some(w) = &self.waker {
                w();
            }
        }
        let current_q = TileKey::quantize(rs);
        let incomplete: HashSet<u32> = tiles.iter().filter(|k| !self.tiles.contains_key(k)).map(|k| k.page).collect();
        let previewed: HashSet<u32> = vis.clone().filter(|&i| self.tiles.contains_key(&preview_key(&self.view.layout, id, i, generation).with_theme(theme))).map(|i| i as u32).collect();
        let moving = self.view.with_flips(vis.clone());
        let gone: Vec<(TileKey, Shown)> = self
            .tiles
            .extract_if(|k, _| {
                !(show.contains(k)
                    || (k.doc == id && k.theme == theme && k.kind == TileKind::Preview && moving.contains(&(k.page as usize)) && !previewed.contains(&k.page))
                    || (k.doc == id
                        && k.theme == theme
                        && matches!(k.kind, TileKind::Tile { .. })
                        && (k.scale_q != current_q || k.layers != generation)
                        && vis.contains(&(k.page as usize))
                        && incomplete.contains(&k.page)))
            })
            .collect();
        changed |= !gone.is_empty();
        for (k, sh) in gone {
            if let Some(lent) = sh.lent.filter(|_| !sh.provisional) {
                let keep = match k.kind {
                    TileKind::Preview => true,
                    TileKind::Tile { .. } => k.scale_q == current_q && !self.gpu.as_ref().is_some_and(|g| g.draws_themed(k.doc, k.page as usize, k.theme)),
                };
                if keep {
                    let data = sh.px.map_or_else(Vec::new, |px| px.replace(0, 0, Vec::new()));
                    self.renderer.put(k, &lent, data);
                }
            }
        }
        for i in vis.clone() {
            self.search.want(i);
        }
        let key = vis_key(&self.view, vp, scale);
        let top = self.view.layout.tops[vis.start.min(self.view.layout.len().saturating_sub(1))];
        if (self.view.pinch == 1.0 && key != self.view.vis) || self.view.origin_y != top {
            self.view.vis = key;
            self.view.origin_y = top;
            self.view.apply_scroll(vp, scale);
            changed = true;
        }
        changed
    }

    fn emit_camera_changes(&mut self) {
        let count = self.page_count();
        if count > 0 {
            let page = self.current_page();
            if self.last_page != Some((page, count)) {
                self.last_page = Some((page, count));
                self.events.push(PdfViewEvent::PageChanged { page, page_count: count });
            }
            let z = (self.zoom().to_bits(), self.fit());
            if self.last_zoom != Some(z) {
                self.last_zoom = Some(z);
                self.events.push(PdfViewEvent::ZoomChanged { zoom: self.zoom(), fit: self.fit() });
            }
        }
    }

    // ---- Internal pointer & keyboard handlers ----

    /// `still`: motion is reduced, and a notched mouse wheel's step lands at once.
    fn on_wheel_event(&mut self, e: WheelEvent, still: bool, tx: &mut Tx) -> bool {
        if e.mods.cmd {
            self.pinch(-e.dy / 200.0, [e.x, e.y]);
            tx.wake_after(Duration::from_millis(60));
            tx.live_only();
            return true;
        }
        let (dx, dy) = if e.mods.shift && e.dx == 0.0 { (e.dy, 0.0) } else { (e.dx, e.dy) };
        let moved = if View::glides(&e) {
            tx.wake_after(Duration::ZERO);
            self.notch(-dx, -dy, tx.clock(), !still)
        } else if e.precise && !e.notch && !e.touch {
            self.wheel(&e, -dx, -dy)
        } else {
            self.scroll_by(-dx, -dy)
        };
        if !moved {
            tx.live_only();
        }
        true
    }

    fn on_magnify_event(&mut self, e: MagnifyEvent, tx: &mut Tx) -> bool {
        self.pinch(e.delta, [e.x, e.y]);
        if e.phase == GesturePhase::Ended && !e.wheel {
            self.commit_pinch();
        } else {
            tx.wake_after(Duration::from_millis(60));
            tx.live_only();
        }
        true
    }

    fn on_bar_hover(&mut self, p: &PointerEvent, tx: &mut Tx) -> bool {
        let vp = self.effective_viewport();
        if self.view.bar_press.is_some() {
            if p.pressing {
                tx.live_only();
                return true;
            }
            self.view.bar_press = None;
        }
        let on = self.doc.is_some() && !p.pressing;
        let near = on && self.view.bar_at(vp, p.x, p.y, BAR_REVEAL).is_some();
        let hover = if on { self.view.bar_at(vp, p.x, p.y, BAR_STRIP) } else { None };
        if near != self.view.bar_near {
            self.view.bar_near = near;
            self.view.show_bars();
        }
        if hover == self.view.bar_hover {
            if hover.is_some() {
                tx.live_only();
            }
            return hover.is_some();
        }
        self.view.bar_hover = hover;
        self.view.place_bars(vp);
        if hover.is_some() {
            self.view.nav.over_link = None;
        }
        true
    }

    fn on_bar_leave(&mut self, tx: &mut Tx) {
        let vp = self.effective_viewport();
        if self.view.bar_press.is_some() || (!self.view.bar_near && self.view.bar_hover.is_none()) {
            tx.live_only();
            return;
        }
        let hot = self.view.bar_hover.take().is_some();
        self.view.bar_near = false;
        self.view.place_bars(vp);
        self.view.show_bars();
        if !hot {
            tx.live_only();
        }
    }

    fn on_bar_drag(&mut self, d: &Drag, tx: &mut Tx) -> bool {
        let vp = self.effective_viewport();
        if d.phase == Phase::Down {
            if tx.button() != PointerButton::Primary || self.doc.is_none() {
                return false;
            }
            let Some((a, t)) = self.view.bar_at(vp, d.x, d.y, BAR_STRIP).and_then(|a| Some((a, self.view.bar_track(a, vp)?))) else {
                return false;
            };
            let along = [d.x, d.y][a] - t.start;
            let grab = if (t.at..=t.at + t.thumb).contains(&along) { along - t.at } else { t.thumb * 0.5 };
            (self.view.bar_press, self.view.bar_hover, self.view.bar_near) = (Some((a, grab)), Some(a), true);
            self.view.place_bars(vp);
            self.view.show_bars();
        }
        let Some((a, grab)) = self.view.bar_press else { return false };
        if d.phase == Phase::Up && d.cancelled {
            self.view.clear_bar(vp);
            return true;
        }
        let mut moved = false;
        if let Some(t) = self.view.bar_track(a, vp) {
            let mut by = [0.0; 2];
            by[a] = t.scroll_at([d.x, d.y][a] - grab) - self.view.scroll[a];
            if by[a] != 0.0 {
                moved = self.scroll_by(by[0], by[1]);
            }
        }
        match d.phase {
            Phase::Up => {
                self.view.bar_press = None;
                self.view.bar_hover = self.view.bar_at(vp, d.x, d.y, BAR_STRIP);
                self.view.bar_near = self.view.bar_at(vp, d.x, d.y, BAR_REVEAL).is_some();
                self.view.place_bars(vp);
                self.view.show_bars();
            }
            Phase::Move if !moved => tx.live_only(),
            _ => {}
        }
        true
    }

    fn on_pan_drag(&mut self, d: &Drag, button: PointerButton, tx: &mut Tx) -> bool {
        if d.phase == Phase::Down {
            if button != PointerButton::Middle && !self.space_pan {
                return false;
            }
            self.panning = Some([d.x, d.y]);
            return true;
        }
        let Some(from) = self.panning else { return false };
        let moved = self.scroll_by(from[0] - d.x, from[1] - d.y);
        if d.phase == Phase::Up {
            self.panning = None;
        } else {
            self.panning = Some([d.x, d.y]);
            if !moved {
                tx.live_only();
            }
        }
        true
    }

    fn on_pointer_move(&mut self, p: &PointerEvent, tx: &mut Tx) {
        if self.on_bar_hover(p, tx) {
            return;
        }
        if p.pressing || self.panning.is_some() {
            tx.live_only();
            return;
        }
        let over = self.doc.clone().and_then(|doc| self.view.link_at(&doc, p.x, p.y)).map(|l| l.target);
        if over != self.view.nav.over_link {
            self.view.nav.over_link = over;
        } else {
            tx.live_only();
        }
    }

    fn on_drag_event(&mut self, d: &Drag, tx: &mut Tx, focus_key: &str) {
        if d.phase == Phase::Down {
            self.view.stop_notch();
            tx.focus(focus_key, false);
        }
        if self.on_bar_drag(d, tx) {
            return;
        }
        let button = tx.button();
        if self.on_pan_drag(d, button, tx) || button != PointerButton::Primary {
            return;
        }
        let Some(doc) = self.doc.clone() else { return };
        if self.view.layout.is_empty() || self.view.pinch != 1.0 {
            return;
        }
        let Some((p, pt)) = self.view.hit_page(d.x, d.y) else { return };
        if self.view.layout.arrange.grid() && d.phase == Phase::Down {
            if d.clicks == 2 {
                self.set_arrange(Arrange::default());
                self.go_to_page(p);
                return;
            }
            self.view.current = Some(p);
        }
        let Ok(tp) = doc.text_page(p) else { return };
        let caret = tp.caret_at(pt);
        match d.phase {
            Phase::Down => {
                let g = match d.clicks {
                    0 | 1 => Granularity::Char,
                    2 => Granularity::Word,
                    _ => Granularity::Line,
                };
                let at = if g == Granularity::Char { Some(caret) } else { tp.char_near(pt) };
                self.set_selection(at.map(|i| Selection::start(&tp, i, g)));
            }
            Phase::Move => {
                if let Some(mut sel) = self.view.selection {
                    sel.extend(&tp, caret);
                    self.set_selection(Some(sel));
                }
            }
            Phase::Up => {
                let click = self.view.selection.is_none_or(|sel| sel.is_empty());
                if self.view.selection.is_some_and(|sel| sel.is_empty()) {
                    self.set_selection(None);
                }
                if click
                    && d.clicks <= 1
                    && let Some(link) = self.view.link_at(&doc, d.x, d.y)
                {
                    self.activate_link(p, link.target);
                }
            }
        }
    }

    fn activate_link(&mut self, page: usize, target: LinkTarget) {
        match &target {
            LinkTarget::Page { page: dest, top, .. } => {
                self.go_to_page_top(*dest, *top);
            }
            LinkTarget::Named(action) => match action {
                reader_core::NamedAction::NextPage => self.go_to_page(self.current_page().saturating_add(1)),
                reader_core::NamedAction::PrevPage => self.go_to_page(self.current_page().saturating_sub(1)),
                reader_core::NamedAction::FirstPage => self.go_to_page(0),
                reader_core::NamedAction::LastPage => self.go_to_page(self.page_count().saturating_sub(1)),
                reader_core::NamedAction::GoBack => {
                    self.back();
                }
                reader_core::NamedAction::GoForward => {
                    self.forward();
                }
                _ => {}
            },
            _ => {}
        }
        self.events.push(PdfViewEvent::LinkClicked { page, target });
    }

    fn on_secondary_press(&mut self, p: PointerEvent) {
        let vp = self.effective_viewport();
        if self.doc.is_some() && self.view.bar_at(vp, p.x, p.y, BAR_STRIP).is_some() {
            return;
        }
        let hit = self.view.hit_page(p.x, p.y);
        self.events.push(PdfViewEvent::ContextMenu {
            local: [p.x, p.y],
            window: [p.window_x, p.window_y],
            page: hit.map(|(page, _)| page),
            page_point: hit.map(|(_, pt)| pt),
        });
    }

    /// Scoped key handler invoked ONLY when this widget has Rune focus. Returns `true` only for
    /// keys consumed by the viewer so host shortcuts bubble up cleanly.
    fn on_key_event(&mut self, e: &KeyEvent, tx: &mut Tx) -> bool {
        if self.doc.is_none() {
            return false;
        }
        let vp = self.effective_viewport();
        let page_step = (vp[1] * 0.9).max(SCROLL_STEP);
        let ch = match &e.key {
            Key::Text(s) if s.chars().count() == 1 => s.chars().next(),
            Key::Command(c) => Some(*c),
            _ => None,
        };
        if e.mods.cmd && !e.mods.alt {
            match ch {
                Some('+') | Some('=') => {
                    self.zoom_in();
                    return true;
                }
                Some('-') | Some('_') => {
                    self.zoom_out();
                    return true;
                }
                Some('0') => {
                    self.set_fit(Fit::Width);
                    return true;
                }
                Some('a') | Some('A') => {
                    self.select_all();
                    return true;
                }
                Some('c') | Some('C') if self.view.selection.is_some_and(|s| !s.is_empty()) => {
                    if let Some(text) = self.selected_text() {
                        tx.copy(text);
                    } else {
                        self.copy_selection();
                    }
                    return true;
                }
                Some('g') | Some('G') if !self.search.query.trim().is_empty() => {
                    if e.mods.shift {
                        self.prev_match();
                    } else {
                        self.next_match();
                    }
                    return true;
                }
                Some('[') if self.can_back() => {
                    self.back();
                    return true;
                }
                Some(']') if self.can_forward() => {
                    self.forward();
                    return true;
                }
                _ => return false,
            }
        }
        if e.mods.cmd || e.mods.ctrl || e.mods.alt {
            return false;
        }
        match &e.key {
            Key::Down => {
                self.scroll_by(0.0, SCROLL_STEP);
                true
            }
            Key::Up => {
                self.scroll_by(0.0, -SCROLL_STEP);
                true
            }
            Key::Right => {
                self.scroll_by(SCROLL_STEP, 0.0);
                true
            }
            Key::Left => {
                self.scroll_by(-SCROLL_STEP, 0.0);
                true
            }
            Key::PageDown => {
                self.scroll_by(0.0, page_step);
                true
            }
            Key::PageUp => {
                self.scroll_by(0.0, -page_step);
                true
            }
            Key::Text(s) if s == " " => {
                let dy = if e.mods.shift { -page_step } else { page_step };
                self.scroll_by(0.0, dy);
                true
            }
            Key::Home => {
                self.go_to_page(0);
                true
            }
            Key::End => {
                self.go_to_page(self.page_count().saturating_sub(1));
                true
            }
            Key::Escape if self.view.selection.is_some() => {
                self.clear_selection();
                true
            }
            _ => false,
        }
    }
}

/// Start building an embeddable Rune [`El`] for a [`PdfView`] stored inside host state `S`.
pub fn view<'a, S, G, M>(state: &'a S, get: G, get_mut: M) -> PdfViewBuilder<'a, S, G, M>
where
    S: 'static,
    G: Fn(&S) -> &PdfView + Copy + 'static,
    M: Fn(&mut S) -> &mut PdfView + Copy + 'static,
{
    PdfViewBuilder {
        state,
        get,
        get_mut,
        key: "pdf-view".to_string(),
        theme_override: None,
        handle_keys: true,
        empty_placeholder: None,
        on_event: None,
        reduced_motion: false,
    }
}

type EventCallback<S> = Arc<dyn Fn(&mut S, PdfViewEvent, &mut Tx) + 'static>;

/// Fluent builder returned by [`view`] to mount a [`PdfView`] into any Rune layout tree.
pub struct PdfViewBuilder<'a, S, G, M> {
    state: &'a S,
    get: G,
    get_mut: M,
    key: String,
    theme_override: Option<&'a PdfViewTheme>,
    handle_keys: bool,
    empty_placeholder: Option<El>,
    on_event: Option<EventCallback<S>>,
    reduced_motion: bool,
}

impl<'a, S, G, M> PdfViewBuilder<'a, S, G, M>
where
    S: 'static,
    G: Fn(&S) -> &PdfView + Copy + 'static,
    M: Fn(&mut S) -> &mut PdfView + Copy + 'static,
{
    /// Set a unique Rune element key (required when mounting multiple `PdfView`s in one window).
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    /// Override the theme for this render pass without mutating [`PdfView::theme`].
    pub fn theme(mut self, theme: &'a PdfViewTheme) -> Self {
        self.theme_override = Some(theme);
        self
    }

    /// Enable or disable built-in focus-scoped keyboard shortcuts (enabled by default).
    pub fn keys(mut self, enabled: bool) -> Self {
        self.handle_keys = enabled;
        self
    }

    /// Motion is reduced (`cx.is_reduced_motion()`): a notched mouse wheel's steps land at once
    /// rather than glide (off by default).
    pub fn reduced_motion(mut self, on: bool) -> Self {
        self.reduced_motion = on;
        self
    }

    /// Optional Rune element rendered inside the viewport when no document is loaded.
    pub fn empty(mut self, placeholder: El) -> Self {
        self.empty_placeholder = Some(placeholder);
        self
    }

    /// Register a host callback that receives [`PdfViewEvent`]s as soon as interactions produce
    /// them. Events dispatched to this callback are drained so they aren't duplicated in
    /// [`PdfView::take_events`].
    pub fn on_event(mut self, f: impl Fn(&mut S, PdfViewEvent, &mut Tx) + 'static) -> Self {
        self.on_event = Some(Arc::new(f));
        self
    }

    /// Build the Rune [`El`] ready to drop into any Rune `col()`, `row()`, or sub-rect container.
    pub fn build(self) -> El {
        let pdf = (self.get)(self.state);
        let theme = self.theme_override.unwrap_or(&pdf.theme);
        let get_mut = self.get_mut;
        let on_event = self.on_event;
        let dispatch = move |s: &mut S, tx: &mut Tx| {
            if let Some(cb) = &on_event {
                let events = (get_mut)(s).take_events();
                for ev in events {
                    cb(s, ev, tx);
                }
            }
        };

        let root_key = self.key;
        let viewport_key = format!("{root_key}-viewport");
        let focus_key = viewport_key.clone();

        let mut body = el()
            .key(viewport_key.clone())
            .grow(1.0)
            .w_full()
            .min_h(0.0)
            .clip_soft(0.0)
            .focusable(true)
            .fill(viewport_bg(pdf.doc.is_some(), theme));

        let d_layout = dispatch.clone();
        body = body.on_layout_tx(move |s: &mut S, r: [f32; 4], tx: &mut Tx| {
            let resized = (get_mut)(s).set_bounds(r);
            if !resized {
                tx.live_only();
            }
            d_layout(s, tx);
        });

        let d_focus = dispatch.clone();
        body = body.on_focus_change(move |s: &mut S, focused: bool, tx: &mut Tx| {
            let p = (get_mut)(s);
            if p.focused != focused {
                p.focused = focused;
                p.events.push(PdfViewEvent::FocusChanged { focused });
            }
            d_focus(s, tx);
        });

        let d_wheel = dispatch.clone();
        let still = self.reduced_motion;
        body = body.on_wheel(move |s: &mut S, e: WheelEvent, tx: &mut Tx| {
            let handled = (get_mut)(s).on_wheel_event(e, still, tx);
            d_wheel(s, tx);
            handled
        });

        let d_mag = dispatch.clone();
        body = body.on_magnify(move |s: &mut S, e: MagnifyEvent, tx: &mut Tx| {
            let handled = (get_mut)(s).on_magnify_event(e, tx);
            d_mag(s, tx);
            handled
        });

        let d_drag = dispatch.clone();
        body = body.pointer_buttons([PointerButton::Primary, PointerButton::Middle]).on_drag(move |s: &mut S, d: &mut Drag, tx: &mut Tx| {
            (get_mut)(s).on_drag_event(d, tx, &focus_key);
            d_drag(s, tx);
        });

        let d_sec = dispatch.clone();
        body = body.on_secondary_press_local(move |s: &mut S, p: PointerEvent, tx: &mut Tx| {
            (get_mut)(s).on_secondary_press(p);
            d_sec(s, tx);
        });

        let d_move = dispatch.clone();
        body = body.on_pointer_move_local(move |s: &mut S, p: PointerEvent, tx: &mut Tx| {
            (get_mut)(s).on_pointer_move(&p, tx);
            d_move(s, tx);
        });

        let d_hover = dispatch.clone();
        body = body.on_hover_change(move |s: &mut S, inside: bool, tx: &mut Tx| {
            if inside {
                tx.live_only();
            } else {
                (get_mut)(s).on_bar_leave(tx);
                d_hover(s, tx);
            }
        });

        if self.handle_keys {
            let d_key = dispatch;
            body = body.on_key(move |s: &mut S, e: &KeyEvent, tx: &mut Tx| {
                let consumed = (get_mut)(s).on_key_event(e, tx);
                d_key(s, tx);
                consumed
            });
        }

        let Some(doc) = &pdf.doc else {
            if let Some(empty) = self.empty_placeholder {
                body = body.child(empty);
            }
            return col().key(root_key).grow(1.0).w_full().min_h(0.0).child(body);
        };

        let v = &pdf.view;
        let cursor = match () {
            _ if v.bar_press.is_some() || v.bar_hover.is_some() => Cursor::Default,
            _ if pdf.panning.is_some() => Cursor::Grabbing,
            _ if v.nav.over_link.is_some() && !pdf.space_pan => Cursor::Pointer,
            _ if pdf.space_pan => Cursor::Grab,
            _ => Cursor::Text,
        };
        body = body.cursor(cursor);

        let l = &v.layout;
        let world_key = format!("{root_key}-world-{}", doc.id());
        let mut world = el()
            .key(world_key)
            .absolute(0.0, 0.0)
            .origin(0.0, 0.0)
            .size(l.width, (l.height - v.origin_y).max(1.0))
            .live_offset(v.offset.smooth(RETURN))
            .live_scale(&v.scale);

        let height = pdf.effective_viewport()[1];
        let vis = l.range(v.scroll[1] - 1.0, v.scroll[1] + height / v.pinch.min(1.0) + 1.0);
        let pages = v.with_flips(vis);
        let passing = |i: &usize| v.flip(*i).is_some_and(|f| f.passing);
        let grid = l.arrange.grid();

        for i in pages.clone().filter(passing).chain(pages.filter(|i| !passing(i))) {
            let r = l.page_rect(i);
            let ctx = PageLayer {
                doc: Some(doc),
                view: v,
                page: i,
                scale: pdf.scale,
                tiles: &pdf.tiles,
                renderer: &pdf.renderer,
                gpu: pdf.gpu.as_ref(),
                search: &pdf.search,
                theme,
            };
            let p = page_el(
                &ctx,
                |root| apply_theme_elevation(root, theme),
                |e| e,
                |e| if grid { grid_marks_el(v, &pdf.search, i, r, theme, e) } else { e },
            );
            world = world.child(p);
        }

        body = body.child(world).dir(rune::Direction::Ltr);
        let bars = scroll_bars_el(v, theme);
        col().key(root_key).grow(1.0).w_full().min_h(0.0).child(body).child(bars)
    }
}