//! Glyph and image collection: a hayro `Device` that records instead of drawing.

use super::HayroBackend;
use crate::backend::{FontInfo, PageContent, RawGlyph};
use crate::geom::{Point, Quad, Rect};
use hayro_interpret::font::{Glyph, GlyphId, GlyphRun, OutlineGlyph};
use hayro_interpret::hayro_cmap::{BfString, WritingMode};
use hayro_interpret::util::TransformExt;
use hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, Paint, SoftMask,
    interpret_page,
};
use hayro_interpret::hayro_syntax::object::{Array, Dict, Name, Object};
use kurbo::{Affine, BezPath, PathEl, Rect as KRect};
use rustc_hash::FxHashMap;

/// Glyph-space box of an em, in the 1000-units-per-em space glyph transforms map from.
const ASCENT: f64 = 880.0;
const DESCENT: f64 = -220.0;

/// The cells glyphs are filed in by place, for the fills that may paint over them (points).
const COVER_CELL: f64 = 24.0;

struct Collect {
    /// Styled: glyphs' inked areas, the thread's (`RenderCache::glyph_areas`) while a page is read.
    areas: FxHashMap<u128, f64>,
    /// Unmapped outlines checked on this page, including misses. A code's advance can vary
    /// even for the same outline, so check centring in the cell on each use.
    bars: FxHashMap<u128, Option<KRect>>,
    /// Tentative minus signs and their ink boxes in page space, until later paint is known.
    minuses: Vec<(usize, KRect)>,
    /// Non-text paint can hide a bar from either side of the draw order.
    /// None means the page exceeded the budget for this optional inference.
    backdrop: Option<Vec<KRect>>,
    /// Styled: glyphs by the cells their boxes touch, and how much of each fills have painted over.
    cells: std::collections::HashMap<(i32, i32), Vec<usize>>,
    painted: Vec<f32>,
    /// Clips' boxes, each within the one before; transparency groups, whether each shows through.
    clips: Vec<KRect>,
    groups: Vec<bool>,
    /// The fill each glyph was last weighed against (fills counted), so once a fill.
    stamp: Vec<u32>,
    fills: u32,
    out: PageContent,
    calls: u64,
    /// Measure fonts and ink (`Backend::content_styled`).
    styled: bool,
    /// Marked-content ids, innermost last (`None` for a sequence without one).
    marked: Vec<Option<i32>>,
    /// Fonts read so far (styled): the font dictionary's identity, its `RawGlyph::font` key and
    /// weight. A page uses a handful, so a list.
    fonts: Vec<(u64, u32, u16)>,
    /// Font dictionaries' identities by where their bytes are (address, length): each hashed
    /// once, not for every run set in it.
    seen: Vec<((usize, usize), u64)>,
    /// Type 3 fonts' ems (`type3_em`), by where their dictionaries' bytes are.
    type3: Vec<((usize, usize), f64)>,
}

/// Rules kept per page at most (a map draws hundreds of thousands of strokes).
const MAX_RULES: usize = 20_000;

/// Words in font names that say how a font is set.
const BOLD_NAMES: [&str; 5] = ["bold", "black", "heavy", "semibold", "demi"];
const ITALIC_NAMES: [&str; 4] = ["italic", "oblique", "cmti", "cmsl"];
const MONO_NAMES: [&str; 9] = ["mono", "courier", "consol", "menlo", "code", "cmtt", "typewriter", "inconsolata", "lucidaconsole"];

/// `/BaseFont` without a subset prefix (six capitals and `+`).
fn base_name(dict: &Dict<'_>) -> String {
    let name = dict.get::<Name<'_>>(b"BaseFont").map(|n| n.as_str().to_string()).unwrap_or_default();
    match name.split_once('+') {
        Some((tag, rest)) if tag.len() == 6 && tag.chars().all(|c| c.is_ascii_uppercase()) => rest.to_string(),
        _ => name,
    }
}

/// The font's descriptor: its own, or its descendant's for a composite font.
fn descriptor<'a>(dict: &Dict<'a>) -> Option<Dict<'a>> {
    dict.get::<Dict<'_>>(b"FontDescriptor").or_else(|| dict.get::<Array<'_>>(b"DescendantFonts")?.iter::<Object<'_>>().next()?.into_dict()?.get::<Dict<'_>>(b"FontDescriptor"))
}

impl Collect {
    /// The run's font key and weight, reading its dictionary the first time the page uses it.
    fn font_of(&mut self, run: &GlyphRun<'_, '_>) -> (u32, u16) {
        let data = || {
            run.glyphs().iter().find_map(|g| match &**g {
                Glyph::Outline(o) => Some(o.font_data()),
                _ => None,
            })
            .flatten()
        };
        let Some(dict) = run.font_dict() else {
            // The fallback font: what its program says.
            return data()
                .map(|f| {
                    let name = f.postscript_name.unwrap_or_default().to_ascii_lowercase();
                    let bold = BOLD_NAMES.iter().any(|w| name.contains(w));
                    ((f.cache_key as u32).max(1), f.weight.unwrap_or(if bold { 700 } else { 400 }).max(if bold { 700 } else { 0 }).min(1000) as u16)
                })
                .unwrap_or((0, 0));
        };
        // Its object and its own bytes: a dictionary written inline in the page's resources has
        // the page's object number, as every other font written there does.
        let bytes = dict.data();
        let at = (bytes.as_ptr() as usize, bytes.len());
        let id = match self.seen.iter().find(|s| s.0 == at) {
            Some(&(_, id)) => id,
            None => {
                use std::hash::{Hash, Hasher};
                let mut h = rustc_hash::FxHasher::default();
                dict.obj_id().hash(&mut h);
                bytes.hash(&mut h);
                let id = h.finish();
                self.seen.push((at, id));
                id
            }
        };
        if let Some(&(_, key, weight)) = self.fonts.iter().find(|f| f.0 == id) {
            return (key, weight);
        }
        let name = base_name(dict);
        let lower = name.to_ascii_lowercase();
        let desc = descriptor(dict);
        let flags = desc.as_ref().and_then(|d| d.get::<u32>(b"Flags")).unwrap_or(0);
        let angle = desc.as_ref().and_then(|d| d.get::<f32>(b"ItalicAngle")).unwrap_or(0.0);
        let program = data();
        let bold = BOLD_NAMES.iter().any(|w| lower.contains(w) || program.as_ref().and_then(|f| f.postscript_name.as_ref()).is_some_and(|p| p.to_ascii_lowercase().contains(w)));
        // Fonts whose program says: its weight (400 when it doesn't, 700 when the name says
        // bold). A Type 1 font says nothing: 0, which leaves bold to the ink (the name's word is
        // in `FontInfo::bold`).
        let weight = match &program {
            Some(f) => f.weight.unwrap_or(if bold { 700 } else { 400 }).max(if bold { 700 } else { 0 }),
            None => 0,
        }
        .min(1000) as u16;
        let italic = flags & 64 != 0 || angle.abs() > 0.5 || program.as_ref().is_some_and(|f| f.is_italic) || ITALIC_NAMES.iter().any(|w| lower.contains(w)) || lower.ends_with("-it");
        let mono = flags & 1 != 0 || program.as_ref().is_some_and(|f| f.is_monospace) || MONO_NAMES.iter().any(|w| lower.contains(w));
        let key = ((id ^ (id >> 32)) as u32).max(1);
        self.fonts.push((id, key, weight));
        self.out.fonts.push(FontInfo { key, name, bold, italic, mono });
        (key, weight)
    }
}

/// A Type 3 font's em against the one glyph boxes are set in (1000 units of its glyph
/// transform): 1 for a font whose widths are an em's. A font whose glyph units are its text
/// space's (FontMatrix [1 0 0 -1] set at 0.12 points: pdf.js's issue14999_reduced.pdf) has
/// letters a hundred ems wide, and its characters' boxes were slivers, each word a line of its
/// own; its widths say how big its em is, a letter being about half of one, as Poppler guesses.
fn type3_em(dict: &Dict<'_>) -> f64 {
    // A glyph unit's length along the text: the matrix's first column, turned or not.
    let scale = dict.get::<[f64; 6]>(b"FontMatrix").map_or(0.001, |m| m[0].hypot(m[1]));
    let mut widths: Vec<f64> = dict.get::<Array<'_>>(b"Widths").map(|w| w.iter::<f64>().take(256).map(|w| w * scale).filter(|w| w.is_finite() && *w > 0.0).collect()).unwrap_or_default();
    if widths.is_empty() {
        return 1.0;
    }
    let mid = widths.len() / 2;
    let typical = *widths.select_nth_unstable_by(mid, f64::total_cmp).1;
    if (0.1..=3.0).contains(&typical) { 1.0 } else { (typical / 0.5).clamp(1e-3, 1e3) }
}

/// A single solid bar on the math axis (a quarter em above the baseline). Require both
/// long, straight edges and allow a little missing ink at the ends for round caps.
fn minus_bar(path: &BezPath) -> Option<KRect> {
    let [PathEl::MoveTo(_), sides @ .., PathEl::ClosePath] = path.elements() else { return None };
    if sides.len() > 6 || sides.iter().any(|e| matches!(e, PathEl::MoveTo(_) | PathEl::ClosePath)) || !path.is_finite() {
        return None;
    }
    let b = path.control_box();
    if !(580.0..=640.0).contains(&b.width()) || !(35.0..=60.0).contains(&b.height()) || (b.center().y - 250.0).abs() > 10.0 {
        return None;
    }
    let edge = |y| path.segments().any(|s| matches!(s, kurbo::PathSeg::Line(l) if l.p0.y == y && l.p1.y == y && (l.p1.x - l.p0.x).abs() >= 0.88 * b.width()));
    (edge(b.y0) && edge(b.y1) && (0.97..=1.001).contains(&(kurbo::Shape::area(path).abs() / b.area()))).then_some(b)
}

/// Straight horizontal and vertical strokes, and thin filled bars, of `path` drawn with `t`.
fn rules(path: &BezPath, t: Affine, mode: &DrawMode, out: &mut Vec<Rect>) {
    let els = path.elements();
    if out.len() >= MAX_RULES || els.len() > 4096 {
        return;
    }
    let [a, b, c, d, ..] = t.as_coeffs();
    let scale = (a * d - b * c).abs().sqrt();
    let stroke = match mode {
        DrawMode::Stroke(s) | DrawMode::FillAndStroke(_, s) => Some((s.line_width as f64 * scale).max(0.1)),
        _ => None,
    };
    let fill = matches!(mode, DrawMode::Fill(_) | DrawMode::FillAndStroke(..));
    let mut sub: Vec<kurbo::Point> = Vec::new();
    let flush = |sub: &mut Vec<kurbo::Point>, out: &mut Vec<Rect>| {
        let pts: Vec<kurbo::Point> = sub.drain(..).map(|p| t * p).collect();
        if pts.len() < 2 {
            return;
        }
        let axis = |p: kurbo::Point, q: kurbo::Point| (p.y - q.y).abs() < 0.3 || (p.x - q.x).abs() < 0.3;
        if let Some(w) = stroke {
            for s in pts.windows(2) {
                let (p, q) = (s[0], s[1]);
                if axis(p, q) && (p - q).hypot() >= 4.0 && out.len() < MAX_RULES {
                    let r = KRect::from_points(p, q).inflate(w / 2.0, w / 2.0);
                    out.push(Rect::new(r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32));
                }
            }
        }
        if fill && (4..=5).contains(&pts.len()) && pts.windows(2).all(|s| axis(s[0], s[1])) {
            let r = pts.iter().fold(KRect::from_points(pts[0], pts[0]), |r, p| r.union_pt(*p));
            let (thin, long) = (r.width().min(r.height()), r.width().max(r.height()));
            if thin <= 3.0 && long >= 4.0 && out.len() < MAX_RULES {
                out.push(Rect::new(r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32));
            }
        }
    };
    for el in els {
        match *el {
            PathEl::MoveTo(p) => {
                flush(&mut sub, out);
                sub.push(p);
            }
            PathEl::LineTo(p) => sub.push(p),
            PathEl::ClosePath => {
                if let (Some(f), Some(l)) = (sub.first().copied(), sub.last().copied())
                    && f != l
                {
                    sub.push(f);
                }
                flush(&mut sub, out);
            }
            // A curve: not a rule; what came before it still can be.
            PathEl::QuadTo(..) | PathEl::CurveTo(..) => {
                flush(&mut sub, out);
            }
        }
    }
    flush(&mut sub, out);
}

/// Device calls one page's text extraction may take (the heaviest real page makes ~41 k).
/// Past it, interpretation stops, as rendering does (`Guard`).
const MAX_TEXT_CALLS: u64 = 500_000;

impl Collect {
    fn check_minus(&mut self, glyph: &OutlineGlyph, advance: f64, t: Affine, paint: &Paint<'_>) {
        // Dark, opaque ink only. White text on white paper can be an invisible text layer.
        let Paint::Color(color) = paint else { return };
        let [r, g, b, alpha] = color.to_rgba().components();
        if self.backdrop.is_none() || alpha < 1.0 || r.max(g).max(b) > 0.5 || !(740.0..=800.0).contains(&advance) || glyph.glyph_id() == GlyphId::NOTDEF {
            return;
        }
        // Bound both outline reads and the work per later draw, even on a wholly unmapped page.
        let key = glyph.identifier().cache_key();
        if self.minuses.len() >= 128 || (self.bars.len() >= 128 && !self.bars.contains_key(&key)) {
            return;
        }
        if let Some(b) = self.bars.entry(key).or_insert_with(|| minus_bar(&glyph.outline()))
            && (b.center().x - advance / 2.0).abs() <= 8.0
        {
            self.minuses.push((self.out.glyphs.len(), t.transform_rect_bbox(*b)));
        }
    }

    fn note_paint(&mut self, bounds: KRect, light: bool) {
        let Some(boxes) = &mut self.backdrop else { return };
        if !bounds.is_finite() || boxes.len() >= 1024 {
            self.backdrop = None;
        } else if light {
            // A pale table background gives enough contrast, but the same
            // fill after the glyph can completely erase a thin stroke.
            self.minuses.retain(|(_, bar)| bounds.intersect(*bar).area() == 0.0);
        } else {
            boxes.push(bounds);
        }
    }

    fn finish_minuses(&mut self, page: KRect) {
        let Some(boxes) = &self.backdrop else { return };
        if self.out.glyphs.len() > 16_384 {
            return;
        }
        for &(i, ink) in &self.minuses {
            if !page.contains_rect(ink) || boxes.iter().any(|b| b.intersect(ink).area() > 0.0) {
                continue;
            }
            // Fill and stroke can arrive as separate glyphs. A second text
            // pass may paint over just the bar, leaving the number visible.
            if self.out.glyphs.iter().enumerate().any(|(j, g)| {
                let r = g.quad.bbox();
                j != i && !g.invisible && ink.intersect(KRect::new(r.x0 as f64, r.y0 as f64, r.x1 as f64, r.y1 as f64)).area() > 0.0
            }) {
                continue;
            }
            self.out.glyphs[i].text.push('−');
        }
    }

    /// The glyphs drawn so far that opaque fills after them paint over, four fifths of each at
    /// least: PLOS ONE's "Check for updates" badge (a gradient in hundreds of strips) over the
    /// placeholder text under it. Not a strike through text, a highlight's edge.
    fn cover(&mut self, path: &BezPath, props: &DrawProps<'_>, mode: &DrawMode) {
        if !matches!(mode, DrawMode::Fill(_)) || props.soft_mask.is_some() || !matches!(props.blend_mode, BlendMode::Normal) || self.out.glyphs.is_empty() || self.groups.iter().any(|&g| g) {
            return;
        }
        // A solid colour or a shading (the badge's grey gradient), opaque.
        let opaque = match &props.paint {
            Paint::Color(c) => c.to_rgba().components()[3] >= 1.0,
            Paint::Pattern(p) => matches!(&**p, hayro_interpret::pattern::Pattern::Shading(s) if s.opacity >= 1.0),
        };
        if !opaque {
            return;
        }
        let shape = props.transform * path.clone();
        // What the clip leaves of it: a page-sized fill clipped to a figure's box covers the box.
        let b = kurbo::Shape::bounding_box(&shape);
        let b = self.clips.last().map_or(b, |c| c.intersect(b));
        if b.width() <= 0.0 || b.height() <= 0.0 {
            return;
        }
        // A rectangle covers what its box does; another shape only glyphs wholly inside it.
        let els = shape.elements();
        let axis = |p: kurbo::Point, q: kurbo::Point| (p.y - q.y).abs() < 0.3 || (p.x - q.x).abs() < 0.3;
        let pts: Vec<kurbo::Point> = els.iter().filter_map(|e| match *e {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => Some(p),
            _ => None,
        }).collect();
        let rect = els.len() <= 6 && (4..=5).contains(&pts.len()) && pts.windows(2).all(|w| axis(w[0], w[1])) && els.iter().all(|e| !matches!(e, PathEl::QuadTo(..) | PathEl::CurveTo(..)));
        // A map's water, a chart's area, its thousands of segments: not a badge over its text.
        if !rect && els.len() > 64 {
            return;
        }
        self.fills += 1;
        let cell = |v: f64| (v / COVER_CELL).floor() as i32;
        let (x0, y0, x1, y1) = (cell(b.x0), cell(b.y0), cell(b.x1), cell(b.y1));
        let mut cover_ids = |ids: &[usize]| {
            for &i in ids {
                if self.stamp[i] == self.fills || self.out.glyphs[i].covered {
                    continue;
                }
                self.stamp[i] = self.fills;
                let g = self.out.glyphs[i].quad.bbox();
                let gb = KRect::new(g.x0 as f64, g.y0 as f64, g.x1 as f64, g.y1 as f64);
                let area = gb.area().max(1e-6);
                let over = if rect {
                    b.intersect(gb).area()
                } else if b.contains(gb.origin()) && b.contains(kurbo::Point::new(gb.x1, gb.y1)) && kurbo::Shape::winding(&shape, gb.center()) != 0 {
                    area
                } else {
                    0.0
                };
                if over > 0.0 {
                    self.painted[i] += over as f32;
                    if self.painted[i] as f64 >= 0.8 * area {
                        self.out.glyphs[i].covered = true;
                    }
                }
            }
        };
        let area = (i64::from(x1) - i64::from(x0) + 1) as u64;
        let area = area.saturating_mul((i64::from(y1) - i64::from(y0) + 1) as u64);
        // A fill may extend billions of points beyond the page. Visit at most the occupied
        // cells, not every point of an attacker-controlled bounding box.
        if area > self.cells.len() as u64 {
            for (&(cx, cy), ids) in &self.cells {
                if (x0..=x1).contains(&cx) && (y0..=y1).contains(&cy) {
                    cover_ids(ids);
                }
            }
        } else {
            for cx in x0..=x1 {
                for cy in y0..=y1 {
                    if let Some(ids) = self.cells.get(&(cx, cy)) {
                        cover_ids(ids);
                    }
                }
            }
        }
    }

    fn charge(&mut self) {
        self.calls += 1;
        if self.calls > MAX_TEXT_CALLS {
            std::panic::resume_unwind(Box::new(super::render::StopRender));
        }
    }
}

fn quad(t: Affine, x0: f64, y0: f64, x1: f64, y1: f64) -> Quad {
    // Glyph space is y-up; page space is y-down, which `t` already flips.
    let p = |x: f64, y: f64| {
        let q = t * kurbo::Point::new(x, y);
        Point::new(q.x as f32, q.y as f32)
    };
    Quad { points: [p(x0, y1), p(x1, y1), p(x1, y0), p(x0, y0)] }
}

/// A glyph set in a vertical CMap: an em wide across the column about its vertical origin
/// (`origin`, in glyph space), its advance down it, with the text running down the page and its
/// top to the right, as on a page turned a quarter clockwise, so a column's glyphs make one line
/// (#467). Set upright, each was a line of its own; about the glyph's own origin, half an em left
/// of its ink and 0.88 em below.
fn column_quad(t: Affine, origin: kurbo::Vec2, advance: f64) -> Quad {
    let p = |x: f64, y: f64| {
        let q = t * kurbo::Point::new(origin.x + x, origin.y + y);
        Point::new(q.x as f32, q.y as f32)
    };
    Quad { points: [p(500.0, 0.0), p(500.0, -advance), p(-500.0, -advance), p(-500.0, 0.0)] }
}

// Allow for sharp joins and square caps. A hairline stays a device
// pixel even under a tiny transform, so budget one point in page space.
fn paint_bounds(b: KRect, t: Affine, mode: &DrawMode) -> KRect {
    let (DrawMode::Stroke(s) | DrawMode::FillAndStroke(_, s)) = mode else {
        return t.transform_rect_bbox(b);
    };
    let reach = s.miter_limit.max(2.0) as f64 / 2.0;
    if s.line_width == 0.0 {
        return t.transform_rect_bbox(b).inflate(reach, reach);
    }
    let pad = s.line_width.abs() as f64 * reach;
    t.transform_rect_bbox(b.inflate(pad, pad))
}

impl<'a> Device<'a> for Collect {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        self.charge();
        self.out.paths += 1;
        // A correction can hide just the bar, too little of its cell for `cover`. Err on
        // the side of leaving it unmapped if later paint could obscure it.
        if self.backdrop.is_some() && !matches!(mode, DrawMode::Invisible) {
            if path.elements().len() > 4096 {
                self.backdrop = None;
            } else {
                let bounds = paint_bounds(path.control_box(), props.transform, mode);
                let light = matches!(mode, DrawMode::Fill(_)) && matches!(props.blend_mode, BlendMode::Normal)
                    && matches!(&props.paint, Paint::Color(c) if c.to_rgba().components()[..3].iter().all(|v| *v >= 0.85));
                self.note_paint(bounds, light);
            }
        }
        if self.styled {
            rules(path, props.transform, mode, &mut self.out.rules);
            self.cover(path, &props, mode);
        }
    }
    fn push_clip_path(&mut self, clip: &ClipPath) {
        let b = kurbo::Shape::bounding_box(&clip.path);
        let inside = self.clips.last().map_or(b, |c| c.intersect(b));
        self.clips.push(inside);
    }
    fn push_transparency_group(&mut self, opacity: f32, mask: Option<SoftMask<'a>>, blend: BlendMode) {
        self.groups.push(opacity < 1.0 || mask.is_some() || !matches!(blend, BlendMode::Normal));
    }
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        self.charge();
        let invisible = matches!(mode, DrawMode::Invisible);
        let stroked = matches!(mode, DrawMode::Stroke(_) | DrawMode::FillAndStroke(_, _));
        let vertical = run.writing_mode() == WritingMode::Vertical;
        let mcid = self.marked.iter().rev().find_map(|m| *m);
        // The run's font: its dictionary's name and descriptor, and its program's weight.
        let (font, weight) = if self.styled { self.font_of(run) } else { (0, 0) };
        let em = match run.font_dict() {
            Some(dict) if run.glyphs().iter().any(|g| matches!(&**g, Glyph::Type3(_))) => {
                let bytes = dict.data();
                let at = (bytes.as_ptr() as usize, bytes.len());
                match self.type3.iter().find(|t| t.0 == at) {
                    Some(&(_, em)) => em,
                    None => {
                        let em = type3_em(dict);
                        self.type3.push((at, em));
                        em
                    }
                }
            }
            _ => 1.0,
        };
        for g in run.glyphs() {
            // The stroke width is in user space, not scaled with the
            // glyph. It can cover a sign well outside the advance box.
            if stroked && self.backdrop.is_some() {
                if let Glyph::Outline(o) = &**g {
                    let ink = g.transform().transform_rect_bbox(o.outline().control_box());
                    self.note_paint(paint_bounds(ink, props.transform, mode), false);
                } else {
                    self.backdrop = None;
                }
            }
            // A substitute's glyph is fitted to its width (condensed, or centred): its box is the
            // cell the PDF gives it, so it's taken from the transform without that fit.
            let fit = match &**g {
                Glyph::Outline(o) => o.fit(),
                Glyph::Type3(_) => Affine::IDENTITY,
            };
            let t = props.transform * g.transform() * if fit.determinant().abs() > 1e-9 { fit.inverse() } else { Affine::IDENTITY };
            // Down a column, the glyph's vertical advance: its width (none in a vertical font,
            // so half an em) left gaps between a column's Latin letters, read as word breaks.
            let column = match &**g {
                Glyph::Outline(o) if vertical => o.vertical_metrics(),
                _ => None,
            };
            let advance = match &**g {
                Glyph::Outline(_) if vertical => column.map(|c| c.1),
                Glyph::Outline(o) => o.advance_width(),
                Glyph::Type3(t3) => t3.advance_width(),
            }
            .filter(|a| a.is_finite() && *a > 0.0)
            .unwrap_or(if vertical { 1000.0 } else { 500.0 }) as f64;
            let em = if matches!(&**g, Glyph::Type3(_)) { em } else { 1.0 };
            let q = if vertical { column_quad(t, column.map_or(kurbo::Vec2::new(500.0, 880.0), |c| c.0), advance) } else { quad(t, 0.0, DESCENT * em, advance, ASCENT * em) };
            // Form appearances can place text outside their /BBox. Such text is clipped
            // from the page, and must not escape a widget's text-export region.
            if self.clips.last().is_some_and(|clip| {
                let b = q.bbox();
                clip.intersect(KRect::new(b.x0 as f64, b.y0 as f64, b.x1 as f64, b.y1 as f64)).area() <= 0.0
            }) {
                continue;
            }
            let [a, b, c, d, ..] = t.as_coeffs();
            let size = ((a * d - b * c).abs().sqrt() * 1000.0 * em) as f32;
            let text = match g.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(s)) => s,
                None => {
                    // An omitted minus reverses a measurement. Only infer it for plain fills
                    // outside marked content (which may supply its own /ActualText).
                    if let Glyph::Outline(o) = &**g
                        && !vertical && size > 0.0 && fit == Affine::IDENTITY && self.marked.is_empty()
                        && matches!(mode, DrawMode::Fill(_)) && matches!(props.blend_mode, BlendMode::Normal)
                        && props.soft_mask.is_none() && self.groups.is_empty() && self.clips.is_empty()
                    {
                        self.check_minus(o, advance, t, &props.paint);
                    }
                    String::new()
                }
            };
            let ink = match &**g {
                Glyph::Outline(o) if self.styled && text.chars().next().is_some_and(|c| c.is_alphanumeric()) => {
                    let area = *self.areas.entry(o.identifier().cache_key()).or_insert_with(|| kurbo::Shape::area(&o.outline()).abs());
                    (area / (advance * 1000.0)) as f32
                }
                _ => 0.0,
            };
            if self.styled {
                let g = q.bbox();
                let cell = |v: f32| (v as f64 / COVER_CELL).floor() as i32;
                for cx in cell(g.x0)..=cell(g.x1).min(cell(g.x0) + 4) {
                    for cy in cell(g.y0)..=cell(g.y1).min(cell(g.y0) + 4) {
                        self.cells.entry((cx, cy)).or_default().push(self.out.glyphs.len());
                    }
                }
                self.painted.push(0.0);
                self.stamp.push(0);
            }
            self.out.glyphs.push(RawGlyph { text, quad: q, size, invisible, covered: false, mcid, font, weight, ink });
        }
    }
    fn begin_marked_content(&mut self, _tag: &[u8], properties: Option<&hayro_interpret::hayro_syntax::object::Dict<'_>>) {
        self.marked.push(properties.and_then(|p| p.get::<i32>(b"MCID")));
    }
    fn end_marked_content(&mut self) {
        self.marked.pop();
    }
    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        self.charge();
        // The transform maps the image's pixel grid.
        let (w, h) = (image.width() as f64, image.height() as f64);
        self.note_paint(props.transform.transform_rect_bbox(KRect::new(0.0, 0.0, w, h)), false);
        self.out.images.push(quad(props.transform, 0.0, 0.0, w, h));
    }
    fn pop_clip(&mut self) {
        self.clips.pop();
    }
    fn pop_transparency_group(&mut self) {
        self.groups.pop();
    }
}

pub(crate) fn content(b: &HayroBackend, index: usize) -> PageContent {
    collect(b, index, false)
}

pub(crate) fn content_styled(b: &HayroBackend, index: usize) -> PageContent {
    collect(b, index, true)
}

fn collect(b: &HayroBackend, index: usize, styled: bool) -> PageContent {
    let mut dev = Collect { areas: Default::default(), bars: Default::default(), minuses: Vec::new(), backdrop: Some(Vec::new()), cells: Default::default(), painted: Vec::new(), clips: Vec::new(), groups: Vec::new(), stamp: Vec::new(), fills: 0, out: PageContent::default(), calls: 0, styled, marked: Vec::new(), fonts: Vec::new(), seen: Vec::new(), type3: Vec::new() };
    // The thread's render cache holds the document's parsed fonts: a fresh cache per page spent
    // 37% of extraction parsing them again. A stop at the call cap keeps what was collected.
    super::raster::guarded(b, || {
        super::raster::with_cache(b, |pdf, cache| {
            let Some(page) = pdf.pages().get(index) else { return };
            // A detached copy: the shared page would keep its decoded content stream for good,
            // so a pass over every page would hold all of them.
            let page = &page.detached();
            // Fonts this page shares with the last stay; the rest go (`raster::page`).
            cache.interpreter_cache.age_fonts();
            let (w, h) = page.render_dimensions();
            // The document's layer state, so text hidden now isn't extracted.
            let mut settings = b.settings.clone();
            settings.ocg_visibility = Some(b.current_visibility());
            let mut ctx = Context::new(
                page.initial_transform(true).to_kurbo(),
                KRect::new(0.0, 0.0, w as f64, h as f64),
                &cache.interpreter_cache,
                page.xref(),
                settings,
            );
            dev.areas = cache.glyph_areas.take();
            interpret_page(page, &mut ctx, &mut dev);
            dev.finish_minuses(KRect::new(0.0, 0.0, w as f64, h as f64));
            cache.glyph_areas.replace(std::mem::take(&mut dev.areas));
        })
    });
    dev.out
}
