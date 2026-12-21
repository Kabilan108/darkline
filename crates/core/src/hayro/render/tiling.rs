use super::Renderer;

use hayro_interpret::CacheKey;
use hayro_interpret::pattern::TilingPattern;
use hayro_interpret::util::x_y_advances;
use kurbo::{Affine, Rect};
use std::ops::{Range, RangeInclusive};
use std::sync::Arc;
use vello_cpu::peniko::{ImageQuality, ImageSampler};
use vello_cpu::{Image, ImageSource, Pixmap, peniko};

mod cell;

#[derive(Hash, PartialEq, Eq)]
pub(super) struct Key {
    pattern: u128,
    window: u128,
    stroke: bool,
    highlight: bool,
    glyph: bool,
    shape: bool,
}

/// The most cells drawn per axis. A cell is placed at a multiple of the step, so the topmost
/// copies (the ones drawn last, over the earlier ones) are all that can be seen; a legitimate
/// pattern needs a handful. Without the bound a `/BBox` billions of steps wide is billions of
/// empty-cell interpretations, which neither the drawing budget nor cancelling stop on their
/// own (both are charged only on device draw calls, and an empty cell makes none).
const MAX_TILE_COPIES_PER_AXIS: i32 = 32;

impl Renderer<'_> {
    pub(crate) fn tiling_paint(
        &mut self,
        t: &TilingPattern<'_>,
        area: Rect,
        is_stroke: bool,
    ) -> (Image, Affine) {
        if self.global.aliasing_threshold.is_none()
            && !self.inside_pattern
            && let Some(image) = self.integrated_tile(t, area, is_stroke)
        {
            return image;
        }
        let area = t.matrix.inverse().transform_rect_bbox(area);
        let (x_advance, y_advance) = x_y_advances(&t.matrix);
        let x = TileAxis::new(
            x_advance.length(),
            t.bbox.x0..t.bbox.x1,
            t.x_step,
            area.x0..area.x1,
        );
        let y = TileAxis::new(
            y_advance.length(),
            t.bbox.y0..t.bbox.y1,
            t.y_step,
            area.y0..area.y1,
        );

        let image = Image {
            image: ImageSource::Pixmap(Arc::new(self.render_tiling(t, &x, &y, is_stroke))),
            sampler: ImageSampler {
                x_extend: x.extend,
                y_extend: y.extend,
                quality: if self.global.aliasing_threshold.is_some() {
                    ImageQuality::Low
                } else {
                    ImageQuality::Medium
                },
                alpha: t.opacity,
            },
        };
        let transform = t.matrix
            * Affine::translate((x.start, y.start))
            * Affine::scale_non_uniform(1.0 / x.scale, 1.0 / y.scale);

        (image, transform)
    }

    fn integrated_tile(
        &mut self,
        t: &TilingPattern<'_>,
        area: Rect,
        stroke: bool,
    ) -> Option<(Image, Affine)> {
        let visible = self.visible_bounds().intersect(area);
        if visible.is_zero_area() || !visible.is_finite() {
            return None;
        }
        let mut window = visible.expand();
        // Integer translations preserve pixel footprints. Materialise at most
        // one period per such axis, even for a page-sized fill.
        let [a, b, c, d, ..] = t.matrix.as_coeffs();
        let axis_aligned = (b == 0. && c == 0.) || (a == 0. && d == 0.);
        let (sx, sy) = (f64::from(t.x_step.abs()), f64::from(t.y_step.abs()));
        let repeat = |period: f64, start: f64, end: &mut f64| {
            if axis_aligned && period >= 1. && period.fract() == 0. && period < *end - start {
                *end = start + period;
                peniko::Extend::Repeat
            } else {
                peniko::Extend::Pad
            }
        };
        let x_extend = repeat(a.abs() * sx + c.abs() * sy, window.x0, &mut window.x1);
        let y_extend = repeat(b.abs() * sx + d.abs() * sy, window.y0, &mut window.y1);
        let key = Key {
            pattern: t.cache_key(),
            window: window.cache_key(),
            stroke,
            highlight: self.is_highlight(),
            glyph: self.in_glyph_run,
            shape: self.shape != 0,
        };
        let pixmap = if let Some(hit) = self.tiles.get(&key).and_then(std::sync::Weak::upgrade) {
            hit
        } else {
            let pixels = window.area() as usize;
            // Float accumulation and the final RGBA8 image coexist during conversion.
            // Declining an optional texture must not invalidate the recording.
            if pixels.saturating_mul(20) > hayro_interpret::hayro_syntax::max_decoded_len()
                || !self.ctx.can_fit(pixels.saturating_mul(4))
            {
                return None;
            }
            let pixmap = Arc::new(cell::integrate(self, t, window, stroke)?);
            self.tiles.insert(key, Arc::downgrade(&pixmap));
            pixmap
        };
        let image = Image {
            image: ImageSource::Pixmap(pixmap),
            sampler: ImageSampler {
                x_extend,
                y_extend,
                quality: ImageQuality::Low,
                alpha: t.opacity,
            },
        };
        Some((image, Affine::translate(window.origin().to_vec2())))
    }

    fn render_tiling(&self, t: &TilingPattern<'_>, x: &TileAxis, y: &TileAxis, is_stroke: bool) -> Pixmap {
        let to_texture =
            Affine::scale_non_uniform(x.scale, y.scale) * Affine::translate((-x.start, -y.start));
        let mut ctx = self.child_context(x.size, y.size);
        let mut renderer = Renderer::new(&mut ctx, self.global);
        renderer.theme = self.theme;
        renderer.page_area = self.page_area;
        renderer.page_extent = self.page_extent;
        renderer.highlight_depth = usize::from(self.is_highlight());
        renderer.in_glyph_run = self.in_glyph_run;
        renderer.inside_pattern = true;

        for j in y.copies.clone() {
            for i in x.copies.clone() {
                // A cell can draw nothing, so no device call charges the budget or checks the
                // cancellation token inside the loop: charge a copy here, or a huge `/BBox`
                // spins with the render never cancelled.
                let _ = self.global.guard.charge(1);
                let offset = Affine::translate((f64::from(i) * x.step, f64::from(j) * y.step));
                t.interpret(&mut renderer, to_texture * offset, is_stroke);
            }
        }

        let mut pixmap = Pixmap::new(x.size, y.size);
        ctx.flush();
        ctx.render(&mut pixmap, &mut vello_cpu::Resources::default());

        pixmap
    }
}

struct TileAxis {
    start: f64,
    scale: f64,
    size: u16,
    step: f64,
    copies: RangeInclusive<i32>,
    extend: peniko::Extend,
}

impl TileAxis {
    fn new(scale: f64, cell: Range<f64>, step: f32, area: Range<f64>) -> Self {
        let step = f64::from(step.abs());
        let width = cell.end - cell.start;
        let visible = (area.end - area.start).max(0.0);
        let repeat = visible >= step;

        let scale = (step * scale).round().max(1.0) / step;

        if repeat {
            let from = (-width / step).floor() as i32 + 1;
            Self {
                start: cell.start,
                scale,
                // A cell wider than the u16 texture maximum clamps; wrapping would misrender it.
                size: (step * scale).round().max(1.0).min(f64::from(u16::MAX)) as u16,
                step,
                copies: from.max(-(MAX_TILE_COPIES_PER_AXIS - 1))..=0,
                extend: peniko::Extend::Repeat,
            }
        } else {
            let start = cell.start + ((area.start - cell.start) * scale).floor() / scale;
            let to = ((area.end - cell.start) / step).floor() as i32;

            Self {
                start,
                scale,
                size: ((area.end - start) * scale)
                    .ceil()
                    .max(1.0)
                    .min(f64::from(u16::MAX)) as u16,
                step,
                copies: (((area.start - cell.end) / step).ceil() as i32)
                    .max(to.saturating_sub(MAX_TILE_COPIES_PER_AXIS - 1))..=to,
                extend: peniko::Extend::Pad,
            }
        }
    }
}
