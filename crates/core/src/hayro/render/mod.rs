// Vendored from hayro 0.9.0 (https://github.com/LaurenzV/hayro, crate `hayro`), Copyright Laurenz
// Stampfl, Apache-2.0 OR MIT. Changes: the renderer draws through `canvas::Canvas` (a vello_cpu
// context or a display-list recorder), checks a `Guard` (cancellation and a drawing budget) on
// every device call, and refuses to rasterise full-target soft masks while recording (hayro draws a soft mask at the
// size of the whole target: a page at 8x would be gigabytes). Fidelity
// fixes: a small stencil mask painted with a pattern is filled as the outline
// of its set pixels (image.rs, `set_pixels`); a dash pattern finer than a tenth of a pixel is
// drawn at its mean ink coverage (path.rs); a stroke with more than 100,000 dashes
// along it is dashed only where it crosses the target (path.rs, `visible_dashes`).
#![allow(dead_code, unused_imports, clippy::all)]

pub(crate) mod canvas;
pub(crate) mod record;

use canvas::Canvas;
use fearless_simd::Level;
use glyph_cache::GlyphCache;
use hayro_interpret::Device;
use hayro_interpret::FillRule;
use hayro_interpret::InterpreterCache;
use hayro_interpret::InterpreterSettings;
use hayro_interpret::font::{GlyphRun, HintingCache};
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::{max_decoded_len, with_max_decoded_len};
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::util::{RectExt, TransformExt};
use hayro_interpret::{BlendMode, Context, DrawMode, DrawProps, ImageDrawProps, SoftMask};
use hayro_interpret::{ClipPath, interpret_page};
use kurbo::{Affine, BezPath, Rect};
use pic_scale::Scaler;
use rustc_hash::FxHashMap;
use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::rc::Rc;


use vello_cpu::color::palette::css::{TRANSPARENT, WHITE};
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::peniko::{Compose, Fill, Mix};
use vello_cpu::{Mask, Pixmap, RenderContext, peniko};

mod batch;
mod clip;
mod form;
mod glyph;
mod glyph_cache;
pub use glyph_cache::set_glyph_budget;
mod image;
mod mask;
mod night;
mod paint;
mod path;
mod reduce;
mod tiling;

type OutlineCache = FxHashMap<(u128, u32), Option<std::sync::Arc<BezPath>>>;

pub(crate) struct GlobalState {
    level: Level,
    forms: RefCell<form::Cache>,
    outline_cache: Rc<RefCell<OutlineCache>>,
    glyph_cache: Rc<RefCell<GlyphCache>>,
    hinting_cache: HintingCache,
    scaler: Scaler,
    force_image_interpolation: bool,
    aliasing_threshold: Option<u8>,
    hinting: bool,
    glyph_caching: bool,
    pub(crate) guard: Guard,
}

/// Stops drawing once a render is cancelled or has drawn past its budget (path segments,
/// glyphs and image pixels, in rough units). A stop unwinds out of the interpreter.
/// Cheap to clone: clones share one count, so the caller keeps a handle that survives the unwind.
#[derive(Clone)]
pub(crate) struct Guard(std::rc::Rc<GuardInner>);

pub(crate) struct GuardInner {
    cancel: Option<crate::render::CancelToken>,
    budget: u64,
    max_calls: u64,
    used: std::cell::Cell<u64>,
    scene: std::cell::Cell<u64>,
    calls: std::cell::Cell<u64>,
    samples: std::cell::Cell<u64>,
    pub(crate) exceeded: std::cell::Cell<bool>,
    pub(crate) cancelled: std::cell::Cell<bool>,
}

impl std::ops::Deref for Guard {
    type Target = GuardInner;
    fn deref(&self) -> &GuardInner {
        &self.0
    }
}

impl Guard {
    pub(crate) fn new(cancel: Option<crate::render::CancelToken>, budget: u64, max_calls: u64) -> Self {
        Self(std::rc::Rc::new(GuardInner { cancel, budget, max_calls, used: Default::default(), scene: Default::default(), calls: Default::default(), samples: Default::default(), exceeded: Default::default(), cancelled: Default::default() }))
    }

    /// Long single draws can run for many scanlines between device calls.
    fn check_cancelled(&self) {
        if self.cancel.as_ref().is_some_and(|c| c.is_cancelled()) {
            self.cancelled.set(true);
            std::panic::resume_unwind(Box::new(StopRender));
        }
    }

    /// Charge one drawing call of `units` work. When the render was cancelled or ran past
    /// its budget, interpretation stops: the rest of the content stream isn't even read. It
    /// unwinds with [`StopRender`] (no panic hook runs), which the raster code catches.
    fn charge(&self, units: u64) -> bool {
        self.account(units, 1);
        false
    }

    /// Only the tile's own pixels go away after compositing. Reinterpreting
    /// content, even offscreen, must share one work and call budget across
    /// the entire retry, not a fresh allowance per tile.
    pub(super) fn next_tile(&self) {
        self.used.set(self.used.get() - self.scene.replace(0));
    }

    fn charge_scene(&self, units: u64) {
        self.account(units, 0);
        self.scene.set(self.scene.get() + units);
    }

    fn stop(&self) -> ! {
        self.exceeded.set(true);
        std::panic::resume_unwind(Box::new(StopRender))
    }

    // Streamed pixels and transient edges, like image samples, don't leave a
    // command or a path in the scene. Carry fractions across draws and still
    // check cancellation even when no sample reaches the target.
    fn stream(&self, samples: usize) {
        let samples = self.samples.get() + samples as u64;
        self.samples.set(samples % 256);
        self.account(samples / 256, 0);
    }

    fn account(&self, units: u64, commands: u64) {
        self.check_cancelled();
        let used = self.used.get() + units;
        let calls = self.calls.get() + commands;
        self.used.set(used);
        self.calls.set(calls);
        if used > self.budget || calls > self.max_calls {
            self.exceeded.set(true);
        }
        if self.exceeded.get() || self.cancelled.get() {
            std::panic::resume_unwind(Box::new(StopRender));
        }
    }


    pub(crate) fn used(&self) -> (u64, u64) {
        (self.used.get(), self.calls.get())
    }

    fn calls_left(&self) -> u64 {
        self.max_calls.saturating_sub(self.calls.get())
    }

    /// The units left of the budget.
    fn left(&self) -> u64 {
        self.budget.saturating_sub(self.used.get())
    }
}

/// Drop the glyphs placed for lists replayed at other scales (an idle thread's).
pub(crate) fn trim_replayed_glyphs() {
    glyph_cache::trim_replayed();
}

/// Drop every thread's glyphs placed for lists replayed at other scales (memory pressure).
pub(crate) fn trim_all_replayed_glyphs() {
    glyph_cache::trim_all_replayed();
}

/// The unwind payload that ends an interpretation early.
pub(crate) struct StopRender;

impl GlobalState {
    pub(crate) fn new(cache: &RenderCache<'_>, settings: &RenderSettings, guard: Guard) -> Self {
        Self {
            guard,
            level: Level::new(),
            forms: RefCell::default(),
            outline_cache: cache.outline_cache.clone(),
            glyph_cache: cache.glyph_cache.clone(),
            hinting_cache: cache.hinting_cache.clone(),
            scaler: Scaler::new(image::RESAMPLING_FUNCTION),
            force_image_interpolation: settings.force_image_interpolation,
            aliasing_threshold: settings.aliasing_threshold,
            hinting: settings.hinting,
            glyph_caching: settings.glyph_caching,
        }
    }
}

pub(crate) struct Renderer<'a> {
    theme: crate::PageTheme,
    page_area: f64,
    page_extent: (f64, f64),
    // Depth from the outermost highlight group, including any nested normal groups.
    highlight_depth: usize,
    in_glyph_run: bool,
    global: &'a GlobalState,
    pub(crate) ctx: &'a mut dyn Canvas,
    pub(crate) inside_pattern: bool,
    clip_bounds: Vec<Rect>,
    // Queued commands own the pixels. These indices must not extend their lifetime.
    masks: FxHashMap<(u128, u128), vello_cpu::WeakMask>,
    tiles: FxHashMap<tiling::Key, std::sync::Weak<Pixmap>>,
    form_space: bool,
    pub(crate) in_type3_glyph: bool,
    /// The transparency groups open, innermost last.
    groups: Vec<Group>,
    /// Knockout shapes being drawn (`Device::push_knockout_shape`): everything opaque, in the
    /// layer that clears the group under it.
    shape: usize,
    /// Raster images drawn more than once, decoded for a target size (`image::DecodedImages`).
    decoded_images: image::DecodedImages,
    /// The groups open when the glyph run being drawn began (`None` outside one).
    run_groups: Option<usize>,
    batch: Option<Box<RefCell<batch::Batch>>>,
    /// Whether strokes of sub-pixel dashes are drawn as runs here (`path::StrokeRun`): on the
    /// page's own renderer, which finishes its last run.
    runs: bool,
    run: Option<Box<path::StrokeRun>>,
    /// The paper, while nothing is drawn over it yet: the page's opaque backdrop.
    paper: Option<[u8; 4]>,
}

/// An open transparency group: whether it drew into a layer of its own (a non-isolated group
/// composited normally draws straight onto its backdrop), and whether it's a knockout group.
#[derive(Clone, Copy)]
struct Group {
    layer: bool,
    knockout: bool,
}

impl<'r> Renderer<'r> {
    pub(crate) fn new(ctx: &'r mut dyn Canvas, global: &'r GlobalState) -> Self {
        Self {
            global,
            theme: crate::PageTheme::Original,
            page_area: f64::INFINITY,
            page_extent: (f64::INFINITY, f64::INFINITY),
            highlight_depth: 0,
            in_glyph_run: false,
            ctx,
            inside_pattern: false,
            clip_bounds: Vec::new(),
            masks: FxHashMap::default(),
            tiles: FxHashMap::default(),
            form_space: false,
            in_type3_glyph: false,
            groups: Vec::new(),
            shape: 0,
            decoded_images: Default::default(),
            run_groups: None,
            batch: None,
            runs: false,
            run: None,
            paper: None,
        }
    }

    /// Before anything but a stroke a run takes: the run first, and the page is no longer bare.
    fn touch(&mut self) {
        self.finish_strokes();
        self.paper = None;
    }

    /// Draw `draw` as an element of the knockout group it's in, if it is: its shape first
    /// clears what the group's earlier elements left under it.
    fn knock_out(&mut self, draw: impl Fn(&mut Self)) {
        if self.knocks_out() {
            self.push_knockout_shape();
            draw(self);
            self.pop_knockout_shape();
        }
        draw(self);
    }

    fn knocks_out(&self) -> bool {
        // A Type 3 glyph's drawings are its run's, which knocked out as a whole; a group of
        // their own knocks out within itself.
        self.shape == 0
            && self.groups.len() > self.run_groups.unwrap_or(0)
            && self.groups.last().is_some_and(|g| g.knockout)
    }

    fn push_knockout_shape(&mut self) {
        self.ctx.push_layer(None, Some(peniko::BlendMode::new(Mix::Normal, Compose::DestOut)), None, None, None);
        self.shape += 1;
    }

    fn pop_knockout_shape(&mut self) {
        self.shape -= 1;
        self.ctx.pop_layer();
    }

    fn is_highlight(&self) -> bool {
        self.highlight_depth != 0 || self.ctx.blend_mode().mix == Mix::Screen
    }

    fn misses_target(&self, bbox: Rect) -> bool {
        let target = Rect::new(0.0, 0.0, self.ctx.width() as f64, self.ctx.height() as f64);
        !bbox.overlaps(target)
    }

    fn child_context(&self, width: u16, height: u16) -> RenderContext {
        let mut ctx =
            RenderContext::new_with(width, height, derive_settings(self.ctx.render_settings()));
        ctx.set_aliasing_threshold(self.global.aliasing_threshold);
        ctx
    }

    fn apply_draw_props(&mut self, props: &DrawProps<'_>) {
        self.ctx.set_transform(props.transform);
        if self.shape != 0 {
            self.ctx.reset_mask();
            self.ctx.set_blend_mode(peniko::BlendMode::default());
            return;
        }
        self.apply_soft_mask(props.soft_mask.as_ref());
        self.ctx
            .set_blend_mode(convert_blend_mode(props.blend_mode, self.theme));
    }

    fn apply_image_props(&mut self, props: &ImageDrawProps<'_>) {
        self.ctx.set_transform(props.transform);
        if self.shape != 0 {
            self.ctx.reset_mask();
            self.ctx.set_blend_mode(peniko::BlendMode::default());
            return;
        }
        self.apply_soft_mask(props.soft_mask.as_ref());
        self.ctx
            .set_blend_mode(convert_blend_mode(props.blend_mode, self.theme));
    }
}

impl<'a, 'r> Device<'a> for Renderer<'r> {
    fn draw_isolated(&mut self, form: &hayro_interpret::IsolatedForm<'_, 'a>) -> bool {
        self.touch();
        self.finish_batch();
        self.isolated(form)
    }

    fn draw_image(&mut self, image: hayro_interpret::Image<'a, '_>, props: ImageDrawProps<'a>) {
        self.touch();
        self.finish_batch();
        // An image costs its pixels, 256 a unit, at most the decode limit's. Only a full
        // charge permits streaming a larger source into a reduced image. One past what's left of the
        // budget stopped the page there, blank after it (125 images declaring 900 M pixels each:
        // the third); it gets half of what's left instead, its decodes limited to that, so it's
        // drawn less sharp and the rest of the page is drawn. Only while that half is worth a
        // decode (16 KB past the 64 every image costs): a page of small images past the budget
        // stops as it did (73047 inline 16 x 16 stencils: drawn on, each decoded under a
        // limit of a few bytes was a canvas-sized mask, 8 GB in 14 s), and a page gets halves
        // for at most 16 images.
        const SMALLEST_SHARE: u64 = 64 + 64;
        // A strip doesn't decode the images in the other strips. Still count
        // every placement: an offscreen form can do just as much interpreter work.
        let local = Rect::new(0., 0., image.width() as f64, image.height() as f64);
        let bounds = props.transform.transform_rect_bbox(local);
        if self.misses_target(bounds) {
            self.global.guard.charge(64);
            return;
        }
        let pixels = u64::from(image.width()) * u64::from(image.height());
        let units = 64 + pixels.min(max_decoded_len() as u64) / 256;
        let left = self.global.guard.left();
        let share = left / 2;
        let full = units <= left || share < SMALLEST_SHARE;
        let decode = if full { units } else { share } - 64;
        let guard = &self.global.guard;
        guard.charge(64);
        // A placement spanning many tiles can incur a full decode in each.
        // Only release the decode charge for tile-sized placements.
        if bounds.width() <= f64::from(crate::TILE) && bounds.height() <= f64::from(crate::TILE) {
            guard.charge_scene(decode);
        } else {
            guard.account(decode, 0);
        }
        if full {
            Self::draw_pdf_image(self, image, props, true);
        } else {
            let bytes = usize::try_from((share - 64).saturating_mul(256)).unwrap_or(usize::MAX);
            with_max_decoded_len(bytes, || Self::draw_pdf_image(self, image, props, false));
        }
    }

    fn push_clip_path(&mut self, clip_path: &ClipPath) {
        self.finish_strokes();
        if let Some(batch) = &mut self.batch {
            batch.get_mut().push(clip_path, &self.global.guard);
        } else {
            Self::push_clip_path(self, clip_path);
        }
    }

    fn push_clip_rect(&mut self, rect: &Rect) {
        self.finish_strokes();
        if let Some(batch) = &mut self.batch {
            batch.get_mut().push_rect(*rect, &self.global.guard);
        } else {
            Self::push_clip_rect(self, rect);
        }
    }

    fn push_transparency_group(
        &mut self,
        opacity: f32,
        mask: Option<SoftMask<'a>>,
        blend_mode: BlendMode,
    ) {
        self.touch();
        self.finish_batch();
        Self::push_transparency_group(self, opacity, mask, blend_mode);
    }

    fn push_group(
        &mut self,
        opacity: f32,
        mask: Option<SoftMask<'a>>,
        blend_mode: BlendMode,
        isolated: bool,
        knockout: bool,
    ) {
        self.touch();
        self.finish_batch();
        Self::push_group(self, opacity, mask, blend_mode, isolated, knockout);
    }

    fn knocks_out(&self) -> bool {
        Self::knocks_out(self)
    }

    fn push_knockout_shape(&mut self) {
        self.touch();
        self.finish_batch();
        Self::push_knockout_shape(self);
    }

    fn pop_knockout_shape(&mut self) {
        self.touch();
        Self::pop_knockout_shape(self);
    }

    fn pop_clip(&mut self) {
        self.finish_strokes();
        if let Some(batch) = &mut self.batch {
            batch.get_mut().pop();
        } else {
            Self::pop_clip(self);
        }
    }

    fn pop_transparency_group(&mut self) {
        self.touch();
        Self::pop_transparency_group(self);
    }

    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, draw_mode: &DrawMode) {
        if let Some(batch) = &self.batch {
            if batch.borrow_mut().path(path, &props, draw_mode, self) {
                return;
            }
            self.finish_batch();
        }
        self.charge_path(path, &props, draw_mode);
        if self.join_strokes(path, &props, draw_mode) {
            return;
        }
        self.touch();
        self.knock_out(|r| Self::draw_path(r, path, props.clone(), draw_mode));
    }

    fn draw_rect(&mut self, rect: &Rect, props: DrawProps<'a>, draw_mode: &DrawMode) {
        self.touch();
        if let Some(batch) = &self.batch {
            if batch.borrow_mut().rect(*rect, &props, draw_mode, self.global) {
                return;
            }
            self.finish_batch();
        }
        if self.global.guard.charge(5) {
            return;
        }
        self.knock_out(|r| Self::draw_rect(r, rect, props.clone(), draw_mode));
    }

    fn draw_glyph_run(
        &mut self,
        glyph_run: &GlyphRun<'_, 'a>,
        props: DrawProps<'a>,
        draw_mode: &DrawMode,
    ) {
        self.touch();
        if let Some(batch) = &self.batch {
            if batch.borrow_mut().glyphs(glyph_run, &props, draw_mode, self) {
                return;
            }
            self.finish_batch();
        }
        if self.global.guard.charge(8 * glyph_run.glyphs().len() as u64) {
            return;
        }
        let draw = |r: &mut Self| {
            // Type 3 glyphs can draw ordinary paths and even nested glyph runs.
            let previous = std::mem::replace(&mut r.in_glyph_run, true);
            let groups = r.run_groups.replace(r.groups.len());
            Self::draw_glyph_run(r, glyph_run, props.clone(), draw_mode);
            r.run_groups = groups;
            r.in_glyph_run = previous;
        };
        if matches!(draw_mode, DrawMode::Invisible) {
            draw(self);
        } else {
            self.knock_out(draw);
        }
    }
}

/// A cache used by the renderer.
///
/// Ideally, such a cache should be constructed once per PDF and then reused across
/// multiple render invocations on the same document.
// TODO: Allow clearing the cache.
#[derive(Default)]
pub struct RenderCache<'a> {
    pub(crate) interpreter_cache: InterpreterCache<'a>,
    pub(crate) outline_cache: Rc<RefCell<OutlineCache>>,
    pub(crate) glyph_cache: Rc<RefCell<GlyphCache>>,
    pub(crate) hinting_cache: HintingCache,
    /// Glyphs' inked areas by their outline's key (`hayro::text`, styled): drawing the outline of
    /// each letter on each page to measure it was a quarter to a half of reading pages for an export.
    pub(crate) glyph_areas: RefCell<FxHashMap<u128, f64>>,
    /// The pages this thread drew last, detached (`raster::page`).
    pub(crate) pages: RefCell<Vec<(usize, Rc<Page<'a>>)>>,
}

impl<'a> RenderCache<'a> {
    /// Create a new render cache.
    pub fn new() -> Self {
        Self {
            interpreter_cache: InterpreterCache::new(),
            outline_cache: Rc::new(RefCell::new(FxHashMap::default())),
            glyph_cache: Rc::new(RefCell::new(GlyphCache::default())),
            hinting_cache: HintingCache::new(),
            glyph_areas: RefCell::default(),
            pages: RefCell::default(),
        }
    }
}

/// Settings for rendering a page.
#[derive(Clone, Copy)]
pub struct RenderSettings {
    pub theme: crate::PageTheme,
    pub paper: [u8; 4],
    /// Whether all images should forcibly be rendered with bilinear interpolation.
    pub force_image_interpolation: bool,
    /// The aliasing threshold for fills and strokes.
    ///
    /// `None` (the default) enables anti-aliasing; `Some(threshold)` paints pixels
    /// whose coverage exceeds the threshold.
    pub aliasing_threshold: Option<u8>,
    /// Whether text should be hinted.
    pub hinting: bool,
    /// Whether rasterized glyphs should be cached and reused.
    pub glyph_caching: bool,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            theme: crate::PageTheme::Original,
            paper: [0; 4],
            force_image_interpolation: false,
            aliasing_threshold: None,
            hinting: true,
            glyph_caching: true,
        }
    }
}

/// Interpret `page` and draw it into `ctx` with `transform` (page user space to target pixels).
pub(crate) fn render_into<'a>(
    page: &Page<'a>,
    cache: &RenderCache<'a>,
    interpreter_settings: &InterpreterSettings,
    render_settings: &RenderSettings,
    ctx: &mut dyn Canvas,
    transform: Affine,
    guard: Guard,
) {
    let mut reuse;
    let ctx: &mut dyn Canvas = if ctx.recording() {
        ctx
    } else {
        reuse = Reuse::new(ctx, guard.clone());
        &mut reuse
    };
    let target = Rect::new(0.0, 0.0, ctx.width() as f64, ctx.height() as f64);
    let mut state = Context::new(
        transform,
        target,
        &cache.interpreter_cache,
        page.xref(),
        interpreter_settings.clone(),
    );
    ctx.take_current_state();
    ctx.reset_mask();
    ctx.reset_filter_effect();
    ctx.set_aliasing_threshold(render_settings.aliasing_threshold);

    let global = GlobalState::new(cache, render_settings, guard);
    global.forms.borrow_mut().remaining = u64::from(ctx.width()) * u64::from(ctx.height());
    {
        let mut device = Renderer::new(ctx, &global);
        let crop_box = page.intersected_crop_box().to_kurbo();
        let [a, b, c, d, _, _] = transform.as_coeffs();
        let axis_aligned = (b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0);
        let mapped_crop_box = transform.transform_rect_bbox(crop_box);
        device.theme = render_settings.theme;
        device.page_extent = (mapped_crop_box.width(), mapped_crop_box.height());
        device.page_area = mapped_crop_box.width() * mapped_crop_box.height();
        let clip_crop_box = !axis_aligned || !mapped_crop_box.inflate(1.0 / 256.0, 1.0 / 256.0).contains_rect(target);

        if clip_crop_box {
            device.ctx.set_transform(transform);
            device.ctx.push_clip_rect(&crop_box);
            device.clip_bounds.push(mapped_crop_box.intersect(target));
        }

        // For a normal, opaque page the source-over backdrop is paper from
        // the first operation. Don't bake it into a group, mask or replay.
        if !clip_crop_box && !device.ctx.recording() && device.theme == crate::PageTheme::Original
            && interpreter_settings.render_content.contains(hayro_interpret::RenderContent::PAGE)
        {
            if sequential::draw(&mut device, page, interpreter_settings, cache, transform, render_settings.paper) {
                return;
            }
            device.batch = batch::Batch::for_page(page, device.ctx, &global.guard, render_settings.paper);
            if device.batch.is_none() && render_settings.paper[3] == 255 {
                device.paper = Some(render_settings.paper);
            }
        }
        device.runs = !device.ctx.recording();
        // A budget stop still returns what was drawn before it.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| interpret_page(page, &mut state, &mut device)));
        if let Err(payload) = result {
            if payload.is::<StopRender>() && !global.guard.cancelled.get() {
                device.finish_batch();
                device.finish_strokes();
            }
            std::panic::resume_unwind(payload);
        }
        device.finish_batch();
        device.finish_strokes();

        if clip_crop_box {
            device.pop_clip();
        }
    }
}

/// A canvas that expands a recurring stroke once. vello_common strokes a path by expanding it
/// in path space, within a tolerance set by the transform's scale alone (`flatten::stroke`),
/// and filling that outline nonzero: the same outline filled under each transform draws the
/// same pixels. A form placed many times, moved and rotated, otherwise expands its strokes
/// again at every placement (a page of 3,125 placements of a 300-curve rosette: 1.6 s, three
/// quarters of it expanding the same outline).
struct Reuse<'c> {
    inner: &'c mut dyn Canvas,
    /// The outlines kept are geometry kept for the page: they come out of its drawing budget.
    guard: Guard,
    /// Strokes drawn once, by hash: most never recur, and keep no copy.
    seen: rustc_hash::FxHashSet<u64>,
    outlines: FxHashMap<u64, (Vec<u64>, std::sync::Arc<BezPath>)>,
    /// Recurring strokes being expanded off the drawing thread, which strokes them as usual
    /// meanwhile.
    expanding: rustc_hash::FxHashSet<u64>,
    expander: Option<Expander>,
    /// Path elements handed to the rasteriser since its workers last caught up.
    queued: usize,
}

/// Path elements a page hands the rasteriser before waiting for its workers to catch up. Its
/// queue is unbounded: three pages placing a rosette 3,125 times, read faster than the workers
/// rasterise them, peaked at 610 MiB with 8 threads and 1.5 GB with one; 445 MiB with this
/// bound (and 515 with twice it, 410 with half, which took 10% longer).
const QUEUED_ELEMENTS: usize = 1 << 18;

/// A thread expanding strokes in turn. Dropping it ends the thread after the stroke it's on, if
/// any (at most one stroke's expansion, which the drawing thread would have done itself);
/// nothing waits for it, so a cancelled page returns at once.
struct Expander {
    jobs: std::sync::mpsc::Sender<(u64, Vec<u64>, BezPath, kurbo::Stroke, f64)>,
    done: std::sync::mpsc::Receiver<(u64, Vec<u64>, std::sync::Arc<BezPath>)>,
    closed: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for Expander {
    fn drop(&mut self) {
        self.closed.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Expander {
    #[cfg(all(feature = "threads", not(target_arch = "wasm32")))]
    fn spawn() -> Option<Self> {
        let (jobs, inbox) = std::sync::mpsc::channel::<(u64, Vec<u64>, BezPath, kurbo::Stroke, f64)>();
        let (outbox, done) = std::sync::mpsc::channel();
        let closed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let open = closed.clone();
        std::thread::Builder::new()
            .spawn(move || {
                for (hash, key, path, stroke, tolerance) in inbox {
                    if open.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let outline = kurbo::stroke(path.iter(), &stroke, &kurbo::StrokeOpts::default(), tolerance);
                    if outbox.send((hash, key, std::sync::Arc::new(outline))).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self { jobs, done, closed })
    }

    #[cfg(not(all(feature = "threads", not(target_arch = "wasm32"))))]
    fn spawn() -> Option<Self> {
        None
    }
}

impl<'c> Reuse<'c> {
    fn new(inner: &'c mut dyn Canvas, guard: Guard) -> Self {
        Self {
            inner,
            guard,
            seen: Default::default(),
            outlines: Default::default(),
            expanding: Default::default(),
            expander: None,
            queued: 0,
        }
    }

    fn queue(&mut self, elements: usize) {
        self.queued += elements;
        if self.queued >= QUEUED_ELEMENTS {
            self.queued = 0;
            self.inner.flush();
        }
    }

    /// The outline vello_common would fill for `path` under the current stroke and transform,
    /// once the same stroke recurs; none for a first stroke or a dashed one.
    fn outline(&mut self, path: &BezPath) -> Option<std::sync::Arc<BezPath>> {
        use std::hash::Hasher;
        let stroke = self.inner.stroke();
        if !stroke.dash_pattern.is_empty() {
            return None;
        }
        let [a, _, _, d, ..] = self.inner.transform().as_coeffs();
        // vello_common's flatten::TOL.
        let tolerance = 0.25 / a.abs().max(d.abs()).max(1.0);
        let style = [
            stroke.width.to_bits(),
            stroke.miter_limit.to_bits(),
            tolerance.to_bits(),
            stroke.join as u64 | (stroke.start_cap as u64) << 8 | (stroke.end_cap as u64) << 16,
        ];
        // The stroke and every element, bit for bit.
        let words = |f: &mut dyn FnMut(u64)| {
            style.iter().for_each(|w| f(*w));
            for el in path.elements() {
                let (tag, points): (u64, &[kurbo::Point]) = match el {
                    kurbo::PathEl::MoveTo(p) => (0, std::slice::from_ref(p)),
                    kurbo::PathEl::LineTo(p) => (1, std::slice::from_ref(p)),
                    kurbo::PathEl::QuadTo(p, q) => (2, &[*p, *q][..]),
                    kurbo::PathEl::CurveTo(p, q, r) => (3, &[*p, *q, *r][..]),
                    kurbo::PathEl::ClosePath => (4, &[][..]),
                };
                f(tag);
                for p in points {
                    f(p.x.to_bits());
                    f(p.y.to_bits());
                }
            }
        };
        let mut hasher = rustc_hash::FxHasher::default();
        words(&mut |w| hasher.write_u64(w));
        let hash = hasher.finish();
        if let Some(expander) = &self.expander {
            for (hash, key, outline) in expander.done.try_iter() {
                self.expanding.remove(&hash);
                self.outlines.insert(hash, (key, outline));
            }
        }
        if let Some((stored, outline)) = self.outlines.get(&hash) {
            let mut at = 0;
            let mut same = true;
            words(&mut |w| {
                same &= stored.get(at) == Some(&w);
                at += 1;
            });
            return (same && at == stored.len()).then(|| outline.clone());
        }
        if self.seen.insert(hash) || self.expanding.contains(&hash) {
            return None;
        }
        let mut key = Vec::new();
        words(&mut |w| key.push(w));
        // The path is kept (as the key) and so is its outline: charge both, as a draw charges a
        // path's elements, while what's left of the budget allows it.
        let units = 2 * path.elements().len() as u64 + 1;
        if units > self.guard.left() {
            return None;
        }
        self.guard.account(units, 0);
        if self.expander.is_none() {
            self.expander = Expander::spawn();
        }
        if let Some(expander) = &self.expander
            && expander.jobs.send((hash, key.clone(), path.clone(), stroke.clone(), tolerance)).is_ok()
        {
            self.expanding.insert(hash);
            return None;
        }
        let outline = std::sync::Arc::new(kurbo::stroke(path.iter(), stroke, &kurbo::StrokeOpts::default(), tolerance));
        self.outlines.insert(hash, (key, outline.clone()));
        Some(outline)
    }
}

impl Canvas for Reuse<'_> {
    fn width(&self) -> u16 { self.inner.width() }
    fn height(&self) -> u16 { self.inner.height() }
    fn set_transform(&mut self, t: Affine) { self.inner.set_transform(t) }
    fn transform(&self) -> &Affine { self.inner.transform() }
    fn set_fill_rule(&mut self, f: Fill) { self.inner.set_fill_rule(f) }
    fn fill_rule(&self) -> &Fill { self.inner.fill_rule() }
    fn set_paint_dyn(&mut self, p: vello_cpu::PaintType) { self.inner.set_paint_dyn(p) }
    fn set_paint_transform(&mut self, t: Affine) { self.inner.set_paint_transform(t) }
    fn set_stroke(&mut self, s: kurbo::Stroke) { self.inner.set_stroke(s) }
    fn stroke(&self) -> &kurbo::Stroke { self.inner.stroke() }
    fn set_blend_mode(&mut self, b: peniko::BlendMode) { self.inner.set_blend_mode(b) }
    fn blend_mode(&self) -> peniko::BlendMode { self.inner.blend_mode() }
    fn set_tint(&mut self, t: Option<vello_cpu::Tint>) { self.inner.set_tint(t) }
    fn set_aliasing_threshold(&mut self, a: Option<u8>) { self.inner.set_aliasing_threshold(a) }
    fn fill_path(&mut self, p: &BezPath) {
        self.inner.fill_path(p);
        self.queue(p.elements().len());
    }
    fn stroke_path(&mut self, p: &BezPath) {
        match self.outline(p) {
            Some(outline) => {
                let rule = *self.inner.fill_rule();
                self.inner.set_fill_rule(Fill::NonZero);
                self.inner.fill_path(&outline);
                self.inner.set_fill_rule(rule);
                self.queue(outline.elements().len());
            }
            None => {
                self.inner.stroke_path(p);
                self.queue(p.elements().len());
            }
        }
    }
    fn fill_rect(&mut self, r: &Rect) {
        self.inner.fill_rect(r);
        // A rectangle's task takes about what a path element's does.
        self.queue(1);
    }
    fn push_clip_path(&mut self, p: &BezPath) { self.inner.push_clip_path(p) }
    fn push_clip_rect(&mut self, r: &Rect) { self.inner.push_clip_rect(r) }
    fn pop_clip(&mut self) { self.inner.pop_clip() }
    fn push_layer(&mut self, clip: Option<&BezPath>, blend: Option<peniko::BlendMode>, opacity: Option<f32>, mask: Option<Mask>, filter: Option<vello_cpu::filter_effects::Filter>) {
        self.inner.push_layer(clip, blend, opacity, mask, filter)
    }
    fn pop_layer(&mut self) { self.inner.pop_layer() }
    fn set_mask(&mut self, m: Mask) { self.inner.set_mask(m) }
    fn reset_mask(&mut self) { self.inner.reset_mask() }
    fn reset_filter_effect(&mut self) { self.inner.reset_filter_effect() }
    fn take_current_state(&mut self) { self.inner.take_current_state() }
    fn render_settings(&self) -> &vello_cpu::RenderSettings { self.inner.render_settings() }
    fn flush(&mut self) { self.inner.flush() }
    fn render_to(&mut self, pix: &mut Pixmap, res: &mut vello_cpu::Resources) { self.inner.render_to(pix, res) }
    fn recording(&self) -> bool { self.inner.recording() }
    fn unsupported(&mut self, what: &'static str) { self.inner.unsupported(what) }
    fn can_fit(&self, bytes: usize) -> bool { self.inner.can_fit(bytes) }
    fn cannot_hold(&mut self, bytes: usize) -> bool { self.inner.cannot_hold(bytes) }
    fn scale_bound(&mut self) { self.inner.scale_bound() }
    fn record_glyph(&mut self, g: record::GlyphOp, ppem: Option<f64>) { self.inner.record_glyph(g, ppem) }
    fn set_stroke_spec(&mut self, s: &path::StrokeSpec) { self.inner.set_stroke_spec(s) }
    fn set_gradient_transform(&mut self, inverse: Affine, gradient: Affine) { self.inner.set_gradient_transform(inverse, gradient) }
    fn fill_segment(&mut self, ends: [kurbo::Point; 2], outline: &BezPath) {
        self.inner.fill_segment(ends, outline);
        self.queue(outline.elements().len());
    }
}

pub(crate) fn derive_settings(settings: &vello_cpu::RenderSettings) -> vello_cpu::RenderSettings {
    vello_cpu::RenderSettings {
        num_threads: 0,
        ..*settings
    }
}

fn convert_fill_rule(fill_rule: FillRule) -> Fill {
    match fill_rule {
        FillRule::NonZero => Fill::NonZero,
        FillRule::EvenOdd => Fill::EvenOdd,
    }
}

fn convert_blend_mode(blend_mode: BlendMode, theme: crate::PageTheme) -> peniko::BlendMode {
    let mix = match blend_mode {
        BlendMode::Normal => Mix::Normal,
        BlendMode::Multiply => Mix::Multiply,
        BlendMode::Screen => Mix::Screen,
        BlendMode::Overlay => Mix::Overlay,
        BlendMode::Darken => Mix::Darken,
        BlendMode::Lighten => Mix::Lighten,
        BlendMode::ColorDodge => Mix::ColorDodge,
        BlendMode::ColorBurn => Mix::ColorBurn,
        BlendMode::HardLight => Mix::HardLight,
        BlendMode::SoftLight => Mix::SoftLight,
        BlendMode::Difference => Mix::Difference,
        BlendMode::Exclusion => Mix::Exclusion,
        BlendMode::Hue => Mix::Hue,
        BlendMode::Saturation => Mix::Saturation,
        BlendMode::Color => Mix::Color,
        BlendMode::Luminosity => Mix::Luminosity,
    };

    // Multiply highlights can only darken the paper. Use the dual blend on light ink.
    let mix = if theme == crate::PageTheme::Night {
        match mix {
            Mix::Multiply => Mix::Screen,
            Mix::Screen => Mix::Multiply,
            Mix::Darken => Mix::Lighten,
            Mix::Lighten => Mix::Darken,
            other => other,
        }
    } else {
        mix
    };
    peniko::BlendMode::new(mix, Compose::SrcOver)
}

// Very large file-backed streams need an immediate target before we know
// the decoded length. Keep the pass private until the last stream validates:
// a bad filter or an unsupported paint can still use the normal pipeline.
mod sequential {
    use super::*;
    use hayro_interpret::{
        ContentStream, Paint, StreamDevice, StrokeProps,
        font::OutlineGlyph,
        hayro_syntax::{
            content::{self, TypedIter, stream::Contents},
            object::Name,
        },
    };
    use kurbo::{PathEl, Point, Shape};
    use std::sync::Arc;
    use vello_common::strip_generator::{StripGenerator, StripStorage};
    use vello_cpu::{
        Image, ImageSource,
        peniko::{ImageQuality, ImageSampler},
    };
    type Color = [u8; 4];

    pub(super) fn draw<'a>(
        r: &mut Renderer<'_>,
        page: &Page<'a>,
        settings: &InterpreterSettings,
        cache: &RenderCache<'a>,
        transform: Affine,
        paper: Color,
    ) -> bool {
        let (w, h) = (r.ctx.width(), r.ctx.height());
        let guard = &r.global.guard;
        let area = usize::from(w) * usize::from(h);
        let Some(input) = Contents::for_page(page, (guard.budget as usize).max(area.saturating_mul(4))) else {
            return false;
        };
        let res = page.resources();
        if paper[3] != 255
            || !res.ext_g_states.is_empty()
            || !res.x_objects.is_empty()
            || !res.patterns.is_empty()
            || page.raw().contains_key(b"Annots")
            || !res.fonts.keys().all(|n| {
                res.get_font(&n)
                    .and_then(|d| d.get::<Name<'_>>(b"Subtype"))
                    .is_some_and(|t| matches!(t.as_ref(), b"Type1" | b"TrueType"))
            })
        {
            return false;
        }
        let target = Rect::new(0., 0., w.into(), h.into());
        let mut context = Context::new(transform, target, &cache.interpreter_cache, page.xref(), settings.clone());
        let mut stream = ContentStream::default();
        let mut pixels = Pixmap::new(w, h);
        pixels.data_as_u8_slice_mut().as_chunks_mut::<4>().0.fill(paper);
        pixels.set_may_have_transparency(false);
        let level = r.ctx.render_settings().level;
        let mut surface = Surface {
            r,
            pixels,
            target,
            clip: None,
            generator: StripGenerator::new(w, h, level),
            strips: StripStorage::default(),
            stamps: std::iter::repeat_with(|| None).take(256).collect(),
            blank: content::BlankText::install(),
            mask: Vec::new(),
            pool: std::iter::repeat_with(Lane::default)
                .take(if cfg!(feature = "threads") {
                    usize::from(r.ctx.render_settings().num_threads)
                        .saturating_sub(1)
                        .max(1)
                        .min(std::thread::available_parallelism().map_or(1, usize::from))
                } else {
                    1
                })
                .collect(),
            lanes: Vec::new(),
            coverage: Vec::new(),
            fills: Fills::default(),
            batch_fills: cfg!(feature = "threads") && r.ctx.render_settings().num_threads > 1,
            painted: Default::default(),
            next_lane: 0,
            split: false,
            valid: true,
        };
        let (used, calls) = guard.used();
        let samples = guard.samples.get();
        let scene = guard.scene.get();
        guard.charge(64);
        guard.charge_scene(area as u64 / 256);
        let parallel = r.ctx.render_settings().num_threads > 1;
        // As on the regular batch path, a budget stop submits the prefix
        // already painted. Cancellation still unwinds without submitting.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            pipeline(input, parallel, |block| {
                guard.check_cancelled();
                surface.split = cfg!(feature = "threads") && block.len() >= 256 * 1024;
                stream.push(block, res, &mut context, &mut surface)
            }) && stream.push(&[], res, &mut context, &mut surface)
        }));
        if result.as_ref().is_err_and(|e| !e.is::<StopRender>() || guard.cancelled.get()) {
            std::panic::resume_unwind(result.unwrap_err());
        }
        if matches!(result, Ok(false)) || (stream.has_tail() && surface.clip.is_some()) {
            guard.used.set(used);
            guard.calls.set(calls);
            guard.samples.set(samples);
            guard.scene.set(scene);
            return false;
        }
        surface.settle();
        let pixels = surface.pixels;
        drop(surface.blank);
        r.ctx.set_transform(Affine::IDENTITY);
        r.ctx.set_paint_transform(Affine::IDENTITY);
        r.ctx.set_paint(Image {
            image: ImageSource::Pixmap(Arc::new(pixels)),
            sampler: ImageSampler {
                quality: ImageQuality::Low,
                ..Default::default()
            },
        });
        r.ctx.fill_rect(&target);
        if let Err(e) = result {
            std::panic::resume_unwind(e);
        }
        stream.finish(res, &mut context, r);
        true
    }

    #[allow(unused_mut, unused_variables)]
    fn pipeline(input: Contents, parallel: bool, mut consume: impl FnMut(&[u8]) -> bool) -> bool {
        #[cfg(feature = "threads")]
        if parallel {
            return std::thread::scope(|scope| {
                let (tx, rx) = std::sync::mpsc::sync_channel(1);
                let producer = scope.spawn(move || input.read(|bytes| tx.send(bytes.to_vec()).is_ok()));
                for block in rx {
                    if !consume(&block) {
                        return false;
                    }
                }
                producer.join().unwrap()
            });
        }
        input.read(consume)
    }

    struct Surface<'s, 'r> {
        r: &'s Renderer<'r>,
        pixels: Pixmap,
        target: Rect,
        clip: Option<Rect>,
        generator: StripGenerator,
        strips: StripStorage,
        stamps: Vec<Option<glyph::Stamp>>,
        /// Characters of the runs read that leave no ink, for the reader to skip.
        blank: content::Installed,
        mask: Vec<u8>,
        pool: Vec<Lane>,
        lanes: Vec<(StripGenerator, StripStorage)>,
        /// Stroke coverage still being drawn on the lanes.
        coverage: Vec<std::sync::mpsc::Receiver<(StripGenerator, StripStorage)>>,
        /// Opaque fills not yet sent to a lane, and those on the lanes, in page order.
        fills: Fills,
        batch_fills: bool,
        painted: std::collections::VecDeque<std::sync::mpsc::Receiver<Painted>>,
        next_lane: usize,
        split: bool,
        valid: bool,
    }

    fn solid(props: &DrawProps<'_>) -> Option<Color> {
        let Paint::Color(c) = &props.paint else {
            return None;
        };
        let color = c.to_rgba().to_rgba8();
        (color[3] == 255 && props.blend_mode == BlendMode::Normal && props.soft_mask.is_none()).then_some(color)
    }

    pub(super) fn over(dst: &mut Color, color: Color, a: u8) {
        let a = u16::from(a);
        for c in 0..3 {
            dst[c] = ((u16::from(color[c]) * a + u16::from(dst[c]) * (255 - a) + 255) >> 8) as u8;
        }
    }

    /// Fills batched for a lane: their elements end to end, and each one's end, rule,
    /// transform and colour.
    #[derive(Default)]
    struct Fills {
        elements: Vec<PathEl>,
        items: Vec<(usize, Fill, Affine, Color)>,
    }

    /// A lane's batch of fills drawn: each one's strips (a range of the storage's, with
    /// their sentinel) and colour.
    type Painted = (StripGenerator, StripStorage, Vec<(usize, usize, Color)>, Fills);

    // A run of small opaque fills (a million buildings under a pixel each) costs the
    // drawing thread more to rasterise than to read. Lanes rasterise batches of them while
    // the content is read on; their coverage is painted in page order, before anything
    // else touches the pixels.
    const FILL_BATCH: usize = 1 << 13;

    fn paint_strips(pixels: &mut Pixmap, mask: &mut [u8], strips: &[vello_common::strip::Strip], alphas: &[u8], color: Color) {
        let (w, h) = (usize::from(pixels.width()), usize::from(pixels.height()));
        let pixels = pixels.data_as_u8_slice_mut().as_chunks_mut::<4>().0;
        for pair in strips.windows(2) {
            let (s, next) = (pair[0], pair[1]);
            let (x, y) = (usize::from(s.x), usize::from(s.y));
            if x >= w || y >= h {
                continue;
            }
            let end = (x + usize::from(s.width_to(&next))).min(w);
            let alphas = &alphas[s.alpha_idx() as usize..];
            for row in 0..4.min(h - y) {
                let start = (y + row) * w;
                let right = if next.fill_gap() && next.y == s.y {
                    usize::from(next.x).min(w)
                } else {
                    end
                };
                for col in x..right {
                    let a = if col >= end { 255 } else { alphas[4 * (col - x) + row] };
                    let i = start + col;
                    if !mask.is_empty() {
                        mask[i] = mask[i].saturating_add(a);
                    } else if a != 0 {
                        over(&mut pixels[i], color, a);
                    }
                }
            }
        }
    }

    impl Surface<'_, '_> {
        /// Send the batched fills to the next lane, painting any batches already drawn.
        fn submit_fills(&mut self) {
            // One batch a lane: a lane's generator and strips are as large as its largest path.
            while self.painted.len() >= self.pool.len()
                && let Some(job) = self.painted.pop_front()
            {
                if let Ok(done) = job.recv() {
                    self.paint(done);
                }
            }
            let (w, h) = (self.pixels.width(), self.pixels.height());
            let level = self.r.ctx.render_settings().level;
            let (mut generator, mut strips) = self
                .lanes
                .pop()
                .unwrap_or_else(|| (StripGenerator::new(w, h, level), StripStorage::default()));
            let fills = std::mem::take(&mut self.fills);
            let lane = self.next_lane % self.pool.len();
            self.next_lane += 1;
            self.painted.push_back(self.pool[lane].submit(move || {
                strips.clear();
                strips.set_generation_mode(vello_common::strip_generator::GenerationMode::Append);
                let mut ranges = Vec::with_capacity(fills.items.len());
                let mut start = 0;
                for &(end, rule, t, color) in &fills.items {
                    let from = strips.strips.len();
                    generator.generate_filled_path(fills.elements[start..end].iter().copied(), rule, t, None, &mut strips, None);
                    ranges.push((from, strips.strips.len(), color));
                    start = end;
                }
                strips.set_generation_mode(vello_common::strip_generator::GenerationMode::Replace);
                (generator, strips, ranges, fills)
            }));
            while self.painted.len() > 1 {
                match self.painted[0].try_recv() {
                    Ok(done) => {
                        self.painted.pop_front();
                        self.paint(done);
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.painted.pop_front();
                    }
                }
            }
        }

        fn paint(&mut self, (generator, strips, ranges, mut fills): Painted) {
            for (from, to, color) in ranges {
                paint_strips(&mut self.pixels, &mut [], &strips.strips[from..to], &strips.alphas, color);
            }
            self.lanes.push((generator, strips));
            if self.fills.items.is_empty() {
                fills.elements.clear();
                fills.items.clear();
                self.fills = fills;
            }
        }

        /// Paint every batched fill: anything else drawing on the pixels comes after them.
        fn settle(&mut self) {
            if !self.fills.items.is_empty() {
                self.submit_fills();
            }
            while let Some(job) = self.painted.pop_front() {
                if let Ok(done) = job.recv() {
                    self.paint(done);
                }
            }
        }

        /// Add finished lane coverage to the stroke mask, or wait for all of it. Coverage is
        /// added saturating, which for coverages (never negative) is the same in any order.
        fn gather(&mut self, wait: bool) {
            let mut i = 0;
            while i < self.coverage.len() {
                let done = if wait {
                    self.coverage[i].recv().ok()
                } else {
                    match self.coverage[i].try_recv() {
                        Err(std::sync::mpsc::TryRecvError::Empty) => {
                            i += 1;
                            continue;
                        }
                        result => result.ok(),
                    }
                };
                self.coverage.swap_remove(i);
                let Some((generator, mut strips)) = done else { continue };
                std::mem::swap(&mut self.strips, &mut strips);
                self.apply([0; 4]);
                std::mem::swap(&mut self.strips, &mut strips);
                self.lanes.push((generator, strips));
            }
        }

        fn apply(&mut self, color: Color) {
            if self.mask.is_empty() {
                self.settle();
            }
            paint_strips(&mut self.pixels, &mut self.mask, &self.strips.strips, &self.strips.alphas, color);
        }

        fn path(&mut self, path: &BezPath, props: &DrawProps<'_>, mode: &DrawMode) -> bool {
            let guard = &self.r.global.guard;
            // A single contour cannot be broken at an arbitrary point. The
            // band renderer handles large continuous paths and fill winding.
            if path.elements().len() as u64 > guard.max_calls {
                return false;
            }
            guard.stream(size_of_val(path.elements()) / 4 + 1);
            let t = props.transform;
            let Some(color) = solid(props) else {
                return false;
            };
            self.strips.clear();
            match mode {
                DrawMode::Fill(rule) => {
                    if self.clip.is_some() {
                        return false;
                    }
                    let b = t.transform_rect_bbox(path.control_box());
                    if !b.overlaps(self.target) {
                        return true;
                    }
                    if b.width() > 4. || b.height() > 4. {
                        guard.account(path.elements().len() as u64, 0);
                    }
                    guard.stream(b.intersect(self.target).expand().area() as usize);
                    if self.batch_fills {
                        self.fills.elements.extend_from_slice(path.elements());
                        self.fills.items.push((self.fills.elements.len(), convert_fill_rule(*rule), t, color));
                        if self.fills.elements.len() >= FILL_BATCH {
                            self.submit_fills();
                        }
                        return true;
                    }
                    self.generator
                        .generate_filled_path(path.iter(), convert_fill_rule(*rule), t, None, &mut self.strips, None);
                }
                DrawMode::Stroke(s) => {
                    if let [PathEl::MoveTo(p), PathEl::LineTo(q)] = path.elements()
                        && p == q
                        && s.dash_array.is_empty()
                        && self.mask.is_empty()
                    {
                        if s.line_cap != kurbo::Cap::Round {
                            return true;
                        }
                        if !round_point(t, s) {
                            return false;
                        }
                        if let Some(dot) = Dot::new(t * *p, self.clip.unwrap_or(self.target)) {
                            self.settle();
                            dot.paint(&mut self.pixels, color);
                        }
                        return true;
                    }
                    if self.clip.is_some() {
                        return false;
                    }
                    let stroke = self.r.stroke_spec(s, false).stroke(&t);
                    let extent = stroke.width * 0.5 * stroke.miter_limit.max(2.);
                    let bounds = t.transform_rect_bbox(path.control_box().inflate(extent, extent));
                    if !bounds.overlaps(self.target) {
                        return true;
                    }
                    if !s.dash_array.is_empty() && (stroke.dash_pattern.is_empty() || super::path::many_dashes(path, &stroke)) {
                        return false;
                    }
                    if self.mask.is_empty() {
                        guard.account(super::path::stroke_units(path, s, bounds, self.target, size_of_val(path.elements()) / 4) + 1, 0);
                    }
                    self.generator
                        .generate_stroked_path(path.iter(), &stroke, t, None, &mut self.strips, None);
                }
                _ => return false,
            }
            self.apply(color);
            true
        }
    }
    fn round_point(t: Affine, s: &StrokeProps) -> bool {
        let [a, b, c, d, ..] = t.as_coeffs();
        b == 0. && c == 0. && a.is_finite() && a != 0. && a.abs() == d.abs() && f64::from(s.line_width) * a.abs() <= 1.
    }
    // The four coverages of a round cap, stored in pixel order so that
    // workers can integrate in parallel but composition stays in PDF order.
    struct Dot {
        x: i32,
        y: i32,
        alpha: [u8; 4],
    }
    impl Dot {
        fn new(p: Point, clip: Rect) -> Option<Self> {
            if !clip.inflate(0.5, 0.5).contains(p) {
                return None;
            }
            let (x, y) = ((p.x - 0.5).floor(), (p.y - 0.5).floor());
            let (dx, dy) = (x + 1. - p.x, y + 1. - p.y);
            let (ax, ay) = (segment(dx.abs()), segment(dy.abs()));
            let corner = if dx * dx + dy * dy >= 0.25 {
                0.
            } else {
                (ax + ay) * 0.5 + dx.abs() * dy.abs() - std::f64::consts::PI / 16.
            };
            let flip = usize::from(dx < 0.) + 2 * usize::from(dy < 0.);
            let mut alpha = [0; 4];
            let inside = clip.contains_rect(Rect::new(x, y, x + 2., y + 2.));
            for (i, area) in [std::f64::consts::PI / 4. - ax - ay + corner, ax - corner, ay - corner, corner]
                .into_iter()
                .enumerate()
            {
                let j = i ^ flip;
                let coverage = if inside {
                    area
                } else {
                    let x = x + (j & 1) as f64;
                    let y = y + (j >> 1) as f64;
                    Rect::new(x, y, x + 1., y + 1.).intersect(clip).area() * area
                };
                alpha[j] = (coverage * 255.).round() as u8;
            }
            Some(Self {
                x: x as i32,
                y: y as i32,
                alpha,
            })
        }
        #[inline]
        fn paint(self, pixels: &mut Pixmap, color: Color) {
            let (w, h) = (usize::from(pixels.width()), usize::from(pixels.height()));
            let pixels = pixels.data_as_u8_slice_mut().as_chunks_mut::<4>().0;
            for (j, a) in self.alpha.into_iter().enumerate() {
                let x = (self.x + (j & 1) as i32) as usize;
                let y = (self.y + (j >> 1) as i32) as usize;
                if a != 0 && x < w && y < h {
                    over(&mut pixels[y * w + x], color, a);
                }
            }
        }
    }

    // Keep threads across decode blocks. Each lane has at most one item
    // in flight; collect its result in source order before reusing it.
    type Task = Box<dyn FnOnce() + Send>;
    #[derive(Default)]
    struct Lane {
        tx: Option<std::sync::mpsc::SyncSender<Task>>,
        thread: Option<std::thread::JoinHandle<()>>,
    }
    impl Lane {
        fn submit<T: Send + 'static>(&mut self, work: impl FnOnce() -> T + Send + 'static) -> std::sync::mpsc::Receiver<T> {
            #[cfg(feature = "threads")]
            if self.tx.is_none() {
                let (tx, rx) = std::sync::mpsc::sync_channel::<Task>(1);
                if let Ok(worker) = std::thread::Builder::new().spawn(move || {
                    for task in rx {
                        task();
                    }
                }) {
                    self.thread = Some(worker);
                    self.tx = Some(tx);
                }
            }
            let (tx, rx) = std::sync::mpsc::channel();
            let task = move || {
                let _ = tx.send(work());
            };
            if let Some(queue) = &self.tx {
                queue.send(Box::new(task)).unwrap();
            } else {
                task();
            }
            rx
        }
    }
    impl Drop for Lane {
        fn drop(&mut self) {
            self.tx.take();
            if let Some(worker) = self.thread.take() {
                let _ = worker.join();
            }
        }
    }

    fn dots(
        ops: &mut TypedIter<'_>,
        pixels: &mut Pixmap,
        pool: &mut [Lane],
        t: Affine,
        clip: Rect,
        color: Color,
        round: bool,
    ) -> usize {
        let project = move |x, y| if round { Dot::new(t * Point::new(x, y), clip) } else { None };
        if pool.len() < 2 {
            return ops.points(|x, y| {
                if let Some(dot) = project(x, y) {
                    dot.paint(pixels, color);
                }
            });
        }
        let mut jobs = Vec::new();
        let parts = ops.point_parts(pool.len());
        for (part, lane) in parts.into_iter().zip(pool) {
            let bytes = part.to_vec();
            jobs.push(lane.submit(move || {
                let mut stamps = Vec::new();
                let mut iter = TypedIter::new(&bytes);
                let n = iter.points(|x, y| {
                    if let Some(dot) = project(x, y) {
                        stamps.push(dot);
                    }
                });
                (iter.offset(), bytes.len(), n, stamps)
            }));
        }
        let mut count = 0;
        let mut contiguous = true;
        for job in jobs {
            // Drain even a rejected suffix before the next block can reuse
            // those workers. Only the validated prefix can affect pixels.
            let (used, len, n, stamps) = job.recv().unwrap();
            if !contiguous {
                continue;
            }
            count += n;
            for stamp in stamps {
                stamp.paint(pixels, color);
            }
            ops.advance(used);
            contiguous = used + 1 == len;
        }
        count
    }
    fn segment(distance: f64) -> f64 {
        0.25 * (2. * distance).clamp(0., 1.).acos() - distance * (0.25 - distance * distance).max(0.).sqrt()
    }

    impl<'a> Device<'a> for Surface<'_, '_> {
        fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
            self.valid = self.valid
                && if !self.mask.is_empty() {
                    match mode {
                        DrawMode::Stroke(s) => self.stroke_chunk(path, props.clone(), s),
                        _ => false,
                    }
                } else {
                    self.path(path, &props, mode)
                };
            if !self.mask.is_empty() && self.valid {
                self.gather(true);
                self.settle();
                self.lanes.clear();
                let color = solid(&props).unwrap();
                for (dst, a) in self
                    .pixels
                    .data_as_u8_slice_mut()
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(self.mask.drain(..))
                {
                    if a != 0 {
                        over(dst, color, a);
                    }
                }
            }
        }
        fn push_clip_rect(&mut self, rect: &Rect) {
            self.valid &= self.clip.is_none();
            // On whole pixels, as the canvas clips (`crate::display::pixel_clip`).
            let rect = crate::display::pixel_clip(Affine::IDENTITY, *rect).unwrap_or(rect.abs());
            self.clip = Some(rect.intersect(self.target));
            self.r.global.guard.account(5, 0);
        }
        fn pop_clip(&mut self) {
            self.clip = None;
        }
        fn push_clip_path(&mut self, _: &ClipPath) {
            self.valid = false;
        }
        fn draw_image(&mut self, _: hayro_interpret::Image<'a, '_>, _: ImageDrawProps<'a>) {
            self.valid = false;
        }
        fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {
            self.valid = false;
        }
        fn pop_transparency_group(&mut self) {
            self.valid = false;
        }
        fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) {
            self.valid = false;
        }
    }

    impl<'a> StreamDevice<'a> for Surface<'_, '_> {
        fn supported(&self) -> bool {
            self.valid
        }
        fn points(&mut self, ops: &mut TypedIter<'_>, props: DrawProps<'a>, stroke: &StrokeProps) {
            let Some(color) = solid(&props) else {
                self.valid = false;
                return;
            };
            let t = props.transform;
            let clip = self.clip.unwrap_or(self.target);
            let round = stroke.line_cap == kurbo::Cap::Round;
            if round && !round_point(t, stroke) {
                return;
            }
            let workers = if self.split {
                self.split = false;
                self.pool.len()
            } else {
                1
            };
            self.settle();
            let count = dots(ops, &mut self.pixels, &mut self.pool[..workers], t, clip, color, round);
            self.r.global.guard.stream(count * (size_of::<PathEl>() / 2 + 1));
        }
        fn stroke_chunk(&mut self, path: &BezPath, props: DrawProps<'a>, s: &StrokeProps) -> bool {
            if self.clip.is_some() || solid(&props).is_none() {
                return false;
            }
            let t = props.transform;
            let stroke = self.r.stroke_spec(s, false).stroke(&t);
            let extent = stroke.width
                * 0.5
                * if stroke.join == kurbo::Join::Miter {
                    stroke.miter_limit.max(2.)
                } else {
                    2.
                };
            let guard = &self.r.global.guard;
            guard.check_cancelled();
            let (w, h) = (self.pixels.width(), self.pixels.height());
            let mask_size = if self.mask.is_empty() { usize::from(w) * usize::from(h) } else { 0 };

            // Never hand the stroker a path with unbounded tile expansion.
            // In particular a page-spanning compound fill must reach the
            // ordinary band renderer, not be expanded as a speculative stroke.
            // Accumulate coverage rather than painting subpaths separately:
            // an undashed stroke has nonnegative winding, and overlapping
            // parts of one stroke must not darken antialiased pixels twice.
            let mut visible = Vec::new();
            let mut cost = 0u64;
            for sub in path.subpaths() {
                // Open subpaths can have lone coincident endpoints. Their
                // cap rules differ from the special case of a single point.
                if !matches!(sub.last(), Some(PathEl::ClosePath)) {
                    return false;
                }
                let b = t.transform_rect_bbox(sub.bounding_box().inflate(extent, extent));
                if !b.overlaps(self.target) {
                    continue;
                }
                if !b.is_finite() {
                    return false;
                }
                let area = b.intersect(self.target).expand().area() as u64;
                cost = cost.saturating_add(area.saturating_mul(sub.len() as u64));
                if cost > guard.budget {
                    return false;
                }
                visible.push(sub);
            }
            // This may still turn out to be a fill, a clip or an unpainted
            // path. Never trip the shared guard on speculative stroke work:
            // let the regular interpreter charge the actual operation.
            let samples = size_of_val(path.elements()) / 4 + 1 + mask_size;
            if (guard.samples.get() + samples as u64) / 256 + cost / 256 > guard.left() {
                return false;
            }
            guard.stream(samples);
            guard.account(cost / 256, 0);
            if mask_size != 0 {
                self.mask.resize(mask_size, 0);
            }
            if visible.is_empty() {
                return true;
            }
            let level = self.r.ctx.render_settings().level;
            let workers = self.pool.len().min(visible.len().div_ceil(256));
            if workers == 1 {
                let elements = visible.iter().flat_map(|s| s.iter().copied());
                self.strips.clear();
                self.generator.generate_stroked_path(elements, &stroke, t, None, &mut self.strips, None);
                self.apply([0; 4]);
                return true;
            }
            let stride = visible.len().div_ceil(workers);
            // As for fills, one chunk a lane.
            while self.coverage.len() + workers > self.pool.len() {
                if let Ok((generator, mut strips)) = self.coverage.remove(0).recv() {
                    std::mem::swap(&mut self.strips, &mut strips);
                    self.apply([0; 4]);
                    std::mem::swap(&mut self.strips, &mut strips);
                    self.lanes.push((generator, strips));
                }
            }
            for (lane, subs) in self.pool.iter_mut().zip(visible.chunks(stride)) {
                let (mut generator, mut strips) = self
                    .lanes
                    .pop()
                    .unwrap_or_else(|| (StripGenerator::new(w, h, level), StripStorage::default()));
                let path: Vec<_> = subs.iter().flat_map(|s| s.iter().copied()).collect();
                let stroke = stroke.clone();
                self.coverage.push(lane.submit(move || {
                    strips.clear();
                    generator.generate_stroked_path(path, &stroke, t, None, &mut strips, None);
                    (generator, strips)
                }));
            }
            // Keep reading while the lanes work: the mask only has to be complete
            // when the stroke paints.
            self.gather(false);
            true
        }
        fn glyph(&mut self, glyph: &OutlineGlyph, id: u128, transform: Affine, color: Color) {
            if self.clip.is_some() || !self.r.global.hinting || color[3] != 255 || !transform.is_finite() {
                self.valid = false;
                return;
            }
            let r = self.r;
            r.global.guard.stream(8);
            let code = glyph.char_code() as usize;
            glyph::Stamp::prepare(r, glyph, id, transform, &mut self.stamps[code]);
            let size = (self.pixels.width(), self.pixels.height());
            match self.stamps[code].as_mut().unwrap().bitmap(r, size, transform) {
                Some(Some((g, x, y))) => {
                    self.settle();
                    glyph::Stamp::blit(r, &g, x, y, &mut self.pixels, color);
                }
                Some(None) => {
                    if self.stamps[code].as_ref().is_some_and(glyph::Stamp::blank) {
                        self.blank.blank().mark(code as u8);
                    }
                }
                None => {
                    r.global.guard.charge(8);
                    let stamp = self.stamps[code].as_ref().unwrap();
                    let transform = stamp.outline_transform(transform);
                    self.strips.clear();
                    self.generator
                        .generate_filled_path(stamp.outline().iter(), Fill::NonZero, transform, None, &mut self.strips, None);
                    self.apply(color);
                }
            }
        }
    }
}
