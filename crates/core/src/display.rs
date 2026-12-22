//! Display lists for rasterisers outside this crate (the GPU renderer in `reader-render-gpu`).
//!
//! A [`PageList`] is a page interpreted once at a scale and kept as drawing operations in that
//! scale's device pixels (the same lists the CPU tiles replay).
//! [`PageList::replay`] hands the operations that touch a region to a [`Sink`] in order. The
//! paint, stroke and path types are vello_cpu's, re-exported as [`vello_cpu`], so a sink
//! converts them to its own renderer's.

use crate::hayro::render::record::DisplayList;
use std::sync::Arc;

pub use vello_cpu;
use vello_cpu::kurbo::{Affine, BezPath, Rect, Stroke};
use vello_cpu::peniko::{BlendMode, Fill};
use vello_cpu::{PaintType, Tint};

/// How to record a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListOptions {
    /// Draw annotation appearances (form fields, stamps).
    pub annotations: bool,
    pub theme: crate::PageTheme,
    /// Draw notes, which keep one size at any zoom (`RenderRequest::no_zoom`).
    pub no_zoom: bool,
    /// Glyphs as outlines instead of cached bitmaps, so the list stays sharp when drawn at
    /// another scale. The CPU tiles use bitmaps (`false`).
    pub vector_glyphs: bool,
}

impl Default for ListOptions {
    fn default() -> Self {
        Self { theme: crate::PageTheme::Original, annotations: true, no_zoom: true, vector_glyphs: true }
    }
}

/// Receives a list's operations. State calls come before the drawing they apply to; a
/// renderer's state starts at its defaults (identity transform, non-zero fill, opaque black
/// paint, default stroke, normal blending, no tint, anti-aliased) and `reset_state` returns
/// to them. Pushes and pops are balanced.
pub trait Sink {
    fn set_transform(&mut self, t: Affine);
    fn set_fill_rule(&mut self, f: Fill);
    fn set_paint(&mut self, p: &PaintType);
    fn set_paint_transform(&mut self, t: Affine);
    fn set_stroke(&mut self, s: &Stroke);
    fn set_blend_mode(&mut self, b: BlendMode);
    fn set_tint(&mut self, t: Option<Tint>);
    fn set_aliasing_threshold(&mut self, a: Option<u8>);
    fn reset_state(&mut self);
    fn fill_path(&mut self, p: &BezPath);
    fn stroke_path(&mut self, p: &BezPath);
    fn fill_rect(&mut self, r: &Rect);
    fn push_clip_path(&mut self, p: &BezPath);
    fn push_clip_rect(&mut self, r: &Rect);
    fn pop_clip(&mut self);
    fn push_layer(&mut self, clip: Option<&BezPath>, blend: Option<BlendMode>, opacity: Option<f32>);
    fn pop_layer(&mut self);
}

/// Where an axis-aligned rectangular clip drawn with `t` lands, on whole device pixels: every pixel
/// it covers, as PDFium clips to rectangles, so the edges are those of what's drawn inside. An
/// antialiased clip covers only its part of an edge pixel, so content clipped on both sides of a
/// shared fractional edge left paper showing between them (images placed edge to edge, each
/// clipped to its own rectangle: a light line at every join, up to 164 on gray 48); now the later
/// covers the pixel, as without the clips. Rounded to the nearest boundary instead, a stroke along
/// the clip's edge could round away (a map's frame on pdf.js's issue1905.pdf). Across less than a
/// pixel a clip keeps its edges: snapped, underlines 0.4 px tall, each clipped to its own height
/// and widened to the thinnest stroke drawn, came out at full strength (bug1978317.pdf). `None` for
/// a clip that isn't axis-aligned there.
pub fn pixel_clip(t: Affine, r: Rect) -> Option<Rect> {
    let [a, b, c, d, _, _] = t.as_coeffs();
    if !((b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0)) {
        return None;
    }
    let r = t.transform_rect_bbox(r);
    if ![r.x0, r.y0, r.x1, r.y1].iter().all(|v| v.is_finite()) {
        return None;
    }
    // A pixel covered less than 1/255 stays out: a whole-pixel edge worked out in floating point
    // (72 * 1.3333) must not take in the next pixel's column.
    const LEAST: f64 = 1.0 / 255.0;
    // A pixel wide or wider by the same allowance, so a one-pixel clip snaps wherever it lands.
    let axis = |lo: f64, hi: f64| if hi - lo < 1.0 - LEAST { (lo, hi) } else { ((lo + LEAST).floor(), (hi - LEAST).ceil()) };
    let ((x0, x1), (y0, y1)) = (axis(r.x0, r.x1), axis(r.y0, r.y1));
    Some(Rect::new(x0, y0, x1, y1))
}

/// A recorded page. Cheap to clone, `Send + Sync`.
#[derive(Clone)]
pub struct PageList {
    pub(crate) list: Arc<DisplayList>,
    pub(crate) scale: f32,
    pub(crate) theme: crate::PageTheme,
    /// The layer state's fingerprint it was recorded with (`0`: every group on).
    pub(crate) layers: u64,
}

impl std::fmt::Debug for PageList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PageList({}x{} at {}, {} ops)", self.list.width, self.list.height, self.scale, self.list.len())
    }
}

impl PageList {
    /// Paints already carry this appearance. The compositor supplies its paper.
    pub fn theme(&self) -> crate::PageTheme {
        self.theme
    }

    /// The scale it was recorded at (device pixels per point).
    pub fn scale(&self) -> f32 {
        self.scale
    }
    /// The layer state it was recorded with; a list from another state draws other content.
    pub fn layers_fingerprint(&self) -> u64 {
        self.layers
    }
    /// The page's size in device pixels at that scale.
    pub fn size(&self) -> (u16, u16) {
        (self.list.width, self.list.height)
    }
    pub fn ops(&self) -> usize {
        self.list.len()
    }
    /// Estimated memory, images included.
    pub fn bytes(&self) -> usize {
        self.list.bytes
    }
    /// Hand the operations that touch `region` (device pixels at the list's scale; `None` for
    /// all) to `sink`. Transforms are in the list's device space: a sink drawing at another
    /// scale or offset multiplies its own view transform in front.
    pub fn replay(&self, sink: &mut dyn Sink, region: Option<Rect>) {
        self.list.visit(sink, region);
    }
}
