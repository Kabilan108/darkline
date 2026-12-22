//! Text boxes typed where they sit. The text box tool puts a caret where the page is clicked and
//! the box grows with the text, up to the page's edge; a drag across sets the width it wraps at
//! instead, and a drag across and down a box of its own size, whose text gets smaller as it's
//! typed to fit it (to `annots::FIT_MIN`; bigger again, to the size picked, as there's room).
//! A picked box copied (⌘C) pastes into this document or another (⌘V) while the system's
//! clipboard still holds its words. A picked text box is typed in again with a double-click or Return. The box is drawn
//! as typed the way the saved file will draw it (`annots::text_box_preview_with_font`: its font,
//! size and colour, at the zoom), over the page drawn without it where it was; a text field
//! under it, its own text unseen, takes the keys and is what screen readers read. Esc or a click
//! elsewhere keeps it as one edit, the box picked; a box left empty goes. Text with a character
//! no font has can't be kept: the box stays open with what was typed, outlined in the danger
//! colour with the error under it, checked as it's typed, until it's fixed or Esc closes it as
//! it was (DESIGN.md: errors).

use crate::app::App;
use reader_i18n::t;
use reader_core::{CancelToken, PageTheme, PixelRect, RenderRequest};
use reader_ops::edit::{FontSpec, Op};
use reader_ops::edit::annots::{self, Markup, Shape, TextBoxPreview};
use reader_ops::pdf::Ref;
use rune::shape::Shape as Drawn;
use rune::{Color, Cursor, Drag, El, Phase, TextEdit, Tx, canvas, el, text_input};
use rune_kit::Kit;
use std::cell::RefCell;
use std::rc::Rc;

/// Room kept between a box that grows and the page's right edge, in points.
const EDGE: f64 = 8.0;
/// Space between a box's edge and its text (`annots::TEXT_PAD`), in points.
const PAD: f64 = 2.0;

/// The box being typed in.
pub struct Open {
    tab: u64,
    pub page: usize,
    /// The annotation it is; none for a new one, made when it's kept.
    pub annot: Option<Ref>,
    /// Where it is: its top-left, and the width its text wraps at.
    pub rect: [f64; 4],
    pub size: f64,
    pub color: [f64; 3],
    pub font: Option<FontSpec>,
    /// Placed with a click: it grows with its text, to the page's edge, rather than wrapping at
    /// a width it was given.
    grows: bool,
    /// Drawn across and down: `rect` is its own, its text set to fit it (`size` the most).
    pub fit: bool,
    /// Its text, rectangle, size, colour and font when it was opened: kept as they were, it's no edit.
    was: Option<Original>,
}

type Original = (String, [f64; 4], f64, [f64; 3], Option<FontSpec>);
type Unset = (String, Option<FontSpec>, Vec<char>, Option<String>);

#[derive(Default)]
pub struct State {
    pub open: Option<Open>,
    pub text: TextEdit,
    /// The box just opened: its field takes the keys on the next poll (`app::poll`).
    pub focus: bool,
    /// The box as typed, drawn (worked out again only when what it's drawn for changes).
    shown: RefCell<Option<(Key, Rc<Shown>)>>,
    /// A box just kept: drawn over the page until the page's new pixels are on screen.
    linger: Option<Linger>,
    /// The page under where a box was drawn, without it (none: it couldn't be drawn).
    under: RefCell<Option<(UnderKey, Option<Rc<Under>>)>>,
    /// Missing characters or a face that can't be embedded, for this text and font only.
    unset: RefCell<Option<Unset>>,
    /// The text box copied last (`copy`), for a paste.
    pub clip: Option<Clip>,
}

/// A text box copied: what it is, and where it was (a paste on its page goes beside it).
#[derive(Clone, Debug)]
pub struct Clip {
    pub markup: Markup,
    pub tab: u64,
    pub page: usize,
}

/// What the page under a box is drawn for: the shown document, the page, the box's place in its
/// list, its rectangle (as bits) and the pixels per point.
type UnderKey = (PageTheme, u64, usize, usize, [u64; 4], u32);

/// The page where a box was drawn, without the box: its annotation left out by the renderer, at
/// the tiles' pixels, `origin` (view points on the page), `size` big. Over the page's old
/// drawing of a box being moved or typed in, which shows only what's under it (a plain fill
/// hid the page's text too).
pub struct Under {
    pixels: rune::Pixels,
    origin: [f32; 2],
    size: [f32; 2],
}

/// What a box is drawn for: its text, rectangle, size, whether it fits its rectangle, font and colour
/// (as bits) and the pixels per point.
type Key = (PageTheme, String, [u64; 4], u64, bool, Option<FontSpec>, [u64; 3], u32);

/// A box's text as drawn: the preview, and its glyphs as pixels (by the renderer's own
/// rasteriser, as the page's tiles are drawn) on nothing, at `origin` (view points on the page),
/// `size` big.
pub struct Shown {
    theme: PageTheme,
    pub preview: TextBoxPreview,
    pixels: rune::Pixels,
    origin: [f32; 2],
    size: [f32; 2],
}

struct Linger {
    tab: u64,
    page: usize,
    /// The document the edit made (another edit, or an undo, ends it).
    doc: u64,
    shown: Rc<Shown>,
    /// The page where the box was drawn before, without it (none for a new one).
    under: Option<Rc<Under>>,
    /// The zoom it was drawn for.
    z: f32,
}

/// The size `text` is set at in a box at `rect` given `size`: as given, or for one that fits its
/// rectangle, as much smaller as its lines need (`annots::text_box_fit`).
pub fn set_size(text: &str, rect: [f64; 4], size: f64, fit: bool, font: Option<&FontSpec>) -> f64 {
    if fit { annots::text_box_fit_with_font(text, rect, size, font).unwrap_or(size) } else { size }
}

/// `text` set in a box at `rect`, `size` points (or less, to `fit` it), in `color`, drawn for zoom
/// `z`. Keep the field editable even when its font or a character is unavailable.
#[allow(clippy::too_many_arguments)]
pub fn shown(s: &App, text: &str, rect: [f64; 4], size: f64, fit: bool, font: Option<&FontSpec>, color: [f64; 3], z: f32) -> Option<Rc<Shown>> {
    let ds = s.scale;
    let px = z * ds;
    let theme = s.tab().map(|t| t.view.page_theme).unwrap_or_default();
    let key: Key = (theme, text.to_string(), rect.map(f64::to_bits), size.to_bits(), fit, font.cloned(), color.map(f64::to_bits), px.to_bits());
    let mut cache = s.edit.tb.shown.borrow_mut();
    if let Some((was, d)) = cache.as_ref()
        && *was == key
    {
        return Some(d.clone());
    }
    let t0 = rune::time::now();
    let set = set_size(text, rect, size, fit, font);
    let p = match annots::text_box_preview_with_font(text, rect, set, font) {
        Ok(p) => {
            *s.edit.tb.unset.borrow_mut() = None;
            p
        }
        Err(e) => {
            let mut unset = s.edit.tb.unset.borrow_mut();
            if unset.as_ref().is_none_or(|u| u.0 != text || u.1.as_ref() != font) {
                let chars = annots::text_box_unset_with_font(text, font);
                let why = chars.is_empty().then(|| e.to_string());
                *unset = Some((text.to_string(), font.cloned(), chars, why));
            }
            // A reopened box can be the first preview, with no previous pixels to show.
            // Give it a caret and the inline error even if the font isn't installed here.
            let (_, _, missing, why) = unset.as_ref()?;
            let substitute: String = text.chars().map(|c| if missing.contains(&c) { '?' } else { c }).collect();
            let fallback = if why.is_some() { None } else { font };
            annots::text_box_preview_with_font(&substitute, rect, set, fallback).or_else(|_| annots::text_box_preview("", rect, set)).ok()?
        }
    };
    // The box the text takes, a little over for glyphs that reach past their advance (a box that
    // fits its rectangle is at least as tall as it).
    let snap = |v: f32| (v * ds).floor() / ds;
    let bottom = if fit { p.height.max(rect[3] - rect[1]) } else { p.height };
    let (right, bottom) = ((rect[0] + p.width.max(rect[2] - rect[0])) as f32, (rect[1] + bottom) as f32);
    let origin = [snap(rect[0] as f32 * z - 2.0), snap(rect[1] as f32 * z - 2.0)];
    let (w, h) = (((right * z + 2.0 - origin[0]) * ds).ceil().max(1.0) as u16, ((bottom * z + 2.0 - origin[1]) * ds).ceil().max(1.0) as u16);
    let to_px = kurbo::Affine::scale(ds as f64) * kurbo::Affine::translate((-origin[0] as f64, -origin[1] as f64)) * kurbo::Affine::scale(z as f64);
    let glyphs: Vec<kurbo::BezPath> = p.glyphs.iter().map(|g| to_px * g.clone()).collect();
    let c = color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    let pixels = rune::Pixels::new();
    pixels.set(w as u32, h as u32, reader_core::fill_paths(&glyphs, theme.ink([c[0], c[1], c[2], 255], true), [0; 4], w, h));
    if s.trace {
        eprintln!("trace: text box: {} glyphs in {} lines drawn in {:.1} ms", p.glyphs.len(), p.lines.len(), t0.elapsed().as_secs_f32() * 1000.0);
    }
    let d = Rc::new(Shown { theme, preview: p, pixels, origin, size: [w as f32 / ds, h as f32 / ds] });
    *cache = Some((key, d.clone()));
    Some(d)
}

/// The page under `rect`, where annotation `annot` of `page` is drawn, without it, for zoom `z`.
pub fn under(s: &App, page: usize, annot: Ref, rect: [f64; 4], z: f32) -> Option<Rc<Under>> {
    let tab = s.tab()?;
    let (doc, ed) = (tab.doc.as_ref()?, tab.edit.editor.as_ref()?);
    let index = annots::place(&ed.doc, page, annot)?;
    let (ds, px) = (s.scale, z * s.scale);
    let key: UnderKey = (tab.view.page_theme, doc.id(), page, index, rect.map(f64::to_bits), px.to_bits());
    let mut cache = s.edit.tb.under.borrow_mut();
    if let Some((was, u)) = cache.as_ref()
        && *was == key
    {
        return u.clone();
    }
    let t0 = rune::time::now();
    // The box's rectangle and a little over (as its text is drawn, `shown`), in the page's pixels.
    let (fw, fh) = RenderRequest::full_pixels(doc.page_size(page).ok()?, px);
    let x0 = ((rect[0] as f32 * z - 2.0) * ds).floor().max(0.0) as u32;
    let y0 = ((rect[1] as f32 * z - 2.0) * ds).floor().max(0.0) as u32;
    let x1 = (((rect[2] as f32 * z + 2.0) * ds).ceil().max(0.0) as u32).min(fw);
    let y1 = (((rect[3] as f32 * z + 2.0) * ds).ceil().max(0.0) as u32).min(fh);
    let req = RenderRequest { theme: tab.view.page_theme, hidden_annot: Some(index), ..RenderRequest::page(page, px).region(PixelRect::new(x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0))) };
    let u = doc.render(&req, &CancelToken::new()).ok().map(|b| {
        let pixels = rune::Pixels::new();
        let size = [b.width as f32 / ds, b.height as f32 / ds];
        pixels.set(b.width, b.height, b.data);
        Rc::new(Under { pixels, origin: [x0 as f32 / ds, y0 as f32 / ds], size })
    });
    if s.trace {
        eprintln!("trace: text box: the page under it drawn in {:.1} ms", t0.elapsed().as_secs_f32() * 1000.0);
    }
    *cache = Some((key, u.clone()));
    u
}

/// The shown text over page `e`, over `under` (the page where the box was, without it).
/// The page drawn without an annotation over where it was (`under`), keyed `key`.
pub fn draw_under(e: El, key: &str, u: &Under) -> El {
    e.child(el().key(key.to_string()).absolute(u.origin[0], u.origin[1]).size(u.size[0], u.size[1]).pixels(&u.pixels))
}

pub fn draw(e: El, key: &str, d: &Shown, under: Option<&Under>) -> El {
    let e = match under {
        Some(u) => draw_under(e, &format!("{key}-under"), u),
        None => e,
    };
    e.child(el().key(key.to_string()).absolute(d.origin[0], d.origin[1]).size(d.size[0], d.size[1]).pixels(&d.pixels))
}

fn page_w(s: &App, page: usize) -> f64 {
    s.tab().and_then(|t| t.view.layout.sizes.get(page)).map_or(612.0, |z| z.w as f64)
}

/// The rectangle `o`'s text is laid out in: a growing box has the room to the page's edge.
fn layout_rect(s: &App, o: &Open) -> [f64; 4] {
    let r = o.rect;
    if o.grows { [r[0], r[1], (page_w(s, o.page) - EDGE).max(r[0] + o.size * 2.0), r[3]] } else { r }
}

/// The box that holds `p`, `o`'s text: as wide as it was given, or as its text for one that
/// grows; as tall as its lines; one that fits its rectangle, that rectangle.
fn fitted(o: &Open, p: &TextBoxPreview) -> [f64; 4] {
    if o.fit {
        return o.rect;
    }
    // A point over its widest line, whole: set again at exactly its width, rounding wrapped the
    // last word.
    let w = if o.grows { (p.width + 1.0).ceil().max(o.size) } else { o.rect[2] - o.rect[0] };
    [o.rect[0], o.rect[1], o.rect[0] + w, o.rect[1] + p.height]
}

/// What a drag of the text box tool from page point `from` to `to` makes at zoom `z` with text
/// `size` points: none for a click (a box that grows); a box wrapping at the width dragged
/// across, a line tall (false); or one of the size dragged across and down, its text set to fit
/// it (true). Its outline follows the drag (`markup::overlay`).
pub fn dragged(from: [f64; 2], to: [f64; 2], size: f64, z: f32) -> Option<([f64; 4], bool)> {
    let far = |a: f64, b: f64| (a - b).abs() * z as f64 >= super::sign::DRAG;
    let (x0, x1) = (from[0].min(to[0]), from[0].max(to[0]));
    match (far(from[0], to[0]), far(from[1], to[1])) {
        (true, true) => Some(([x0, from[1].min(to[1]), x1, from[1].max(to[1])], true)),
        (true, false) => {
            // The caret's middle where the page was pressed.
            let y = (from[1] - PAD - size * 0.6).max(0.0);
            Some(([(x0 - PAD).max(0.0), y, x1 + PAD, y + size * 1.2 + 2.0 * PAD], false))
        }
        _ => None,
    }
}

/// The character index nearest page point `pt` in `p`.
fn char_at(p: &TextBoxPreview, pt: [f64; 2]) -> usize {
    let Some(line) = p.lines.iter().find(|l| pt[1] < l.bottom).or(p.lines.last()) else { return 0 };
    let k = line.carets.iter().enumerate().min_by(|a, b| (a.1 - pt[0]).abs().total_cmp(&(b.1 - pt[0]).abs())).map_or(0, |c| c.0);
    line.start + k
}

fn byte_of(text: &str, ci: usize) -> usize {
    text.char_indices().nth(ci).map_or(text.len(), |(i, _)| i)
}

// ---- Acting ----

/// A new box on `page`: with the caret at page point `at`, growing with its text, or as
/// `drawn` (`dragged`): wrapping at the width dragged, or of the size dragged, its text fitting
/// it. Not while the open one can't be kept.
pub fn place(s: &mut App, page: usize, at: [f64; 2], drawn: Option<([f64; 4], bool)>) {
    if !commit(s) {
        return;
    }
    let Some(tab) = s.tab() else { return };
    let tab_id = tab.id;
    let (size, color) = (s.edit.mk.size, super::markup::text_box_color(s));
    let (rect, fit) = drawn.unwrap_or_else(|| {
        // The caret's middle where the page was pressed.
        let y = (at[1] - PAD - size * 0.6).max(0.0);
        ([(at[0] - PAD).max(0.0), y, at[0] + size, y + size * 1.2 + 2.0 * PAD], false)
    });
    s.edit.mk.picked = None;
    let font = annots::normalize_text_box_font(s.edit.mk.font.clone());
    open(s, Open { tab: tab_id, page, annot: None, rect, size, color, font, grows: drawn.is_none(), fit, was: None }, String::new(), 0);
}

/// Type in picked text box `annot` of `page` again, the caret at page point `at` (none: at its
/// end). False when it isn't one this app can type in; true, doing nothing, while the open one
/// can't be kept.
pub fn edit(s: &mut App, page: usize, annot: Ref, at: Option<[f64; 2]>) -> bool {
    if !commit(s) {
        return true;
    }
    let Some(tab_id) = s.tab().map(|t| t.id) else { return false };
    let Some(ed) = super::editor(s) else { return false };
    let Some(m) = annots::list(&ed.doc, page).ok().and_then(|l| l.into_iter().find(|a| a.annot == annot)).and_then(|a| a.markup) else { return false };
    let Shape::FreeText { rect, size, font, fit, .. } = m.shape else { return false };
    let font = annots::normalize_text_box_font(font);
    let text = m.contents.unwrap_or_default();
    let p = annots::text_box_preview_with_font(&text, rect, set_size(&text, rect, size, fit, font.as_ref()), font.as_ref()).ok();
    // A box its text doesn't wrap in (placed with a click, or never made narrower) goes on growing.
    let grows = !fit && p.as_ref().is_some_and(|p| p.lines.len() == text.split('\n').count());
    let o = Open { tab: tab_id, page, annot: Some(annot), rect, size, color: m.color, grows, fit, was: Some((text.clone(), rect, size, m.color, font.clone())), font };
    let caret = match (at, p) {
        (Some(pt), Some(p)) => char_at(&p, pt),
        _ => text.chars().count(),
    };
    open(s, o, text, caret);
    true
}

fn open(s: &mut App, o: Open, text: String, caret: usize) {
    let byte = byte_of(&text, caret);
    let mut t = TextEdit::new(text);
    t.set_selection(byte, byte);
    t.focused = true;
    s.edit.tb.text = t;
    s.edit.tb.linger = None;
    s.edit.tb.open = Some(o);
    s.edit.tb.focus = true;
}

/// Discard an open text box for `tab_id` (e.g. when reloading the document from disk).
pub(super) fn discard_tab(s: &mut App, tab_id: u64) {
    if s.edit.tb.open.as_ref().is_some_and(|o| o.tab == tab_id) {
        s.edit.tb.open = None;
    }
}

/// Whether the text or appearance of the open box has changed since it was opened.
#[cfg(any(test, feature = "updates"))]
pub(super) fn has_uncommitted(s: &App) -> bool {
    s.edit.tb.open.as_ref().is_some_and(|o| has_uncommitted_in(s, o.tab))
}

/// Whether tab `tab_id` has an open text box with uncommitted changes.
#[cfg(any(test, feature = "fs"))]
pub(super) fn has_uncommitted_in(s: &App, tab_id: u64) -> bool {
    let Some(o) = &s.edit.tb.open else { return false };
    if o.tab != tab_id {
        return false;
    }
    let text = s.edit.tb.text.text.trim_end();
    match &o.was {
        None => !text.trim().is_empty(),
        Some((was, rect, size, color, font)) => was != text || *rect != o.rect || *size != o.size || *color != o.color || *font != o.font,
    }
}

/// Keep what was typed: the new box made, the box changed, or (left empty) taken away; one edit.
/// The box stays picked. False when it can't be kept (a character no font has): it stays open
/// with what was typed, saying why.
pub fn commit(s: &mut App) -> bool {
    let Some(o) = s.edit.tb.open.take() else { return true };
    if s.tab().is_none_or(|t| t.id != o.tab) {
        return true;
    }
    let text = s.edit.tb.text.text.trim_end().to_string();
    let Ok(p) = annots::text_box_preview_with_font(&text, layout_rect(s, &o), set_size(&text, o.rect, o.size, o.fit, o.font.as_ref()), o.font.as_ref()) else {
        s.edit.tb.open = Some(o);
        return false;
    };
    let rect = fitted(&o, &p);
    let empty = text.trim().is_empty();
    let z = s.tab().map_or(1.0, |t| t.view.layout.zoom);
    let shown = (!empty).then(|| shown(s, &text, layout_rect(s, &o), o.size, o.fit, o.font.as_ref(), o.color, z)).flatten();
    let under = o.annot.zip(o.was.as_ref()).and_then(|(r, w)| under(s, o.page, r, w.1, z));
    let date = annots::stamp().1;
    let kept = match o.annot {
        None if empty => return true,
        None => {
            let (id, date) = annots::stamp();
            let m = Markup {
                shape: Shape::FreeText { rect, size: o.size, align: None, border_color: None, fill_color: None, font: o.font.clone(), fit: o.fit },
                color: o.color,
                opacity: 1.0,
                width: 1.0,
                contents: Some(text),
                ..Markup::default()
            };
            match super::apply(s, Op::AddMarkup { page: o.page, markup: m, id, date }) {
                Some(reader_ops::edit::OpResult::Annot(r)) => Some(r),
                _ => None,
            }
        }
        Some(r) if empty => {
            super::apply(s, Op::DeleteAnnots { items: vec![(o.page, r)] });
            s.edit.mk.picked = None;
            return true;
        }
        // As it was: its rectangle as the file keeps it, to the thousandth of a point (opened and
        // closed untouched, it made an edit that changed nothing, an undo step of its own).
        Some(r) if o.was.as_ref().is_some_and(|w| w.0 == text && w.1.iter().zip(rect).all(|(a, b)| (a - b).abs() < 0.01) && (w.2, w.3, &w.4) == (o.size, o.color, &o.font)) => {
            s.edit.mk.picked = Some((o.page, r));
            return true;
        }
        Some(r) => {
            let was = s.tab().and_then(|t| t.edit.editor.as_ref()).and_then(|ed| annots::list(&ed.doc, o.page).ok()).and_then(|l| l.into_iter().find(|a| a.annot == r)).and_then(|a| a.markup);
            let Some(m) = was else { return true };
            let (align, border_color, fill_color) = match m.shape {
                Shape::FreeText { align, border_color, fill_color, .. } => (align, border_color, fill_color),
                _ => (None, None, None),
            };
            let m = Markup { shape: Shape::FreeText { rect, size: o.size, align, border_color, fill_color, font: o.font.clone(), fit: o.fit }, color: o.color, contents: Some(text), ..m };
            super::apply(s, Op::EditMarkup { page: o.page, annot: r, markup: m, date }).map(|_| r)
        }
    };
    let Some(r) = kept else { return true };
    s.edit.mk.picked = Some((o.page, r));
    // The page's old pixels stay up until its new ones land: the box as typed stays over them.
    let doc = s.tab().and_then(|t| t.doc.as_ref()).map(|d| d.id());
    s.edit.tb.linger = shown.zip(doc).map(|(shown, doc)| Linger { tab: o.tab, page: o.page, doc, shown, under, z });
    true
}

/// Close the box being typed in as it was (Esc on text that can't be kept): a new one isn't
/// made, one there stays as it was, picked.
pub fn close(s: &mut App) {
    let Some(o) = s.edit.tb.open.take() else { return };
    s.edit.tb.text = TextEdit::default();
    s.edit.mk.picked = o.annot.map(|r| (o.page, r));
}

/// Why the box being typed in can't be kept, as it's typed.
fn error(s: &App, text: &str, font: Option<&FontSpec>) -> Option<String> {
    let unset = s.edit.tb.unset.borrow();
    let (_, _, missing, why) = unset.as_ref().filter(|u| u.0 == text && u.1.as_ref() == font)?;
    if let Some(why) = why {
        return Some(why.clone());
    }
    let chars = missing.iter().map(|c| format!("“{c}”")).collect::<Vec<_>>().join(" ");
    Some(t::text_box_cant_set(chars))
}

/// Apply `op`, which moves picked text box `a` of `page` or makes it wider, to `to`: drawn
/// where it goes, over the page drawn without it where it was, until the page's new pixels are
/// on screen (they took a moment: the box jumped back, then went).
pub fn apply_moved(s: &mut App, page: usize, a: &annots::PageAnnot, to: &Markup, op: Op) {
    let z = s.tab().map_or(1.0, |t| t.view.layout.zoom);
    let drawn = match (&a.markup, &to.shape) {
        (Some(Markup { shape: Shape::FreeText { rect: from, .. }, .. }), Shape::FreeText { rect, size, font, fit, .. }) => {
            shown(s, to.contents.as_deref().unwrap_or(""), *rect, *size, *fit, font.as_ref(), to.color, z).map(|d| (d, under(s, page, a.annot, *from, z)))
        }
        _ => None,
    };
    super::apply(s, op);
    let (tab, doc) = (s.tab().map(|t| t.id), s.tab().and_then(|t| t.doc.as_ref()).map(|d| d.id()));
    s.edit.tb.linger = drawn.zip(tab.zip(doc)).map(|((shown, under), (tab, doc))| Linger { tab, page, doc, shown, under, z });
}


// ---- Copy and paste ----

/// How far a box pasted on the page it was copied from goes from it, right and down, in points.
const BESIDE: f64 = 12.0;

/// A text box is picked (not typed in) on pages shown with no text selected: ⌘C copies the box
/// (Read mode's text is what it copies there).
pub fn copies(s: &App) -> bool {
    super::markup::picked_text_box(s) && !crate::export::has_selection(s) && !s.tab().is_some_and(|t| t.reading.shows())
}

/// ⌘C, or its menu's Copy, on the picked text box: the box kept for a paste (its words, size,
/// colour, rectangle, whether it fits it, alignment, frame and fill), and its words on the
/// system's clipboard.
pub fn copy(s: &mut App, tx: &mut Tx) {
    let Some((page, a)) = super::markup::picked_annot(s) else { return };
    let Some(m) = a.markup.filter(|m| matches!(m.shape, Shape::FreeText { .. })) else { return };
    let Some(tab) = s.tab().map(|t| t.id) else { return };
    tx.copy(m.contents.clone().unwrap_or_default());
    // The box is what's copied now: a paste no longer falls back to an image copied before.
    s.edit.pi.clip = None;
    s.edit.tb.clip = Some(Clip { markup: m, tab, page });
}

/// Edit ▸ Paste (⌘V off the browser): the clipboard read, for a text box copied here
/// (`on_paste`), else an image (`picture::paste_command`).
pub fn paste_command(s: &mut App, tx: &mut Tx) {
    if image_since(s) {
        return super::picture::paste_command(s, tx);
    }
    let tab = s.tab().map(|t| t.id);
    tx.read_clipboard(move |s: &mut App, content, tx| {
        // Another tab came to the front meanwhile: the paste was this one's.
        if s.tab().map(|t| t.id) == tab {
            on_paste(s, content, tx);
        }
    });
}

/// What a paste with no field focused puts on the page in view: the text box copied, while the
/// system's clipboard still holds its words and nothing else; else, the box let go of (another
/// app's words, an image or the page's text copied since are the clipboard's to paste), what
/// the clipboard holds as an image (`picture::on_paste`).
pub fn on_paste(s: &mut App, content: &rune::ClipboardContent, tx: &mut Tx) {
    if image_since(s) {
        return super::picture::on_paste(s, content, tx);
    }
    let Some(clip) = s.edit.tb.clip.clone() else { return super::picture::on_paste(s, content, tx) };
    // A system's clipboard may give the words back with Windows' line ends.
    let ours = content.image().is_none() && content.files().is_empty() && content.text().replace("\r\n", "\n") == clip.markup.contents.as_deref().unwrap_or("");
    if !ours {
        s.edit.tb.clip = None;
        return super::picture::on_paste(s, content, tx);
    }
    if super::picture::pastes(s) && !typing(s) && !crate::keymap::document_blocked(s, tx) {
        paste_clip(s, clip);
    }
}

/// No text box is kept, or an image was copied since (copying a box lets go of the image kept, so
/// one kept now came after it): a paste is the image's. The box is let go of then.
fn image_since(s: &mut App) -> bool {
    if s.edit.pi.clip.is_some() {
        s.edit.tb.clip = None;
    }
    s.edit.tb.clip.is_none()
}

/// `clip` added to the page in view as one edit, picked to be moved: beside the one copied on
/// its own page, else in the middle of what's seen of the page, kept on it.
pub fn paste_clip(s: &mut App, mut clip: Clip) {
    if !commit(s) {
        return;
    }
    let viewport = s.viewport;
    let Some(tab) = s.tab() else { return };
    let tab_id = tab.id;
    let (v, l) = (&tab.view, &tab.view.layout);
    let page = v.current_page(viewport);
    let (Some(sz), Some(&top), Some(&left)) = (l.sizes.get(page).copied(), l.tops.get(page), l.lefts.get(page)) else { return };
    let Shape::FreeText { rect, .. } = clip.markup.shape else { return };
    let (pw, ph, z) = (sz.w as f64, sz.h as f64, l.zoom as f64);
    let (w, h) = (rect[2] - rect[0], rect[3] - rect[1]);
    let at = if clip.tab == tab_id && clip.page == page {
        [rect[0] + BESIDE, rect[1] + BESIDE]
    } else {
        let seen = |scroll: f32, start: f32, span: f32, size: f64| {
            let a = ((scroll - start) as f64 / z).clamp(0.0, size);
            let b = ((scroll + span - start) as f64 / z).clamp(0.0, size);
            (a + b) / 2.0
        };
        [seen(v.scroll[0], left, viewport[0], pw) - w / 2.0, seen(v.scroll[1], top, viewport[1], ph) - h / 2.0]
    };
    let to = [at[0].clamp(0.0, (pw - w).max(0.0)), at[1].clamp(0.0, (ph - h).max(0.0))];
    let Some(shape) = clip.markup.shape.shifted([to[0] - rect[0], to[1] - rect[1]]) else { return };
    // A new annotation of this document: not a reply, nor in a layer, of the one it was copied from.
    let m = Markup { shape: shape.clone(), in_reply_to: None, ocg: None, insert_at: None, ..clip.markup.clone() };
    let (id, date) = annots::stamp();
    let Some(reader_ops::edit::OpResult::Annot(r)) = super::apply(s, Op::AddMarkup { page, markup: m.clone(), id, date }) else { return };
    s.edit.pi.picked = None;
    s.edit.mk.picked = Some((page, r));
    // Shown as it is until the page's new pixels are on screen, as a box just typed.
    let z = s.tab().map_or(1.0, |t| t.view.layout.zoom);
    if let Shape::FreeText { rect, size, ref font, fit, .. } = shape {
        let shown = shown(s, m.contents.as_deref().unwrap_or(""), rect, size, fit, font.as_ref(), m.color, z);
        let doc = s.tab().and_then(|t| t.doc.as_ref()).map(|d| d.id());
        s.edit.tb.linger = shown.zip(doc).map(|(shown, doc)| Linger { tab: tab_id, page, doc, shown, under: None, z });
    }
    // The next paste here goes beside this one.
    (clip.tab, clip.page, clip.markup.shape) = (tab_id, page, shape);
    s.edit.tb.clip = Some(clip);
}

/// Take the box being typed in away (its menu's Delete): a new one isn't made, one there goes.
pub fn discard(s: &mut App) {
    let Some(o) = s.edit.tb.open.take() else { return };
    s.edit.tb.text = TextEdit::default();
    s.edit.mk.picked = None;
    if let Some(r) = o.annot {
        super::apply(s, Op::DeleteAnnots { items: vec![(o.page, r)] });
    }
}

/// The size, colour and font of the box being typed in.
pub fn style(s: &App) -> Option<(f64, [f64; 3], Option<FontSpec>)> {
    s.edit.tb.open.as_ref().map(|o| (o.size, o.color, o.font.clone()))
}

/// A size, colour or font for the box being typed in, which takes the keys again; false
/// when none is.
pub fn restyle(s: &mut App, size: Option<f64>, color: Option<[f64; 3]>, font: Option<Option<FontSpec>>) -> bool {
    let Some(o) = s.edit.tb.open.as_mut() else { return false };
    o.size = size.unwrap_or(o.size);
    o.color = color.unwrap_or(o.color);
    if let Some(font) = font {
        o.font = annots::normalize_text_box_font(font);
    }
    s.edit.tb.focus = true;
    true
}


/// A press or drag on the box being typed in: the caret, or a selection, where the glyphs are.
fn drag(s: &mut App, d: &Drag, origin: [f32; 2], z: f32) {
    // Left open by a click elsewhere (its text can't be kept): a press on it takes the keys again.
    if d.phase == Phase::Down && !s.edit.tb.text.focused {
        s.edit.tb.focus = true;
    }
    let Some(sh) = s.edit.tb.shown.borrow().as_ref().map(|c| c.1.clone()) else { return };
    let pt = [((origin[0] + d.x) / z) as f64, ((origin[1] + d.y) / z) as f64];
    let t = &mut s.edit.tb.text;
    let byte = byte_of(&t.text, char_at(&sh.preview, pt));
    let anchor = if d.phase == Phase::Down { byte } else { t.anchor };
    t.set_selection(anchor, byte);
}

/// Where the menu of the box being typed in opens from the keyboard: under its left end, in the
/// window.
pub fn menu_point(s: &App) -> Option<(f32, f32)> {
    let o = s.edit.tb.open.as_ref()?;
    let tab = s.tab()?;
    let l = &tab.view.layout;
    if o.page >= l.len() {
        return None;
    }
    let (z, r) = (l.zoom, l.page_rect(o.page));
    let d = shown(s, &s.edit.tb.text.text, layout_rect(s, o), o.size, o.fit, o.font.as_ref(), o.color, z)?;
    let b = fitted(o, &d.preview);
    Some((s.canvas_at[0] + r.x0 + b[0] as f32 * z - tab.view.scroll[0], s.canvas_at[1] + r.y0 + b[3] as f32 * z - tab.view.scroll[1] + 4.0))
}

/// What a text box's keys reach: one is being typed in.
pub fn typing(s: &App) -> bool {
    s.edit.tb.open.is_some()
}

// ---- Drawing ----

/// The box being typed in on page `i` at zoom `z` (its caret and selection drawn from where the
/// glyphs are), or the one just kept.
pub fn overlay(s: &App, i: usize, z: f32, k: &Kit, e: El) -> El {
    let e = linger(s, i, z, e);
    let Some(o) = s.edit.tb.open.as_ref().filter(|o| o.page == i && s.tab().is_some_and(|t| t.id == o.tab)) else { return e };
    let t = &s.edit.tb.text;
    // What the field shows: the text, with an input method's composition at the caret.
    let (text, pre) = t.display();
    let Some(d) = shown(s, &text, layout_rect(s, o), o.size, o.fit, o.font.as_ref(), o.color, z) else { return e };
    let err = error(s, &text, o.font.as_ref());
    let p = &d.preview;
    let frame = fitted(o, p);
    let under = o.annot.zip(o.was.as_ref()).and_then(|(r, w)| under(s, i, r, w.1, z));
    let mut e = draw(e, "text-box-typed", &d, under.as_deref());
    // The caret and selection, from the glyphs' places; while composing, the caret in the
    // composition, which is underlined (the clause being converted thicker), as a native field
    // draws it.
    let paper = crate::chrome::kit(s.dark_pages());
    let ci = |byte: usize| text[..byte.min(text.len())].chars().count();
    let (a, b) = match (pre, t.preedit()) {
        (Some((pa, pb)), Some((_, cursor))) => {
            let c = ci(pa + cursor.map_or(pb - pa, |c| c.1));
            (c, c)
        }
        _ => (ci(t.anchor.min(t.focus)), ci(t.anchor.max(t.focus))),
    };
    let marks: Vec<(usize, usize, bool)> = match pre {
        Some((pa, pb)) => {
            let clauses = t.preedit_clauses();
            if clauses.is_empty() { vec![(ci(pa), ci(pb), false)] } else { clauses.iter().map(|c| (ci(pa + c.range().start), ci(pa + c.range().end), c.is_target())).collect() }
        }
        None => Vec::new(),
    };
    let mut shape = Drawn::new();
    let [fx0, fy0, fx1, fy1] = frame.map(|v| v as f32 * z);
    for l in &p.lines {
        let at = |c: usize| l.carets[c.clamp(l.start, l.end) - l.start] as f32 * z - fx0 + 2.0;
        let (top, bottom) = (l.top as f32 * z - fy0 + 2.0, l.bottom as f32 * z - fy0 + 2.0);
        if b > a && a <= l.end && b >= l.start {
            let (x0, x1) = (at(a.max(l.start)), at(b.min(l.end)));
            shape = shape.fill(vec![[x0, top], [x1, top], [x1, bottom], [x0, bottom]], paper.selection());
        } else if b == a && t.focused && a >= l.start && a <= l.end {
            shape = shape.line([at(a), top], [at(a), bottom], 1.0, rune::LineCap::Butt, paper.c.text_base);
        }
        for &(ma, mb, target) in &marks {
            let (x0, x1) = (at(ma.max(l.start)), at(mb.min(l.end)));
            if mb > ma && ma <= l.end && mb >= l.start && x1 > x0 + 2.0 {
                let y = bottom - 2.0;
                shape = shape.line([x0 + 1.0, y], [x1 - 1.0, y], if target { 2.0 } else { 1.0 }, rune::LineCap::Butt, paper.c.text_base);
            }
        }
    }
    let (w, h) = (fx1 - fx0 + 4.0, fy1 - fy0 + 4.0);
    let origin = [fx0 - 2.0, fy0 - 2.0];
    // Where the field's characters are drawn, for the input method's candidate window and what
    // screen readers report (the field's own layout, in another font, isn't what's drawn).
    let total = text.chars().count();
    let geometry: Vec<rune::TextGeometryLine> = p
        .lines
        .iter()
        .enumerate()
        .map(|(k, l)| {
            // Each line keeps the space or line break it ends at, as the field's text does.
            let end = p.lines.get(k + 1).map_or(total, |n| n.start).max(l.start);
            let mut carets: Vec<f32> = l.carets.iter().map(|c| *c as f32 * z - origin[0]).collect();
            let last = carets.last().copied().unwrap_or(0.0);
            carets.resize(end - l.start + 1, last);
            let rect = [carets[0], l.top as f32 * z - origin[1], carets[carets.len() - 1] - carets[0], (l.bottom - l.top) as f32 * z];
            rune::TextGeometryLine { range: byte_of(&text, l.start)..byte_of(&text, end), rect, carets }
        })
        .collect();
    // Takes the keys (Return a new line, as a word processor's), its own text unseen; what screen
    // readers read and edit.
    let clear = Color { a: 0.0, ..paper.c.text_base };
    let style = rune::TextStyle { size: (o.size as f32 * z).max(6.0), line_height: 0.0, ..k.ty.ui };
    let input = text_input(t, style)
        .key("text-box-edit")
        .label(t::markup_text_box())
        .absolute(origin[0], origin[1])
        .w(w)
        .h(h)
        .px(PAD as f32 * z)
        .color(clear)
        .caret(clear, clear)
        .text_geometry(geometry)
        .on_edit(|s: &mut App| &mut s.edit.tb.text)
        .on_input_key(|s: &mut App, ev: &rune::KeyEvent, _tx: &mut Tx| up_down(s, ev))
        .on_submit(|s: &mut App, _tx: &mut Tx| s.edit.tb.text.insert("\n"))
        // Esc keeps it, focus going with it (`keymap.rs`'s TextEdit layer); so does a click
        // elsewhere. Not the strip's colours or sizes: the keys come back after (`restyle`).
        .on_focus_change(|s: &mut App, on, _tx: &mut Tx| {
            if !on && !super::markup::choosing(s) {
                commit(s);
            }
        });
    e = e.child(input);
    // Text that can't be kept: the error under the box, until it's fixed or the box closes.
    let note = err.map(|words| super::text_edit::bar(k, super::text_edit::Tone::Error).key("text-box-note").absolute(origin[0], origin[1] + h + 6.0).child(crate::chrome::inline_error("text-box-error", words, k)));
    // Over the field, so a press lands where the glyphs are drawn rather than where the field
    // would have put them; the field keeps the keys.
    e.child(
        el().key("text-box-frame")
            .absolute(origin[0], origin[1])
            .size(w, h)
            .radius(2.0)
            .border(1.5, if note.is_some() { k.c.danger.border } else { k.c.border_focus })
            .cursor(Cursor::Text)
            .child(canvas(shape).absolute(0.0, 0.0).size(w, h))
            .preserve_focus_on_press(true)
            .on_drag(move |s: &mut App, d: &mut Drag, _tx: &mut Tx| drag(s, d, origin, z))
            // Its colour, font and size, in its menu (no strip over it).
            .on_secondary_press(|s: &mut App, p: rune::PointerPress, _tx: &mut Tx| super::markup::typing_menu(s, crate::own_menu::At::from(p))),
    )
    .children(note)
}

/// Up and Down in the box: the caret to the line above or below, nearest where it is across, by
/// where the glyphs are drawn (the field's own layout isn't what's shown); Shift extends.
fn up_down(s: &mut App, ev: &rune::KeyEvent) -> bool {
    let down = match ev.key {
        rune::Key::Up => false,
        rune::Key::Down => true,
        _ => return false,
    };
    if ev.mods.cmd || ev.mods.alt || ev.mods.ctrl || s.edit.tb.text.preedit().is_some() {
        return false;
    }
    let Some(sh) = s.edit.tb.shown.borrow().as_ref().map(|c| c.1.clone()) else { return false };
    let p = &sh.preview;
    let t = &mut s.edit.tb.text;
    let ci = t.text[..t.focus.min(t.text.len())].chars().count();
    let Some(k) = p.lines.iter().rposition(|l| ci >= l.start) else { return false };
    let l = &p.lines[k];
    let x = l.carets[ci.clamp(l.start, l.end) - l.start];
    let middle = |l: &annots::TextBoxLine| (l.top + l.bottom) / 2.0;
    // Past the first or last line: its start or end, as a text field does.
    let to = match (down, p.lines.get(if down { k + 1 } else { k.wrapping_sub(1) })) {
        (_, Some(next)) => char_at(p, [x, middle(next)]),
        (false, None) => 0,
        (true, None) => t.text.chars().count(),
    };
    let byte = byte_of(&t.text, to);
    let anchor = if ev.mods.shift { t.anchor } else { byte };
    t.set_selection(anchor, byte);
    true
}

/// The box just kept, over page `i` at zoom `z` until the page is drawn anew.
fn linger(s: &App, i: usize, z: f32, e: El) -> El {
    let Some(l) = s.edit.tb.linger.as_ref().filter(|l| l.page == i) else { return e };
    let same = s.tab().is_some_and(|t| t.id == l.tab && t.view.page_theme == l.shown.theme && t.doc.as_ref().is_some_and(|d| d.id() == l.doc));
    if !same || l.z != z || crate::tiles::page_current(s, i) {
        return e;
    }
    draw(e, "text-box-linger", &l.shown, l.under.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::markup;
    use crate::own_menu::At;
    use reader_ops::edit::StandardFont;

    fn blank() -> App {
        let mut s = crate::app::init_headless();
        let mut tab = crate::tab::Tab::new(1, "test.pdf".into());
        tab.doc = Some(reader_core::Document::from_bytes(reader_ops::edit::blank_pdf(300.0, 400.0), None).unwrap());
        s.tabs = vec![tab];
        s.active = 0;
        s.viewport = [600.0, 800.0];
        s.scale = 1.0;
        crate::edit::editor(&mut s).unwrap();
        crate::edit::show(&mut s, 0);
        s
    }

    fn saved(s: &App) -> (String, f64, Option<FontSpec>) {
        let doc = &s.tab().unwrap().edit.editor.as_ref().unwrap().doc;
        let m = annots::list(doc, 0).unwrap().pop().unwrap().markup.unwrap();
        let Shape::FreeText { size, font, .. } = m.shape else { panic!() };
        (m.contents.unwrap(), size, font)
    }

    #[test]
    fn a_text_box_keeps_its_font_through_typing_restyling_and_undo() {
        let mut s = blank();
        let times = Some(FontSpec::Standard(StandardFont::TimesRoman));
        let courier = Some(FontSpec::Standard(StandardFont::Courier));
        place(&mut s, 0, [30.0, 40.0], None);
        s.edit.tb.text.insert("First");
        markup::pick_font(&mut s, times.clone());
        assert!(commit(&mut s));
        assert_eq!(saved(&s).2, times);
        let (page, annot) = s.edit.mk.picked.unwrap();
        markup::pick_font(&mut s, courier.clone());
        assert_eq!(saved(&s).2, courier);
        crate::edit::undo(&mut s);
        assert_eq!(saved(&s).2, times);

        assert!(edit(&mut s, page, annot, None));
        s.edit.tb.text.insert(" line");
        assert!(commit(&mut s));
        markup::pick_size(&mut s, 18.0);
        assert_eq!(saved(&s), ("First line".into(), 18.0, times));

        assert!(edit(&mut s, page, annot, None));
        markup::pick_font(&mut s, courier.clone());
        assert!(has_uncommitted(&s));
        assert!(commit(&mut s));
        assert_eq!(saved(&s).2, courier);
    }

    #[test]
    fn font_choices_are_in_the_tool_and_both_text_box_menus() {
        let mut s = blank();
        markup::open_text_box_options(&mut s);
        assert_eq!(s.own_menu.take().unwrap().item_ids(), ["fonts", "sizes", "colours"]);
        place(&mut s, 0, [30.0, 40.0], None);
        s.edit.tb.text.insert("Text");
        markup::typing_menu(&mut s, At::Point(30.0, 40.0));
        assert!(s.own_menu.take().unwrap().has_item("fonts"));
        assert!(commit(&mut s));
        markup::open_menu(&mut s, At::Point(30.0, 40.0));
        assert!(s.own_menu.take().unwrap().has_item("fonts"));
    }
}
