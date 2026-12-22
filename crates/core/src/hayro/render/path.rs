use super::{Renderer, convert_fill_rule};
use crate::hayro::raster::{ExactFill, exact_workers, paint_exact};
use hayro_interpret::util::RectExt;
use hayro_interpret::{BlendMode, DrawMode, DrawProps, FillRule, Paint, StrokeProps};
use kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape};
use std::f64::consts::SQRT_2;
use std::sync::Arc;
use vello_common::geometry::RectU16;
use vello_common::strip_generator::{GenerationMode, StripGenerator, StripStorage};
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::peniko::{self, Fill, ImageQuality, ImageSampler};
use vello_cpu::{Image, ImageSource, Pixmap};

/// Fills with fewer path elements stay on the rasteriser's analytic coverage, which antialiases
/// horizontal edges finer than `ExactFill`'s subscanlines; parts of such paths seldom overlap
/// inside a pixel.
const EXACT_ELEMENTS: usize = 4096;

const MIN_DASH_PERIOD: f32 = 0.1;
/// Strokes with more dashes than this along their whole length are dashed where visible only.
const MAX_DASHES: f64 = 100_000.0;

/// The dashes of `path` (under `stroke`'s pattern and offset) in the stretches crossing `view`,
/// each stretch dashed from the phase it has along the whole path; curves flattened within
/// `tolerance`.
fn visible_dashes(path: &BezPath, stroke: &kurbo::Stroke, view: Rect, tolerance: f64) -> BezPath {
    let mut pieces: Vec<(f64, BezPath)> = Vec::new();
    let (mut start, mut last, mut along) = (Point::ZERO, Point::ZERO, 0.0);
    let mut open = false;
    let segment = |a: Point, b: Point, along: &mut f64, pieces: &mut Vec<(f64, BezPath)>, open: &mut bool| {
        let len = a.distance(b);
        if let Some((t0, t1)) = clip_line(a, b, view) {
            let (p0, p1) = (a.lerp(b, t0), a.lerp(b, t1));
            if *open && t0 == 0.0 {
                pieces.last_mut().expect("open piece").1.line_to(p1);
            } else {
                let mut piece = BezPath::new();
                piece.move_to(p0);
                piece.line_to(p1);
                pieces.push((*along + t0 * len, piece));
            }
            *open = t1 == 1.0;
        } else {
            *open = false;
        }
        *along += len;
    };
    kurbo::flatten(path.iter(), tolerance, |el| match el {
        kurbo::PathEl::MoveTo(p) => {
            (start, last, open) = (p, p, false);
        }
        kurbo::PathEl::LineTo(p) => {
            segment(last, p, &mut along, &mut pieces, &mut open);
            last = p;
        }
        kurbo::PathEl::ClosePath => {
            segment(last, start, &mut along, &mut pieces, &mut open);
            last = start;
        }
        _ => {}
    });
    let period: f64 = stroke.dash_pattern.iter().map(|d| d.abs()).sum();
    let mut out = BezPath::new();
    for (at, piece) in pieces {
        let phase = (stroke.dash_offset + at).rem_euclid(period);
        out.extend(kurbo::dash(piece.into_iter(), phase, &stroke.dash_pattern));
    }
    out
}

/// The part of the line from `a` to `b` inside `r`, as parameters (Liang–Barsky).
fn clip_line(a: Point, b: Point, r: Rect) -> Option<(f64, f64)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.x - r.x0), (dx, r.x1 - a.x), (-dy, a.y - r.y0), (dy, r.y1 - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 { t0 = t0.max(t) } else { t1 = t1.min(t) }
        }
    }
    (t0 < t1).then_some((t0, t1))
}

/// The strip generator retains coverage, not the path. For a dense polyline
/// in a small box, charge for its alpha bytes in RGBA-sized units, plus
/// the transient geometry at the guard's byte rate. The immediate paths
/// have already streamed part of that cost. Keep the segment charge for
/// dashes, curves and round joins/caps, and paths too large for the queue.
pub(super) fn stroke_units(path: &BezPath, stroke: &StrokeProps, bounds: Rect, target: Rect, streamed: usize) -> u64 {
    let elements = path.elements();
    let count = elements.len() as u64;
    // A grazing stroke is still expanded in full before clipping.
    let pixels = if bounds.overlaps(target) { bounds.expand().area() as u64 } else { 0 };
    let coverage = pixels.div_ceil(4);
    if coverage < count && elements.len() <= super::QUEUED_ELEMENTS && bounds.is_finite()
        && stroke.dash_array.is_empty()
        && stroke.line_cap != kurbo::Cap::Round && stroke.line_join != kurbo::Join::Round
        && elements.iter().all(|el| matches!(el, PathEl::MoveTo(_) | PathEl::LineTo(_) | PathEl::ClosePath))
    {
        let transient = (size_of_val(elements) - streamed) as u64;
        count.min(coverage + transient.div_ceil(256))
    } else {
        count
    }
}

impl Renderer<'_> {
    /// A display list keeps geometry. On the direct page the rasteriser
    /// retains strips; Reuse::queue bounds the geometry awaiting its workers.
    pub(super) fn charge_path(&self, path: &BezPath, props: &DrawProps<'_>, mode: &DrawMode) {
        let guard = &self.global.guard;
        let elements = path.elements();
        let mut units = elements.len() as u64;
        if self.runs && elements.len() > 2
            && let DrawMode::Stroke(s) = mode
            && s.dash_array.is_empty()
            && props.soft_mask.is_none()
            && matches!(props.paint, Paint::Color(_))
        {
            let stroke = self.stroke_spec(s, false).stroke(&props.transform);
            let extent = stroke.width * 0.5 * stroke.miter_limit.max(SQRT_2);
            let bounds = props.transform.transform_rect_bbox(path.control_box().inflate(extent, extent));
            let target = Rect::new(0., 0., self.ctx.width().into(), self.ctx.height().into());
            units = stroke_units(path, s, bounds, target, 0);
        }
        guard.charge(units + 1);
    }

    pub(super) fn stroke_spec(&self, stroke_props: &StrokeProps, is_text: bool) -> StrokeSpec {
        StrokeSpec {
            line_width: stroke_props.line_width,
            // If we are stroking text, we reduce the threshold as it will otherwise lead to very
            // bold-looking text at low resolutions.
            threshold: if is_text { 0.25 } else { 1.0 },
            // Only enforce line width if not inside of pattern or type 3 glyph.
            widen: !self.inside_pattern && !self.in_type3_glyph,
            cap: stroke_props.line_cap,
            join: stroke_props.line_join,
            miter_limit: stroke_props.miter_limit,
            dash: stroke_props.dash_array.iter().map(|n| *n as f64).collect(),
            dash_offset: stroke_props.dash_offset,
        }
    }

    pub(super) fn set_stroke_properties(&mut self, stroke_props: &StrokeProps, is_text: bool) -> f32 {
        let spec = self.stroke_spec(stroke_props, is_text);
        // Dashes too fine to draw here show at a larger scale, where a stroke with that many is
        // dashed only where it's seen (`bounded_dashes`): a list keeps its scale.
        self.ctx.set_stroke_spec(&spec);
        if spec.dash.is_empty() || !self.ctx.stroke().dash_pattern.is_empty() {
            return 1.0;
        }
        if self.ctx.recording() {
            self.ctx.scale_bound();
        }
        spec.dash_coverage(self.ctx.stroke().width)
    }

    pub(super) fn stroke_path(
        &mut self,
        path: &BezPath,
        props: DrawProps<'_>,
        stroke_props: &StrokeProps,
        is_text: bool,
    ) {
        // A lone point has no tangent for a square cap. Only a round cap
        // paints it (ISO 32000-2, 8.5.3.2).
        if let [PathEl::MoveTo(p), PathEl::LineTo(q)] = path.elements()
            && p == q && stroke_props.dash_array.is_empty()
        {
            if stroke_props.line_cap == kurbo::Cap::Round {
                let width = self.stroke_spec(stroke_props, is_text).stroke(&props.transform).width;
                let factor = f64::from(max_factor(&props.transform));
                if !(width * factor).is_finite() || factor == 0.0 {
                    return;
                }
                // The outline includes the minimum device width at this scale.
                self.ctx.scale_bound();
                let circle = kurbo::Circle::new(*p, width * 0.5);
                if self.misses_target(props.transform.transform_rect_bbox(circle.bounding_box())) {
                    return;
                }
                let mut outline = BezPath::new();
                for el in circle.path_elements(0.1 / factor) {
                    self.global.guard.account(1, 0);
                    outline.push(el);
                }
                self.fill_path(&outline, props, FillRule::NonZero);
            }
            return;
        }
        self.apply_draw_props(&props);
        let coverage = self.set_stroke_properties(stroke_props, is_text);

        let stroke = self.ctx.stroke();
        let extent = stroke.width / 2.0 * stroke.miter_limit.max(SQRT_2);
        let bbox = path.control_box().inflate(extent, extent);
        if self.misses_target(props.transform.transform_rect_bbox(bbox)) {
            return;
        }

        // A dash pattern with more dashes along the path than the limit is dashed only where the
        // path crosses the target, each stretch from its own phase, and stroked solid.
        let dashed;
        let mut path = path;
        if !self.ctx.stroke().dash_pattern.is_empty()
            && let Some(visible) = self.bounded_dashes(path, props.transform, extent)
        {
            dashed = visible;
            path = &dashed;
        }

        let clip_path = self.set_paint(&props.paint, || path.bounding_box(), Some(coverage));
        if let Some(clip_path) = clip_path.as_ref() {
            self.push_clip_path_inner(clip_path, FillRule::NonZero);
        }
        if let [PathEl::MoveTo(p0), PathEl::LineTo(p1)] = path.elements()
            && let Some(outline) = segment_outline([*p0, *p1], self.ctx.stroke())
        {
            self.ctx.set_fill_rule(convert_fill_rule(FillRule::NonZero));
            self.ctx.fill_segment([*p0, *p1], &outline);
        } else {
            self.ctx.stroke_path(path);
        }
        if clip_path.is_some() {
            self.ctx.pop_clip();
        }
    }

    pub(super) fn fill_path(&mut self, path: &BezPath, props: DrawProps<'_>, fill_rule: FillRule) {
        self.ctx.set_fill_rule(convert_fill_rule(fill_rule));
        self.apply_draw_props(&props);

        if path.elements().len() >= EXACT_ELEMENTS
            && let Paint::Color(c) = &props.paint
            && self.fill_exact(path, props.transform, fill_rule, self.solid_color(c.to_rgba().to_rgba8()))
        {
            return;
        }

        let clip_path = self.set_paint(&props.paint, || path.bounding_box(), None);
        if let Some(clip_path) = clip_path.as_ref() {
            self.push_clip_path_inner(clip_path, fill_rule);
        }

        self.ctx.fill_path(path);

        if clip_path.is_some() {
            self.ctx.pop_clip();
        }
    }

    pub(super) fn draw_path<'a>(
        &mut self,
        path: &BezPath,
        props: DrawProps<'a>,
        draw_mode: &DrawMode,
    ) {
        match draw_mode {
            DrawMode::Fill(f) => {
                Self::fill_path(self, path, props, *f);
            }
            DrawMode::Stroke(s) => {
                Self::stroke_path(self, path, props, s, false);
            }
            DrawMode::FillAndStroke(f, s) => {
                Self::fill_path(self, path, props.clone(), *f);
                Self::stroke_path(self, path, props, s, false);
            }
            DrawMode::Invisible => {}
        }
    }

    pub(super) fn draw_rect<'a>(
        &mut self,
        rect: &Rect,
        props: DrawProps<'a>,
        draw_mode: &DrawMode,
    ) {
        match draw_mode {
            DrawMode::Fill(fill_rule) => {
                self.ctx.set_fill_rule(convert_fill_rule(*fill_rule));
                self.apply_draw_props(&props);

                let clip_path = self.set_paint(&props.paint, || *rect, None);
                if let Some(clip_path) = clip_path.as_ref() {
                    self.push_clip_path_inner(clip_path, *fill_rule);
                }

                self.ctx.fill_rect(rect);

                if clip_path.is_some() {
                    self.ctx.pop_clip();
                }
            }
            DrawMode::Stroke(s) => {
                let path = rect.to_path(0.1);
                Self::stroke_path(self, &path, props, s, false);
            }
            DrawMode::FillAndStroke(fill_rule, stroke_props) => {
                self.draw_rect(rect, props.clone(), &DrawMode::Fill(*fill_rule));
                let path = rect.to_path(0.1);
                Self::stroke_path(self, &path, props, stroke_props, false);
            }
            DrawMode::Invisible => {}
        }
    }

    /// `path` in `color` through `ExactFill` where its parts overlap inside pixels, drawn as an
    /// image of its coverage; false, with nothing drawn, elsewhere.
    #[inline(never)]
    fn fill_exact(&mut self, path: &BezPath, transform: Affine, rule: FillRule, color: AlphaColor<Srgb>) -> bool {
        let (w, h) = (self.ctx.width(), self.ctx.height());
        let mut lines = Vec::new();
        vello_common::flatten::fill(self.ctx.render_settings().level, path.iter(), transform, &mut lines, &mut Default::default(), RectU16::new(0, 0, w, h));
        // The path's own bounds, not its lines': those past the target are culled, and the fill
        // still reaches its edge.
        let target = Rect::new(0.0, 0.0, f64::from(w), f64::from(h));
        let bounds = transform.transform_rect_bbox(path.control_box()).intersect(target).expand().intersect(target);
        if !bounds.is_finite() || bounds.is_zero_area() || !ExactFill::overlaps_in_pixels(&lines, bounds) {
            return false;
        }
        let (x0, y0) = (bounds.x0 as f32, bounds.y0 as f32);
        for l in &mut lines {
            (l.p0.x, l.p0.y, l.p1.x, l.p1.y) = (l.p0.x - x0, l.p0.y - y0, l.p1.x - x0, l.p1.y - y0);
        }
        let (bw, bh) = (bounds.width() as u16, bounds.height() as u16);
        let exact = ExactFill::new(&lines, rule == FillRule::EvenOdd, bw, bh);
        drop(lines);
        let premultiplied = color.premultiply().to_rgba8().to_u8_array();
        let mut pixmap = Pixmap::new(bw, bh);
        let pixels = pixmap.data_as_u8_slice_mut().as_chunks_mut::<4>().0;
        paint_exact(&exact, pixels, exact_workers(self.ctx.render_settings()), self.global.guard.cancel.as_ref(), |row, cover| {
            for (dst, &c) in row.iter_mut().zip(cover) {
                *dst = premultiplied.map(|v| (f32::from(v) * c + 0.5) as u8);
            }
        });
        // The coverage is this scale's: a list holding it draws no other.
        if self.ctx.recording() {
            self.ctx.scale_bound();
        }
        self.ctx.set_transform(Affine::translate((bounds.x0, bounds.y0)));
        self.ctx.set_paint_transform(Affine::IDENTITY);
        self.ctx.set_paint(Image {
            image: ImageSource::Pixmap(Arc::new(pixmap)),
            sampler: ImageSampler { quality: ImageQuality::Low, ..Default::default() },
        });
        self.ctx.fill_rect(&Rect::new(0.0, 0.0, f64::from(bw), f64::from(bh)));
        true
    }

    /// The visible dashes of a stroke with more than `MAX_DASHES` along it, with the stroke set
    /// solid to draw them; none for a stroke within the limit.
    #[inline(never)]
    fn bounded_dashes(&mut self, path: &BezPath, transform: Affine, extent: f64) -> Option<BezPath> {
        let stroke = self.ctx.stroke();
        if !many_dashes(path, stroke) {
            return None;
        }
        let inv = Some(transform.inverse()).filter(|i| i.determinant().is_finite() && i.determinant() != 0.0)?;
        let target = Rect::new(0.0, 0.0, self.ctx.width() as f64, self.ctx.height() as f64);
        let view = inv.transform_rect_bbox(target).inflate(extent, extent);
        let tolerance = 0.25 * inv.as_coeffs()[..4].iter().map(|c| c.abs()).fold(0.0, f64::max).max(1e-9);
        let visible = visible_dashes(path, stroke, view, tolerance);
        let mut solid = stroke.clone();
        solid.dash_pattern = kurbo::Dashes::new();
        // Solid, with the width worked out at this scale: a list keeps its scale.
        if self.ctx.recording() {
            self.ctx.scale_bound();
        }
        self.ctx.set_stroke(solid);
        Some(visible)
    }
}

/// Path elements a run of strokes keeps (`StrokeRun`) before it's drawn and another begins.
const RUN_ELEMENTS: usize = 1 << 18;
/// Pixels from which a run is composited on the rasteriser's threads.
const RUN_PARALLEL_PIXELS: usize = 1 << 18;

/// Sub-pixel-dashed strokes drawn one after another (`Renderer::join_strokes`), composited together
/// when the run ends. Each is a solid stroke at its dashes' mean coverage; drawn one by one, two
/// that meet inside a pixel each leave the part the other covers uncovered, so the seam is
/// lighter than either (a page of abutting hatched bands: a mean error of 2.997 against an exact
/// rendering, nearly all of it at seams). Here a pixel's parts of strokes of one colour add while
/// they fit in it and composite where they must overlap, which is exact for strokes that abut
/// and for strokes that cover each other; strokes of another colour composite over them in order.
/// It's all in floating point, rounded once, and over the bare page onto its paper.
#[derive(Default)]
pub(super) struct StrokeRun {
    strokes: Vec<RunStroke>,
    elements: usize,
}

/// A stroke of a run: its path (an outline to fill when `stroke` is none), transform and colour
/// (red, green, blue and alpha, the paint's times the dashes' coverage, from 0 to 1).
struct RunStroke {
    path: BezPath,
    stroke: Option<kurbo::Stroke>,
    transform: Affine,
    color: [f32; 4],
}

/// Where a stroke's strips on a strip row begin: in which part's storage, the stroke, its first
/// strip there and the end of the stroke's strips (its sentinel included).
#[derive(Clone, Copy, Default)]
struct RowStart {
    part: u32,
    stroke: u32,
    first: u32,
    end: u32,
}

/// The strips of a part of a run's strokes, their rows' starts (with the strip row's y) and the
/// pixels they cover (`x0, x1, y0, y1`).
struct RunStrips {
    storage: StripStorage,
    rows: Vec<(u16, RowStart)>,
    bounds: (usize, usize, usize, usize),
}

/// A strip row of a run being composited, a value per pixel in the strips' order (a column's
/// four pixels, then the next column's): what the run's colours before the current one left
/// (premultiplied), and the current colour's strokes' coverage and ink.
#[derive(Default)]
struct RunBand {
    rgb: [Vec<f32>; 3],
    alpha: Vec<f32>,
    covered: Vec<f32>,
    ink: Vec<f32>,
}

impl RunBand {
    fn reset(&mut self, len: usize) {
        for v in self.rgb.iter_mut().chain([&mut self.alpha, &mut self.covered, &mut self.ink]) {
            v.clear();
            v.resize(len, 0.0);
        }
    }

    /// A stroke's coverage of the pixels from `at` on (`covers`, or all of `n` of them), at
    /// `alpha`.
    #[inline]
    fn add(&mut self, at: usize, alpha: f32, covers: Option<&[u8]>, n: usize) {
        let (covered, ink) = (&mut self.covered[at..at + n], &mut self.ink[at..at + n]);
        // Parts of one colour fill the pixel before they overlap: the least overlap their
        // coverages allow. Where they do, the ink already there is taken as even.
        let mut add = |i: usize, cover: f32| {
            let overlap = (covered[i] + cover - 1.0).max(0.0);
            ink[i] += alpha * (cover - overlap * (ink[i] / covered[i].max(f32::MIN_POSITIVE)));
            covered[i] += cover - overlap;
        };
        match covers {
            Some(covers) => {
                let covers = &covers[..n];
                for i in 0..n {
                    add(i, f32::from(covers[i]) * (1.0 / 255.0));
                }
            }
            None => (0..n).for_each(|i| add(i, 1.0)),
        }
    }

    /// The current colour's ink composited over the colours before it, in `range`.
    fn settle(&mut self, color: [f32; 4], range: std::ops::Range<usize>) {
        let [r, g, b] = &mut self.rgb;
        let (r, g, b, alpha) = (&mut r[range.clone()], &mut g[range.clone()], &mut b[range.clone()], &mut self.alpha[range.clone()]);
        let (covered, ink) = (&mut self.covered[range.clone()], &mut self.ink[range]);
        for i in 0..ink.len() {
            let (k, rest) = (ink[i], 1.0 - ink[i]);
            r[i] = color[0] * k + r[i] * rest;
            g[i] = color[1] * k + g[i] * rest;
            b[i] = color[2] * k + b[i] * rest;
            alpha[i] = k + alpha[i] * rest;
        }
        covered.fill(0.0);
        ink.fill(0.0);
    }
}

/// The strips of `strokes` (`first` the index of the first) on a `w` x `h` target.
fn run_strips(strokes: &[RunStroke], first: usize, part: u32, (w, h): (u16, u16), level: vello_cpu::Level, cancel: Option<&crate::CancelToken>) -> RunStrips {
    let mut generator = StripGenerator::new(w, h, level);
    let mut storage = StripStorage::default();
    storage.set_generation_mode(GenerationMode::Append);
    let (w, h) = (usize::from(w), usize::from(h));
    let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
    let mut rows = Vec::new();
    for (k, s) in strokes.iter().enumerate() {
        if cancel.is_some_and(crate::CancelToken::is_cancelled) {
            break;
        }
        let from = storage.strips.len();
        match &s.stroke {
            Some(stroke) => generator.generate_stroked_path(s.path.iter(), stroke, s.transform, None, &mut storage, None),
            None => generator.generate_filled_path(s.path.iter(), Fill::NonZero, s.transform, None, &mut storage, None),
        }
        let strips = &storage.strips;
        let end = strips.len();
        let mut last = None;
        for i in from..end.saturating_sub(1) {
            let (s, next) = (strips[i], strips[i + 1]);
            let (x, y) = (usize::from(s.x), usize::from(s.y));
            if x >= w || y >= h {
                continue;
            }
            let right = if next.fill_gap() && next.y == s.y { usize::from(next.x) } else { x + usize::from(s.width_to(&next)) };
            (x0, x1, y0, y1) = (x0.min(x), x1.max(right.min(w)), y0.min(y), y1.max((y + 4).min(h)));
            if last != Some(s.y) {
                rows.push((s.y, RowStart { part, stroke: (first + k) as u32, first: i as u32, end: end as u32 }));
                last = Some(s.y);
            }
        }
    }
    RunStrips { storage, rows, bounds: (x0, x1, y0, y1) }
}

impl Renderer<'_> {
    /// Adds a stroke of sub-pixel dashes to the run being drawn (`StrokeRun`). True if it took
    /// the stroke or the stroke misses the target; false for anything else, which the run is to
    /// be finished before.
    pub(super) fn join_strokes(&mut self, path: &BezPath, props: &DrawProps<'_>, mode: &DrawMode) -> bool {
        let (DrawMode::Stroke(s), Paint::Color(c)) = (mode, &props.paint) else {
            return false;
        };
        if !self.runs
            || s.dash_array.is_empty()
            || props.blend_mode != BlendMode::Normal
            || props.soft_mask.is_some()
            || self.shape != 0
            || self.knocks_out()
            || self.in_glyph_run
            || self.in_type3_glyph
            || self.inside_pattern
            || self.global.aliasing_threshold.is_some()
        {
            return false;
        }
        let spec = self.stroke_spec(s, false);
        let stroke = spec.stroke(&props.transform);
        // Dashes resolved at this scale are drawn as dashes.
        if !stroke.dash_pattern.is_empty() {
            return false;
        }
        let extent = stroke.width / 2.0 * stroke.miter_limit.max(SQRT_2);
        if self.misses_target(props.transform.transform_rect_bbox(path.control_box().inflate(extent, extent))) {
            return true;
        }
        let coverage = spec.dash_coverage(stroke.width);
        let [r, g, b, a] = self.solid_color(c.to_rgba().to_rgba8()).to_rgba8().to_u8_array().map(|v| f32::from(v) / 255.0);
        // As `stroke_path` draws it.
        let (path, stroke) = match path.elements() {
            [PathEl::MoveTo(p0), PathEl::LineTo(p1)] => match segment_outline([*p0, *p1], &stroke) {
                Some(outline) => (outline, None),
                None => (path.clone(), Some(stroke)),
            },
            _ => (path.clone(), Some(stroke)),
        };
        let run = self.run.get_or_insert_default();
        run.elements += path.elements().len();
        run.strokes.push(RunStroke { path, stroke, transform: props.transform, color: [r, g, b, a * coverage] });
        if run.elements >= RUN_ELEMENTS {
            self.finish_strokes();
        }
        true
    }

    /// Draws the run of strokes joined (`StrokeRun`), if there is one.
    pub(super) fn finish_strokes(&mut self) {
        let Some(run) = self.run.take() else { return };
        let strokes = run.strokes;
        let size = (self.ctx.width(), self.ctx.height());
        let (w, h) = (usize::from(size.0), usize::from(size.1));
        let level = self.ctx.render_settings().level;
        let cancel = self.global.guard.cancel.as_ref();
        let workers = exact_workers(self.ctx.render_settings());
        // The strips, in parts on the rasteriser's threads: as many as it has, a part at least
        // 16 strokes.
        let parts: Vec<RunStrips> = {
            let n = workers.min(strokes.len().div_ceil(16)).max(1);
            let per = strokes.len().div_ceil(n);
            if n == 1 {
                vec![run_strips(&strokes, 0, 0, size, level, cancel)]
            } else {
                crate::par::scope(|scope| {
                    let jobs: Vec<_> = strokes
                        .chunks(per)
                        .enumerate()
                        .skip(1)
                        .map(|(part, chunk)| scope.spawn(move || run_strips(chunk, part * per, part as u32, size, level, cancel)))
                        .collect();
                    let mut parts = vec![run_strips(&strokes[..per], 0, 0, size, level, cancel)];
                    parts.extend(jobs.into_iter().map(|j| j.join().unwrap_or_else(|e| std::panic::resume_unwind(e))));
                    parts
                })
            }
        };
        self.global.guard.check_cancelled();
        let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
        for part in &parts {
            let (a, b, c, d) = part.bounds;
            (x0, x1, y0, y1) = (x0.min(a), x1.max(b), y0.min(c), y1.max(d));
        }
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        // Each band's (strip row's) rows, in drawing order: parts are in order, and a part's
        // rows are in its strokes' order.
        let bands = (y1 - y0).div_ceil(4);
        let mut starts = vec![0usize; bands + 1];
        for part in &parts {
            for &(y, _) in &part.rows {
                starts[(usize::from(y) - y0) / 4 + 1] += 1;
            }
        }
        for b in 0..bands {
            starts[b + 1] += starts[b];
        }
        let mut rows = vec![RowStart::default(); starts[bands]];
        let mut at = starts.clone();
        for part in &parts {
            for &(y, row) in &part.rows {
                let b = (usize::from(y) - y0) / 4;
                rows[at[b]] = row;
                at[b] += 1;
            }
        }
        // Over the bare page the run's pixels are final, composited on its paper here.
        let paper = self.paper.take().map(|p| p.map(f32::from));
        let colors: Vec<[f32; 4]> = strokes.iter().map(|s| s.color).collect();
        let groups: Vec<u32> = (0..colors.len())
            .scan(0u32, |group, k| {
                if k > 0 && colors[k - 1][..3] != colors[k][..3] {
                    *group = k as u32;
                }
                Some(*group)
            })
            .collect();
        drop(strokes);
        let (bw, bh) = (x1 - x0, y1 - y0);
        let mut pixmap = Pixmap::new(bw as u16, bh as u16);
        let composite = |band: usize, part: &mut [[u8; 4]], cells: &mut RunBand| {
            let y = (y0 + 4 * band) as u16;
            cells.reset(4 * bw);
            // The current colour (its first stroke) and the columns it touched.
            let mut group = None;
            let (mut from, mut to) = (bw, 0);
            for row in &rows[starts[band]..starts[band + 1]] {
                let RunStrips { storage, .. } = &parts[row.part as usize];
                let (strips, alphas) = (&storage.strips, &storage.alphas);
                let k = row.stroke as usize;
                if group != Some(groups[k]) {
                    if let Some(g) = group.filter(|_| from < to) {
                        cells.settle(colors[g as usize], 4 * from..4 * to);
                    }
                    (group, from, to) = (Some(groups[k]), bw, 0);
                }
                let alpha = colors[k][3];
                let mut i = row.first as usize;
                while i + 1 < row.end as usize && strips[i].y == y {
                    let (s, next) = (strips[i], strips[i + 1]);
                    i += 1;
                    let x = usize::from(s.x);
                    if x >= w {
                        continue;
                    }
                    let edge = (x + usize::from(s.width_to(&next))).min(w);
                    let right = if next.fill_gap() && next.y == s.y { usize::from(next.x).min(w) } else { edge };
                    (from, to) = (from.min(x - x0), to.max(right - x0));
                    cells.add(4 * (x - x0), alpha, Some(&alphas[s.alpha_idx() as usize..]), 4 * (edge - x));
                    cells.add(4 * (edge - x0), alpha, None, 4 * (right - edge));
                }
            }
            if let Some(g) = group.filter(|_| from < to) {
                cells.settle(colors[g as usize], 4 * from..4 * to);
            }
            let byte = |v: f32| (v.clamp(0.0, 255.0) + 0.5) as u8;
            let [r, g, b] = &cells.rgb;
            for (line, out) in part.chunks_exact_mut(bw).enumerate() {
                let at = |i: usize| 4 * i + line;
                match paper {
                    Some(p) => {
                        for (i, dst) in out.iter_mut().enumerate() {
                            let rest = 1.0 - cells.alpha[at(i)];
                            *dst = [byte(r[at(i)] * 255.0 + p[0] * rest), byte(g[at(i)] * 255.0 + p[1] * rest), byte(b[at(i)] * 255.0 + p[2] * rest), 255];
                        }
                    }
                    None => {
                        for (i, dst) in out.iter_mut().enumerate() {
                            let a = byte(cells.alpha[at(i)] * 255.0);
                            *dst = [byte(r[at(i)] * 255.0).min(a), byte(g[at(i)] * 255.0).min(a), byte(b[at(i)] * 255.0).min(a), a];
                        }
                    }
                }
            }
        };
        {
            let pixels = pixmap.data_as_u8_slice_mut().as_chunks_mut::<4>().0;
            let queue = std::sync::Mutex::new(pixels.chunks_mut(4 * bw).enumerate());
            let work = || {
                let mut cells = RunBand::default();
                while !cancel.is_some_and(crate::CancelToken::is_cancelled) {
                    let Some((band, part)) = queue.lock().unwrap_or_else(|e| e.into_inner()).next() else { break };
                    composite(band, part, &mut cells);
                }
            };
            if workers == 1 || bw * bh < RUN_PARALLEL_PIXELS {
                work();
            } else {
                crate::par::scope(|scope| {
                    for _ in 1..workers {
                        scope.spawn(work);
                    }
                    work();
                });
            }
        }
        self.global.guard.check_cancelled();
        pixmap.set_may_have_transparency(paper.is_none());
        let blend = self.ctx.blend_mode();
        self.ctx.reset_mask();
        self.ctx.set_blend_mode(peniko::BlendMode::default());
        self.ctx.set_transform(Affine::translate((x0 as f64, y0 as f64)));
        self.ctx.set_paint_transform(Affine::IDENTITY);
        self.ctx.set_paint(Image {
            image: ImageSource::Pixmap(Arc::new(pixmap)),
            sampler: ImageSampler { quality: ImageQuality::Low, ..Default::default() },
        });
        self.ctx.fill_rect(&Rect::new(0.0, 0.0, bw as f64, bh as f64));
        self.ctx.set_blend_mode(blend);
    }
}

/// A stroke as the content gives it; its device width depends on the transform it's drawn with
/// (`stroke`), so a display list keeps this and works the stroke out when it's replayed.
#[derive(Clone)]
pub(crate) struct StrokeSpec {
    line_width: f32,
    threshold: f32,
    widen: bool,
    cap: kurbo::Cap,
    join: kurbo::Join,
    miter_limit: f32,
    dash: kurbo::Dashes,
    dash_offset: f32,
}

impl StrokeSpec {
    pub(crate) fn stroke(&self, transform: &Affine) -> kurbo::Stroke {
        // Best-effort attempt to ensure a line width of at least 1.0, as required by the PDF
        // specification.
        let min_factor = max_factor(transform);
        let mut line_width = self.line_width.max(0.01 / min_factor);
        let transformed_width = line_width * min_factor;

        if transformed_width < self.threshold && self.widen {
            line_width /= transformed_width;
            line_width *= self.threshold;
        }

        // At a device width of at most one pixel, round caps and joins are indistinguishable
        // from square caps and bevel joins, which are much cheaper to construct.
        let is_thin = transformed_width <= 1.0;
        let cap = match self.cap {
            kurbo::Cap::Round if is_thin => kurbo::Cap::Square,
            cap => cap,
        };
        let join = match self.join {
            kurbo::Join::Round if is_thin => kurbo::Join::Bevel,
            join => join,
        };

        kurbo::Stroke {
            width: line_width as f64,
            join,
            miter_limit: self.miter_limit as f64,
            start_cap: cap,
            end_cap: cap,
            dash_pattern: if self.subpixel_dashes(min_factor) {
                kurbo::Dashes::new()
            } else {
                // Keep kurbo's existing zero-length workaround for resolved dashes.
                self.dash.iter().map(|&d| if d == 0.0 { f64::from(0.01_f32) } else { d }).collect()
            },
            dash_offset: self.dash_offset as f64,
        }
    }

    fn subpixel_dashes(&self, factor: f32) -> bool {
        let period: f32 = self.dash.iter().map(|n| (*n as f32).abs()).sum();
        // An odd list repeats with the roles reversed before the phase recurs.
        let cycle = if self.dash.len().is_multiple_of(2) { period } else { period * 2.0 };
        let resolved = cycle * factor >= MIN_DASH_PERIOD;
        !self.dash.is_empty() && !resolved
    }

    // Mean area of ink over a complete cycle. A pair of projecting caps
    // covers at most the intervening gap. For round caps integrate the
    // circular chord clipped to the gap, then divide by the stroke width.
    fn dash_coverage(&self, width: f64) -> f32 {
        use kurbo::Cap;
        let period: f64 = self.dash.iter().sum();
        // An invalid transform can defeat the minimum-width calculation.
        // Neither a negative width nor a malformed pattern can define coverage.
        if !width.is_finite() || width <= 0.0 || !period.is_finite() || period <= 0.0
            || self.dash.iter().any(|&n| n < 0.0)
        {
            return 1.0;
        }
        let cap_ink = |gap: f64| match self.cap {
            Cap::Butt => 0.0,
            Cap::Square => gap.min(width),
            Cap::Round => {
                let t = (gap / width).min(1.0);
                0.5 * width * (t.asin() + t * (1.0 - t * t).sqrt())
            }
        };
        if self.dash.len().is_multiple_of(2) {
            let ink: f64 = self.dash.chunks_exact(2).map(|pair| pair[0] + cap_ink(pair[1])).sum();
            (ink / period).min(1.0) as f32
        } else {
            let caps: f64 = self.dash.iter().copied().map(cap_ink).sum();
            (0.5 + 0.5 * caps / period).min(1.0) as f32
        }
    }
}

pub(crate) fn max_factor(transform: &Affine) -> f32 {
    let scale_skew_transform = {
        let c = transform.as_coeffs();
        Affine::new([c[0], c[1], c[2], c[3], 0.0, 0.0])
    };

    let x_advance = scale_skew_transform * Point::new(1.0, 0.0);
    let y_advance = scale_skew_transform * Point::new(0.0, 1.0);

    x_advance
        .to_vec2()
        .length()
        .max(y_advance.to_vec2().length()) as f32
}

/// A single segment's stroke as the outline it fills (cheaper to draw): butt or square caps, no
/// dashes.
pub(super) fn segment_outline([p0, p1]: [Point; 2], stroke: &kurbo::Stroke) -> Option<BezPath> {
    use kurbo::Cap;

    if !stroke.dash_pattern.is_empty() || stroke.start_cap != stroke.end_cap {
        return None;
    }

    let d = p1 - p0;
    let len = d.hypot();
    if len <= 0.0 || !len.is_finite() {
        return None;
    }

    let half = 0.5 * stroke.width;
    let dir = d / len;
    let n = kurbo::Vec2::new(-dir.y, dir.x) * half;
    let (a, b) = match stroke.start_cap {
        Cap::Butt => (p0, p1),
        Cap::Square => (p0 - dir * half, p1 + dir * half),
        Cap::Round => return None,
    };

    Some(BezPath::from_vec(vec![
        PathEl::MoveTo(a + n),
        PathEl::LineTo(b + n),
        PathEl::LineTo(b - n),
        PathEl::LineTo(a - n),
        PathEl::ClosePath,
    ]))
}

pub(super) fn many_dashes(path: &BezPath, stroke: &kurbo::Stroke) -> bool {
    let period: f64 = stroke.dash_pattern.iter().map(|d| d.abs()).sum();
    // The control polygon's length: at least the path's, and cheap.
    let length: f64 = path
        .segments()
        .map(|s| match s {
            kurbo::PathSeg::Line(l) => l.p0.distance(l.p1),
            kurbo::PathSeg::Quad(q) => q.p0.distance(q.p1) + q.p1.distance(q.p2),
            kurbo::PathSeg::Cubic(c) => c.p0.distance(c.p1) + c.p1.distance(c.p2) + c.p2.distance(c.p3),
        })
        .sum();
    period > 0.0 && length / period > MAX_DASHES
}
