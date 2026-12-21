//! Integrate rectilinear cell descriptions in pattern space. The placement of
//! each cell may be any affine map. Paint the result through the original PDF
//! path: its winding, blend mode, mask and backdrop still belong to the caller.
use super::{Affine, Pixmap, Rect, Renderer, TilingPattern};

mod flat;
use crate::hayro::render::Guard;
use hayro_interpret::font::GlyphRun;
use hayro_interpret::pattern::Pattern;
use hayro_interpret::{
    BlendMode, CacheKey, ClipPath, Device, DrawMode, DrawProps, FillRule, Image, ImageDrawProps, Paint,
    SoftMask,
};
use kurbo::{BezPath, PathEl, Point, Shape, Vec2};
use rustc_hash::FxHashMap;
use std::rc::Rc;

type Color = [f64; 4]; // premultiplied linear combinations of device components

fn add(dst: &mut Color, src: Color, weight: f64) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d += s * weight;
    }
}

struct Cell {
    bounds: Rect,
    step: Vec2,
    regions: Vec<(Rect, Ink)>,
    mean: Color,
}

#[derive(Clone)]
enum Ink {
    Flat(Color),
    Tile(Rc<Cell>, Affine, f64, Color),
}

impl Ink {
    fn mean(&self) -> Color {
        match self {
            Self::Flat(color) => *color,
            Self::Tile(_, _, _, color) => *color,
        }
    }
}

struct Mark {
    path: BezPath,
    rule: FillRule,
    ink: Ink,
}

struct Compiler<'r, 's> {
    renderer: &'r Renderer<'s>,
    cells: FxHashMap<(u128, bool), Rc<Cell>>,
}

struct Collector<'c, 'r, 's> {
    compiler: &'c mut Compiler<'r, 's>,
    marks: Vec<Mark>,
    clips: usize,
    supported: bool,
}

impl Compiler<'_, '_> {
    fn compile(&mut self, pattern: &TilingPattern<'_>, stroke: bool) -> Option<Rc<Cell>> {
        let key = (pattern.cache_key(), stroke);
        if let Some(cell) = self.cells.get(&key) {
            return Some(cell.clone());
        }
        let step = Vec2::new(f64::from(pattern.x_step.abs()), f64::from(pattern.y_step.abs()));
        let bounds = pattern.bbox;
        if !(bounds.is_finite()
            && bounds.width() > 0.
            && bounds.height() > 0.
            && bounds.width() <= step.x
            && bounds.height() <= step.y
            && step.is_finite()
            && pattern.matrix.inverse().is_finite())
        {
            return None;
        }
        let mut collector = Collector {
            compiler: self,
            marks: Vec::new(),
            clips: 0,
            supported: true,
        };
        pattern.interpret(&mut collector, Affine::IDENTITY, stroke)?;
        if !collector.supported {
            return None;
        }
        let marks = collector.marks;

        // Edges partition the period into disjoint constant-paint rectangles.
        // Winding at any interior point is exact throughout such a rectangle.
        let mut xs = vec![bounds.x0, bounds.x1];
        let mut ys = vec![bounds.y0, bounds.y1];
        let mut edges = 0u64;
        for mark in &marks {
            for seg in mark.path.segments() {
                let kurbo::PathSeg::Line(line) = seg else {
                    return None;
                };
                if line.p0.x != line.p1.x && line.p0.y != line.p1.y {
                    return None;
                }
                xs.push(line.p0.x.clamp(bounds.x0, bounds.x1));
                ys.push(line.p0.y.clamp(bounds.y0, bounds.y1));
                edges += 1;
            }
        }
        for axis in [&mut xs, &mut ys] {
            axis.sort_unstable_by(f64::total_cmp);
            axis.dedup();
        }
        let work = edges
            .saturating_mul(xs.len() as u64)
            .saturating_mul(ys.len() as u64);
        let guard = &self.renderer.global.guard;
        if work > guard.left() {
            return None;
        }
        guard.charge(work);
        let mut regions: Vec<(Rect, Ink)> = Vec::new();
        let mut mean = [0.; 4];
        for y in ys.windows(2) {
            let mut previous = None;
            for x in xs.windows(2) {
                let rect = Rect::new(x[0], y[0], x[1], y[1]);
                let mut ink = Ink::Flat([0.; 4]);
                let mut top = None;
                for (id, mark) in marks.iter().enumerate() {
                    let winding = mark.path.winding(rect.center());
                    if match mark.rule {
                        FillRule::EvenOdd => winding % 2 == 0,
                        FillRule::NonZero => winding == 0,
                    } {
                        continue;
                    }
                    top = Some(id);
                    if mark.ink.mean()[3] == 1. || ink.mean()[3] == 0. {
                        ink = mark.ink.clone();
                    } else if let (Ink::Flat(bottom), Ink::Flat(color)) = (&ink, &mark.ink) {
                        let mut over = *color;
                        add(&mut over, *bottom, 1. - color[3]);
                        ink = Ink::Flat(over);
                        top = None;
                    } else {
                        return None;
                    }
                }
                if top.is_some() && previous == top && ink.mean()[3] != 0. {
                    regions.last_mut()?.0.x1 = rect.x1;
                } else if ink.mean()[3] != 0. {
                    regions.push((rect, ink));
                }
                previous = top;
            }
        }
        // Integrate the *visible window* of each child, including its phase.
        // A parent can expose just one corner of a much larger child cell.
        for (rect, ink) in &mut regions {
            if let Ink::Tile(child, matrix, opacity, average) = ink {
                let to_pixel = Affine::scale_non_uniform(1. / rect.width(), 1. / rect.height())
                    * Affine::translate(-rect.origin().to_vec2());
                let mut pixel = Raster {
                    guard,
                    width: 1,
                    buf: vec![[0.; 4]],
                };
                let unit = [
                    Point::ZERO,
                    Point::new(1., 0.),
                    Point::new(1., 1.),
                    Point::new(0., 1.),
                ];
                flat::raster(&mut pixel, child, to_pixel * *matrix, &unit, *opacity)?;
                *average = pixel.buf[0].map(f64::from);
            }
            add(&mut mean, ink.mean(), rect.area() / (step.x * step.y));
        }
        let cell = Rc::new(Cell {
            bounds,
            step,
            regions,
            mean,
        });
        self.cells.insert(key, cell.clone());
        Some(cell)
    }
}

impl Collector<'_, '_, '_> {
    fn mark(&mut self, path: &BezPath, props: DrawProps<'_>, mode: &DrawMode) -> Option<()> {
        if props.soft_mask.is_some() || props.blend_mode != BlendMode::Normal || !props.transform.is_finite()
        {
            return None;
        }
        let (mut path, rule, stroke) = match mode {
            DrawMode::Fill(rule) => {
                // PDF closes every subpath for a fill; the winding query only
                // sees edges actually present in the BezPath.
                let mut closed = BezPath::new();
                let mut open = false;
                for el in path.iter() {
                    if matches!(el, PathEl::MoveTo(_)) && open {
                        closed.close_path();
                    }
                    open = !matches!(el, PathEl::ClosePath);
                    closed.push(el);
                }
                if open {
                    closed.close_path();
                }
                (closed, *rule, false)
            }
            DrawMode::Stroke(s)
                if s.dash_array.is_empty()
                    && s.line_width > 0.
                    && s.line_join == kurbo::Join::Miter
                    && s.miter_limit >= std::f32::consts::SQRT_2 =>
            {
                let rect = path.bounding_box();
                if path.elements() != rect.to_path(0.1).elements() {
                    return None;
                }
                let half = f64::from(s.line_width) / 2.;
                let mut outline = rect.inflate(half, half).to_path(0.1);
                if rect.width() > 2. * half && rect.height() > 2. * half {
                    outline.extend(rect.inflate(-half, -half).path_elements(0.1));
                }
                (outline, FillRule::EvenOdd, true)
            }
            _ => return None,
        };
        path.apply_affine(props.transform);
        if !path.is_finite() {
            return None;
        }
        let ink = match props.paint {
            Paint::Color(color) => {
                let rgba = self.compiler.renderer.solid_color(color.to_rgba().to_rgba8());
                Ink::Flat(rgba.premultiply().components.map(f64::from))
            }
            Paint::Pattern(p) => {
                let Pattern::Tiling(t) = *p else { return None };
                let cell = self.compiler.compile(&t, stroke)?;
                let opacity = f64::from(t.opacity);
                let average = cell.mean.map(|c| c * opacity);
                Ink::Tile(cell, t.matrix, opacity, average)
            }
        };
        self.marks.push(Mark { path, rule, ink });
        Some(())
    }
}

impl<'a> Device<'a> for Collector<'_, '_, '_> {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        self.compiler
            .renderer
            .global
            .guard
            .charge(path.elements().len() as u64 + 1);
        if self.supported && self.mark(path, props, mode).is_none() {
            self.supported = false;
        }
    }
    fn push_clip_path(&mut self, _: &ClipPath) {
        self.clips += 1;
        self.supported &= self.clips == 1;
    }
    fn pop_clip(&mut self) {
        self.clips = self.clips.saturating_sub(1);
    }
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {
        self.supported = false;
    }
    fn pop_transparency_group(&mut self) {}
    fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) {
        self.supported = false;
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {
        self.supported = false;
    }
}

pub(super) fn integrate(
    renderer: &Renderer<'_>,
    pattern: &TilingPattern<'_>,
    area: Rect,
    stroke: bool,
) -> Option<Pixmap> {
    let mut compiler = Compiler {
        renderer,
        cells: FxHashMap::default(),
    };
    let root = compiler.compile(pattern, stroke)?;
    let (w, h) = (area.width() as u16, area.height() as u16);
    let guard = &renderer.global.guard;
    let pixels = usize::from(w) * usize::from(h);
    let work = (pixels as u64 * 20).div_ceil(256);
    if work > guard.left() {
        return None;
    }
    guard.charge(work);
    let placement = Affine::translate(area.origin().to_vec2());
    let matrix = placement.inverse() * pattern.matrix;
    let mut raster = Raster {
        guard,
        width: usize::from(w),
        buf: vec![[0.; 4]; pixels],
    };
    let rect = Rect::new(0., 0., f64::from(w), f64::from(h));
    let clip = [
        rect.origin(),
        Point::new(rect.x1, 0.),
        Point::new(rect.x1, rect.y1),
        Point::new(0., rect.y1),
    ];
    raster.draw(&root, matrix, &clip, 1.)?;
    let mut pixmap = Pixmap::new(w, h);
    for (dst, src) in pixmap.data_as_u8_slice_mut().chunks_exact_mut(4).zip(raster.buf) {
        dst.copy_from_slice(&src.map(|x| (x * 255.).round() as u8));
    }
    Some(pixmap)
}

struct Raster<'a> {
    guard: &'a Guard,
    width: usize,
    buf: Vec<[f32; 4]>,
}

fn bounds(points: &[Point]) -> Rect {
    points
        .iter()
        .fold(Rect::from_points(points[0], points[0]), |r, p| r.union_pt(*p))
}

// Intersect a convex footprint with one half-plane. Measure distances in
// pattern coordinates, but interpolate in device coordinates: at very high
// zoom even subtracting the cell's origin can erase the entire viewport.
fn cut(poly: &[Point], out: &mut Vec<Point>, distance: impl Fn(Point) -> f64) {
    out.clear();
    let Some(mut prev) = poly.last().copied() else {
        return;
    };
    let mut d = distance(prev);
    for &p in poly {
        let next = distance(p);
        if (d < 0. && next > 0.) || (d > 0. && next < 0.) {
            out.push(prev.lerp(p, d / (d - next)));
        }
        if next >= 0. {
            out.push(p);
        }
        prev = p;
        d = next;
    }
}

impl Raster<'_> {
    fn draw(&mut self, cell: &Cell, matrix: Affine, poly: &[Point], alpha: f64) -> Option<()> {
        let inv = matrix.inverse();
        if !inv.is_finite() {
            return None;
        }
        let view = inv.transform_rect_bbox(bounds(poly));
        let [a, b, c, d, ..] = matrix.as_coeffs();
        let (w, h) = (a.hypot(b) * cell.step.x, c.hypot(d) * cell.step.y);
        // Integrate subpixel periods and edge fragments analytically. For
        // resolved cells, clip each visible placement and recurse.
        if w <= 1. && h <= 1. {
            return flat::raster(self, cell, matrix, poly, alpha);
        }
        let span = |lo: f64, hi: f64, start: f64, end: f64, step: f64| {
            (((lo - end) / step).floor() as i64).saturating_add(1)..=((hi - start) / step).floor() as i64
        };
        let cols = span(view.x0, view.x1, cell.bounds.x0, cell.bounds.x1, cell.step.x);
        let rows = span(view.y0, view.y1, cell.bounds.y0, cell.bounds.y1, cell.step.y);
        if cols.is_empty() || rows.is_empty() {
            return Some(());
        }
        let copies = cols
            .start()
            .abs_diff(*cols.end())
            .saturating_add(1)
            .saturating_mul(rows.start().abs_diff(*rows.end()).saturating_add(1));
        let cost = copies.saturating_mul(1 + cell.regions.len() as u64);
        if cost > self.guard.left() || copies >= self.guard.calls_left() || w <= 1. || h <= 1. {
            if cell.regions.iter().all(|(_, ink)| matches!(ink, Ink::Flat(_))) {
                return flat::raster(self, cell, matrix, poly, alpha);
            }
            return None;
        }
        let mut p = Vec::new();
        let mut q = Vec::new();
        for j in rows {
            for i in cols.clone() {
                self.guard.charge(1 + cell.regions.len() as u64);
                let offset = Vec2::new(i as f64 * cell.step.x, j as f64 * cell.step.y);
                for (rect, ink) in &cell.regions {
                    let rect = *rect + offset;
                    if !view.overlaps(rect) {
                        continue;
                    }
                    let clipped = if rect.contains_rect(view) {
                        poly
                    } else {
                        cut(poly, &mut p, |v| (inv * v).x - rect.x0);
                        cut(&p, &mut q, |v| rect.x1 - (inv * v).x);
                        cut(&q, &mut p, |v| (inv * v).y - rect.y0);
                        cut(&p, &mut q, |v| rect.y1 - (inv * v).y);
                        if q.len() < 3 {
                            continue;
                        }
                        &q
                    };
                    match ink {
                        Ink::Flat(color) => self.paint(clipped, *color, alpha),
                        Ink::Tile(child, m, opacity, _) => {
                            self.draw(
                                child,
                                matrix * Affine::translate(offset) * *m,
                                clipped,
                                alpha * opacity,
                            )?;
                        }
                    }
                }
            }
        }
        Some(())
    }

    // Green's theorem: the covered area in a pixel is the signed integral of
    // clamp(x - left, 0, 1) dy along edges inside that pixel's horizontal strip.
    fn paint(&mut self, poly: &[Point], color: Color, alpha: f64) {
        let area = bounds(poly).expand();
        let mut prev = *poly.last().unwrap();
        for &next in poly {
            let (lo, hi, sign) = if prev.y < next.y {
                (prev, next, 1.)
            } else {
                (next, prev, -1.)
            };
            prev = next;
            if hi.y == lo.y {
                continue;
            }
            let slope = (hi.x - lo.x) / (hi.y - lo.y);
            for y in lo.y.floor() as usize..hi.y.ceil() as usize {
                let y0 = lo.y.max(y as f64);
                let y1 = hi.y.min(y as f64 + 1.);
                let x0 = lo.x + slope * (y0 - lo.y);
                let x1 = lo.x + slope * (y1 - lo.y);
                let left = x0.min(x1);
                let right = x0.max(x1);
                let prim = |x: f64| if x >= 1. { x - 0.5 } else { 0.5 * x.max(0.).powi(2) };
                for x in area.x0 as usize..(right.ceil() as usize).min(self.width) {
                    let t = x as f64;
                    let weight = if left >= t + 1. {
                        1.
                    } else if right == left {
                        left - t
                    } else {
                        (prim(right - t) - prim(left - t)) / (right - left)
                    };
                    let weight = weight * sign * alpha * (y1 - y0);
                    for (dst, src) in self.buf[y * self.width + x].iter_mut().zip(color) {
                        *dst += (weight * src) as f32;
                    }
                }
            }
        }
    }
}
