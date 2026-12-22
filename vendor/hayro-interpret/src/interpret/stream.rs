use super::{dispatch, text::TextRenderingMode};
use crate::{
    Context, Device, DrawProps, StrokeProps,
    font::{FontGlyph, OutlineGlyph, UNITS_PER_EM},
};
use hayro_syntax::{
    content::{TypedIter, ops::TypedInstruction as Op},
    object::{Name, Object},
    page::Resources,
};
use kurbo::{Affine, BezPath, PathEl};
use rustc_hash::FxHashMap;

/// A transactional, immediate paint target. Returning false discards the
/// whole pass; the caller must then use ordinary interpretation.
pub trait StreamDevice<'a>: Device<'a> {
    /// Whether the device can still accept this stream.
    fn supported(&self) -> bool;
    /// Consume independent point strokes under a common graphics state.
    fn points(&mut self, ops: &mut TypedIter<'_>, props: DrawProps<'a>, stroke: &StrokeProps);
    /// Accumulate complete subpaths into one pending nonzero stroke mask.
    fn stroke_chunk(&mut self, path: &BezPath, props: DrawProps<'a>, stroke: &StrokeProps) -> bool;
    /// Draw simple horizontal text using reusable metrics and outlines.
    fn glyph(&mut self, glyph: &OutlineGlyph, id: u128, transform: Affine, color: [u8; 4]);
}

/// Interpretation state for one page. Only the unfinished instruction is
/// retained across decode buffers; graphics and text state live in Context.
#[derive(Default)]
pub struct ContentStream {
    pending: Vec<u8>,
    started: bool,
    command_tail: bool,
    stroking: bool,
    font: Option<Vec<u8>>,
    letters: Vec<Option<Letter>>,
}

struct Letter {
    id: u128,
    glyph: OutlineGlyph,
    fit: Affine,
    width: f32,
}

impl ContentStream {
    /// Continue a page on a decoded block or finish it with an empty block.
    /// Use a fresh context and discard it together with the device on failure.
    pub fn push<'a>(
        &mut self,
        block: &[u8],
        resources: &Resources<'a>,
        ctx: &mut Context<'a>,
        device: &mut impl StreamDevice<'a>,
    ) -> bool {
        if !self.started {
            ctx.save_state();
            self.started = true;
        }
        if self.command_tail {
            if self.pending.len() + block.len() > hayro_syntax::content::stream::BLOCK_SIZE {
                return false;
            }
            self.pending.extend_from_slice(block);
            return true;
        }
        let last = block.is_empty();
        let mut buf = std::mem::take(&mut self.pending);
        buf.extend_from_slice(block);
        let mut ops = TypedIter::new(&buf);
        let mut fonts = FxHashMap::default();
        loop {
            // An indivisible subpath is for the ordinary band renderer.
            if !device.supported()
                || size_of_val(ctx.path().elements()) > hayro_syntax::content::stream::BLOCK_SIZE
            {
                return false;
            }
            if !self.stroking
                && let Some(font) = &self.font
                && let Some((size, matrix, text)) = ops.positioned_text(font)
            {
                let state = ctx.text_state_mut();
                state.font_size = size;
                state.text_matrix = Affine::new(matrix);
                state.text_line_matrix = state.text_matrix;
                if !self.show(text.as_bytes(), ctx, device) {
                    return false;
                }
                continue;
            }
            let start = ops.offset();
            let Some(op) = ops.next_complete(last) else {
                // Invalid path operators stop the normal iterator. Never
                // recover by resuming in the middle of such a path.
                if !last && ops.offset() != start {
                    return false;
                }
                break;
            };
            if self.stroking
                && !matches!(
                    op,
                    Op::MoveTo(_)
                        | Op::RectPath(_)
                        | Op::LineTo(_)
                        | Op::ClosePath(_)
                        | Op::CubicTo(_)
                        | Op::CubicStartTo(_)
                        | Op::CubicEndTo(_)
                        | Op::StrokePath(_)
                )
            {
                return false;
            }
            match &op {
                Op::Fallback(name) if name.as_ref() == b"BI" => return false,
                Op::InlineImage(_)
                | Op::XObject(_)
                | Op::Shading(_)
                | Op::SetGraphicsState(_)
                | Op::BeginMarkedContentWithProperties(_)
                | Op::TextRenderingMode(_) => return false,
                Op::RestoreState(_) => self.font = None,
                Op::MoveTo(_) | Op::RectPath(_) => {
                    // A moveto finishes the preceding subpath. Speculate on
                    // an undashed stroke, but apply no paint until S. A fill,
                    // clip or state change instead restarts from the source.
                    if size_of_val(ctx.path().elements())
                        >= hayro_syntax::content::stream::BLOCK_SIZE / 2
                    {
                        if ctx.clip_mut().is_some()
                            || !ctx.stroke_props().dash_array.is_empty()
                            || !device.stroke_chunk(
                                ctx.path(),
                                ctx.draw_props(true),
                                ctx.stroke_props(),
                            )
                        {
                            return false;
                        }
                        self.stroking = true;
                        ctx.path_mut().truncate(0);
                    }
                }
                // The normal opaque batch ends on a stroked rectangle. Keep
                // that boundary: subsequent text is tinted by the command
                // renderer, with different rounding at antialiased edges.
                Op::StrokePath(_) | Op::CloseAndStrokePath(_)
                    if !self.stroking && crate::context::path_as_rect(ctx.path()).is_some() =>
                {
                    buf.drain(..start);
                    self.pending = buf;
                    self.command_tail = true;
                    return true;
                }
                Op::StrokePath(_) => {
                    let point = matches!(ctx.path().elements(),[PathEl::MoveTo(p),PathEl::LineTo(_)] if p==ctx.last_point())
                        && ctx.stroke_props().dash_array.is_empty();
                    dispatch(op, resources, ctx, device, &mut fonts);
                    self.stroking = false;
                    if point && device.supported() {
                        device.points(&mut ops, ctx.draw_props(true), ctx.stroke_props());
                    }
                    continue;
                }
                Op::TextFont(t) => {
                    let name = t.0;
                    if self.font.as_deref() == Some(t.0.as_ref()) {
                        ctx.text_state_mut().font_size = t.1.as_f32();
                        continue;
                    }
                    self.font = None;
                    dispatch(op, resources, ctx, device, &mut fonts);
                    if let Some(dict) = &ctx.text_state().font_dict
                        && matches!(
                            dict.get::<Name<'_>>(b"Subtype").as_deref(),
                            Some(b"Type1" | b"TrueType")
                        )
                        && matches!(
                            ctx.text_state().font,
                            Some(super::state::TextStateFont::Font(_))
                        )
                    {
                        self.font = Some(name.to_vec());
                        self.letters.clear();
                        self.letters.resize_with(256, || None);
                    }
                    continue;
                }
                Op::ShowText(s) if self.font.is_some() => {
                    if !self.show(s.0.as_bytes(), ctx, device) {
                        return false;
                    }
                    continue;
                }
                Op::ShowTexts(s) if self.font.is_some() => {
                    for obj in s.0.iter::<Object<'_>>() {
                        match obj {
                            Object::String(text) => {
                                if !self.show(text.as_bytes(), ctx, device) {
                                    return false;
                                }
                            }
                            Object::Number(n) => ctx.text_state_mut().apply_adjustment(n.as_f32()),
                            _ => {}
                        }
                    }
                    continue;
                }
                _ => {}
            }
            let starts_path = matches!(
                op,
                Op::MoveTo(_)
                    | Op::LineTo(_)
                    | Op::CubicTo(_)
                    | Op::CubicStartTo(_)
                    | Op::CubicEndTo(_)
            );
            dispatch(op, resources, ctx, device, &mut fonts);
            if starts_path && !last && !ctx.path().elements().is_empty() {
                let n = segments(&buf[ops.offset()..], ctx);
                ops.advance(n);
            }
        }
        let consumed = ops.offset();
        if last {
            return !self.stroking && device.supported();
        }
        // A single unusually long operand (e.g. an inline image) needs
        // the full parser. Don't keep reparsing an ever-growing prefix.
        if consumed == 0 && buf.len() >= hayro_syntax::content::stream::BLOCK_SIZE {
            return false;
        }
        buf.drain(..consumed);
        self.pending = buf;
        true
    }

    /// Whether a command-rendered suffix remains after decoding.
    pub fn has_tail(&self) -> bool {
        self.command_tail
    }

    /// Continue from the first unbatched operator, with the same graphics
    /// stack and unfinished path, after committing the streamed surface.
    pub fn finish<'a>(
        self,
        resources: &Resources<'a>,
        ctx: &mut Context<'a>,
        device: &mut impl Device<'a>,
    ) {
        if !self.command_tail {
            return;
        }
        let mut ops = TypedIter::new(&self.pending);
        let mut fonts = FxHashMap::default();
        while let Some(op) = ops.next() {
            dispatch(op, resources, ctx, device, &mut fonts);
        }
        while ctx.num_states() > 1 {
            ctx.restore_state(device);
        }
    }

    fn show<'a>(
        &mut self,
        bytes: &[u8],
        ctx: &mut Context<'a>,
        device: &mut impl StreamDevice<'a>,
    ) -> bool {
        // A fused run may already be proven blank at every phase. Keep
        // the same font/paint eligibility without cloning a graphics state.
        if bytes.is_empty() {
            return ctx.fill_paint().pattern.is_none() && ctx.text_state().font.is_some();
        }
        let props = ctx.draw_props(false);
        let crate::Paint::Color(paint) = &props.paint else {
            return false;
        };
        let color = paint.to_rgba().to_rgba8();
        let state = ctx.text_state_mut();
        debug_assert!(matches!(state.render_mode, TextRenderingMode::Fill));
        let Some(font) = &state.font else {
            return false;
        };
        for &b in bytes {
            let code = u32::from(b);
            let slot = &mut self.letters[usize::from(b)];
            if slot.is_none() {
                let id = font.map_code(code);
                let FontGlyph::Outline(glyph) = font.glyph(id, code) else {
                    return false;
                };
                *slot = Some(Letter {
                    id: glyph.identifier().cache_key(),
                    glyph,
                    fit: font.glyph_fit(id, code),
                    width: font.code_advance(code).x as f32,
                });
            }
            let letter = slot.as_ref().unwrap();
            let t =
                state.full_transform() * Affine::scale(1. / f64::from(UNITS_PER_EM)) * letter.fit;
            device.glyph(&letter.glyph, letter.id, props.transform * t, color);
            let word = if b == 32 { state.word_space } else { 0. };
            let dx = (letter.width / UNITS_PER_EM * state.font_size + state.char_space + word)
                * (state.horizontal_scaling / 100.);
            state.text_matrix *= Affine::translate((f64::from(dx), 0.));
        }
        true
    }
}

// After a moveto the common case is a long run of numeric path segments.
// Keep the current point in the loop and append directly to the existing path.
// Commit only complete, whitespace-delimited segments. The typed iterator
// handles comments, odd numbers, malformed arities and split instructions.
fn segments(data: &[u8], ctx: &mut Context<'_>) -> usize {
    use kurbo::Point;

    #[inline(always)]
    fn space(b: u8) -> bool {
        matches!(b, 0 | 9 | 10 | 12 | 13 | 32)
    }

    #[inline(always)]
    fn skip(s: &mut &[u8]) -> Option<u8> {
        while space(*s.first()?) {
            *s = &s[1..];
        }
        s.first().copied()
    }

    #[inline(always)]
    fn digits(s: &mut &[u8], mut value: u64) -> u64 {
        // With four ASCII digits, adding 0x46 and subtracting 0x30
        // both leave each high bit clear. Combine two digit pairs at once.
        while let Some(group) = s.first_chunk::<4>() {
            let v = u32::from_le_bytes(*group);
            if ((v.wrapping_add(0x46464646) | v.wrapping_sub(0x30303030)) & 0x80808080) != 0 {
                break;
            }
            let d = v - 0x30303030;
            let pairs = (d.wrapping_mul(10) + (d >> 8)) & 0x00ff00ff;
            value = value
                .wrapping_mul(10000)
                .wrapping_add(u64::from((pairs & 255) * 100 + (pairs >> 16)));
            *s = &s[4..];
        }
        while let Some(&b @ b'0'..=b'9') = s.first() {
            value = value.wrapping_mul(10).wrapping_add(u64::from(b - b'0'));
            *s = &s[1..];
        }
        value
    }

    #[inline(always)]
    fn number(s: &mut &[u8]) -> Option<f64> {
        let sign = skip(s)?;
        if sign == b'-' || sign == b'+' {
            *s = &s[1..];
        }
        let start = s.len();
        let mut mantissa = digits(s, 0);
        let whole = start - s.len();
        let decimal = s.first() == Some(&b'.');
        let mut places = 0;
        if decimal {
            *s = &s[1..];
            let dot = s.len();
            mantissa = digits(s, mantissa);
            places = dot - s.len();
        }
        // Match Number::read_simple, including integer vs real negative zero.
        if !(1..=18).contains(&(whole + places)) || !space(*s.first()?) {
            return None;
        }
        let divisor = [
            1., 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
            1e16, 1e17, 1e18,
        ][places];
        let v = mantissa as f64 / divisor;
        Some(if sign == b'-' && (decimal || mantissa != 0) {
            -v
        } else {
            v
        })
    }

    #[inline(always)]
    fn point(s: &mut &[u8]) -> Option<Point> {
        Some(Point::new(number(s)?, number(s)?))
    }

    let mut last = *ctx.last_point();
    let mut start = *ctx.sub_path_start();
    let path = ctx.path_mut();
    let mut committed = data;
    let mut s = data;
    while size_of_val(path.elements()) <= hayro_syntax::content::stream::BLOCK_SIZE {
        if skip(&mut s) == Some(b'h') && s.get(1).is_some_and(|b| space(*b)) {
            if path.elements().last() != Some(&PathEl::ClosePath) && !path.is_empty() {
                path.close_path();
                last = start;
            }
            s = &s[1..];
            committed = s;
            continue;
        }
        let Some(a) = point(&mut s) else { break };
        let mut op = skip(&mut s);
        if op == Some(b'l') && s.get(1).is_some_and(|b| space(*b)) {
            let mut p = a;
            if p == last {
                p.x += 0.0001;
            }
            path.line_to(p);
            last = a;
        } else if op == Some(b'm') && s.get(1).is_some_and(|b| space(*b)) {
            // Leave the chunk boundary to the speculative stroker above.
            if size_of_val(path.elements()) >= hayro_syntax::content::stream::BLOCK_SIZE / 2 {
                break;
            }
            path.move_to(a);
            start = a;
            last = a;
        } else {
            let Some(b) = point(&mut s) else { break };
            op = skip(&mut s);
            if matches!(op, Some(b'v' | b'y')) && s.get(1).is_some_and(|b| space(*b)) {
                if op == Some(b'v') {
                    path.curve_to(last, a, b);
                } else {
                    path.curve_to(a, b, b);
                }
                last = b;
            } else {
                let Some(c) = point(&mut s) else { break };
                if skip(&mut s) != Some(b'c') || !s.get(1).is_some_and(|b| space(*b)) {
                    break;
                }
                path.curve_to(a, b, c);
                last = c;
            }
        }
        s = &s[1..];
        committed = s;
    }
    *ctx.sub_path_start_mut() = start;
    *ctx.last_point_mut() = last;
    data.len() - committed.len()
}
