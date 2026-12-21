//! Show both versions as read-only page images. The signed version never runs
//! scripts, follows links, enters history or becomes a target for Save.
#[cfg(any(feature = "fs", not(target_arch = "wasm32")))]
use super::snapshot;
use super::{Outcome, Problem, back};
use crate::{app::App, chrome};
use reader_core::{CancelToken, Document, RenderRequest};
use reader_i18n::t;
use rune::{Color, El, Key, Pixels, col, el, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, Preview, PreviewFrame, Spinner};
use rune_theme_opencode::icons as ic;
use zeroize::Zeroizing;

// PreviewFrame pins its body 12 points in from the sides and inside 44-point top and bottom
// bands (rune-kit's image_zoom PAD and BAND; the desktop kit is unscaled). Both panes take
// this explicit size: build_auto only learns its size from layout feedback, so its first
// frame fits the page into a zero-sized pane.
const PREVIEW_PAD: f32 = 12.0;
const PREVIEW_BAND: f32 = 44.0;

pub(super) struct Page {
    signed: Document,
    index: usize,
    natural: [f32; 2],
    pictures: [Option<Pixels>; 2],
}

#[cfg(all(not(feature = "fs"), target_arch = "wasm32"))]
pub(super) fn open(s: &mut App) {
    let Some(tab) = s.tab() else { return };
    let page = tab.view.current_page(s.viewport);
    let path = tab.path.clone();
    let Some(st) = &mut s.signatures.state else { return };
    let Some(index) = st.selected else { return };
    st.inspect(path, super::Inspection::Revision { index, page });
}

#[cfg(all(not(feature = "fs"), target_arch = "wasm32"))]
pub(super) fn show(st: &mut super::State, bytes: Vec<u8>, password: Option<Zeroizing<String>>, page: usize) {
    let current = st.doc.clone();
    st.work(move || {
        let signed = Document::from_bytes(bytes, password.as_ref().map(|p| p.as_str())).map_err(|_| Problem::Preview)?;
        render(signed, &current, page)
    });
}

#[cfg(any(feature = "fs", not(target_arch = "wasm32")))]
pub(super) fn open(s: &mut App) {
    let Some(tab) = s.tab() else { return };
    let page = tab.view.current_page(s.viewport);
    let path = tab.path.clone();
    let Some(st) = &mut s.signatures.state else { return };
    let Some(selected) = st.selected().cloned() else { return };
    let current = st.doc.clone();
    st.work(move || {
        let pdf = snapshot(&current, &path)?;
        let bytes = selected.signed_version(&pdf).map_err(|_| Problem::Preview)?;
        let password = crate::edit::document::password(&path).map(Zeroizing::new);
        let signed = Document::from_bytes(bytes, password.as_ref().map(|p| p.as_str())).map_err(|_| Problem::Preview)?;
        render(signed, &current, page)
    });
}

fn render(signed: Document, current: &Document, index: usize) -> Result<Outcome, Problem> {
    // Compare at the same physical scale, even when the paper size changed.
    // Bound both rasters to 2400 px on their longest side.
    let mut edge = 0.0_f32;
    for doc in [&signed, current] {
        if index < doc.page_count() {
            let size = doc.page_size(index).map_err(|_| Problem::Preview)?;
            if !size.w.is_finite() || !size.h.is_finite() || size.w <= 0.0 || size.h <= 0.0 {
                return Err(Problem::Preview);
            }
            edge = edge.max(size.w).max(size.h);
        }
    }
    if edge == 0.0 {
        return Err(Problem::Preview);
    }
    let request = RenderRequest::page(index, (2400.0 / edge).min(8.0));
    let mut natural = [0.0_f32; 2];
    let mut draw = |doc: &Document| {
        if index >= doc.page_count() {
            return Ok(None);
        }
        let bitmap = doc.render(&request, &CancelToken::new()).map_err(|_| Problem::Preview)?;
        if bitmap.truncated || bitmap.provisional {
            return Err(Problem::Preview);
        }
        natural[0] = natural[0].max(bitmap.width as f32);
        natural[1] = natural[1].max(bitmap.height as f32);
        Ok(Some(Pixels::from_rgba(bitmap.width, bitmap.height, bitmap.data)))
    };
    let pictures = [draw(&signed)?, draw(current)?];
    Ok(Outcome::Page(Page { signed, index, natural, pictures }))
}

fn step(s: &mut App, by: isize) {
    let Some(st) = &mut s.signatures.state else { return };
    let Some(p) = &st.preview else { return };
    let n = p.signed.page_count().max(st.doc.page_count());
    let Some(page) = p.index.checked_add_signed(by).filter(|&i| i < n) else {
        return;
    };
    let signed = p.signed.clone();
    let current = st.doc.clone();
    st.work(move || render(signed, &current, page));
}

fn pane(s: &App, page: &Page, side: usize, k: &Kit, reduced_motion: bool, size: [f32; 2]) -> El {
    let (key, label) = if side == 0 { ("signature-signed", t::signature_version()) } else { ("signature-current", t::sig_panel_current()) };
    let label_h = k.ty.ui_medium.line_px();
    let preview_size = [size[0], (size[1] - label_h).max(0.0)];
    let pane = col()
        .key(key)
        .w(size[0])
        .h(size[1])
        .min_w(0.0)
        .min_h(0.0)
        .child(text(label).font(k.ty.ui_medium).color(k.c.text_base).w_full().h(label_h).align(rune::Align::Center).truncate());
    let content = if let Some(pixels) = &page.pictures[side] {
        let (w, h) = pixels.size();
        let sheet = el()
            .pixels(pixels)
            .fill(Color::WHITE)
            .w_frac(w as f32 / page.natural[0])
            .h_frac(h as f32 / page.natural[1])
            .role("img")
            .label(label);
        // Two equal viewports, one shared transform. Both use the same explicit pane size,
        // so they fit alike on the first frame and stay in step through zoom and pan.
        Preview::pane(|s: &mut App| &mut s.signatures.zoom, page.natural, el().child(sheet))
            .key(format!("{key}-page"))
            .label(label)
            .padding(14.0)
            .build(&s.signatures.zoom, k, preview_size, reduced_motion)
    } else {
        col()
            .w_full()
            .h_full()
            .center()
            .padding(12.0)
            .child(text(t::sig_panel_missing()).font(k.ty.ui).color(k.c.text_muted).wrap().align(rune::Align::Center))
    };
    pane.child(el().grow(1.0).min_h(0.0).w_full().child(content))
}

pub(super) fn dialog(s: &App, page: &Page, layer: &mut Vec<El>, window: [f32; 2], insets: rune::ChromeInsets, reduced_motion: bool) {
    let Some(st) = &s.signatures.state else { return };
    let k = chrome::kit(true);
    let n = page.signed.page_count().max(st.doc.page_count());
    let position = t::mobile_page_of_count(page.index + 1, n);
    let title = format!("{} · {position}", t::sig_panel_compare());
    let window = window.map(|v| if v.is_finite() { v.max(0.0) } else { 0.0 });
    let body = [(window[0] - 2.0 * PREVIEW_PAD).max(0.0), (window[1] - 2.0 * PREVIEW_BAND).max(0.0)];
    let pane_w = ((body[0] - 1.0) / 2.0).max(0.0);
    let pane_size = [pane_w, body[1]];
    let panes = row()
        .key("signature-split")
        .w(body[0])
        .h(body[1])
        .child(pane(s, page, 0, k, reduced_motion, pane_size))
        .child(el().w(1.0).h_full().fill(k.c.border_muted))
        .child(pane(s, page, 1, k, reduced_motion, pane_size));
    let rtl = reader_i18n::Language::current().rtl();
    let preview = PreviewFrame::new(panes)
        .zoom(
            t::zoom_percent(s.signatures.zoom.level()),
            |s: &mut App, tx| s.signatures.zoom.zoom_out(tx),
            |s, tx| s.signatures.zoom.fit(tx),
            |s, tx| s.signatures.zoom.zoom_in(tx),
        )
        .label(title.clone())
        .focus_return("signature-view-version")
        .on_close(|s, _| back(s))
        .on_key(move |s, event, tx| {
            let by = match event.key {
                Key::Escape if s.signatures.zoom.owns_escape() => {
                    s.signatures.zoom.fit(tx);
                    return true;
                }
                Key::Left if rtl => 1,
                Key::Right if rtl => -1,
                Key::Left | Key::PageUp => -1,
                Key::Right | Key::PageDown => 1,
                _ => return false,
            };
            step(s, by);
            true
        })
        .icons(&ic::MINUS, &ic::PLUS)
        .labels(t::zoom_out(), t::image_fit(), t::zoom_in(), t::back())
        .build(k);
    let mut top = row()
        .key("signature-version-tools")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .pl(16.0f32.max(insets.leading + 8.0))
        .pr(16.0f32.max(insets.trailing + 8.0))
        .py(10.0)
        .gap(8.0)
        .center_y()
        .child(Button::new(t::back()).variant(ButtonVariant::Ghost).on_press(back).build(k).key("signature-back"))
        .child(text(title).font(k.ty.ui_medium.features(chrome::TNUM)).color(k.c.text_base).truncate().min_w(0.0).shrink().grow(1.0));
    if st.job.is_some() {
        top = top.child(Spinner::new().size(14.0).color(chrome::progress(k, k.c.text_muted)).build(k));
    }
    let button = |by, after, label: &'static str| {
        let glyph = if rtl == after { &ic::CHEVRON_LEFT } else { &ic::CHEVRON_RIGHT };
        IconButton::new(glyph).variant(IconButtonVariant::Ghost).label(label).help(label).on_press(move |s: &mut App| step(s, by)).build(k)
    };
    if page.index > 0 {
        top = top.child(button(-1, false, t::previous_page()).key("signature-previous"));
    }
    if page.index + 1 < n {
        top = top.child(button(1, true, t::next_page()).key("signature-next"));
    }
    let mut preview = preview.child(top);
    if st.problem.is_some() {
        preview =
            preview.child(
                chrome::inline_error("signature-page-error", t::signature_preview_failed().to_owned(), k)
                    .fill(k.c.layer_01)
                    .padding(8.0)
                    .pin(Some(16.0), Some(48.0), Some(16.0), None),
            );
    }
    layer.push(el().key("signature-version").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).fill(k.c.layer_01).child(preview));
}
