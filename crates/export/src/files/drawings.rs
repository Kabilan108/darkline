//! Diagrams drawn with paths or labelled over a raster, for Markdown with image files.

use crate::page::Turn;
use reader_core::{Rect, TextPage, TextSource};
use reader_ops::inspect::{DrawingBounds, DrawingPath};

/// A page with potential drawings. Keep the lines needed to crop them from the
/// styled page read, without retaining glyphs or reading the text a second time.
pub struct DrawingPage {
    /// Zero-based page number.
    pub page: usize,
    turn: Turn,
    rect: Rect,
    lines: Vec<(Rect, bool, bool)>,
    panels: Vec<Rect>,
    pub(crate) equations: Vec<Rect>,
    pub(crate) labelled: Option<Rect>,
    column: Rect,
    pub(crate) overlay_only: bool,
}

// A raster can be just the background of a plot. Look for a set of short
// labels spread over it, not a title, panel letters or a scan's OCR layer.
fn labelled_image(tp: &TextPage, hidden: &[bool], saved: &[(Rect, String)]) -> Option<Rect> {
    let mut images = saved.iter().map(|(r, _)| *r).filter(|r| r.width().min(r.height()) >= 54.0);
    let image = images.next()?;
    if images.next().is_some() {
        return None;
    }
    let mut labels = Rect::EMPTY;
    let mut count = 0;
    for (line, &hidden) in tp.lines.iter().zip(hidden) {
        if hidden || !image.contains(line.bbox.center()) || line.words.len() > 3 || line.chars.len() >= 42 {
            continue;
        }
        let text = &tp.chars[line.chars.clone()];
        if text.iter().rev().find(|c| !c.c.is_whitespace()).is_some_and(|c| matches!(c.c, '.' | '!' | '?')) {
            continue;
        }
        let mut chars = text.iter().map(|c| c.c).filter(|c| c.is_alphanumeric());
        if chars.next().is_some_and(|c| c.is_numeric() || chars.next().is_some()) {
            labels = labels.union(&line.bbox);
            count += 1;
        }
    }
    (count >= 6 && labels.width() >= 0.5 * image.width() && labels.height() >= 0.5 * image.height()).then_some(image)
}

impl DrawingPage {
    fn aligned(&self, r: Rect, caption: Rect, gap: f32) -> bool {
        let cap = self.turn.rect(caption);
        r.width().min(r.height()) >= 54.0 && (-1.0..=gap).contains(&(cap.y0 - r.y1))
            && r.x1.min(cap.x1) - r.x0.max(cap.x0) >= 0.5 * r.width().min(cap.width())
    }

    pub(crate) fn above(&self, image: Rect, caption: Rect) -> bool {
        self.aligned(self.turn.rect(image), caption, 32.0)
    }

    pub(crate) fn labelled_above(&self, captions: &[Rect]) -> bool {
        matches!((self.labelled, captions), (Some(r), [cap]) if self.aligned(r, *cap, 50.0))
    }

    pub(crate) fn read(page: usize, tp: &TextPage, turn: Turn, hidden: &[bool], saved: &[(Rect, String)], paths: usize, equations: Vec<Rect>) -> Option<Box<Self>> {
        let rect = Rect::from_xywh(0.0, 0.0, tp.size.w, tp.size.h);
        if tp.source != TextSource::Pdf || tp.lines.len() > 4096 || rect.is_empty() || !rect.area().is_finite() {
            return None;
        }
        let labelled = labelled_image(tp, hidden, saved);
        if paths < 3 && labelled.is_none() && equations.is_empty() {
            return None;
        }
        let mut column = rect;
        if let Some(image) = labelled {
            for &equation in &equations {
                separate(&mut column, image, equation);
            }
        }
        let mut panels = Vec::new();
        let lines = tp.lines.iter().map(|l| {
            let r = l.bbox;
            let text: String = tp.chars[l.chars.clone()].iter().take(80).map(|c| c.c).collect();
            let prose = (l.words.len() >= 7 || l.chars.len() >= 42) && r.width() > 110.0 && text.chars().filter(|c| c.is_alphabetic()).count() >= 20;
            if matches!(text.as_bytes(), [b'(', b'a'..=b'z', b')', ..]) && panels.len() < 12 {
                panels.push(r);
            }
            let caption = crate::doc::caption(&text);
            if let Some(image) = labelled
                && (caption || text.split_once('|').is_some_and(|(s, _)| crate::doc::caption(s.trim_end())))
            {
                separate(&mut column, image, r);
            }
            (r, prose, caption)
        }).collect();
        Some(Box::new(Self { page, turn, rect, lines, panels, equations, labelled, column, overlay_only: false }))
    }

    pub(crate) fn separate_table(&mut self, table: Rect) {
        if let Some(image) = self.labelled {
            separate(&mut self.column, image, table);
        }
    }
}

// Bound connected panels at the neighboring table, caption or formula.
// Leave room for a painted border without cutting into the raster.
fn separate(column: &mut Rect, image: Rect, other: Rect) {
    if image.y0 - other.y1 > 50.0 || other.y0 - image.y1 > 50.0 {
        return;
    }
    if other.x0 >= image.x1 {
        column.x1 = column.x1.min((other.x0 - 2.0).max(image.x1));
    } else if other.x1 <= image.x0 {
        column.x0 = column.x0.max((other.x1 + 2.0).min(image.x0));
    }
}

// A two-column caption can start in just one column. Stop above it at
// running text in either column or a rule under the page header.
fn mixed_crop(layout: &DrawingPage, paths: &[DrawingPath], images: &[Rect], captions: &[Rect]) -> Option<Rect> {
    let DrawingPage { turn, rect: page, lines, .. } = layout;
    let (&[picture], &[caption], Some(image)) = (images, captions, layout.labelled) else { return None };
    let cap = turn.rect(caption);
    // Label positions came from the full placement. A small clipped
    // fragment may bear no relation to those labels.
    if picture.intersect(&image).area() < 0.95 * image.area() || picture.y1 > cap.y0 {
        return None;
    }
    let mut band = Rect::new(layout.column.x0, 0.0, layout.column.x1, cap.y0);
    for &(r, prose, caption) in lines {
        if (prose || caption) && r.y1 < cap.y0 {
            band.y0 = band.y0.max(r.y1);
        }
    }
    for path in paths.iter().rev().take_while(|p| p.rect.y1 < 0.08 * page.height()) {
        let r = path.rect;
        if !path.white && r.width() > 0.5 * page.width() && r.height() < 2.0 {
            band.y0 = band.y0.max(r.y1);
        }
    }
    if picture.y0 < band.y0 {
        return None;
    }
    // A single raster can underlie just one row of a multi-panel figure.
    let mut bounds = picture;
    // Grow horizontally only through connected panels. A table or plot in
    // another column may occupy exactly the same vertical range.
    let gap = (3.0 * cap.height()).clamp(12.0, 40.0);
    let ink = paths.iter().filter(|p| !p.white && p.rect.y0 >= band.y0 && p.rect.y1 <= band.y1).map(|p| &p.rect);
    for r in ink.clone() {
        if bounds.y0 - r.y1 > 50.0 {
            break;
        }
        if r.width().min(r.height()) >= 2.0 && bounds.x0 - r.x1 <= gap && r.x0 - bounds.x1 <= gap {
            bounds = bounds.union(r);
        }
    }
    // Reach from axes to ticks, their titles and the panel letters.
    for _ in 0..3 {
        let near = bounds.inflate(gap, gap);
        for &(r, prose, caption) in lines {
            if !prose && !caption && r.y0 >= band.y0 && r.y1 <= band.y1 && near.intersects(&r) {
                bounds = bounds.union(&r);
            }
        }
        for r in ink.clone() {
            if near.intersects(r) {
                bounds = bounds.union(r);
            }
        }
    }
    let crop = bounds.inflate(4.0, 4.0).intersect(&band);
    (crop.area() < 0.7 * page.area()).then(|| turn.back(crop))
}

pub(super) struct Crop {
    pub caption: usize,
    pub rect: Rect,
    pub overlay: bool,
}

pub(super) fn find(layout: &DrawingPage, drawings: DrawingBounds, captions: &[Rect], mixed: bool) -> Vec<Crop> {
    // The lines were read upright. The inspector and renderer use the displayed page.
    let DrawingPage { turn, rect: page, lines, panels, .. } = layout;
    let mut paths = drawings.paths;
    let header = |r: Rect| r.y1 < 0.08 * page.height() && r.height() < 30.0;
    paths.retain_mut(|path| {
        path.rect = turn.rect(path.rect);
        path.rect.area() < 0.7 * page.area() && (mixed || !header(path.rect))
    });
    paths.sort_by(|a, b| b.rect.y1.total_cmp(&a.rect.y1));
    let images: Vec<_> = drawings.images.into_iter().map(|r| turn.rect(r)).filter(|r| r.width() >= 54.0 && r.height() >= 54.0).collect();
    let overlay = if mixed {
        // A plot's legend may reach into the header margin.
        let crop = mixed_crop(layout, &paths, &images, captions);
        paths.retain(|p| !header(p.rect));
        crop
    } else {
        None
    };
    // A caption admitted only for its labelled raster must never select a
    // standalone drawing in a neighboring column.
    if layout.overlay_only {
        return overlay.into_iter().map(|rect| Crop { caption: 0, rect, overlay: true }).collect();
    }
    // Several panels can each have an explanation starting with "(a)" or "(b)".
    // Keep all the aligned lines of these short descriptions, even between panels.
    let panel = |r: &Rect| panels.len() >= 2 && panels.iter().any(|p| (p.x0 - r.x0).abs() < 3.0 && (0.0..55.0).contains(&(r.y0 - p.y0)));
    let mut out: Vec<Crop> = Vec::new();
    for (k, cap) in captions.iter().enumerate() {
        let cap = turn.rect(*cap);
        // A short caption can name a whole row of panels. Only split that row if
        // the facing column has its own caption or body text beside the drawing.
        let mut band = Rect::new(0.0, 0.0, page.x1, (cap.y0 + 0.15 * cap.height()).min(page.y1));
        let mid = page.center().x;
        let left = cap.center().x < mid;
        // Estimate the row's height from nearby paths on this side. Captions on
        // opposite sides can be staggered. A panel's white frame can include its
        // axes, but a backdrop across both columns says nothing about either.
        let mut top = cap.y0;
        let mut nearby = Rect::EMPTY;
        let mut next = page.y1;
        for path in &paths {
            let r = path.rect;
            if top - r.y1 > 80.0 {
                break;
            }
            if !path.white && r.y0 >= cap.y1 && r.height() >= 8.0 {
                next = next.min(r.y1);
            }
            if r.y1 > band.y1 + 1.0 || r.width().min(r.height()) < 2.0 {
                continue;
            }
            if !path.white {
                nearby = nearby.union(&r);
            }
            let same_side = if left { r.x1 <= mid.max(cap.x1) } else { r.x0 >= mid.min(cap.x0) };
            if same_side && r.x0 < cap.x1 && r.x1 > cap.x0 {
                top = top.min(r.y0);
            }
        }
        // Paired subtitles immediately below side-by-side plots can be long
        // enough to read as prose. Keep the row together across the gutter.
        let subtitle = |r: &Rect| nearby.x0 < mid && nearby.x1 > mid
            && (-2.0..=18.0).contains(&(r.y0 - nearby.y1)) && r.y1 < cap.y0
            && lines.len() <= 256 && lines.iter().any(|(other, _, caption)| !caption && (r.y0 - other.y0).abs() < 2.0
                && ((r.x1 < mid && other.x0 > mid) || (other.x1 < mid && r.x0 > mid)));
        let barrier = |r: &Rect, prose, caption| caption || (prose && r.height() > 0.8 * cap.height() && !panel(r) && !subtitle(r));
        // Text beside an earlier diagram cannot split a later row of
        // panels. Limit the estimate to the uninterrupted area above us.
        for &(r, prose, caption) in lines {
            if r.y1 > top && r.y1 < cap.y0 && r.x0 < cap.x1 && r.x1 > cap.x0 && barrier(&r, prose, caption) {
                top = r.y1;
            }
        }
        // A centered caption spans the gutter. A short one off to one side
        // can share a row with another figure, even at different heights.
        if cap.x1 <= mid + 3.0 || cap.x0 >= mid - 3.0 {
            for &(r, prose, caption) in lines {
                if r.y1 <= top || !barrier(&r, prose, caption) {
                    continue;
                }
                let facing = if left { r.x0 >= cap.x1 && r.center().x > mid } else { r.x1 <= cap.x0 && r.center().x < mid };
                if !facing {
                    continue;
                }
                // The next figure or table below a row of panels starts
                // a new row. It cannot make this one narrower.
                let staggered = caption && r.y0 <= next && r.y0 - cap.y1 < cap.y0 - top
                    && captions.iter().any(|c| turn.rect(*c).intersects(&r));
                if r.y0 >= cap.y1 && !staggered {
                    continue;
                }
                if left {
                    band.x1 = band.x1.min(mid.clamp(cap.x1, r.x0));
                } else {
                    band.x0 = band.x0.max(mid.clamp(r.x1, cap.x0));
                }
            }
        }
        // Set the top after the sides. A full-width paragraph above a
        // column counts even when its midpoint lies in the other column.
        for &(r, prose, caption) in lines {
            if r.y1 < cap.y0 && r.x1 > band.x0 && r.x0 < band.x1 && barrier(&r, prose, caption) {
                band.y0 = band.y0.max(r.y1);
            }
        }
        if band.height() < 40.0 {
            continue;
        }
        // Work up through adjacent rows of panels, starting just above the caption.
        // Rules and rectangular boxes alone can describe a table just as well.
        let mut bounds = Rect::EMPTY;
        let mut count = 0;
        let mut drawn = false;
        let inside = |p: &Rect| p.y1 <= band.y1 + 1.0 && p.y0 >= band.y0 - 1.0 && p.x0 >= band.x0 && p.x1 <= band.x1;
        for path in &paths {
            let p = path.rect;
            if !inside(&p) || p.width().min(p.height()) < 2.0 || (path.white && p.width() > 1.5 * nearby.width().max(cap.width())) {
                continue;
            }
            let gap = if bounds.is_empty() && panels.len() >= 2 { 80.0 } else { 50.0 };
            if bounds.y0.min(cap.y0) - p.y1 > gap {
                break;
            }
            bounds = bounds.union(&p);
            count += 1;
            drawn |= path.curve_or_diagonal;
        }
        if !drawn || count < 3 || bounds.width() < 48.0 || bounds.height() < 36.0 || bounds.x1 <= cap.x0 || bounds.x0 >= cap.x1 {
            continue;
        }
        // Include the axes and nearby labels, including vertical ones omitted in the
        // flow. A label can run past the paths it names.
        let mut marks = Rect::EMPTY;
        for path in &paths {
            let p = &path.rect;
            // Axes can stand clear of the traces. A straight stroke's centreline
            // has no area, unlike a filled bar above a caption.
            let margin = if p.is_empty() && p.width().max(p.height()) >= 36.0 { 12.0 } else { 4.0 };
            if inside(p) && bounds.inflate(margin, margin).intersects(&p.inflate(0.5, 0.5)) && p.width() < 1.5 * bounds.width() {
                bounds = bounds.union(p);
                if path.curve_or_diagonal {
                    marks = marks.union(p);
                }
            }
        }
        // A check mark in one cell doesn't make the whole table a drawing.
        if marks.width() * 3.0 < bounds.width() && marks.height() * 3.0 < bounds.height() {
            continue;
        }
        let panel_area = bounds.inflate(0.0, 60.0);
        for _ in 0..2 {
            let near = bounds.inflate(22.0, 12.0);
            for &(r, prose, caption) in lines {
                let label = !prose && near.intersects(&r) && r.y1 >= bounds.y0 - 6.0;
                if !caption && inside(&r) && (label || ((panel(&r) || subtitle(&r)) && panel_area.intersects(&r))) {
                    bounds = bounds.union(&r);
                }
            }
        }
        let crop = bounds.inflate(4.0, 4.0).intersect(&band);
        if crop.area() >= 0.7 * page.area() || images.iter().any(|r| r.intersects(&crop)) {
            continue;
        }
        let rect = turn.back(crop);
        if !out.iter().any(|crop| crop.rect.intersects(&rect)) {
            out.push(Crop { caption: k, rect, overlay: false });
        }
    }
    // Never replace an existing vector drawing at the same caption.
    if out.is_empty() && let Some(rect) = overlay {
        out.push(Crop { caption: 0, rect, overlay: true });
    }
    out
}
