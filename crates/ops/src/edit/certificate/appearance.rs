use super::{EditDoc, Obj, Options, sign};
use crate::edit::{chain, scripts::Setter};
use crate::pdf::Dict;
use crate::util::{invalid, pdf_date};
use kurbo::{Rect, Shape};
use reader_core::Result;
use std::fmt::Write;

/// Lay out in displayed page space, y up. The form turns the whole composition against /Rotate.
pub(super) fn details(doc: &mut EditDoc, options: &Options<'_>, date: &str, size: [f64; 2], rotate: i32) -> Result<Obj> {
    let [w, h] = size;
    if !size.iter().all(|v| v.is_finite() && *v > 0.0) {
        return Err(invalid("choose a visible signature field"));
    }
    let pad = (w.min(h) * 0.07).min(5.0);
    let mut text = Rect::new(pad, pad, w - pad, h - pad);
    let mut body = String::new();
    let mut image = None;
    if let Some(sig) = options.appearance {
        let mut art = text;
        if w >= 2.2 * h {
            art.x1 = w * 0.4 - pad;
            text.x0 = w * 0.4 + pad;
        } else {
            art.y0 = h * 0.6 + pad;
            text.y1 = h * 0.6 - pad;
        }
        let [sw, sh] = sig.size.map(f64::from);
        if !sig.size.iter().all(|v| v.is_finite() && *v > 0.0) {
            return Err(invalid("a signature needs some size"));
        }
        let k = (art.width() / sw).min(art.height() / sh);
        let x = art.x0 + (art.width() - sw * k) / 2.0;
        let y = art.y0 + (art.height() - sh * k) / 2.0;
        let (ink, im) = sign::content(sig)?;
        image = im;
        let _ = writeln!(body, "q {k:.9} 0 0 {k:.9} {x:.6} {y:.6} cm\n{ink}Q");
    }

    let name = options.identity.display_name();
    if name.trim().is_empty() {
        return Err(invalid("the signing certificate has no name to display"));
    }
    let mut lines = vec![name, pdf_date(date).replace('T', " ").replace('Z', " UTC")];
    for (label, value) in [("Reason", options.reason), ("Location", options.location)] {
        if !value.trim().is_empty() {
            lines.push(format!("{label}: {}", value.trim()));
        }
    }
    let fonts = draw_text(doc, &mut body, text, &lines)?;
    let mut res = Dict::new();
    res.set("Font", fonts);
    Ok(sign::appearance_stream(doc, size, rotate, body, image, res))
}

fn draw_text(doc: &mut EditDoc, body: &mut String, area: Rect, lines: &[String]) -> Result<Dict> {
    let mut set = Setter::new(&lines.concat(), &|_| None, &|_| 0.0, None);
    if !chain::sans_bold().is_some_and(|data| set.seed(data, 0)) {
        return Err(invalid("the signature font is unavailable"));
    }
    let missing = |c| invalid(format!("no font on this system has “{c}”"));
    // Work in thousandths of an em. Wrap at Unicode line breaks before fitting the block,
    // keeping the date together unless the field is particularly narrow.
    let aspect = area.width() / area.height();
    let date_width = set.measure(&lines[1]).map_err(missing)?;
    let wrap_width = (aspect * 1250.0 * (lines.len() as f64 + 0.3)).max(if aspect < 1.5 { date_width * 0.6 } else { date_width });
    let mut rows = Vec::new();
    let (mut width, mut height) = (0.0_f64, 0.0);
    for (i, line) in lines.iter().enumerate() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        let em: f64 = if i == 0 { 1.32 } else { 1.0 };
        let mut ends = vec![];
        if i != 1 || aspect < 1.5 {
            let (mut start, mut used) = (0, 0.0);
            for (end, _) in unicode_linebreak::linebreaks(&line) {
                let advance = set.measure(&line[start..end]).map_err(missing)? * em;
                if used > 0.0 && used + advance > wrap_width {
                    ends.push(start);
                    used = 0.0;
                }
                used += advance;
                start = end;
            }
        }
        let mut start = 0;
        for end in ends.into_iter().chain([line.len()]) {
            let row = set.line(line[start..end].trim()).map_err(missing)?;
            start = end;
            // Accents and fallback scripts can overhang both the advances and the line metrics.
            let mut bounds = Rect::new(0.0, -180.0, row.width, 740.0);
            for path in set.placed(&row, &|_| None).into_iter().filter_map(|g| g.outline) {
                bounds = bounds.union(path.bounding_box());
            }
            let scale = em.min(wrap_width / bounds.width());
            width = width.max(bounds.width() * scale);
            let baseline = height + bounds.y1 * scale;
            rows.push((row, i == 0, scale, -bounds.x0 * scale, baseline));
            height += bounds.height() * scale + 320.0;
        }
    }
    height -= 320.0;
    let fit = (area.width() / width).min(area.height() / height);
    let top = area.y1 - (area.height() - height * fit) / 2.0;
    let fonts = set.fonts(doc);
    let base = fonts.first().ok_or_else(|| invalid("the signature font could not be embedded"))?;
    let base = String::from_utf8_lossy(&base.0);
    for (row, name, scale, left, baseline) in rows {
        let gray = if name { 0.08 } else { 0.25 };
        let (k, x, y) = (scale * fit, area.x0 + left * fit, top - baseline * fit);
        let ops = set.show(&row, &base, 1000.0);
        let _ = writeln!(body, "BT {gray} g {k:.9} 0 0 {k:.9} {x:.6} {y:.6} Tm {ops} ET");
    }
    let mut resources = Dict::new();
    for (name, r) in fonts {
        resources.set(name, r);
    }
    Ok(resources)
}
