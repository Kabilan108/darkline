//! Text boxes typed where they sit, as the desktop's (`apps/desktop/src/edit/text_box.rs`): how a
//! box's text is set as it's typed (`annots::text_box_preview`: its lines, where the caret goes,
//! how big it is), its glyphs drawn into the app's pixels as the saved file will draw them, and a
//! box's text, rectangle, size and colour set as one edit. The page under a box being moved or
//! typed in, without it, is `reader_render_hiding`'s.

use super::*;
use reader_ops::edit::annots::TextBoxPreview;
use std::ffi::c_char;

/// A text box's text as it's set (reader_text_box_layout). Opaque; free it with
/// reader_text_box_free.
pub struct ReaderTextBox {
    preview: TextBoxPreview,
    lines: Vec<ReaderTextBoxLine>,
    carets: Vec<f32>,
}

/// A line of a text box: the text it shows (`start..end`, UTF-16 code units, as Swift's and
/// Kotlin's strings count; the space a line breaks at belongs to neither), its top and bottom
/// (page points), and where the caret goes (x, page points) at each code unit boundary from
/// `start` to `end`: `end - start + 1` of reader_text_box_carets from `carets_offset` (inside a
/// surrogate pair, its start's).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ReaderTextBoxLine {
    pub start: u32,
    pub end: u32,
    pub top: f32,
    pub bottom: f32,
    pub carets_offset: u32,
}

/// `text` (UTF-8; null: none) set in a text box at `rect` (page points; its width the width it
/// wraps at, its top-left where it starts), `size` points high, as the saved file will draw it
/// (`reader_edit_add_text_box`, `reader_edit_set_text_box`): its lines, carets and extent.
/// READER_STATUS_UNSUPPORTED when a character has no font.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_box_layout(text: *const c_char, rect: ReaderRect, size: f32, layout: *mut *mut ReaderTextBox) -> ReaderStatus {
    call(|| unsafe {
        finite(&[rect.x0, rect.y0, rect.x1, rect.y1, size])?;
        if size <= 0.0 {
            return Err(bad("a text box's size is above 0"));
        }
        let t = self::text(text)?.unwrap_or_default();
        let r = [rect.x0.min(rect.x1) as f64, rect.y0.min(rect.y1) as f64, rect.x0.max(rect.x1) as f64, rect.y0.max(rect.y1) as f64];
        let preview = annots::text_box_preview(&t, r, size as f64)?;
        out(layout, Box::into_raw(Box::new(laid_out(&t, preview))))
    })
}

/// The preview with its lines in UTF-16 code units.
fn laid_out(text: &str, preview: TextBoxPreview) -> ReaderTextBox {
    // Each character's first code unit, and the text's length.
    let mut unit = Vec::with_capacity(text.len() + 1);
    let mut n = 0u32;
    for c in text.chars() {
        unit.push(n);
        n += c.len_utf16() as u32;
    }
    unit.push(n);
    let at = |c: usize| unit.get(c).copied().unwrap_or(n);
    let (mut lines, mut carets) = (Vec::new(), Vec::new());
    for l in &preview.lines {
        let carets_offset = carets.len() as u32;
        for c in l.start..l.end {
            let x = l.carets.get(c - l.start).copied().unwrap_or_default() as f32;
            carets.extend(std::iter::repeat_n(x, (at(c + 1) - at(c)) as usize));
        }
        carets.push(l.carets.last().copied().unwrap_or_default() as f32);
        lines.push(ReaderTextBoxLine { start: at(l.start), end: at(l.end), top: l.top as f32, bottom: l.bottom as f32, carets_offset });
    }
    ReaderTextBox { preview, lines, carets }
}

/// The box's lines, top to bottom (as many as `count`; empty text has one).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_box_lines(layout: *const ReaderTextBox, count: *mut usize) -> *const ReaderTextBoxLine {
    get(std::ptr::null(), || unsafe { layout.as_ref() }.map_or(std::ptr::null(), |l| unsafe { slice_out(&l.lines, count) }))
}

/// The carets the lines' `carets_offset` are into.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_box_carets(layout: *const ReaderTextBox, count: *mut usize) -> *const f32 {
    get(std::ptr::null(), || unsafe { layout.as_ref() }.map_or(std::ptr::null(), |l| unsafe { slice_out(&l.carets, count) }))
}

/// How wide its widest line and how tall its lines are, its padding included (points): the box
/// that just holds the text, from the rectangle's top-left.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_box_extent(layout: *const ReaderTextBox, width: *mut f32, height: *mut f32) {
    get((), || {
        let Some(l) = (unsafe { layout.as_ref() }) else { return };
        for (o, v) in [(width, l.preview.width), (height, l.preview.height)] {
            if let Some(o) = unsafe { o.as_mut() } {
                *o = v as f32;
            }
        }
    })
}

/// Draw the box's glyphs in `color` (RGB, 0 to 1) by the rasteriser the page's tiles use, at
/// `scale` pixels per point, into `pixels` (`width` x `height`, RGBA premultiplied, rows `stride`
/// bytes apart, `capacity` bytes in all, as reader_render's) whose top-left is page point `x, y`:
/// transparent where there's no glyph.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_box_draw(layout: *const ReaderTextBox, color: *const f32, scale: f32, x: f32, y: f32, width: u32, height: u32, pixels: *mut u8, stride: usize, capacity: usize) -> ReaderStatus {
    call(|| unsafe {
        let l = layout.as_ref().ok_or_else(|| bad("no text box"))?;
        finite(&[scale, x, y])?;
        if scale <= 0.0 || width > u16::MAX as u32 || height > u16::MAX as u32 {
            return Err(bad("the scale or the size is out of range"));
        }
        let c = if color.is_null() { [0.0; 3] } else { [*color, *color.add(1), *color.add(2)] };
        finite(&c)?;
        let px = buffer(pixels, stride, capacity, width, height)?;
        let to_px = kurbo::Affine::scale(scale as f64) * kurbo::Affine::translate((-x as f64, -y as f64));
        let glyphs: Vec<kurbo::BezPath> = l.preview.glyphs.iter().map(|g| to_px * g.clone()).collect();
        let rgb = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        let drawn = reader_core::fill_paths(&glyphs, [rgb[0], rgb[1], rgb[2], 255], [0; 4], width as u16, height as u16);
        // Premultiplied, as reader_render's RGBA (the rasteriser's are straight over nothing).
        let row = width as usize * 4;
        for (y, src) in drawn.chunks_exact(row).enumerate() {
            let dst = &mut px[y * stride..y * stride + row];
            dst.copy_from_slice(src);
            for p in dst.as_chunks_mut::<4>().0 {
                let a = p[3] as u32;
                for c in &mut p[..3] {
                    *c = ((*c as u32 * a + 127) / 255) as u8;
                }
            }
        }
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_box_free(layout: *mut ReaderTextBox) {
    if !layout.is_null() {
        // SAFETY: from reader_text_box_layout, freed once.
        drop(unsafe { Box::from_raw(layout) });
    }
}

/// Where annotation `id` of page `page` is in its `/Annots` (as reader_document_annots lists it on
/// reader_edit_document), into `index`: what reader_render_hiding leaves out.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_edit_annot_place(edit: *const ReaderEdit, page: u32, id: u64, index: *mut u32) -> ReaderStatus {
    call(|| unsafe {
        let at = session(edit, std::ptr::null_mut(), |s| {
            let page = s.page(page)?;
            let a = s.annot(page, id)?;
            annots::place(&s.doc, page, a.annot).ok_or_else(|| bad("it isn't in the page's list"))
        })?;
        out(index, at as u32)
    })
}

/// Set text box `id` of page `page`: its `text` (UTF-8, not empty), its rectangle `rect` (as
/// reader_edit_add_text_box's) and the style's colour and width as its size; one step to undo.
/// What a box typed in place keeps.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_edit_set_text_box(edit: *mut ReaderEdit, page: u32, id: u64, rect: ReaderRect, text: *const c_char, style: *const ReaderMarkupStyle, state: *mut ReaderEditState) -> ReaderStatus {
    call(|| unsafe {
        let st = styled(style)?;
        finite(&[rect.x0, rect.y0, rect.x1, rect.y1])?;
        let t = self::text(text)?.filter(|t| !t.is_empty()).ok_or_else(|| bad("a text box needs its text"))?;
        let r = [rect.x0.min(rect.x1) as f64, rect.y0.min(rect.y1) as f64, rect.x0.max(rect.x1) as f64, rect.y0.max(rect.y1) as f64];
        session(edit, state, |s| {
            let page = s.page(page)?;
            let a = s.annot(page, id)?;
            let m = a.markup.clone().filter(|m| matches!(m.shape, Shape::FreeText { .. })).ok_or_else(|| Fail(ReaderStatus::Unsupported, "it isn't a text box".into()))?;
            // One set to fit its rectangle stays so.
            let fit = matches!(m.shape, Shape::FreeText { fit: true, .. });
            let markup = Markup { shape: Shape::FreeText { rect: r, size: st.width as f64, align: None, border_color: None, fill_color: None, font: None, fit }, color: st.color.map(f64::from), opacity: st.opacity as f64, contents: Some(t), ..m };
            s.apply(vec![Op::EditMarkup { page, annot: a.annot, markup, date: annots::stamp().1 }])
        })
    })
}
