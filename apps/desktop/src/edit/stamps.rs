//! Stamps (a watermark across the page, or a stamp at an edge; text or an image), page or Bates
//! numbers, and 6-slot running headers and footers, in a rune-kit `Dialog` with a live preview of the page
//! they'd change: the edit applied to a copy of the document (cheap: the copy shares the file)
//! and the page drawn small on a worker that always takes the newest request, so dragging a
//! slider or typing never waits for a render. Applying is one `Op`, undone like any edit.

use crate::app::App;
use crate::chrome::{self, Countdown};
use reader_core::{CancelToken, Document, RenderRequest};
use reader_i18n::{Msg, msg, t};
use reader_ops::edit::{
    Anchor, EditDoc, FontSpec, HeaderFooterSlot, HeaderFooterSpec, ImageStampSpec, Numbering, Op, StampFont, StampSpec, StandardFont, number_labels, stamp_labels, unknown_macro,
};
use reader_ops::edit::picture::{self, ImageData};
use rune::time::Instant;
use rune::{Color, El, FileDialogOptions, Pixels, ScrollSpec, TextEdit, Tx, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, Checkbox, ControlSize, Dialog, Field, Kit, SegmentedControl, Select, SelectAppearance, SelectOption, Slider, TextInput,
};
use rune_theme_opencode::icons as ic;
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Stamp,
    Number,
    HeaderFooter,
}

pub struct State {
    pub open: Option<Kind>,
    pub text: TextEdit,
    pub watermark: bool,
    /// Made from `image` rather than `text`.
    pub from_image: bool,
    pub image: Option<ImageData>,
    /// Why the file chosen last can't be used; it stays until another is chosen.
    pub image_error: Option<String>,
    /// The image's share of the page (`ImageStampSpec::scale`).
    pub image_scale: f32,
    /// Degrees counter-clockwise.
    pub image_rotate: f32,
    /// Beneath the pages' own content.
    pub image_under: bool,
    /// 0..9, top-left to bottom-right.
    pub anchor: usize,
    pub size: f32,
    pub color: usize,
    pub opacity: f32,
    pub selected_only: bool,
    pub bates: bool,
    pub format: usize,
    /// The formats' menu is open (shown where their examples don't fit side by side).
    pub format_open: bool,
    pub start: TextEdit,
    pub prefix: TextEdit,
    pub digits: TextEdit,
    /// The six header/footer slots, in the order of `HF_ANCHORS`.
    pub hf_slots: [TextEdit; 6],
    pub hf_active: usize,
    /// 0 Sans, 1 Serif, 2 Mono, 3 the chosen font file.
    pub hf_font: usize,
    pub hf_custom_font: Option<(String, Arc<Vec<u8>>)>,
    pub hf_size: TextEdit,
    /// 0 `18 Dec 2026`, 1 `2026-12-18`, 2 `12/18/2026`.
    pub hf_date_style: usize,
    pub hf_margin: TextEdit,
    pub hf_skip_first: bool,
    pub hf_done: Option<(String, Instant)>,
    hf_font_open: bool,
    hf_date_open: bool,
    job: u64,
    jobs: Option<crate::background::Lane<Job>>,
    rx: Option<Receiver<(u64, Rendered)>>,
    pub preview: Option<(Pixels, f32, f32)>,
    pub error: Option<String>,
    /// OK was pressed with something missing: the note says what, in full ink.
    pub pressed: bool,
}

impl Default for State {
    fn default() -> Self {
        State {
            open: None,
            text: TextEdit::new("CONFIDENTIAL"),
            watermark: true,
            from_image: false,
            image: None,
            image_error: None,
            image_scale: 0.5,
            image_rotate: 0.0,
            image_under: false,
            anchor: 2,
            size: 72.0,
            color: 5,
            opacity: 0.25,
            selected_only: false,
            bates: false,
            format: 0,
            format_open: false,
            start: TextEdit::new("1"),
            prefix: TextEdit::new(""),
            digits: TextEdit::new("6"),
            hf_slots: std::array::from_fn(|_| TextEdit::new("")),
            hf_active: 0,
            hf_font: 0,
            hf_custom_font: None,
            hf_size: TextEdit::new("9"),
            hf_date_style: 0,
            hf_margin: TextEdit::new("36"),
            hf_skip_first: false,
            hf_done: None,
            hf_font_open: false,
            hf_date_open: false,
            job: 0,
            jobs: None,
            rx: None,
            preview: None,
            error: None,
            pressed: false,
        }
    }
}

impl State {
    /// The look each of the Watermark dialog's styles starts with.
    fn style_defaults(&mut self) {
        (self.size, self.opacity, self.color, self.image_scale) = if self.watermark { (72.0, 0.25, 5, 0.5) } else { (36.0, 0.6, 4, 0.2) };
    }
}

/// A preview's pixels (width, height, RGBA), or why it couldn't be drawn.
type Rendered = Result<(u32, u32, Vec<u8>), String>;

enum JobOp {
    Stamp { items: Vec<(usize, String)>, spec: StampSpec },
    StampImage { pages: Vec<usize>, image: ImageData, spec: ImageStampSpec },
    HeaderFooter { spec: HeaderFooterSpec },
}

struct Job {
    job: u64,
    doc: EditDoc,
    base: Document,
    page: usize,
    op: JobOp,
    scale: f32,
}

const ANCHORS: [(Anchor, Msg); 9] = [
    (Anchor::TopLeft, msg::AT_TOP_LEFT),
    (Anchor::Top, msg::AT_TOP),
    (Anchor::TopRight, msg::AT_TOP_RIGHT),
    (Anchor::Left, msg::AT_LEFT),
    (Anchor::Center, msg::AT_CENTRE),
    (Anchor::Right, msg::AT_RIGHT),
    (Anchor::BottomLeft, msg::AT_BOTTOM_LEFT),
    (Anchor::Bottom, msg::AT_BOTTOM),
    (Anchor::BottomRight, msg::AT_BOTTOM_RIGHT),
];

/// The six header/footer slots: three across the top and three across the bottom.
const HF_ANCHORS: [Anchor; 6] = [Anchor::TopLeft, Anchor::Top, Anchor::TopRight, Anchor::BottomLeft, Anchor::Bottom, Anchor::BottomRight];

/// How long a header/footer done pill stays, unless the pointer rests on it.
const HF_SHOWN: Duration = Duration::from_secs(4);

thread_local! {
    /// The running countdown of the header/footer done hint. Kept outside `State` so its
    /// `Tween` survives frames and hover can pause it.
    static HF_HINT: RefCell<Option<(Instant, Countdown)>> = const { RefCell::new(None) };
}

/// The page number formats: each one's label, and its template, drawn on the pages in the
/// current language.
fn formats() -> [(String, String); 4] {
    [
        ("1".into(), "{n}".into()),
        (t::stamp_format_page(1), t::stamp_format_page("{n}")),
        (t::stamp_format_of(1, 9), t::stamp_format_of("{n}", "{pages}")),
        ("1 / 9".into(), "{n} / {pages}".into()),
    ]
}
/// The preview's box, in points.
const PREVIEW: [f32; 2] = [232.0, 300.0];
/// The most pixels a side the preview draws a stamp's image from: `PREVIEW` on a 2x screen, and to
/// spare.
const PREVIEW_IMAGE: f64 = 800.0;
/// The point unit beside the From edge field.
const PT: &str = "pt";

/// The format menu over the dialog is open (its Esc is the menu's).
pub fn format_open(s: &App) -> bool {
    let st = &s.edit.st;
    st.format_open || st.hf_font_open || st.hf_date_open
}

/// The fixed height of the dialog body: switching Watermark ↔ Stamp or Page numbers ↔ Bates
/// never moves the footer, and a tall mode scrolls inside it.
fn body_height(s: &App) -> f32 {
    let win_h = if s.viewport[1] > 0.0 { s.viewport[1] } else { crate::WINDOW.1 };
    (win_h - 216.0).clamp(320.0, 486.0)
}

pub fn open(s: &mut App, kind: Kind, tx: &mut Tx) {
    if s.tab().is_none_or(|t| t.doc.is_none()) || super::editor(s).is_none() {
        return;
    }
    // Two pages selected or more: the dialog starts on them (`page_commands::for_dialog`).
    let selected = super::page_commands::for_dialog(s).is_some();
    let st = &mut s.edit.st;
    if st.open != Some(kind) {
        // Each opens with its own defaults for what they share.
        match kind {
            Kind::Stamp => {
                st.style_defaults();
                (st.image_rotate, st.image_under, st.image_error) = (0.0, false, None);
            }
            Kind::Number => {
                st.size = 10.0;
                st.anchor = if st.bates { 8 } else { 7 };
            }
            Kind::HeaderFooter => {
                (st.opacity, st.color) = (1.0, 5);
            }
        }
    }
    st.open = Some(kind);
    st.selected_only = selected;
    st.hf_done = None;
    st.format_open = false;
    st.hf_font_open = false;
    st.hf_date_open = false;
    s.popup = None;
    let st = &mut s.edit.st;
    st.error = None;
    st.pressed = false;
    st.preview = None;
    // The words come selected in their field, so typing replaces them (the default
    // "CONFIDENTIAL", or the last ones used) rather than adding to them.
    match kind {
        // Made from an image: on its size, where Return applies it (the style's segments take
        // Return themselves), or on Choose file… while there's none.
        Kind::Stamp if st.from_image => tx.focus_when_shown(if st.image.is_some() { "stamp-image-size" } else { "stamp-choose" }, false),
        Kind::Stamp => {
            let n = st.text.text.len();
            st.text.set_selection(0, n);
            tx.focus_when_shown("stamp-text", false);
        }
        Kind::HeaderFooter => tx.focus_when_shown("hf-text", false),
        Kind::Number => {}
    }
    let (jobs, rx) = worker();
    st.jobs = Some(jobs);
    st.rx = Some(rx);
    refresh(s);
}

fn close(s: &mut App) {
    let st = &mut s.edit.st;
    st.open = None;
    st.format_open = false;
    st.hf_font_open = false;
    st.hf_date_open = false;
    // The worker ends with its channel.
    st.jobs = None;
    st.rx = None;
    st.preview = None;
}

/// The preview worker: renders the newest job, dropping the ones it hasn't started.
fn worker() -> (crate::background::Lane<Job>, Receiver<(u64, Rendered)>) {
    let (out, rx) = channel();
    // The image last drawn, and its small copy.
    let mut small: Option<(Arc<Vec<u8>>, ImageData)> = None;
    let jobs = crate::background::Lane::latest("stamp-preview", move |mut job: Job| {
        reader_core::memtag::set(reader_core::memtag::Tag::Edit);
        if let JobOp::StampImage { image, .. } = &mut job.op {
            if small.as_ref().is_none_or(|(of, _)| !Arc::ptr_eq(of, &image.bytes)) {
                // One that can't be made is drawn from the image itself, which says why.
                small = picture::preview_copy(image, PREVIEW_IMAGE).ok().map(|c| (image.bytes.clone(), c));
            }
            if let Some((_, c)) = &small {
                *image = c.clone();
            }
        }
        let id = job.job;
        if out.send((id, render(job))).is_err() {
            return false;
        }
        crate::boot::wake();
        true
    })
    .expect("spawn preview");
    (jobs, rx)
}

fn render(job: Job) -> Rendered {
    let Job { doc: mut d, base, page, op, scale, .. } = job;
    match op {
        JobOp::Stamp { items, spec } if !items.is_empty() => {
            d.apply(Op::Stamp { items, spec }).map_err(|e| e.to_string())?;
        }
        JobOp::StampImage { pages, image, spec } => {
            d.apply(Op::StampImage { pages, image, spec }).map_err(|e| e.to_string())?;
        }
        JobOp::HeaderFooter { spec } if !spec.slots.is_empty() => {
            d.apply(Op::HeaderFooter { spec }).map_err(|e| e.to_string())?;
        }
        _ => {}
    }
    let doc = d.overlay().and_then(|o| base.with_overlay(o)).map_err(|e| e.to_string())?;
    let b = doc.render(&RenderRequest::page(page, scale), &CancelToken::new()).map_err(|e| e.to_string())?;
    Ok((b.width, b.height, b.data))
}

/// The pages the edit goes on.
fn targets(s: &App) -> Vec<usize> {
    let Some(tab) = s.tab() else { return vec![] };
    if s.edit.st.selected_only
        && let Some(pages) = super::page_commands::for_dialog(s)
    {
        return pages;
    }
    (0..tab.view.layout.len()).collect()
}

fn rgb(c: Color) -> [f64; 3] {
    [c.r as f64, c.g as f64, c.b as f64]
}

fn hf_number(t: &TextEdit) -> Option<f64> {
    t.text.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

#[allow(clippy::too_many_arguments)]
fn stamp_spec(font: StampFont, size: f64, color: [f64; 3], opacity: f64, rotate: f64, anchor: Anchor, margin: f64, artifact_subtype: Option<String>) -> StampSpec {
    StampSpec {
        font,
        size,
        color,
        opacity,
        rotate,
        anchor,
        margin,
        offset: (0.0, 0.0),
        under: false,
        face: None,
        origin: None,
        invisible: false,
        letter_spacing: 0.0,
        ocg: None,
        artifact_subtype,
    }
}

fn spec(s: &App) -> StampSpec {
    let st = &s.edit.st;
    let color = rgb(super::markup::color(st.color, false));
    match st.open {
        Some(Kind::Number) => stamp_spec(StampFont::Helvetica, st.size as f64, [0.0; 3], 1.0, 0.0, ANCHORS[st.anchor].0, 28.0, None),
        Some(Kind::HeaderFooter) => stamp_spec(
            StampFont::Helvetica,
            hf_number(&st.hf_size).unwrap_or(9.0).clamp(1.0, 2000.0),
            color,
            st.opacity.clamp(0.01, 1.0) as f64,
            0.0,
            Anchor::TopLeft,
            hf_number(&st.hf_margin).unwrap_or(36.0).clamp(0.0, 1000.0),
            None,
        ),
        Some(Kind::Stamp) if st.watermark => stamp_spec(StampFont::HelveticaBold, st.size as f64, color, st.opacity as f64, 45.0, Anchor::Center, 28.0, Some("Watermark".into())),
        Some(Kind::Stamp) => stamp_spec(StampFont::HelveticaBold, st.size as f64, color, st.opacity as f64, 0.0, ANCHORS[st.anchor].0, 28.0, None),
        None => stamp_spec(StampFont::HelveticaBold, st.size as f64, color, st.opacity as f64, 0.0, ANCHORS[st.anchor].0, 28.0, None),
    }
}

/// Whether the dialog stamps an image, not text.
fn stamps_image(st: &State) -> bool {
    st.open == Some(Kind::Stamp) && st.from_image
}

fn image_spec(st: &State) -> ImageStampSpec {
    ImageStampSpec {
        scale: st.image_scale as f64,
        opacity: st.opacity as f64,
        rotate: st.image_rotate as f64,
        anchor: if st.watermark { Anchor::Center } else { ANCHORS[st.anchor].0 },
        margin: 28.0,
        offset: (0.0, 0.0),
        origin: None,
        under: st.image_under,
        ocg: None,
        artifact_subtype: st.watermark.then(|| "Watermark".into()),
    }
}

fn hf_date_text(style: usize, iso: &str) -> String {
    match style {
        0 => super::document::day_text(iso),
        1 => iso.to_string(),
        _ => {
            let parts: Vec<u32> = iso.split('-').filter_map(|p| p.parse().ok()).collect();
            match parts.as_slice() {
                [y, m, d] => format!("{m}/{d}/{y}"),
                _ => iso.to_string(),
            }
        }
    }
}

fn hf_date(s: &App) -> String {
    hf_date_text(s.edit.st.hf_date_style, &reader_ops::edit::stamps::today())
}

fn hf_date_labels() -> Vec<String> {
    let iso = reader_ops::edit::stamps::today();
    (0..3).map(|style| hf_date_text(style, &iso)).collect()
}

fn hf_file(s: &App) -> String {
    s.tab()
        .map(|tab| tab.path.file_stem().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default())
        .unwrap_or_default()
}

fn hf_title(s: &App) -> String {
    s.tab().and_then(|tab| tab.doc.as_ref()).and_then(|doc| doc.info().title).unwrap_or_default()
}

fn hf_face(st: &State) -> (StampFont, FontSpec) {
    match st.hf_font {
        1 => (StampFont::Helvetica, FontSpec::Standard(StandardFont::TimesRoman)),
        2 => (StampFont::Courier, FontSpec::Standard(StandardFont::Courier)),
        3 => match &st.hf_custom_font {
            Some((name, bytes)) => (StampFont::Helvetica, FontSpec::Embedded { bytes: Arc::clone(bytes), index: 0, name: Some(name.clone()) }),
            None => (StampFont::Helvetica, FontSpec::Standard(StandardFont::Helvetica)),
        },
        _ => (StampFont::Helvetica, FontSpec::Standard(StandardFont::Helvetica)),
    }
}

fn hf_spec(s: &App) -> HeaderFooterSpec {
    let st = &s.edit.st;
    let slots = HF_ANCHORS
        .iter()
        .enumerate()
        .filter_map(|(i, &anchor)| {
            let text = st.hf_slots[i].text.trim().to_string();
            (!text.is_empty()).then_some(HeaderFooterSlot { anchor, text })
        })
        .collect();
    let (font, face) = hf_face(st);
    let stamp = StampSpec {
        font,
        size: hf_number(&st.hf_size).unwrap_or(9.0).clamp(1.0, 2000.0),
        color: rgb(super::markup::color(st.color, false)),
        opacity: st.opacity.clamp(0.01, 1.0) as f64,
        rotate: 0.0,
        anchor: Anchor::TopLeft,
        margin: hf_number(&st.hf_margin).unwrap_or(36.0).clamp(0.0, 1000.0),
        offset: (0.0, 0.0),
        under: false,
        face: Some(face),
        origin: None,
        invisible: false,
        letter_spacing: 0.0,
        ocg: None,
        artifact_subtype: None,
    };
    let pages = if st.selected_only { super::page_commands::for_dialog(s) } else { None };
    HeaderFooterSpec {
        slots,
        spec: stamp,
        date: hf_date(s),
        file: hf_file(s),
        title: hf_title(s),
        skip_first: st.hf_skip_first,
        pages,
    }
}

fn hf_unknown(s: &App) -> Option<String> {
    s.edit.st.hf_slots.iter().find_map(|slot| unknown_macro(&slot.text))
}

fn hf_empty(s: &App) -> bool {
    s.edit.st.hf_slots.iter().all(|slot| slot.text.trim().is_empty())
}

fn hf_problem(s: &App) -> Option<String> {
    if let Some(token) = hf_unknown(s) {
        return Some(t::hf_err_unknown_macro(token));
    }
    if hf_empty(s) {
        return Some(t::hf_err_empty().to_string());
    }
    None
}

fn hf_pages(s: &App) -> Vec<usize> {
    let skip = s.edit.st.hf_skip_first;
    targets(s).into_iter().filter(|&p| !(skip && p == 0)).collect()
}

fn number(t: &TextEdit) -> Option<u64> {
    t.text.trim().parse().ok()
}

/// What goes on each target page, or why nothing can.
fn items(s: &App) -> Result<Vec<(usize, String)>, String> {
    let st = &s.edit.st;
    let Some(tab) = s.tab() else { return Err(String::new()) };
    let pages = targets(s);
    let n = tab.view.layout.len();
    match st.open {
        Some(Kind::Number) => {
            let start = number(&st.start).ok_or_else(|| t::stamp_start_invalid().to_string())?;
            let bates = if st.bates {
                let digits = number(&st.digits)
                    .filter(|d| (1..=12).contains(d))
                    .ok_or_else(|| t::stamp_digits_invalid().to_string())? as usize;
                Some((st.prefix.text.trim().to_string(), digits))
            } else {
                None
            };
            let format = if st.bates { "{n}".to_string() } else { formats()[st.format].1.clone() };
            Ok(number_labels(&Numbering { format, start, bates }, &pages, n))
        }
        Some(Kind::HeaderFooter) => Err(String::new()),
        _ => {
            let t = st.text.text.trim();
            if t.is_empty() {
                return Err(t::stamp_text_needed().to_string());
            }
            let file = hf_file(s);
            Ok(stamp_labels(t, &pages, n, &file))
        }
    }
}

/// Why nothing can go on the pages yet.
fn problem(s: &App) -> Option<String> {
    let st = &s.edit.st;
    match st.open {
        Some(Kind::HeaderFooter) => hf_problem(s),
        _ if stamps_image(st) => st.image.is_none().then(|| t::stamp_image_needed().to_string()),
        _ => items(s).err(),
    }
}

/// Ask for a new preview of the page in view (or the first page the edit goes on).
fn refresh(s: &mut App) {
    let pages = targets(s);
    let (viewport, scale) = (s.viewport, s.scale);
    let Some(tab) = s.tab() else { return };
    let here = tab.view.current_page(viewport);
    let page = if pages.contains(&here) { here } else { pages.first().copied().unwrap_or(0) };
    let Some(size) = tab.view.layout.sizes.get(page).copied() else { return };
    let op = match s.edit.st.open {
        Some(Kind::HeaderFooter) => {
            let mut spec = hf_spec(s);
            spec.pages = Some(vec![page]);
            JobOp::HeaderFooter { spec }
        }
        _ if stamps_image(&s.edit.st) => match s.edit.st.image.clone() {
            Some(image) => JobOp::StampImage { pages: vec![page], image, spec: image_spec(&s.edit.st) },
            // The page as it is, until there's an image.
            None => JobOp::Stamp { items: Vec::new(), spec: spec(s) },
        },
        _ => {
            let items: Vec<(usize, String)> = items(s).unwrap_or_default().into_iter().filter(|(p, _)| *p == page).collect();
            JobOp::Stamp { items, spec: spec(s) }
        }
    };
    let Some(ed) = super::editor(s) else { return };
    let (doc, base) = (ed.doc.clone(), ed.base.clone());
    let fit = (PREVIEW[0] / size.w).min(PREVIEW[1] / size.h);
    let st = &mut s.edit.st;
    st.job += 1;
    st.error = None;
    if let Some(jobs) = &st.jobs {
        jobs.send(Job { job: st.job, doc, base, page, op, scale: fit * scale.max(1.0) });
    }
}

/// The preview worker's results. True when the dialog changed.
pub fn poll(s: &mut App) -> bool {
    let scale = s.scale.max(1.0);
    let mut changed = false;
    {
        let st = &mut s.edit.st;
        if let Some(rx) = &st.rx {
            while let Ok((job, r)) = rx.try_recv() {
                match r {
                    Ok((w, h, data)) => {
                        // An older one still beats an empty box; the newest replaces it.
                        if job == st.job || st.preview.is_none() {
                            let px = Pixels::new();
                            px.set(w, h, data);
                            st.preview = Some((px, w as f32 / scale, h as f32 / scale));
                            changed = true;
                        }
                    }
                    Err(e) if job == st.job => {
                        st.error = Some(e);
                        changed = true;
                    }
                    Err(_) => {}
                }
            }
        }
    }
    if poll_hf_done(s) {
        changed = true;
    }
    changed
}

fn poll_hf_done(s: &mut App) -> bool {
    let Some(started) = s.edit.st.hf_done.as_ref().map(|(_, at)| *at) else {
        HF_HINT.with(|h| *h.borrow_mut() = None);
        return false;
    };
    let now = Instant::now();
    let expired = HF_HINT.with(|h| {
        let mut h = h.borrow_mut();
        if h.as_ref().is_none_or(|(at, _)| *at != started) {
            *h = Some((started, Countdown::new(HF_SHOWN, started)));
        }
        h.as_ref().and_then(|(_, c)| c.until).is_some_and(|until| now >= until)
    });
    if expired {
        s.edit.st.hf_done = None;
        HF_HINT.with(|h| *h.borrow_mut() = None);
        true
    } else {
        false
    }
}

fn apply(s: &mut App) {
    if s.edit.st.open == Some(Kind::HeaderFooter) {
        apply_header_footer(s);
        return;
    }
    if stamps_image(&s.edit.st) {
        let Some(image) = s.edit.st.image.clone() else {
            s.edit.st.pressed = true;
            return;
        };
        let (pages, spec) = (targets(s), image_spec(&s.edit.st));
        close(s);
        super::apply(s, Op::StampImage { pages, image, spec });
        return;
    }
    let Ok(items) = items(s) else {
        s.edit.st.pressed = true;
        return;
    };
    let spec = spec(s);
    close(s);
    super::apply(s, Op::Stamp { items, spec });
}

fn apply_header_footer(s: &mut App) {
    if hf_problem(s).is_some() {
        s.edit.st.pressed = true;
        return;
    }
    let count = hf_pages(s).len() as u64;
    let spec = hf_spec(s);
    match super::apply(s, Op::HeaderFooter { spec }) {
        Some(_) => {
            close(s);
            s.edit.st.hf_done = Some((t::hf_done(count), Instant::now()));
        }
        None => {
            s.edit.st.error = s.edit.error.clone();
        }
    }
}

// ---- The dialog ----

/// Where on the page: a small sheet of paper with a spot for each of the nine places.
fn grid(s: &App, k: &Kit) -> El {
    let paper = crate::chrome::kit(false);
    let mut g = col().key("stamp-position").role("radiogroup").label(t::stamp_position()).size(64.0, 80.0).padding(6.0).justify_between().radius(4.0).fill(paper.c.bg_base).border(1.0, k.c.border_base);
    for r in 0..3 {
        let mut line = row().w_full().justify_between();
        for c in 0..3 {
            let i = r * 3 + c;
            let on = s.edit.st.anchor == i;
            let dot = el().size(10.0, 10.0).radius(5.0).fill(if on { k.c.border_focus } else { rune::Color::srgb_u8(0x8A, 0x8A, 0x8A) });
            line = line.child(
                el().key(format!("stamp-at-{i}"))
                    .role("radio")
                    .label(ANCHORS[i].1.text())
                    .help(ANCHORS[i].1.text())
                    .checked(on)
                    .size(16.0, 16.0)
                    .center()
                    .cursor(rune::Cursor::Pointer)
                    .child(dot)
                    .on_press(move |s: &mut App| {
                        s.edit.st.anchor = i;
                        refresh(s);
                    }),
            );
        }
        g = g.child(line);
    }
    g
}

fn hf_slot_name(i: usize) -> &'static str {
    match i {
        0 => t::at_top_left(),
        1 => t::at_top(),
        2 => t::at_top_right(),
        3 => t::at_bottom_left(),
        4 => t::at_bottom(),
        _ => t::at_bottom_right(),
    }
}

/// The header/footer positions: a small sheet with three spots along the top and three along
/// the bottom. The active spot is in the focus colour, a filled one muted, an empty one faint.
fn hf_paper(s: &App, k: &Kit) -> El {
    let paper = crate::chrome::kit(false);
    let mut g = col().key("hf-position").role("radiogroup").label(t::hf_position()).size(64.0, 80.0).padding(6.0).justify_between().radius(4.0).fill(paper.c.bg_base).border(1.0, k.c.border_base);
    for r in 0..2 {
        let mut line = row().w_full().justify_between();
        for c in 0..3 {
            let i = r * 3 + c;
            let on = s.edit.st.hf_active == i;
            let filled = !s.edit.st.hf_slots[i].text.trim().is_empty();
            let dot_color = if on { k.c.border_focus } else if filled { paper.c.text_muted } else { Color::srgb_u8(0x8A, 0x8A, 0x8A) };
            let name = hf_slot_name(i);
            let dot = el().size(10.0, 10.0).radius(5.0).fill(dot_color);
            line = line.child(
                el().key(format!("hf-spot-{i}"))
                    .role("radio")
                    .label(name)
                    .help(name)
                    .checked(on)
                    .size(16.0, 16.0)
                    .center()
                    .cursor(rune::Cursor::Pointer)
                    .child(dot)
                    .on_press(move |s: &mut App, tx: &mut Tx| {
                        s.edit.st.hf_active = i;
                        tx.focus_when_shown("hf-text", false);
                    }),
            );
        }
        g = g.child(line);
    }
    g
}

fn hf_chip(s: &App, k: &Kit, key: &'static str, label: String, token: &'static str) -> El {
    let example = match token {
        "{date}" => hf_date(s),
        "{page}" => "1".to_string(),
        "{pages}" => s.tab().map_or(0, |tab| tab.view.layout.len()).to_string(),
        "{title}" => {
            let title = hf_title(s);
            if title.is_empty() { hf_file(s) } else { title }
        }
        _ => hf_file(s),
    };
    let tip = t::hf_chip_tip(token, example);
    Button::new(label)
        .variant(ButtonVariant::Outline)
        .control_size(ControlSize::Small)
        .help(tip)
        .on_press(move |s: &mut App, tx: &mut Tx| {
            let active = s.edit.st.hf_active.min(5);
            s.edit.st.hf_slots[active].insert(token);
            tx.focus("hf-text", false);
            refresh(s);
        })
        .build(chrome::capsule_kit(k.dark))
        .key(key)
}

fn hf_pages_slot(s: &App, k: &Kit) -> El {
    let mut slot = col().key("hf-pages-slot").w_full().h(48.0).min_h(48.0).justify_center();
    if let Some(pages) = super::page_commands::for_dialog(s) {
        let n = pages.len();
        let labels = [t::stamp_all_pages().to_string(), t::stamp_selected_pages(n as u64)];
        let pick = SegmentedControl::new(&labels, Some(s.edit.st.selected_only as usize))
            .fit()
            .label(t::pages_field())
            .on_pick(|s: &mut App, i, _tx: &mut Tx| {
                s.edit.st.selected_only = i == 1;
                refresh(s);
            });
        slot = slot.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text(t::pages_field()).font(k.ty.ui_medium).color(k.c.text_base))
                .child(pick.build(k).key("hf-pages")),
        );
    }
    slot
}

fn hf_controls(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let st = &s.edit.st;
    let mut c = col().w(296.0).gap(14.0);
    let slot = st.hf_active.min(5);
    let slot_label = hf_slot_name(slot).to_lowercase();
    let words_label = t::hf_words_at(slot_label);
    let unknown = hf_unknown(s);

    let mut right = col().w_full().gap(8.0);
    right = right.child(
        Field::new()
            .label(words_label.clone())
            .control(
                TextInput::new(&st.hf_slots[slot])
                    .label(words_label)
                    .width(None)
                    .invalid(unknown.is_some())
                    .on_edit(|s: &mut App| {
                        let i = s.edit.st.hf_active.min(5);
                        &mut s.edit.st.hf_slots[i]
                    })
                    .on_change(|s: &mut App, _tx: &mut Tx| refresh(s))
                    .on_submit(|s: &mut App, _tx: &mut Tx| apply(s))
                    .build(k)
                    .key("hf-text"),
            )
            .build(k),
    );
    if let Some(token) = &unknown {
        right = right.child(chrome::inline_error("hf-error", t::hf_err_unknown_macro(token.clone()), k).w_full());
    }
    let chips = row()
        .w_full()
        .gap(4.0)
        .flex_wrap()
        .child(hf_chip(s, k, "hf-chip-date", t::hf_chip_date().to_string(), "{date}"))
        .child(hf_chip(s, k, "hf-chip-page", t::hf_chip_page().to_string(), "{page}"))
        .child(hf_chip(s, k, "hf-chip-pages", t::hf_chip_pages().to_string(), "{pages}"))
        .child(hf_chip(s, k, "hf-chip-title", t::hf_chip_title().to_string(), "{title}"))
        .child(hf_chip(s, k, "hf-chip-filename", t::hf_chip_filename().to_string(), "{filename}"));
    right = right.child(chips);

    c = c.child(
        row()
            .w_full()
            .gap(12.0)
            .items_start()
            .child(col().w(64.0).child(Field::new().label(t::hf_position()).control(hf_paper(s, k)).build(k)))
            .child(right.grow(1.0).min_w(0.0)),
    );

    let font_opts = [
        SelectOption::new("sans", t::hf_font_sans()),
        SelectOption::new("serif", t::hf_font_serif()),
        SelectOption::new("mono", t::hf_font_mono()),
        SelectOption::new("other", t::hf_font_other()),
    ];
    let font_current = match st.hf_font {
        0 => "sans",
        1 => "serif",
        2 => "mono",
        _ => "other",
    };
    let font_select = Select::options("hf-font", font_opts)
        .appearance(SelectAppearance::Field)
        .fill()
        .label(t::hf_font())
        .current(Some(font_current))
        .open(st.hf_font_open)
        .on_toggle(|s: &mut App| s.edit.st.hf_font_open = !s.edit.st.hf_font_open)
        .on_close(|s: &mut App| s.edit.st.hf_font_open = false)
        .on_choose(|s: &mut App, v: &str, tx: &mut Tx| {
            s.edit.st.hf_font_open = false;
            match v {
                "other" => choose_font(s, tx),
                "sans" => {
                    s.edit.st.hf_font = 0;
                    refresh(s);
                }
                "serif" => {
                    s.edit.st.hf_font = 1;
                    refresh(s);
                }
                "mono" => {
                    s.edit.st.hf_font = 2;
                    refresh(s);
                }
                _ => {}
            }
        })
        .build(k, layer);

    let size_ok = hf_number(&st.hf_size).is_some_and(|v| (1.0..2000.0).contains(&v));
    let size_input = TextInput::new(&st.hf_size)
        .label(t::hf_size())
        .width(None)
        .text_style(k.ty.ui.features(chrome::TNUM))
        .invalid(!size_ok)
        .on_edit(|s: &mut App| &mut s.edit.st.hf_size)
        .on_change(|s: &mut App, _tx: &mut Tx| refresh(s))
        .on_submit(|s: &mut App, _tx: &mut Tx| apply(s))
        .build(k)
        .key("hf-size");
    c = c.child(
        row()
            .w_full()
            .gap(12.0)
            .items_start()
            .child(col().grow(1.0).min_w(0.0).child(Field::new().label(t::hf_font()).control(font_select).build(k)))
            .child(col().w(84.0).child(Field::new().label(t::hf_size()).control(size_input).build(k))),
    );

    c = c.child(Field::new().label(t::colour()).control(swatches(s, k)).build(k));
    c = c.child(slider(
        "hf-opacity",
        t::stamp_opacity(),
        st.opacity,
        0.1..=1.0,
        t::zoom_percent(format_args!("{:.0}", st.opacity * 100.0)),
        |s, v| s.edit.st.opacity = v,
        k,
    ));

    let date_labels = hf_date_labels();
    let date_opts = [
        SelectOption::new("0", date_labels[0].clone()),
        SelectOption::new("1", date_labels[1].clone()),
        SelectOption::new("2", date_labels[2].clone()),
    ];
    let date_current = match st.hf_date_style {
        0 => "0",
        1 => "1",
        _ => "2",
    };
    let date_select = Select::options("hf-date", date_opts)
        .appearance(SelectAppearance::Field)
        .fill()
        .label(t::hf_date_style())
        .current(Some(date_current))
        .open(st.hf_date_open)
        .on_toggle(|s: &mut App| s.edit.st.hf_date_open = !s.edit.st.hf_date_open)
        .on_close(|s: &mut App| s.edit.st.hf_date_open = false)
        .on_choose(|s: &mut App, v: &str, _tx: &mut Tx| {
            s.edit.st.hf_date_open = false;
            s.edit.st.hf_date_style = v.parse::<usize>().unwrap_or(0).min(2);
            refresh(s);
        })
        .build(k, layer);
    let margin_ok = hf_number(&st.hf_margin).is_some_and(|v| v >= 0.0);
    let margin_input = TextInput::new(&st.hf_margin)
        .label(t::hf_from_edge())
        .width(Some(64.0))
        .text_style(k.ty.ui.features(chrome::TNUM))
        .invalid(!margin_ok)
        .on_edit(|s: &mut App| &mut s.edit.st.hf_margin)
        .on_change(|s: &mut App, _tx: &mut Tx| refresh(s))
        .on_submit(|s: &mut App, _tx: &mut Tx| apply(s))
        .build(k)
        .key("hf-margin");
    c = c.child(
        row()
            .w_full()
            .gap(12.0)
            .items_start()
            .child(col().grow(1.0).min_w(0.0).child(Field::new().label(t::hf_date_style()).control(date_select).build(k)))
            .child(
                col().w(84.0).child(
                    Field::new()
                        .label(t::hf_from_edge())
                        .control(row().gap(4.0).center_y().child(margin_input).child(text(PT).font(k.ty.ui).color(k.c.text_muted)))
                        .build(k),
                ),
            ),
    );

    c = c.child(
        Checkbox::new(st.hf_skip_first)
            .label(t::hf_skip_first())
            .on_toggle(|s: &mut App| {
                s.edit.st.hf_skip_first = !s.edit.st.hf_skip_first;
                refresh(s);
            })
            .build(k)
            .key("hf-skip-first"),
    );
    c = c.child(hf_pages_slot(s, k));
    c
}

fn choose_font(_s: &mut App, tx: &mut Tx) {
    let options = FileDialogOptions { title: t::hf_font().into(), ..Default::default() }.filter(t::hf_font(), &["ttf", "otf"]);
    crate::files::ask_open(tx, options, |s: &mut App, paths, _tx| {
        let Some(path) = paths.first() else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = crate::files::read(path);
        crate::files::release(path);
        match bytes {
            Ok(b) => {
                s.edit.st.hf_custom_font = Some((name, Arc::new(b)));
                s.edit.st.hf_font = 3;
                s.edit.st.error = None;
                refresh(s);
            }
            Err(e) => s.edit.st.error = Some(e.to_string()),
        }
    });
}

/// The file a stamp's image comes from.
fn choose_image(_s: &mut App, tx: &mut Tx) {
    let options = FileDialogOptions { title: t::stamp_image_title().into(), ..Default::default() }.filter(t::images_filter(), &super::picture::KINDS);
    crate::files::ask_open(tx, options, |s: &mut App, paths, _tx| {
        let Some(path) = paths.first() else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = crate::files::read(path);
        crate::files::release(path);
        match bytes {
            Ok(b) => use_image(s, name, b),
            Err(e) => s.edit.st.image_error = Some(t::stamps_cant_use(name, e)),
        }
    });
}

/// Stamp image file `bytes`, named `name`; one that can't be read leaves the last one there.
fn use_image(s: &mut App, name: String, bytes: Vec<u8>) {
    if let Err(e) = picture::natural_size(&name, &bytes) {
        // Its message alone (no code), without the name it starts with: ours says that already.
        let why = e.message.strip_prefix(&format!("{name}: ")).unwrap_or(&e.message).to_string();
        s.edit.st.image_error = Some(t::stamps_cant_use(name, why));
        return;
    }
    let st = &mut s.edit.st;
    (st.image, st.image_error) = (Some(ImageData { name, bytes: Arc::new(bytes) }), None);
    refresh(s);
}

fn swatches(s: &App, k: &Kit) -> El {
    row().gap(6.0).role("radiogroup").label(t::colour()).children((0..super::markup::COLORS.len()).map(|i| {
        let on = i == s.edit.st.color;
        let ring = if on { k.c.border_focus } else { Color { a: 0.0, ..k.c.border_focus } };
        let name = super::markup::COLORS[i].0.text();
        el().key(format!("stamp-color-{i}"))
            .role("radio")
            .label(name)
            .help(name)
            .checked(on)
            .padding(2.0)
            .radius(12.0)
            .border(2.0, ring)
            .child(
                super::markup::swatch(super::markup::color(i, false), 16.0, k)
                    .border(1.0, if k.dark { Color::srgb_u8(0x70, 0x70, 0x70) } else { k.c.border_base }),
            )
            .on_press(move |s: &mut App| {
                s.edit.st.color = i;
                refresh(s);
            })
    }))
}

/// A labelled slider with its value shown beside the label; fractions step by 5%, a turn by 5
/// degrees (45 and 90 are easy to land on), the rest by 1.
fn slider(key: &str, label: &str, value: f32, range: std::ops::RangeInclusive<f32>, shown: String, set: fn(&mut App, f32), k: &Kit) -> El {
    let step = if *range.end() <= 1.0 { 0.05 } else if *range.end() >= 180.0 { 5.0 } else { 1.0 };
    let head = row().w_full().justify_between().child(text(label.to_string()).font(k.ty.ui_medium).color(k.c.text_base)).child(text(shown.clone()).font(k.ty.ui).color(k.c.text_muted).dir(rune::Direction::Auto));
    let s = Slider::new(key, value)
        .range(range)
        .step(step)
        .label(label)
        .hide_label()
        .value_text(shown)
        .width(296.0)
        .on_change(move |s: &mut App, v, _done| {
            set(s, v);
            refresh(s);
        })
        .build(k);
    col().key(format!("{key}-field")).w_full().gap(6.0).child(head).child(s)
}

fn input(edit: &TextEdit, key: &str, label: &str, pick: fn(&mut App) -> &mut TextEdit, invalid: bool, k: &Kit) -> El {
    TextInput::new(edit).label(label).width(None).invalid(invalid).on_edit(pick).on_change(|s: &mut App, _tx: &mut Tx| refresh(s)).on_submit(|s: &mut App, _tx: &mut Tx| apply(s)).build(k).key(key.to_string())
}

fn controls(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let st = &s.edit.st;
    let mut c = col().w(296.0).gap(14.0);
    match st.open {
        Some(Kind::HeaderFooter) => return hf_controls(s, k, layer),
        Some(Kind::Number) => {
            let style = SegmentedControl::new(&[t::stamp_page_numbers(), t::stamp_bates()], Some(st.bates as usize)).width(Some(296.0)).label(t::stamp_style()).on_pick(|s: &mut App, i, _tx: &mut Tx| {
                s.edit.st.bates = i == 1;
                s.edit.st.anchor = if i == 1 { 8 } else { 7 };
                refresh(s);
            });
            c = c.child(style.build(k).key("number-style"));
            if st.bates {
                c = c.child(Field::new().label(t::stamp_prefix()).control(input(&st.prefix, "number-prefix", t::stamp_prefix(), |s| &mut s.edit.st.prefix, false, k)).build(k));
                c = c.child(
                    row()
                        .w_full()
                        .gap(12.0)
                        .child(col().grow(1.0).child(Field::new().label(t::stamp_start_at()).control(input(&st.start, "number-start", t::stamp_start_at(), |s| &mut s.edit.st.start, number(&st.start).is_none(), k)).build(k)))
                        .child(col().grow(1.0).child(Field::new().label(t::stamp_digits()).control(input(&st.digits, "number-digits", t::stamp_digits(), |s| &mut s.edit.st.digits, number(&st.digits).is_none_or(|d| !(1..=12).contains(&d)), k)).build(k))),
                );
            } else {
                let labels: Vec<String> = formats().into_iter().map(|f| f.0).collect();
                let format = SegmentedControl::new(&labels, Some(st.format)).width(Some(296.0)).label(t::stamp_format()).on_pick(|s: &mut App, i, _tx: &mut Tx| {
                    s.edit.st.format = i;
                    refresh(s);
                });
                // The formats by example, side by side where they read whole; a menu of them where
                // they don't (in Russian).
                let format = if format.labels_fit(k) {
                    format.build(k).key("number-format")
                } else {
                    Select::new("number-format", &labels)
                        .appearance(SelectAppearance::Field)
                        .width(296.0)
                        .label(t::stamp_format())
                        .current(labels.get(st.format).map(String::as_str))
                        .open(st.format_open)
                        .on_toggle(|s: &mut App| s.edit.st.format_open = !s.edit.st.format_open)
                        .on_close(|s: &mut App| s.edit.st.format_open = false)
                        .on_choose(|s: &mut App, v, _tx: &mut Tx| {
                            s.edit.st.format = formats().iter().position(|f| f.0 == v).unwrap_or(0);
                            s.edit.st.format_open = false;
                            refresh(s);
                        })
                        .build(k, layer)
                };
                c = c.child(Field::new().label(t::stamp_format()).control(format).build(k));
                c = c.child(Field::new().label(t::stamp_start_at()).control(input(&st.start, "number-start", t::stamp_start_at(), |s| &mut s.edit.st.start, number(&st.start).is_none(), k)).build(k));
            }
            c = c.child(Field::new().label(t::stamp_position()).control(grid(s, k)).build(k));
            c = c.child(slider("number-size", t::stamp_size(), st.size, 6.0..=24.0, format!("{:.0} pt", st.size), |s, v| s.edit.st.size = v, k));
        }
        _ => {
            let style = SegmentedControl::new(&[t::stamp_watermark(), t::stamp_stamp()], Some(!st.watermark as usize)).width(Some(296.0)).label(t::stamp_style()).on_pick(|s: &mut App, i, _tx: &mut Tx| {
                let st = &mut s.edit.st;
                if st.watermark != (i == 0) {
                    st.watermark = i == 0;
                    st.style_defaults();
                }
                refresh(s);
            });
            c = c.child(style.build(k).key("stamp-style"));
            let source = SegmentedControl::new(&[t::stamps_text(), t::stamps_image()], Some(st.from_image as usize)).width(Some(296.0)).label(t::stamp_source()).segment_key(0, "stamp-source-text").segment_key(1, "stamp-source-image").on_pick(|s: &mut App, i, tx: &mut Tx| {
                s.edit.st.from_image = i == 1;
                s.edit.st.pressed = false;
                if i == 0 {
                    tx.focus_when_shown("stamp-text", false);
                }
                refresh(s);
            });
            c = c.child(source.build(k).key("stamp-source"));
            if st.from_image {
                let choose = Button::new(t::stamps_choose_file()).variant(ButtonVariant::Outline).icon(&ic::FOLDER).on_press(choose_image);
                let mut file = row().w_full().gap(8.0).center_y().child(choose.build(k).key("stamp-choose"));
                if let Some(image) = &st.image {
                    file = file.child(text(image.name.clone()).key("stamp-image-name").font(k.ty.ui).color(k.c.text_muted).truncate_middle().grow(1.0).shrink().min_w(0.0));
                }
                let mut picker = col().key("stamp-from-image").w_full().gap(6.0).child(file);
                if let Some(e) = &st.image_error {
                    picker = picker.child(chrome::inline_error("stamp-image-error", e.clone(), k).w_full());
                }
                c = c.child(picker);
            } else {
                c = c.child(
                    col()
                        .key("stamp-from-text")
                        .w_full()
                        .gap(6.0)
                        .child(Field::new().label(t::stamp_text()).control(input(&st.text, "stamp-text", t::stamp_text(), |s| &mut s.edit.st.text, st.text.text.trim().is_empty(), k)).build(k))
                        .child(text(t::stamp_text_help("{page}", "{pages}", "{file}")).font(k.ty.small).color(k.c.text_muted).wrap().w_full()),
                );
            }
            if !st.watermark {
                c = c.child(Field::new().label(t::stamp_position()).control(grid(s, k)).build(k).key("stamp-place"));
            }
            if st.from_image {
                c = c.child(slider("stamp-image-size", t::stamp_size(), st.image_scale, 0.05..=1.0, t::zoom_percent(format_args!("{:.0}", st.image_scale * 100.0)), |s, v| s.edit.st.image_scale = v, k));
                // Adding 0 makes -0 (a drag back to the middle) read 0.
                c = c.child(slider("stamp-image-rotation", t::stamp_rotation(), st.image_rotate, -180.0..=180.0, format!("{:.0}°", st.image_rotate + 0.0), |s, v| s.edit.st.image_rotate = v, k));
            } else {
                c = c.child(Field::new().label(t::colour()).control(swatches(s, k)).build(k).key("stamp-colour"));
                c = c.child(slider("stamp-size", t::stamp_size(), st.size, 12.0..=144.0, format!("{:.0} pt", st.size), |s, v| s.edit.st.size = v, k));
            }
            c = c.child(slider("stamp-opacity", t::stamp_opacity(), st.opacity, 0.1..=1.0, t::zoom_percent(format_args!("{:.0}", st.opacity * 100.0)), |s, v| s.edit.st.opacity = v, k));
            if st.from_image {
                let behind = Checkbox::new(st.image_under).label(t::stamp_behind()).on_toggle(|s: &mut App| {
                    s.edit.st.image_under = !s.edit.st.image_under;
                    refresh(s);
                });
                c = c.child(behind.build(k).key("stamp-behind"));
            }
        }
    }
    // Which pages, when two or more are selected in the sidebar or the grid.
    if let Some(pages) = super::page_commands::for_dialog(s) {
        let n = pages.len();
        let selected = t::stamp_selected_pages(n as u64);
        let pick = SegmentedControl::new(&[t::stamp_all_pages().to_string(), selected], Some(st.selected_only as usize)).width(Some(296.0)).label(t::pages_field()).on_pick(|s: &mut App, i, _tx: &mut Tx| {
            s.edit.st.selected_only = i == 1;
            refresh(s);
        });
        c = c.child(Field::new().label(t::pages_field()).control(pick.build(k).key("stamp-pages")).build(k));
    }
    c
}

fn preview(s: &App, k: &Kit) -> El {
    let frame = col().key("stamp-preview").w(PREVIEW[0]).h(PREVIEW[1]).center();
    match &s.edit.st.preview {
        // On paper in both modes, the page's own edge.
        Some((px, w, h)) => frame.child(
            el()
                .key("stamp-preview-page")
                .padding(1.0)
                .fill(if k.dark { k.c.border_base } else { rune::Color::srgb_u8(0xB8, 0xB8, 0xB8) })
                .label(t::stamp_preview())
                .child(el().size(*w, *h).pixels(px)),
        ),
        None => frame.child(text(t::stamp_preview()).font(k.ty.small).color(k.c.text_muted)),
    }
}

pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(kind) = s.edit.st.open else { return };
    let (title, desc, ok) = match kind {
        Kind::Number => (t::number_pages_title(), t::number_pages_about(), t::number_pages_title()),
        Kind::HeaderFooter => (t::hf_title(), t::hf_about(), t::hf_btn()),
        Kind::Stamp => (t::stamp_title(), t::stamp_about(), t::stamp_add()),
    };
    let n = targets(s).len();
    let why = problem(s);
    let mut foot = row().w_full().padding(16.0).gap(8.0).center_y();
    // What's missing reads in full ink once OK was pressed without it.
    let pressed = why.is_some() && s.edit.st.pressed;
    let note_key = if kind == Kind::HeaderFooter { "hf-note" } else { "stamp-note" };
    // An error said under what failed, until it's fixed (DESIGN.md: errors).
    let note = if let Some(e) = &s.edit.st.error {
        chrome::inline_error(note_key, e.clone(), k)
    } else if kind == Kind::HeaderFooter {
        if hf_empty(s) {
            text(t::hf_err_empty().to_string()).font(k.ty.small).color(if pressed { k.c.text_base } else { k.c.text_muted }).wrap().key(note_key.to_string())
        } else {
            text(t::hf_foot(hf_pages(s).len() as u64)).font(k.ty.small).color(k.c.text_muted).wrap().key(note_key.to_string())
        }
    } else if let Some(w) = why {
        text(w).font(k.ty.small).color(if pressed { k.c.text_base } else { k.c.text_muted }).wrap().key(note_key.to_string())
    } else {
        text(t::stamp_on_pages(n as u64)).font(k.ty.small).color(k.c.text_muted).wrap().key(note_key.to_string())
    };
    let (cancel_key, ok_key) = if kind == Kind::HeaderFooter { ("hf-cancel", "hf-ok") } else { ("stamp-cancel", "stamp-ok") };
    foot = foot
        .child(note.grow(1.0).min_w(0.0))
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(close).build(k).key(cancel_key))
        .child({
            // Return stamps the pages from anywhere in the dialog (a field's own Return too).
            let b = Button::new(ok).variant(ButtonVariant::Submit);
            if kind == Kind::Stamp { b.shortcut("↩").on_press(apply).build(k).key(ok_key).default_button() } else { b.on_press(apply).build(k).key(ok_key) }
        });
    let h = body_height(s);
    let controls_scroll = col()
        .key("stamp-controls")
        .w(296.0)
        .h(h)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(controls(s, k, layer));
    let body = row().w_full().px(16.0).gap(20.0).items_start().h(h).child(controls_scroll).child(preview(s, k));
    Dialog::new("stamps", title).close_button(false).description(desc).width(600.0).fit().open(true).on_close(close).child(body).child(foot).build(k, layer);
}

/// The neutral hint pill after adding a header and footer, with its time left along the foot;
/// hover pauses it.
pub fn pill(s: &App, k: &Kit) -> Option<El> {
    let (words, started) = s.edit.st.hf_done.as_ref()?;
    let started = *started;
    let width = rune::text::measure(words, &[], k.ty.small_medium, None).0.ceil() + 20.0;
    let line = HF_HINT.with(|h| {
        let mut h = h.borrow_mut();
        if h.as_ref().is_none_or(|(at, _)| *at != started) {
            *h = Some((started, Countdown::new(HF_SHOWN, started)));
        }
        h.as_ref().expect("hint timer just set").1.line("hf-pill-time", width, 12.0, k)
    });
    let note = chrome::note("hf-pill".into(), words, k)
        .role("status")
        .child(line)
        .on_hover_change(|s: &mut App, over: bool, tx: &mut Tx| {
            let Some(started) = s.edit.st.hf_done.as_ref().map(|(_, at)| *at) else { return };
            HF_HINT.with(|h| {
                let mut h = h.borrow_mut();
                if h.as_ref().is_none_or(|(at, _)| *at != started) {
                    *h = Some((started, Countdown::new(HF_SHOWN, started)));
                }
                if let Some((_, c)) = h.as_mut() {
                    c.hover(over, tx);
                }
            });
        });
    Some(chrome::lifted(note, k).key("hf-pill-row").pin(Some(chrome::INSET), None, Some(chrome::INSET), Some(20.0)))
}
