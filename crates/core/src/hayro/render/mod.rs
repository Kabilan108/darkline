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
        Self(std::rc::Rc::new(GuardInner { cancel, budget, max_calls, used: Default::default(), calls: Default::default(), samples: Default::default(), exceeded: Default::default(), cancelled: Default::default() }))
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
        }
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
        self.finish_batch();
        self.isolated(form)
    }

    fn draw_image(&mut self, image: hayro_interpret::Image<'a, '_>, props: ImageDrawProps<'a>) {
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
        let pixels = u64::from(image.width()) * u64::from(image.height());
        let units = 64 + pixels.min(max_decoded_len() as u64) / 256;
        let left = self.global.guard.left();
        let share = left / 2;
        if units <= left || share < SMALLEST_SHARE {
            if self.global.guard.charge(units) {
                return;
            }
            Self::draw_pdf_image(self, image, props, true);
        } else {
            if self.global.guard.charge(share) {
                return;
            }
            let bytes = usize::try_from((share - 64).saturating_mul(256)).unwrap_or(usize::MAX);
            with_max_decoded_len(bytes, || Self::draw_pdf_image(self, image, props, false));
        }
    }

    fn push_clip_path(&mut self, clip_path: &ClipPath) {
        if let Some(batch) = &mut self.batch {
            batch.get_mut().push(clip_path, &self.global.guard);
        } else {
            Self::push_clip_path(self, clip_path);
        }
    }

    fn push_clip_rect(&mut self, rect: &Rect) {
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
        self.finish_batch();
        Self::push_group(self, opacity, mask, blend_mode, isolated, knockout);
    }

    fn knocks_out(&self) -> bool {
        Self::knocks_out(self)
    }

    fn push_knockout_shape(&mut self) {
        self.finish_batch();
        Self::push_knockout_shape(self);
    }

    fn pop_knockout_shape(&mut self) {
        Self::pop_knockout_shape(self);
    }

    fn pop_clip(&mut self) {
        if let Some(batch) = &mut self.batch {
            batch.get_mut().pop();
        } else {
            Self::pop_clip(self);
        }
    }

    fn pop_transparency_group(&mut self) {
        Self::pop_transparency_group(self);
    }

    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, draw_mode: &DrawMode) {
        if let Some(batch) = &self.batch {
            if batch.borrow_mut().path(path, &props, draw_mode, self) {
                return;
            }
            self.finish_batch();
        }
        if self.global.guard.charge(path.elements().len() as u64 + 1) {
            return;
        }
        self.knock_out(|r| Self::draw_path(r, path, props.clone(), draw_mode));
    }

    fn draw_rect(&mut self, rect: &Rect, props: DrawProps<'a>, draw_mode: &DrawMode) {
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
            device.batch = batch::Batch::for_page(page, device.ctx, &global.guard, render_settings.paper);
        }
        if device.batch.is_some() {
            // A budget stop still returns what was drawn before it.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| interpret_page(page, &mut state, &mut device)));
            if let Err(payload) = result {
                if payload.is::<StopRender>() && !global.guard.cancelled.get() {
                    device.finish_batch();
                }
                std::panic::resume_unwind(payload);
            }
            device.finish_batch();
        } else {
            interpret_page(page, &mut state, &mut device);
        }

        if clip_crop_box {
            device.pop_clip();
        }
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
