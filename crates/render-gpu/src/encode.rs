//! A core display list replayed into a vello scene.

use reader_core::display::vello_cpu::peniko::{self, BlendMode, Compose, Fill, ImageAlphaType, ImageBrush, ImageData, ImageFormat, Mix};
use reader_core::display::vello_cpu::kurbo::{Affine, BezPath, Rect, Shape as _, Stroke};
use reader_core::display::vello_cpu::{ImageSource, PaintType, Pixmap, Tint, TintMode};
use reader_core::display::Sink;
use reader_core::PageTheme;
use std::collections::HashMap;
use std::sync::Arc;
use vello::Scene;

/// A pixmap's bytes as a blob without copying them.
struct PixmapBytes(Arc<Pixmap>);

impl AsRef<[u8]> for PixmapBytes {
    fn as_ref(&self) -> &[u8] {
        self.0.data_as_u8_slice()
    }
}

/// Images seen so far, by pixmap and tint, so each is one blob (vello keeps one atlas entry
/// per blob across frames).
#[derive(Default)]
pub(crate) struct Images {
    map: HashMap<(usize, Option<[u8; 4]>), ImageData>,
    pub(crate) bytes: usize,
    pub(crate) regions: Vec<Rect>,
}

impl Images {
    fn get(&mut self, px: &Arc<Pixmap>, tint: Option<Tint>) -> ImageData {
        let tkey = tint.map(|t| t.color.to_rgba8().to_u8_array());
        let key = (Arc::as_ptr(px) as usize, tkey);
        if let Some(d) = self.map.get(&key) {
            return d.clone();
        }
        let (w, h) = (px.width() as u32, px.height() as u32);
        let data = match tint {
            None => peniko::Blob::new(Arc::new(PixmapBytes(px.clone()))),
            Some(t) => {
                self.bytes += px.data_as_u8_slice().len();
                peniko::Blob::new(Arc::new(tinted(px, t)))
            }
        };
        let d = ImageData { data, format: ImageFormat::Rgba8, alpha_type: ImageAlphaType::AlphaPremultiplied, width: w, height: h };
        self.map.insert(key, d.clone());
        d
    }
}

/// vello has no tints: apply one to a copy (premultiplied).
fn tinted(px: &Pixmap, t: Tint) -> Vec<u8> {
    let c = t.color.premultiply().to_rgba8().to_u8_array();
    let mut out = px.data_as_u8_slice().to_vec();
    for p in out.as_chunks_mut::<4>().0 {
        match t.mode {
            TintMode::AlphaMask => {
                let a = p[3] as u32;
                for i in 0..4 {
                    p[i] = ((c[i] as u32 * a + 127) / 255) as u8;
                }
            }
            TintMode::Multiply => {
                for i in 0..4 {
                    p[i] = ((p[i] as u32 * c[i] as u32 + 127) / 255) as u8;
                }
            }
        }
    }
    out
}

/// The device pixels vello_cpu covers filling `r` with `t` aliased at `threshold`: those whose
/// coverage, rounded to 8 bits, reaches it. `None` where `t` turns it off the axes, or it's thinner
/// than a pixel (both edges can fall in one pixel, which then covers less than either edge says:
/// those stay antialiased).
fn aliased_rect(t: Affine, r: Rect, threshold: u8) -> Option<Rect> {
    let [a, b, c, d, _, _] = t.as_coeffs();
    if !((b == 0.0 && c == 0.0) || (a == 0.0 && d == 0.0)) {
        return None;
    }
    let r = t.transform_rect_bbox(r);
    if !(r.width() >= 1.0 && r.height() >= 1.0) {
        return None;
    }
    let least = ((f64::from(threshold) - 0.5) / 255.0).max(0.0);
    let snapped = Rect::new((r.x0 + least).floor(), (r.y0 + least).floor(), (r.x1 - least).ceil(), (r.y1 - least).ceil());
    let finite = [snapped.x0, snapped.y0, snapped.x1, snapped.y1].iter().all(|v| v.is_finite());
    (finite && snapped.x1 > snapped.x0 && snapped.y1 > snapped.y0).then_some(snapped)
}

/// A layer open in the scene: a clip (its fill rule, transform and shape, to open it again) or
/// a group.
enum Open {
    Clip(Fill, Affine, BezPath),
    Group,
}

/// Records sink calls into a scene, tracking the state vello takes per call.
pub(crate) struct Encoder<'a> {
    pub(crate) scene: &'a mut Scene,
    pub(crate) images: &'a mut Images,
    /// Applied in front of every transform (list space to the scene's space).
    view: Affine,
    /// The page in list space, for layers without a clip.
    bounds: Rect,
    transform: Affine,
    fill: Fill,
    theme: PageTheme,
    paint: PaintType,
    brush: Option<peniko::Brush>,
    paint_transform: Affine,
    stroke: Stroke,
    blend: BlendMode,
    tint: Option<Tint>,
    aliasing: Option<u8>,
    /// The layers open now, innermost last.
    open: Vec<Open>,
    /// Draws vello can't do and dropped (external images).
    pub(crate) dropped: usize,
}

// Only the implicit black needs a themed value: the list already carries mapped paints.
fn default_paint(theme: PageTheme) -> PaintType {
    let [r, g, b, a] = theme.ink([0, 0, 0, 255], false);
    PaintType::Solid(peniko::Color::from_rgba8(r, g, b, a))
}

impl<'a> Encoder<'a> {
    pub(crate) fn new(scene: &'a mut Scene, images: &'a mut Images, view: Affine, bounds: Rect, theme: PageTheme) -> Self {
        Self {
            scene,
            images,
            view,
            bounds,
            transform: Affine::IDENTITY,
            fill: Fill::NonZero,
            theme,
            paint: default_paint(theme),
            brush: None,
            paint_transform: Affine::IDENTITY,
            stroke: Stroke::default(),
            blend: BlendMode::default(),
            tint: None,
            aliasing: None,
            open: Vec::new(),
            dropped: 0,
        }
    }

    fn brush(&mut self) -> Option<peniko::Brush> {
        if self.brush.is_none() {
            self.brush = match &self.paint {
                PaintType::Solid(c) => Some(peniko::Brush::Solid(*c)),
                PaintType::Gradient(g) => Some(peniko::Brush::Gradient(g.clone())),
                PaintType::Image(img) => match &img.image {
                    ImageSource::Pixmap(px) => {
                        let image = self.images.get(px, self.tint);
                        Some(peniko::Brush::Image(ImageBrush { image, sampler: img.sampler }))
                    }
                    _ => None,
                },
            };
        }
        self.brush.clone()
    }

    fn t(&self) -> Affine {
        self.view * self.transform
    }

    fn brush_transform(&self) -> Option<Affine> {
        (self.paint_transform != Affine::IDENTITY).then_some(self.paint_transform)
    }

    /// Non-isolated blending: vello blends only in layers, so a draw with a blend mode gets its
    /// own layer clipped to its shape.
    fn blended(&self) -> bool {
        self.blend.mix != Mix::Normal || self.blend.compose != Compose::SrcOver
    }

    fn draw(&mut self, shape: &impl vello::kurbo::Shape, stroke: bool) {
        let Some(brush) = self.brush() else {
            self.dropped += 1;
            return;
        };
        let t = self.t();
        let bt = self.brush_transform();
        // Record image paints, never glyph bitmaps tinted by the text renderer. Keep a
        // conservative union as the last region on pages with many embedded pictures.
        if matches!(brush, peniko::Brush::Image(_)) && self.tint.is_none() {
            let rect = t.transform_rect_bbox(shape.bounding_box()).intersect(self.bounds);
            if rect.width() > 0.0 && rect.height() > 0.0 {
                if let Some(last) = self.images.regions.get_mut(9) {
                    *last = last.union(rect);
                } else {
                    self.images.regions.push(rect);
                }
            }
        }
        if !self.blended() {
            self.paint_shape(shape, stroke, t, &brush, bt);
            return;
        }
        // vello's layers are all isolated, clips too: a blended draw inside a clip would blend
        // with the clip's empty layer, not the page under it (a highlight's Multiply came out as
        // a plain fill over its words). The clips open on top close first; the blended layer
        // opens clipped by the outermost of them, the others inside it; then they open again.
        let n = self.open.iter().rev().take_while(|o| matches!(o, Open::Clip(..))).count();
        let clips: Vec<(Fill, Affine, BezPath)> = self.open[self.open.len() - n..]
            .iter()
            .filter_map(|o| if let Open::Clip(f, ct, p) = o { Some((*f, *ct, p.clone())) } else { None })
            .collect();
        for _ in 0..n {
            self.scene.pop_layer();
        }
        match clips.first() {
            Some((f, ct, p)) => self.scene.push_layer(*f, self.blend, 1.0, *ct, p),
            None => {
                let clip = shape.bounding_box();
                let clip = if stroke { clip.inflate(self.stroke.width * 2.0 + 1.0, self.stroke.width * 2.0 + 1.0) } else { clip };
                self.scene.push_layer(Fill::NonZero, self.blend, 1.0, t, &clip);
            }
        }
        for (f, ct, p) in clips.iter().skip(1) {
            self.scene.push_clip_layer(*f, *ct, p);
        }
        self.paint_shape(shape, stroke, t, &brush, bt);
        for _ in 0..clips.len().max(1) {
            self.scene.pop_layer();
        }
        for (f, ct, p) in &clips {
            self.scene.push_clip_layer(*f, *ct, p);
        }
    }

    fn paint_shape(&mut self, shape: &impl vello::kurbo::Shape, stroke: bool, t: Affine, brush: &peniko::Brush, bt: Option<Affine>) {
        if stroke {
            self.scene.stroke(&self.stroke, t, brush, bt, shape);
        } else {
            self.scene.fill(self.fill, t, brush, bt, shape);
        }
    }
}

impl Sink for Encoder<'_> {
    fn set_transform(&mut self, t: Affine) {
        self.transform = t;
    }
    fn set_fill_rule(&mut self, f: Fill) {
        self.fill = f;
    }
    fn set_paint(&mut self, p: &PaintType) {
        self.paint = p.clone();
        self.brush = None;
    }
    fn set_paint_transform(&mut self, t: Affine) {
        self.paint_transform = t;
    }
    fn set_stroke(&mut self, s: &Stroke) {
        self.stroke = s.clone();
    }
    fn set_blend_mode(&mut self, b: BlendMode) {
        self.blend = b;
    }
    fn set_tint(&mut self, t: Option<Tint>) {
        if self.tint != t {
            self.tint = t;
            self.brush = None;
        }
    }
    fn set_aliasing_threshold(&mut self, a: Option<u8>) {
        self.aliasing = a;
    }
    fn reset_state(&mut self) {
        self.transform = Affine::IDENTITY;
        self.fill = Fill::NonZero;
        self.paint = default_paint(self.theme);
        self.brush = None;
        self.paint_transform = Affine::IDENTITY;
        self.stroke = Stroke::default();
        self.blend = BlendMode::default();
        self.tint = None;
        self.aliasing = None;
    }
    fn fill_path(&mut self, p: &BezPath) {
        self.draw(p, false);
    }
    fn stroke_path(&mut self, p: &BezPath) {
        self.draw(p, true);
    }
    fn fill_rect(&mut self, r: &Rect) {
        // vello anti-aliases everything. Where the CPU draws a rectangle aliased (images), it
        // covers every pixel it touches: fill those pixels' rectangle, so images placed edge to
        // edge overlap by the shared pixel rather than each covering part of it over paper (a
        // light line at every join).
        let t = self.t();
        let local = self.aliasing.and_then(|a| aliased_rect(t, *r, a)).map(|device| t.inverse().transform_rect_bbox(device));
        match local.filter(|l| [l.x0, l.y0, l.x1, l.y1].iter().all(|v| v.is_finite())) {
            Some(local) => self.draw(&local, false),
            None => self.draw(r, false),
        }
    }
    fn push_clip_path(&mut self, p: &BezPath) {
        self.scene.push_clip_layer(self.fill, self.t(), p);
        self.open.push(Open::Clip(self.fill, self.t(), p.clone()));
    }
    fn push_clip_rect(&mut self, r: &Rect) {
        // On whole pixels of the list, as the CPU clips (every pixel it covers).
        let (t, r) = match reader_core::display::pixel_clip(self.t(), *r) {
            Some(device) => (Affine::IDENTITY, device),
            None => (self.t(), *r),
        };
        self.scene.push_clip_layer(Fill::NonZero, t, &r);
        self.open.push(Open::Clip(Fill::NonZero, t, r.to_path(0.01)));
    }
    fn pop_clip(&mut self) {
        self.scene.pop_layer();
        self.open.pop();
    }
    fn push_layer(&mut self, clip: Option<&BezPath>, blend: Option<BlendMode>, opacity: Option<f32>) {
        let blend = blend.unwrap_or_default();
        let alpha = opacity.unwrap_or(1.0);
        match clip {
            Some(c) => self.scene.push_layer(self.fill, blend, alpha, self.t(), c),
            None => self.scene.push_layer(Fill::NonZero, blend, alpha, self.view, &self.bounds),
        }
        self.open.push(Open::Group);
    }
    fn pop_layer(&mut self) {
        self.scene.pop_layer();
        self.open.pop();
    }
}
