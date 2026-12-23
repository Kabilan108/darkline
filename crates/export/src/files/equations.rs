//! Source rectangles for numbered displays. The number anchors a column and a row,
//! even when the text layer puts the formula, fraction and number on separate lines.

use reader_core::{Rect, TextChar, TextLine, TextPage, TextSource, TextWord};

// (1), (1a), (2.3), (A.1). Some embedded fonts map parentheses to ð and Þ.
fn number(chars: &[TextChar]) -> bool {
    let [open, inner @ .., close] = chars else { return false };
    if !matches!((open.c, close.c), ('(', ')') | ('ð', 'Þ')) {
        return false;
    }
    let inner = match inner {
        [rest @ .., c] if c.c.is_ascii_lowercase() => rest,
        _ => inner,
    };
    let digits = |s: &[TextChar]| (1..=3).contains(&s.len()) && s[0].c != '0' && s.iter().all(|c| c.c.is_ascii_digit());
    if let Some(i) = inner.iter().position(|c| c.c == '.') {
        (digits(&inner[..i]) || i == 1 && inner[0].c.is_ascii_uppercase()) && digits(&inner[i + 1..])
    } else {
        digits(inner)
    }
}

// Require a repeated margin. Measuring from the number handles inset columns and
// leaves pages without enough running text alone.
fn column(tp: &TextPage, tag: Rect, left: bool) -> Option<Rect> {
    let edge = |b: Rect| if left { b.x0 } else { b.x1 };
    let mut widths = Vec::new();
    for line in &tp.lines {
        let b = line.bbox;
        if line.words.len() >= 4 && b.width() >= tp.size.w / 4.0 && (edge(b) - edge(tag)).abs() <= tag.height() {
            widths.push(b.width());
        }
    }
    if widths.len() < 3 {
        return None;
    }
    // Allow for short lines at paragraph ends.
    let q = 3 * widths.len() / 4;
    let width = *widths.select_nth_unstable_by(q, f32::total_cmp).1;
    let (x0, x1) = if left { (tag.x0, tag.x0 + width) } else { (tag.x1 - width, tag.x1) };
    Some(Rect::new(x0, 0.0, x1, tp.size.h).inflate(tag.height(), 0.0))
}

fn operator(c: char) -> bool {
    // The last three are equals and less-or-equal in legacy font encodings.
    "=≤≥≠≈≡∼∝∑∫∈→⇒¼\u{f03d}\u{f0a3}".contains(c)
}

fn barrier(tp: &TextPage, line: &TextLine, col: Rect, tag: Rect) -> bool {
    let cs = &tp.chars[line.chars.clone()];
    let b = line.bbox;
    if b.x0 < col.x0 || b.x1 > col.x1 || line.rtl || line.ocr || cs.first().is_none_or(|c| c.quad.direction().x < 0.99) {
        return true;
    }
    // A short phrase at the margin often introduces or explains the display.
    // Allow variable names on other rows of an aligned system.
    let mut words = cs.split(|c| !c.c.is_alphabetic() || matches!(c.c, 'ð' | 'Þ' | 'þ'));
    if b.x0 < col.x0 + 3.0 * tag.height() && (b.y1 <= tag.y0 || b.y0 >= tag.y1) {
        let length = if cs.iter().any(|c| operator(c.c)) { 4 } else { 2 };
        return words.any(|s| s.len() >= length);
    }
    words.filter(|s| s.len() >= 3).nth(2).is_some()
}

// In reading order a denominator can follow the number. Group by vertical
// gaps instead, stopping at prose so a short lead-in stays outside the crop.
fn cluster(tp: &TextPage, lines: &[&TextLine], col: Rect, tag: &TextWord) -> Option<Rect> {
    let mut group = Rect::EMPTY;
    let mut anchored = false;
    for &line in lines {
        let r = line.bbox;
        if !r.intersects(&col) {
            continue;
        }
        let stop = barrier(tp, line, col, tag.bbox);
        if stop || r.y0 > group.y1 + tag.bbox.height() * 0.5 {
            if anchored {
                break;
            }
            group = Rect::EMPTY;
            if stop {
                continue;
            }
        }
        group = group.union(&r);
        anchored |= line.chars.contains(&tag.chars.start);
    }
    (anchored && group.height() <= tp.size.h / 4.0).then_some(group)
}

fn display(tp: &TextPage, lines: &[&TextLine], tag: &TextWord, left: bool) -> Option<Rect> {
    let b = tag.bbox;
    let em = b.height();
    let col = column(tp, b, left)?;
    let group = cluster(tp, lines, col, tag)?;
    // Tall delimiters draw outside the nominal glyph boxes. Share the gap
    // with the next line instead of extending all the way up to its text.
    let mut crop = group.inflate(em * 0.5, em * 0.5);
    let mut row = Vec::new();
    let mut stacked = false;
    for &line in lines {
        let r = line.bbox;
        if !r.intersects(&col) && !r.intersects(&crop) {
            continue;
        }
        let clearance = if r.x1 > group.x0 && r.x0 < group.x1 { 1.0 } else { 0.0 };
        if r.y1 <= group.y0 {
            crop.y0 = crop.y0.max((r.y1 + group.y0) * 0.5).max(r.y1 + clearance);
        } else if r.y0 >= group.y1 {
            crop.y1 = crop.y1.min((r.y0 + group.y1) * 0.5).min(r.y0 - clearance);
        } else {
            if r.intersect(&group) != r || barrier(tp, line, col, b) {
                return None;
            }
            for w in &tp.words[line.words.clone()] {
                let dy = (w.bbox.center().y - b.center().y).abs();
                stacked |= dy > em / 4.0 && dy < em;
                if w.chars != tag.chars && w.bbox.y0 < b.y1 && w.bbox.y1 > b.y0 {
                    row.push(w);
                }
            }
        }
    }
    if row.len() > 256 || group.intersect(&crop) != group {
        return None;
    }
    // Tables have wide gaps between cells. A left number can also start a
    // list, so require the formula to reach the middle of the column.
    row.sort_unstable_by(|a, b| a.bbox.x0.total_cmp(&b.bbox.x0));
    let mut end = row.first()?.bbox.x0;
    if left && end - b.x1 < 2.0 * em {
        return None;
    }
    // Stacked fractions leave holes on the number's baseline.
    let gap = if stacked { 3.0 * em } else { 1.5 * em };
    let mut math = false;
    for word in row {
        // A short instruction can have an operator too. A pair of letters
        // after the operator is often a product, as in F = ma.
        let cs = &tp.chars[word.chars.clone()];
        let prose = if stacked {
            // A left-hand number can also introduce an instruction such as
            // "Set x = ...". Keep Greek indices and multi-letter products.
            left && !math && cs.iter().all(|c| c.c.is_ascii_alphabetic())
                && (cs.len() >= 3 || matches!(cs, [a, b] if a.c.is_ascii_uppercase() && b.c.is_ascii_lowercase()))
        } else {
            cs.len() >= (if math { 3 } else { 2 }) && cs.iter().all(|c| c.c.is_alphabetic())
        };
        // A label such as “Total:” or “p-value” is still prose when
        // punctuation or a superscript shares the word.
        let footnoted = cs.first().is_some_and(|c| c.c.is_ascii_uppercase())
            && cs.last().is_some_and(|c| c.c.is_ascii_digit());
        let labelled = !math && (footnoted || cs.iter().any(|c| matches!(c.c, ':' | '-')))
            && cs.split(|c| !c.c.is_ascii_alphabetic()).any(|s| s.len() >= 4);
        if prose || labelled || word.bbox.x0 - end > gap {
            return None;
        }
        math |= cs.iter().any(|c| operator(c.c));
        end = end.max(word.bbox.x1);
    }
    let clear = if left { end >= col.center().x } else { b.x0 - end >= em };
    (math && clear).then_some(crop)
}

/// Page-space crops in the order of their numbers in the text layer.
/// Exclude figures and ruled tables only after finding the whole formula.
pub(crate) fn find(tp: &TextPage, excluded: &[Rect]) -> Vec<Rect> {
    let (w, h) = (tp.size.w, tp.size.h);
    if tp.source != TextSource::Pdf || tp.lines.len() > 1024 || tp.words.len() > 16_384 || tp.chars.len() > 65_536
        || excluded.len() > 1024
        || !(1.0..=4096.0).contains(&w) || !(1.0..=4096.0).contains(&h)
    {
        return Vec::new();
    }
    let mut tags = Vec::new();
    for l in &tp.lines {
        let ws = &tp.words[l.words.clone()];
        for (word, left) in [(ws.first(), true), (ws.last(), false)] {
            let Some(word) = word else { continue };
            let b = word.bbox;
            if (5.0..=24.0).contains(&b.height()) && b.y0 > h * 0.05 && b.y1 < h * 0.95 && number(&tp.chars[word.chars.clone()]) {
                tags.push((word, left));
            }
        }
    }
    if tags.is_empty() || tags.len() > 32 {
        return Vec::new();
    }
    let mut lines: Vec<_> = tp.lines.iter().collect();
    lines.sort_unstable_by(|a, b| a.bbox.y0.total_cmp(&b.bbox.y0));
    let page = Rect::new(0.0, 0.0, w, h);
    let mut out = Vec::new();
    // Bound the number and area of attachments even on a page full of numbers.
    for (tag, left) in tags {
        if let Some(crop) = display(tp, &lines, tag, left)
            && crop.intersect(&page) == crop && crop.area() <= 262_144.0
            && !excluded.iter().chain(&out).any(|r| crop.intersects(r))
        {
            out.push(crop);
            if out.len() == 8 {
                break;
            }
        }
    }
    out
}
