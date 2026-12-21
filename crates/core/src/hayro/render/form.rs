use super::{FxHashMap, Renderer};
use hayro_interpret::{CacheKey, IsolatedForm};
use kurbo::{Affine, Rect};
use std::sync::Arc;
use vello_cpu::peniko::{Extend, ImageQuality, ImageSampler};
use vello_cpu::{Image, ImageSource, Pixmap};

#[derive(Default)]
pub(super) struct Cache {
    sources: FxHashMap<u128, bool>,
    surfaces: FxHashMap<(u128, u128, u16, u16, crate::PageTheme, bool, bool), Arc<Pixmap>>,
    pub(super) remaining: u64,
    seen: rustc_hash::FxHashSet<(u128, u128, u16, u16)>,
}

impl Renderer<'_> {
    pub(super) fn isolated(&mut self, form: &IsolatedForm<'_, '_>) -> bool {
        if self.inside_pattern
            || self.in_glyph_run
            || self.shape != 0
            || self.groups.iter().any(|g| g.knockout)
        {
            return false;
        }
        let Some(source) = form.source_key() else {
            return false;
        };
        let bounds = form.bounds;
        let transform = form.transform;
        let visible = transform
            .transform_rect_bbox(bounds)
            .intersect(self.visible_bounds());
        let guard = &self.global.guard;
        guard.charge(1);
        if visible.is_zero_area() {
            return true;
        }
        if !(bounds.width() > 0. && bounds.height() > 0. && transform.inverse().is_finite()) {
            return false;
        }

        // Keep the exact device lattice (including subpixel phase) for ordinary groups.
        // When expanding the graph would exhaust the page budget, evaluate
        // descendants on the group's own lattice and map that surface at each placement.
        let cache = &self.global.forms;
        let dense = if self.form_space {
            true
        } else {
            *cache.borrow_mut().sources.entry(source).or_insert_with(|| {
                form.exceeds_work(guard.max_calls, guard.budget, || guard.check_cancelled())
            })
        };
        if self.ctx.recording() {
            if dense {
                // The recorder cannot replay a group raster at a different resolution.
                self.ctx.unsupported("isolated group raster");
            }
            return dense;
        }
        let target = visible.expand();
        let (width, height, local, placement) = if self.form_space {
            let [a, b, c, d, ..] = transform.as_coeffs();
            let w = (a.hypot(b) * bounds.width()).ceil();
            let h = (c.hypot(d) * bounds.height()).ceil();
            // Only cache contracting groups. A small window onto an enormous form
            // must never allocate the offscreen portion.
            if !(w > 0. && h > 0. && w <= f64::from(self.ctx.width()) && h <= f64::from(self.ctx.height())) {
                return false;
            }
            let local = Affine::scale_non_uniform(w / bounds.width(), h / bounds.height())
                * Affine::translate(-bounds.origin().to_vec2());
            (w as u16, h as u16, local, transform * local.inverse())
        } else {
            let placement = Affine::translate(target.origin().to_vec2());
            (
                target.width() as u16,
                target.height() as u16,
                placement.inverse() * transform,
                placement,
            )
        };
        let highlight = self.theme == crate::PageTheme::Night && self.highlight_depth != 0;
        let key = (
            source,
            local.cache_key(),
            width,
            height,
            self.theme,
            highlight,
            self.form_space,
        );
        // Most groups occur once. Keep those on the direct vector path, and
        // don't pay for a surface until its exact lattice recurs.
        if !dense && cache.borrow_mut().seen.insert((source, key.1, width, height)) {
            return false;
        }
        let hit = cache.borrow().surfaces.get(&key).cloned();
        let surface = if let Some(surface) = hit {
            surface
        } else {
            let pixels = u64::from(width) * u64::from(height);
            // Across all groups keep at most one extra page of cached source pixels.
            if !dense && pixels > cache.borrow().remaining {
                return false;
            }
            guard.charge(pixels / 256);
            let mut ctx = self.child_context(width, height);
            let mut child = Renderer::new(&mut ctx, self.global);
            child.theme = self.theme;
            child.page_area = self.page_area;
            child.page_extent = self.page_extent;
            child.highlight_depth = usize::from(highlight);
            child.form_space = dense;
            let rect = Rect::new(0., 0., f64::from(width), f64::from(height));
            form.interpret(&mut child, local, rect);
            let mut pix = Pixmap::new(width, height);
            ctx.flush();
            ctx.render(&mut pix, &mut vello_cpu::Resources::default());
            let surface = Arc::new(pix);
            let mut cache = cache.borrow_mut();
            if pixels <= cache.remaining {
                cache.remaining -= pixels;
                cache.surfaces.insert(key, surface.clone());
            }
            surface
        };
        // The caller's group owns opacity, mask, blend mode and backdrop. No
        // instance state can leak into the cached transparent source.
        self.ctx.reset_mask();
        self.ctx.set_tint(None);
        self.ctx.set_blend_mode(Default::default());
        self.ctx.set_transform(transform);
        self.ctx.set_paint_transform(transform.inverse() * placement);
        self.ctx.set_paint(Image {
            image: ImageSource::Pixmap(surface),
            sampler: ImageSampler {
                x_extend: Extend::Pad,
                y_extend: Extend::Pad,
                quality: if self.form_space {
                    ImageQuality::Medium
                } else {
                    ImageQuality::Low
                },
                alpha: 1.,
            },
        });
        self.ctx.fill_rect(&bounds);
        true
    }
}
