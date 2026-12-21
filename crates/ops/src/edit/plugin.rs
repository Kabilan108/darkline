//! Plugin edit requests, turned into document operations.
//!
//! Only the document effects a plugin can propose are accepted: markup annotations on one page,
//! a vector stamp recipe, and a bounded metadata proposal. Everything a plugin asks for becomes
//! one grouped operation, so one plugin run is one undo step (and one journal entry).

use super::Op;
use super::annots::{self, Markup, Shape};
use super::stamps::{Border, Look};
use serde_json::Value;

const MAX_EDITS: usize = 16;
const MAX_TEXT_BYTES: usize = 512;
const MAX_METADATA_FIELDS: usize = 32;
const MAX_METADATA_KEY_BYTES: usize = 64;
const MAX_METADATA_VALUE_BYTES: usize = 512;
const MAX_METADATA_BYTES: usize = 4 * 1024;
const PAGE_EPSILON: f64 = 0.01;

const DEFAULT_HIGHLIGHT: u32 = 0xFFD640;
const DEFAULT_NOTE: u32 = 0xFFC247;
const DEFAULT_CALLOUT: u32 = 0x2563EB;
const DEFAULT_STAMP: u32 = 0x1F2937;

/// Turn a plugin's requested edits, vector recipe and metadata proposal into one operation for
/// the current document's page `page` (zero-based).
///
/// The host checks the document generation and page rotation before applying the returned
/// operation. This checks the edit policy itself: only the four annotation kinds, rectangles
/// inside the visible page, integer 24-bit RGB colours, bounded text, safe metadata keys and
/// values, and only the page that was shown to the plugin.
pub fn apply(
    doc: &reader_core::Document,
    page: usize,
    edits: &[Value],
    vector: Option<&Value>,
    metadata: Option<&Value>,
) -> Result<Op, String> {
    reject_protected(doc)?;
    if page >= doc.page_count() {
        return Err(format!("page {} is not in the document", page + 1));
    }
    let size = doc.page_size(page).map_err(|e| e.to_string())?;
    let page_size = [size.w as f64, size.h as f64];
    if !(page_size[0].is_finite() && page_size[1].is_finite() && page_size[0] > 0.0 && page_size[1] > 0.0) {
        return Err("the page has no usable size".into());
    }
    if edits.len() > MAX_EDITS {
        return Err(format!("too many edits ({}; at most {MAX_EDITS})", edits.len()));
    }

    let mut ops = Vec::with_capacity(edits.len() + 2);
    for value in edits {
        ops.push(edit_op(page, page_size, value)?);
    }
    if let Some(recipe) = vector.filter(|v| !v.is_null()) {
        ops.push(super::recipe::stamp_after_policy(doc, page, recipe).map_err(|e| format!("vector recipe: {e}"))?);
    }
    if let Some(meta) = metadata.filter(|v| !v.is_null())
        && let Some(op) = metadata_op(meta)?
    {
        ops.push(op);
    }
    match ops.len() {
        0 => Err("the plugin requested no changes".into()),
        1 => Ok(ops.pop().expect("one operation")),
        _ => Ok(Op::Group(ops)),
    }
}

/// Refuse signed and encrypted documents. Fail closed when the PDF structure can't be inspected.
pub fn reject_protected(doc: &reader_core::Document) -> Result<(), String> {
    if doc.is_encrypted() {
        return Err("encrypted documents can't be edited by a plugin".into());
    }
    let pdf = doc
        .engine_pdf()
        .ok_or_else(|| "the document can't be inspected for encryption or signatures".to_string())?;
    let inspector = crate::inspect::Inspector::from_engine(pdf.clone());
    if inspector.security().is_some() {
        return Err("encrypted documents can't be edited by a plugin".into());
    }
    let form = inspector.form();
    if form
        .fields
        .iter()
        .any(|f| f.kind == "signature" && f.signed == Some(true))
    {
        return Err("signed documents can't be edited by a plugin".into());
    }
    let edit = crate::edit::open_engine(pdf, None, None)
        .map_err(|e| format!("the document can't be inspected for signatures: {e}"))?;
    if edit.source_count() > 0 && edit.source(0).trailer.encrypted {
        return Err("encrypted documents can't be edited by a plugin".into());
    }
    if edit.signatures() > 0 {
        return Err("signed documents can't be edited by a plugin".into());
    }
    Ok(())
}

fn edit_op(page: usize, page_size: [f64; 2], value: &Value) -> Result<Op, String> {
    let obj = value.as_object().ok_or("each edit must be an object")?;
    for key in obj.keys() {
        if !matches!(key.as_str(), "kind" | "rect" | "text" | "color") {
            return Err(format!("unknown edit field `{key}`"));
        }
    }
    let kind = obj.get("kind").and_then(Value::as_str).ok_or("an edit needs a kind")?;
    let rect = edit_rect(obj.get("rect").ok_or("an edit needs rect [x, y, w, h]")?, page_size)?;
    match kind {
        "add_highlight" => {
            let color = edit_color(obj, DEFAULT_HIGHLIGHT)?;
            let text = edit_text(obj, false)?;
            let (id, date) = annots::stamp();
            let markup = Markup {
                shape: Shape::Highlight(vec![rect]),
                color: rgb(color),
                opacity: 0.4,
                width: 2.0,
                contents: text,
                ..Markup::default()
            };
            Ok(Op::AddMarkup { page, markup, id, date })
        }
        "add_note" => {
            let color = edit_color(obj, DEFAULT_NOTE)?;
            let text = edit_text(obj, false)?;
            let (id, date) = annots::stamp();
            let markup = Markup {
                shape: Shape::Note([rect[0], rect[1]]),
                color: rgb(color),
                opacity: 1.0,
                width: 1.0,
                contents: text,
                ..Markup::default()
            };
            Ok(Op::AddMarkup { page, markup, id, date })
        }
        "add_callout" => {
            let color = edit_color(obj, DEFAULT_CALLOUT)?;
            let text = edit_text(obj, false)?;
            let height = rect[3] - rect[1];
            let size = (height * 0.8).clamp(4.0, 12.0);
            let (id, date) = annots::stamp();
            let ink = rgb(color);
            let markup = Markup {
                shape: Shape::FreeText {
                    rect,
                    size,
                    align: None,
                    border_color: Some(ink),
                    fill_color: None,
                    font: None,
                    fit: false,
                },
                color: ink,
                opacity: 1.0,
                width: 1.0,
                contents: text,
                ..Markup::default()
            };
            Ok(Op::AddMarkup { page, markup, id, date })
        }
        "add_stamp" => {
            let color = edit_color(obj, DEFAULT_STAMP)?;
            let text = edit_text(obj, true)?.expect("required text");
            let lines: Vec<String> = text.lines().map(str::to_string).collect();
            let lines = if lines.is_empty() { vec![text] } else { lines };
            let (id, date) = annots::stamp();
            let (x0, y0, x1, y1) = (rect[0], rect[1], rect[2], rect[3]);
            let look = Look::Text {
                lines,
                color: rgb_f32(color),
                border: Border::Box,
                name: None,
                template: None,
            };
            Ok(Op::AddStamp {
                page,
                center: [(x0 + x1) / 2.0, (y0 + y1) / 2.0],
                width: x1 - x0,
                angle: 0.0,
                look,
                author: String::new(),
                id,
                date,
            })
        }
        other => Err(format!("unknown edit kind `{other}`")),
    }
}

fn edit_rect(value: &Value, page_size: [f64; 2]) -> Result<[f64; 4], String> {
    let a = value
        .as_array()
        .filter(|a| a.len() == 4)
        .ok_or("rect must be [x, y, w, h]")?;
    let mut n = [0.0; 4];
    for (slot, raw) in n.iter_mut().zip(a) {
        *slot = raw
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or("rect values must be finite numbers")?;
    }
    let [x, y, w, h] = n;
    if w <= 0.0 || h <= 0.0 {
        return Err("rect width and height must be positive".into());
    }
    let [pw, ph] = page_size;
    if x < -PAGE_EPSILON || y < -PAGE_EPSILON || x + w > pw + PAGE_EPSILON || y + h > ph + PAGE_EPSILON {
        return Err(format!("rect [{x}, {y}, {w}, {h}] leaves the page"));
    }
    let x0 = x.clamp(0.0, pw);
    let y0 = y.clamp(0.0, ph);
    let x1 = (x + w).clamp(0.0, pw);
    let y1 = (y + h).clamp(0.0, ph);
    if x1 <= x0 || y1 <= y0 {
        return Err("rect is outside the page".into());
    }
    Ok([x0, y0, x1, y1])
}

fn edit_color(obj: &serde_json::Map<String, Value>, default: u32) -> Result<u32, String> {
    match obj.get("color") {
        None | Some(Value::Null) => Ok(default),
        Some(value) => {
            let n = value
                .as_f64()
                .filter(|n| n.is_finite() && n.fract() == 0.0 && (0.0..=16_777_215.0).contains(n))
                .ok_or("color must be a 24-bit RGB integer")?;
            Ok(n as u32)
        }
    }
}

fn edit_text(obj: &serde_json::Map<String, Value>, required: bool) -> Result<Option<String>, String> {
    match obj.get("text") {
        None | Some(Value::Null) => {
            if required {
                Err("this edit needs text".into())
            } else {
                Ok(None)
            }
        }
        Some(Value::String(s)) => {
            check_text(s, MAX_TEXT_BYTES)?;
            if required && s.trim().is_empty() {
                return Err("this edit needs non-empty text".into());
            }
            Ok(Some(s.clone()))
        }
        Some(_) => Err("text must be a string".into()),
    }
}

fn rgb(color: u32) -> [f64; 3] {
    [
        f64::from((color >> 16) & 0xFF) / 255.0,
        f64::from((color >> 8) & 0xFF) / 255.0,
        f64::from(color & 0xFF) / 255.0,
    ]
}

fn rgb_f32(color: u32) -> [f32; 3] {
    [
        ((color >> 16) & 0xFF) as f32 / 255.0,
        ((color >> 8) & 0xFF) as f32 / 255.0,
        (color & 0xFF) as f32 / 255.0,
    ]
}

fn metadata_op(value: &Value) -> Result<Option<Op>, String> {
    let obj = value.as_object().ok_or("metadata must be an object")?;
    let map = if let Some(changes) = obj.get("changes") {
        if obj.len() != 1 {
            return Err("metadata must be flat fields or {changes: {...}}".into());
        }
        changes.as_object().ok_or("metadata changes must be an object")?
    } else {
        obj
    };
    if map.len() > MAX_METADATA_FIELDS {
        return Err(format!(
            "too many metadata fields ({}; at most {MAX_METADATA_FIELDS})",
            map.len()
        ));
    }
    let mut changes = Vec::with_capacity(map.len());
    let mut total = 0usize;
    for (raw, value) in map {
        let key = metadata_key(raw)?;
        let (val, len) = match value {
            Value::Null => (None, 0),
            Value::String(s) => {
                check_text(s, MAX_METADATA_VALUE_BYTES)?;
                (Some(s.clone()), s.len())
            }
            _ => return Err(format!("metadata field `{raw}` must be a string or null")),
        };
        total = total.saturating_add(raw.len()).saturating_add(len);
        if total > MAX_METADATA_BYTES {
            return Err("metadata is too large".into());
        }
        changes.push((key.to_string(), val));
    }
    if changes.is_empty() {
        Ok(None)
    } else {
        Ok(Some(Op::SetMetadata {
            changes,
            clear: false,
            strip_xmp: false,
        }))
    }
}

fn metadata_key(raw: &str) -> Result<&'static str, String> {
    if raw.is_empty()
        || raw.len() > MAX_METADATA_KEY_BYTES
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(format!("metadata field `{raw}` is not a usable key"));
    }
    let key = raw.to_ascii_lowercase().replace('-', "_");
    match key.as_str() {
        "title" => Ok("title"),
        "author" => Ok("author"),
        "subject" => Ok("subject"),
        "keywords" => Ok("keywords"),
        "creator" => Ok("creator"),
        "producer" => Ok("producer"),
        "creation_date" | "creationdate" => Ok("creation_date"),
        "modification_date" | "modificationdate" | "moddate" => Ok("modification_date"),
        _ => Err(format!("unknown metadata field `{raw}`")),
    }
}

fn check_text(text: &str, max_bytes: usize) -> Result<(), String> {
    if text.len() > max_bytes {
        return Err(format!("text is too long ({} bytes; at most {max_bytes})", text.len()));
    }
    if text.chars().any(forbidden_char) {
        return Err("text contains a control or bidi formatting character".into());
    }
    Ok(())
}

fn forbidden_char(c: char) -> bool {
    let u = c as u32;
    matches!(
        u,
        0x00..=0x08
            | 0x0B..=0x0C
            | 0x0E..=0x1F
            | 0x7F..=0x9F
            | 0x061C
            | 0x180E
            | 0x200B..=0x200F
            | 0x2028..=0x202E
            | 0x2060..=0x206F
            | 0xFEFF
    )
}
