//! Stamps (the Stamp tool beside Sign): eight standard ones (Approved, Rejected, Draft, Final,
//! Confidential, Received, Reviewed, For comment) in the app's language, carrying the person's
//! name (Settings ▸ General ▸ Stamps) and the date; and their own, words with fields or an image
//! such as a company seal, kept in a library on this computer (reader-ops' edit/stamps.rs: a
//! folder of the app's data, exported to and imported from one file). A stamp goes on a page as
//! a /Stamp annotation: moved and resized as any stamp (sign.rs), turned by its round handle
//! (every 15°; Shift: freely) or R, faded (Opacity…), kept again (Save to my stamps), or repeated
//! on every other page where it is on its own (Repeat on all pages). Each is one edit, undone like
//! the others. The library also leads to Edit ▸ Stamp… (Apply to all pages…), which writes words
//! into the pages.

use super::markup::{self, Tool};
use crate::app::App;
use crate::own_menu::{At, Item, Rows};
use reader_i18n::t;
use reader_ops::edit::annots;
use reader_ops::edit::stamps::{self as engine, Border, Design, Fill, Library, Look, Placed, Standard};
use reader_ops::edit::{Op, OpResult};
use reader_ops::pdf::Ref;
use rune::shape::Shape as Drawn;
use reader_core::Point;
use rune::{Cursor, Drag, El, FileDialogOptions, Icon, Key, KeyEvent, LineCap, Phase, Pixels, TextEdit, Tx, canvas, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, Kit, Placement, Popover, ScrollBar, SegmentedControl, Slider, TextArea, TextInput};
use rune_theme_opencode::icons as ic;
use rune::time::Instant;
use std::time::Duration;

/// A stamp's impression, tilted: the Stamp tool (Edit ▸ Stamp…'s rubber stamp writes text into
/// the page).
pub static ICON: Icon = Icon { name: "markup-stamp", view: 16.0, body: r#"<g transform="matrix(0.978 -0.208 0.208 0.978 -1.488 1.84)"><path d="M4 4.5H12C12.8 4.5 13.5 5.2 13.5 6V10C13.5 10.8 12.8 11.5 12 11.5H4C3.2 11.5 2.5 10.8 2.5 10V6C2.5 5.2 3.2 4.5 4 4.5Z" fill="none" stroke="currentColor" stroke-linejoin="round"/><path d="M5 8H11" fill="none" stroke="currentColor" stroke-linecap="square"/></g>"# };

/// A library cell, and the picture in it, in points.
const CELL: [f32; 2] = [132.0, 46.0];
const PICTURE: f32 = 30.0;
/// The widest a stamp goes down (its own size when narrower), in points: words, and an image.
const MAX_W: f64 = 200.0;
const MAX_IMAGE_W: f64 = 140.0;
/// The turn handle: how far below the frame (clear of the strip above it), and its radius, in
/// view points.
const STEM: f32 = 22.0;
const KNOB: f32 = 6.0;
/// Turning snaps to this many degrees (Shift: not at all).
const SNAP: f64 = 15.0;
/// How long "Saved to your stamps" shows.
const SAID: Duration = Duration::from_millis(2500);
/// A colour words of one's own come in, and its name.
type Ink = ([f32; 3], fn() -> &'static str);
const COLORS: [Ink; 5] = [(engine::GREEN, t::colour_green), (engine::RED, t::colour_red), (engine::BLUE, t::colour_blue), ([0.48, 0.25, 0.65], t::colour_purple), (engine::DARK, t::colour_black)];
/// The New Stamp dialog's width inside its margins.
const BODY_W: f32 = 400.0;

/// Pixels and their size in points.
type Thumb = (Pixels, f32, f32);

/// A stamp in the library: a standard one, or one of the person's own (its id).
#[derive(Clone, Debug, PartialEq)]
pub enum Which {
    Standard(Standard),
    Mine(String),
}

struct Cell {
    which: Which,
    label: String,
    thumb: Option<Thumb>,
}

/// The New Stamp dialog.
pub struct Create {
    /// 0 text, 1 image.
    mode: usize,
    color: usize,
    border: Border,
    /// The image as read (a file's bytes or the clipboard's PNG) and its name.
    source: Option<(Vec<u8>, String)>,
    paper_out: bool,
    opacity: f32,
    /// The image's design, made from `source`.
    image: Option<Design>,
    preview: Option<Thumb>,
    error: Option<String>,
}

impl Default for Create {
    fn default() -> Self {
        Create { mode: 0, color: 0, border: Border::Box, source: None, paper_out: true, opacity: 1.0, image: None, preview: None, error: None }
    }
}

/// The round handle held: the stamp turning about its centre.
#[derive(Clone, Copy)]
struct Turn {
    page: usize,
    annot: Ref,
    center: [f64; 2],
    /// Its box before it's turned, in page space.
    size: [f64; 2],
    start: f64,
    /// The pointer's angle about the centre as it went down.
    from: f64,
    angle: f64,
}

#[derive(Default)]
pub struct State {
    /// The library, read on first use.
    lib: Option<Library>,
    /// Store generation when `lib` was last loaded (refreshes when browser IndexedDB arrives).
    loaded_gen: u64,
    /// The popover's cells, standard then the person's own, and what they were drawn for (the
    /// language, the day, the name): drawn again when that changes.
    cells: Option<(Vec<Cell>, String)>,
    pub menu_open: bool,
    /// The stamp the next click on a page (or Return) puts down.
    pub placing: Option<Which>,
    pub create: Option<Create>,
    pub words: TextEdit,
    pub label: TextEdit,
    /// Settings' name, as typed.
    pub name: TextEdit,
    turn: Option<Turn>,
    /// Shift is held (viewer.rs sets it as the pointer goes): turning doesn't snap.
    pub free: bool,
    opacity_open: bool,
    /// The opacity the slider shows while it's dragged.
    opacity: Option<f32>,
    said: Option<(String, Instant)>,
    /// What Export or Import last did, under Settings' row.
    file_note: Option<String>,
}

// ---- The library ----

/// Refreshes the loaded library when asynchronous browser storage finishes preloading.
pub fn sync_store(s: &mut App) {
    let rev = crate::store::blobs_generation();
    if s.edit.sp.lib.is_some() && s.edit.sp.loaded_gen != rev {
        let prev_name = s.edit.sp.lib.as_ref().map(|l| l.name.clone()).unwrap_or_default();
        if let Some(l) = crate::store::stamps_open(s.dirs.as_ref()) {
            if s.edit.sp.name.text == prev_name {
                s.edit.sp.name = TextEdit::new(&l.name);
            }
            s.edit.sp.lib = Some(l);
            s.edit.sp.loaded_gen = rev;
            s.edit.sp.cells = None;
            if s.edit.sp.menu_open {
                refresh_cells(s);
            }
        }
    }
}

fn lib(s: &mut App) -> Option<&mut Library> {
    let rev = crate::store::blobs_generation();
    if s.edit.sp.lib.is_none() || s.edit.sp.loaded_gen != rev {
        let prev_name = s.edit.sp.lib.as_ref().map(|l| l.name.clone());
        let l = crate::store::stamps_open(s.dirs.as_ref())?;
        if prev_name.as_deref().is_none_or(|p| s.edit.sp.name.text == p) {
            s.edit.sp.name = TextEdit::new(&l.name);
        }
        s.edit.sp.loaded_gen = rev;
        s.edit.sp.lib = Some(l);
        s.edit.sp.cells = None;
    }
    s.edit.sp.lib.as_mut()
}

/// The name standard stamps carry.
fn name(s: &App) -> String {
    s.edit.sp.lib.as_ref().map(|l| l.name.trim().to_string()).unwrap_or_default()
}

/// A standard stamp's word in the app's language.
fn word(st: Standard) -> &'static str {
    match st {
        Standard::Approved => t::stamp_approved(),
        Standard::Rejected => t::stamp_rejected(),
        Standard::Draft => t::stamp_draft(),
        Standard::Final => t::stamp_final(),
        Standard::Confidential => t::stamp_confidential(),
        Standard::Received => t::stamp_received(),
        Standard::Reviewed => t::stamp_reviewed(),
        Standard::ForComment => t::stamp_for_comment(),
    }
}

/// What a stamp's fields hold placed on page `page` (from 0) of `pages`: the word, the name,
/// today as the language writes it.
fn fill(s: &App, st: Option<Standard>, page: usize, pages: usize) -> Fill {
    Fill { word: st.map(word).unwrap_or_default().to_string(), name: name(s), date: super::document::day_text(&engine::today()), page: page + 1, pages }
}

fn thumb(look: &Look, height: f32, scale: f32) -> Option<Thumb> {
    let (w, h, data) = engine::render(look, (height * scale).round().max(1.0) as u32).ok()?;
    let px = Pixels::new();
    px.set(w, h, data);
    Some((px, w as f32 / scale, h as f32 / scale))
}

/// `t`'s size scaled down (never up) to fit `max`.
fn fit(t: &Thumb, max: [f32; 2]) -> [f32; 2] {
    let k = (max[0] / t.1).min(max[1] / t.2).min(1.0);
    [t.1 * k, t.2 * k]
}

/// The popover's cells, drawn again for a new language, day or name, or a changed library.
fn refresh_cells(s: &mut App) {
    if lib(s).is_none() {
        return;
    }
    // In the browser the words' font arrives after the first page (text_fonts.rs): drawn again
    // once it is in.
    let drawn_for = format!("{}|{}|{}|{}", reader_i18n::Language::current().tag(), engine::today(), name(s), reader_ops::edit::text::bundled_ready());
    if s.edit.sp.cells.as_ref().is_some_and(|c| c.1 == drawn_for) {
        return;
    }
    let scale = s.scale.max(1.0);
    let mut cells: Vec<Cell> = Standard::ALL
        .iter()
        .map(|&st| Cell { which: Which::Standard(st), label: word(st).to_string(), thumb: thumb(&engine::resolve(&Design::Standard(st), &fill(s, Some(st), 0, 1)), PICTURE, scale) })
        .collect();
    let f = fill(s, None, 0, 1);
    for sv in s.edit.sp.lib.as_ref().map(|l| &l.stamps[..]).unwrap_or(&[]) {
        cells.push(Cell { which: Which::Mine(sv.id.clone()), label: sv.label.clone(), thumb: thumb(&engine::resolve(&sv.design, &f), PICTURE, scale) });
    }
    s.edit.sp.cells = Some((cells, drawn_for));
}

fn changed(s: &mut App) {
    s.edit.sp.cells = None;
    refresh_cells(s);
}

fn remove(s: &mut App, id: &str) {
    if let Some(Err(e)) = lib(s).map(|l| l.remove(id)) {
        s.edit.error = Some(t::stamps_cant_keep(e));
    }
    if s.edit.sp.placing == Some(Which::Mine(id.to_string())) {
        s.edit.sp.placing = None;
    }
    changed(s);
}

fn say(s: &mut App, what: String) {
    s.edit.sp.said = Some((what, Instant::now()));
}

// ---- Placing ----

/// `which` waits to be placed: a click on a page, or Return for the middle of the page in view.
/// Focus leaves the library's cell (or the New Stamp dialog) for the pages, which hear Return:
/// given back to the library's ▾ as its popover closed, it took Return, opening the library
/// again, and the stamp never went down.
fn start_placing(s: &mut App, which: Which, tx: &mut Tx) {
    s.edit.sp.menu_open = false;
    super::sign::reset(s);
    s.edit.sp.placing = Some(which);
    s.edit.mk.picked = None;
    tx.blur();
}

/// Stamp `which` as placed on page `page`: its look, filled in.
fn look_for(s: &mut App, which: &Which, page: usize) -> Option<Look> {
    let pages = s.tab().and_then(|t| t.doc.as_ref()).map_or(1, |d| d.page_count());
    match which {
        Which::Standard(st) => Some(engine::resolve(&Design::Standard(*st), &fill(s, Some(*st), page, pages))),
        Which::Mine(id) => {
            let f = fill(s, None, page, pages);
            let sv = lib(s)?.get(id)?;
            Some(engine::resolve(&sv.design, &f).labelled(&sv.label))
        }
    }
}

/// Put the stamp being placed on page `page`, centred on `pt` (kept on the page), and pick it.
fn place(s: &mut App, page: usize, pt: [f64; 2]) {
    let Some(which) = s.edit.sp.placing.take() else { return };
    let Some(size) = s.tab().and_then(|t| t.view.layout.sizes.get(page).copied()) else { return };
    let Some(look) = look_for(s, &which, page) else { return };
    let drawn = match engine::draw(&look) {
        Ok(d) => d.size,
        Err(e) => {
            s.edit.error = Some(e.to_string());
            return;
        }
    };
    let (pw, ph) = (size.w as f64, size.h as f64);
    let aspect = drawn[1] as f64 / (drawn[0] as f64).max(1e-3);
    let most = if matches!(look, Look::Image { .. }) { MAX_IMAGE_W } else { MAX_W };
    let w = (drawn[0] as f64).min(most).min(pw * 0.9).min(ph * 0.9 / aspect);
    let h = w * aspect;
    let cx = pt[0].clamp(w / 2.0, (pw - w / 2.0).max(w / 2.0));
    let cy = pt[1].clamp(h / 2.0, (ph - h / 2.0).max(h / 2.0));
    let (id, date) = annots::stamp();
    if let Some(OpResult::Annot(r)) = super::apply(s, Op::AddStamp { page, center: [cx, cy], width: w, angle: 0.0, look, author: name(s), id, date }) {
        s.edit.mk.tool = Tool::Select;
        s.edit.mk.picked = Some((page, r));
    }
}

/// Return while a stamp waits: in the middle of the page in view.
pub fn place_middle(s: &mut App) {
    let Some(tab) = s.tab() else { return };
    let v = &tab.view;
    let (page, p) = v.layout.to_page(Point::new(v.scroll[0] + s.viewport[0] / 2.0, v.scroll[1] + s.viewport[1] / 2.0));
    place(s, page, [p.x as f64, p.y as f64]);
}

// ---- A placed stamp: turning, moving, fading, keeping ----

/// The picked annotation, if it's a stamp placed here: its page, object, rectangle and state.
fn picked(s: &App) -> Option<(usize, Ref, [f64; 4], Placed)> {
    let (page, r) = s.edit.mk.picked?;
    let ed = s.tab()?.edit.editor.as_ref()?;
    let p = engine::placed(&ed.doc, r)?;
    let rect = annots::list(&ed.doc, page).ok()?.into_iter().find(|a| a.annot == r)?.rect;
    Some((page, r, rect, p))
}

/// The picked annotation is a stamp placed here (R turns it).
pub fn picked_stamp(s: &App) -> bool {
    picked(s).is_some()
}

/// The picked annotation if it's any stamp, signatures among them (the arrows move it).
fn picked_any(s: &App) -> Option<(usize, Ref, [f64; 4])> {
    let (page, r) = s.edit.mk.picked?;
    let ed = s.tab()?.edit.editor.as_ref()?;
    annots::list(&ed.doc, page).ok()?.into_iter().find(|a| a.annot == r && a.subtype == "Stamp").map(|a| (page, r, a.rect))
}

/// A stamp is picked to move (not while the split view's chooser has the arrows).
pub fn picked_movable(s: &App) -> bool {
    !crate::split::choosing(s) && picked_any(s).is_some()
}

fn turn_to(s: &mut App, page: usize, annot: Ref, angle: f64) {
    super::apply(s, Op::TurnStamp { page, annot, angle: angle.rem_euclid(360.0), date: annots::stamp().1 });
}

/// Turn the picked stamp `by` degrees clockwise, to a multiple of 15 (R, Shift+R, Turn 90°).
pub fn turn_by(s: &mut App, by: f64) {
    if let Some((page, annot, _, p)) = picked(s) {
        turn_to(s, page, annot, ((p.angle + by) / SNAP).round() * SNAP);
    }
}

/// Move the picked stamp by `dx`, `dy` points, kept on its page.
pub fn nudge(s: &mut App, dx: f64, dy: f64) {
    let Some((page, annot, r)) = picked_any(s) else { return };
    let Some(size) = s.tab().and_then(|t| t.view.layout.sizes.get(page).copied()) else { return };
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    let x = (r[0] + dx).clamp(0.0, (size.w as f64 - w).max(0.0));
    let y = (r[1] + dy).clamp(0.0, (size.h as f64 - h).max(0.0));
    if (x - r[0]).abs() + (y - r[1]).abs() > 1e-6 {
        super::apply(s, Op::SetAnnotRect { page, annot, rect: [x, y, x + w, y + h], date: annots::stamp().1 });
    }
}

/// Make the picked stamp `k` times as big about its centre, its shape kept, on its page.
pub fn grow(s: &mut App, k: f64) {
    let Some((page, annot, r)) = picked_any(s) else { return };
    let Some(size) = s.tab().and_then(|t| t.view.layout.sizes.get(page).copied()) else { return };
    let (w, h) = (r[2] - r[0], r[3] - r[1]);
    let k = k.max(12.0 / w.min(h).max(1e-3)).min(size.w as f64 / w.max(1e-3)).min(size.h as f64 / h.max(1e-3));
    let (nw, nh) = (w * k, h * k);
    let x = ((r[0] + r[2] - nw) / 2.0).clamp(0.0, (size.w as f64 - nw).max(0.0));
    let y = ((r[1] + r[3] - nh) / 2.0).clamp(0.0, (size.h as f64 - nh).max(0.0));
    if (k - 1.0).abs() > 1e-6 {
        super::apply(s, Op::SetAnnotRect { page, annot, rect: [x, y, x + nw, y + nh], date: annots::stamp().1 });
    }
}

fn set_opacity(s: &mut App, v: f32) {
    if let Some((page, annot, _, p)) = picked(s)
        && (p.opacity - v as f64).abs() > 0.004
    {
        super::apply(s, Op::StampOpacity { page, annot, opacity: (v as f64).clamp(0.05, 1.0), date: annots::stamp().1 });
    }
}

/// Repeat on all pages: the picked stamp, as it is, on every other page at the same place on
/// each (as a share of the page), in one edit; it stays picked.
pub fn repeat_all(s: &mut App) {
    let Some((page, annot, _, _)) = picked(s) else { return };
    let pages = s.tab().and_then(|t| t.doc.as_ref()).map_or(0, |d| d.page_count());
    let others: Vec<usize> = (0..pages).filter(|p| *p != page).collect();
    if others.is_empty() {
        return;
    }
    let (id, date) = annots::stamp();
    super::apply(s, Op::RepeatStamp { page, annot, pages: others, id, date });
}

/// Save to my stamps: the picked stamp kept in the library, to place again.
fn keep(s: &mut App) {
    let Some((_, annot, _, _)) = picked(s) else { return };
    let Some((design, words)) = s.tab().and_then(|t| t.edit.editor.as_ref()).and_then(|ed| Some((engine::design_of_placed(&ed.doc, annot)?, engine::words_of(&ed.doc, annot)))) else { return };
    let label: String = words.split(", ").next().unwrap_or("").chars().take(40).collect();
    match lib(s).map(|l| l.add(&label, design)) {
        Some(Ok(_)) => {
            changed(s);
            say(s, t::stamps_saved().into());
        }
        Some(Err(e)) => s.edit.error = Some(t::stamps_cant_keep(e)),
        None => s.edit.error = Some(t::sign_no_folder().into()),
    }
}

/// The handle below the frame (above it at the foot of a page `page_h` tall), in page space at
/// zoom `z`.
fn handle(r: [f64; 4], z: f32, page_h: f64) -> [f64; 2] {
    let down = r[3] + (STEM / z) as f64;
    [(r[0] + r[2]) / 2.0, if down <= page_h { down } else { r[1] - (STEM / z) as f64 }]
}

/// The box `size` across turned `angle` degrees: the size of what holds it.
fn turned(size: [f64; 2], angle: f64) -> [f64; 2] {
    let (sn, cs) = angle.to_radians().sin_cos();
    [size[0] * cs.abs() + size[1] * sn.abs(), size[0] * sn.abs() + size[1] * cs.abs()]
}

fn zoom(s: &App) -> f32 {
    s.tab().map_or(1.0, |t| t.view.layout.zoom)
}

/// The pointer on the pages: placing a stamp, or the picked one's round handle held to turn it.
/// False leaves it to signatures and markup.
pub fn on_drag(s: &mut App, page: usize, pt: [f64; 2], d: &Drag) -> bool {
    match d.phase {
        Phase::Down => {
            if s.edit.sp.placing.is_some() {
                place(s, page, pt);
                return true;
            }
            if s.edit.mk.tool != Tool::Select {
                return false;
            }
            let z = zoom(s);
            let Some((_, annot, rect, p)) = picked(s).filter(|x| x.0 == page) else { return false };
            let page_h = s.tab().and_then(|t| t.view.layout.sizes.get(page)).map_or(f64::MAX, |sz| sz.h as f64);
            let h = handle(rect, z, page_h);
            if (pt[0] - h[0]).hypot(pt[1] - h[1]) * z as f64 > (KNOB + 5.0) as f64 {
                return false;
            }
            let center = [(rect[0] + rect[2]) / 2.0, (rect[1] + rect[3]) / 2.0];
            let k = (rect[2] - rect[0]) / turned(p.size, p.angle)[0].max(1e-3);
            let from = (pt[1] - center[1]).atan2(pt[0] - center[0]).to_degrees();
            s.edit.sp.turn = Some(Turn { page, annot, center, size: [p.size[0] * k, p.size[1] * k], start: p.angle, from, angle: p.angle });
            true
        }
        Phase::Move => {
            let free = s.edit.sp.free;
            let Some(t) = s.edit.sp.turn.as_mut() else { return false };
            let now = (pt[1] - t.center[1]).atan2(pt[0] - t.center[0]).to_degrees();
            let a = t.start + now - t.from;
            t.angle = if free { a } else { (a / SNAP).round() * SNAP }.rem_euclid(360.0);
            true
        }
        Phase::Up => {
            let Some(t) = s.edit.sp.turn.take() else { return false };
            if !d.cancelled() && (t.angle - t.start).abs() > 1e-6 {
                turn_to(s, t.page, t.annot, t.angle);
            }
            true
        }
    }
}

/// On page `i` at zoom `z`: the picked stamp's turn handle and its name for a screen reader, and
/// while it's turned, its box as it will stand and the angle.
pub fn overlay(s: &App, i: usize, z: f32, k: &Kit, mut e: El) -> El {
    let Some(size) = s.tab().and_then(|t| t.view.layout.sizes.get(i).copied()) else { return e };
    let (w, h) = (size.w * z, size.h * z);
    if let Some(t) = s.edit.sp.turn.filter(|t| t.page == i) {
        let (sn, cs) = t.angle.to_radians().sin_cos();
        let corner = |x: f64, y: f64| [((t.center[0] + x * cs - y * sn) * z as f64) as f32, ((t.center[1] + x * sn + y * cs) * z as f64) as f32];
        let (hw, hh) = (t.size[0] / 2.0, t.size[1] / 2.0);
        let outline = vec![corner(-hw, -hh), corner(hw, -hh), corner(hw, hh), corner(-hw, hh), corner(-hw, -hh)];
        e = e.child(canvas(Drawn::new().stroke(outline, 1.5, k.c.border_focus)).key("stamp-turning").absolute(0.0, 0.0).size(w, h));
        let at = corner(0.0, hh + (STEM / z) as f64);
        let degrees = format!("{}°", (t.angle.round() as i64).rem_euclid(360));
        return e.child(text(degrees).font(k.ty.small).color(k.c.text_base).key("stamp-angle").absolute(at[0] + 10.0, at[1] - 8.0));
    }
    let Some((_, annot, r, _)) = picked(s).filter(|x| x.0 == i) else { return e };
    let words = s.tab().and_then(|t| t.edit.editor.as_ref()).map(|ed| engine::words_of(&ed.doc, annot)).unwrap_or_default().replace(" · ", ", ");
    let [x0, y0, x1, y1] = r.map(|v| v as f32 * z);
    e = e.child(el().key("stamp-picked").absolute(x0, y0).size(x1 - x0, y1 - y0).role("image").label(t::stamps_named(words)));
    // Where its opacity slider opens (`opacity_popover`).
    if s.edit.sp.opacity_open {
        e = e.child(el().key("stamp-opacity-trigger").absolute(x0, y0).size(x1 - x0, y1 - y0));
    }
    if super::sign::grabbing(s) {
        return e;
    }
    let hp = handle(r, z, size.h as f64).map(|v| v as f32 * z);
    let above = hp[1] < y0;
    let paper = crate::chrome::kit(false);
    let stem = Drawn::new().line([hp[0], if above { y0 } else { y1 }], [hp[0], if above { hp[1] + KNOB } else { hp[1] - KNOB }], 1.5, LineCap::Butt, k.c.border_focus);
    e = e.child(canvas(stem).key("stamp-stem").absolute(0.0, 0.0).size(w, h));
    e.child(el().key("stamp-turn-handle").absolute(hp[0] - KNOB, hp[1] - KNOB).size(KNOB * 2.0, KNOB * 2.0).radius(KNOB).fill(paper.c.bg_base).border(1.5, k.c.border_focus).cursor(Cursor::Grab))
}

pub fn cursor(s: &App) -> Option<Cursor> {
    if s.edit.sp.turn.is_some() {
        return Some(Cursor::Grabbing);
    }
    s.edit.sp.placing.as_ref().map(|_| Cursor::Crosshair)
}

/// The library or the opacity slider is open (its Esc is the popover's).
pub fn menu_open(s: &App) -> bool {
    s.edit.sp.menu_open || s.edit.sp.opacity_open
}

/// A stamp waits to be placed (Esc lets go of it: `reset`; Return puts it in the middle).
pub fn placing(s: &App) -> bool {
    s.edit.sp.placing.is_some()
}

/// A stamp's rotation handle is being dragged.
pub(crate) fn turning(s: &App) -> bool {
    s.edit.sp.turn.is_some()
}

/// Drop any active stamp-rotation drag on reload.
#[cfg(feature = "fs")]
pub(super) fn clear_turn(s: &mut App) {
    s.edit.sp.turn = None;
}

/// Another tool armed: nothing waits to be placed.
pub fn reset(s: &mut App) {
    let sp = &mut s.edit.sp;
    (sp.placing, sp.menu_open, sp.turn, sp.opacity_open) = (None, false, None, false);
}

/// What a click on the page does while a stamp waits, or what was just done (the pill over the
/// pages).
pub fn hint(s: &App) -> Option<String> {
    if s.edit.sp.placing.is_some() {
        return Some(t::stamps_click_where().to_string());
    }
    s.edit.sp.said.as_ref().filter(|(_, at)| at.elapsed() < SAID).map(|(w, _)| w.clone())
}

// ---- The placed stamp's menu and strip ----

/// A right-click at `x`, `y` (the pages' own points) on a stamp placed here: picked, and its
/// menu opened at `at`. False when there's none there.
pub fn context_menu(s: &mut App, x: f32, y: f32, at: At) -> bool {
    let Some(tab) = s.tab() else { return false };
    if tab.doc.is_none() || tab.view.layout.is_empty() || tab.view.layout.arrange.grid() {
        return false;
    }
    let (page, p) = tab.view.layout.to_page(Point::new(tab.view.scroll[0] + x, tab.view.scroll[1] + y));
    let pt = [p.x as f64, p.y as f64];
    if tab.edit.editor.is_none() && markup::hit(s, page, pt).is_none() {
        return false;
    }
    if super::editor(s).is_none() {
        return false;
    }
    let Some(ed) = s.tab().and_then(|t| t.edit.editor.as_ref()) else { return false };
    let inside = |r: &[f64; 4]| pt[0] >= r[0] && pt[0] <= r[2] && pt[1] >= r[1] && pt[1] <= r[3];
    let Some(annot) = annots::list(&ed.doc, page).ok().and_then(|l| l.into_iter().rev().find(|a| a.subtype == "Stamp" && inside(&a.rect) && engine::placed(&ed.doc, a.annot).is_some()).map(|a| a.annot)) else {
        return false;
    };
    s.edit.pi.picked = None;
    s.edit.mk.picked = Some((page, annot));
    open_menu_at(s, at);
    true
}

/// The picked stamp's menu: Turn 90°, Opacity…, Save to my stamps, Repeat on all pages, Delete.
pub fn open_menu_at(s: &mut App, at: At) {
    let Some((_, _, _, p)) = picked(s) else { return };
    let pages = s.tab().and_then(|t| t.doc.as_ref()).map_or(1, |d| d.page_count());
    let rows = Rows::new()
        .item(Item::new("turn", t::stamps_turn()).icon(&ic::OUTLINE_ROTATE_CLOCKWISE))
        .item(Item::new("opacity", t::stamps_opacity_menu()).icon(&ic::SLIDERS))
        .item_if(p.keepable, Item::new("keep", t::stamps_save_mine()).icon(&ic::GRID_PLUS))
        .item_if(pages > 1, Item::new("repeat", t::stamps_repeat_all()).icon(&ic::OUTLINE_COPY))
        .group()
        .item(Item::new("delete", t::pages_delete()).icon(&ic::TRASH).shortcut_of("delete-selected").danger())
        .done();
    crate::own_menu::open(s, t::stamps(), rows, at, |s, picked, _tx| match picked {
        "turn" => turn_by(s, 90.0),
        "opacity" => s.edit.sp.opacity_open = true,
        "keep" => keep(s),
        "repeat" => repeat_all(s),
        "delete" => markup::delete_selected(s),
        _ => {}
    });
}

/// The stamp's opacity slider, under the stamp (its menu's Opacity…, which the menu keys and the
/// palette reach too): applied as one edit when let go.
fn opacity_popover(s: &App) -> Popover {
    // Keyed as rune-kit keys a popover's trigger: the stamp itself (`overlay`).
    Popover::new("stamp-opacity").label(t::stamps_opacity()).trigger(el()).open(s.edit.sp.opacity_open).placement(Placement::BottomStart).on_close(|s: &mut App| {
        s.edit.sp.opacity_open = false;
        s.edit.sp.opacity = None;
    })
}

// ---- Stamp's ▾: the library ----

/// Stamp (the toolbar, Edit ▸ Stamp): the library, to pick a stamp from (again: put the one
/// waiting away).
pub fn start(s: &mut App) {
    if s.edit.sp.placing.take().is_some() {
        return;
    }
    markup::set_tool(s, Tool::Select);
    if super::editor(s).is_none() {
        return;
    }
    open_menu(s);
}

fn open_menu(s: &mut App) {
    if s.edit.sp.menu_open {
        s.edit.sp.menu_open = false;
        return;
    }
    s.edit.sg.menu_open = false;
    // The browser's stamps are drawn in a font it fetches: asked for again if it hasn't come.
    #[cfg(target_arch = "wasm32")]
    super::text_fonts::fetch();
    refresh_cells(s);
    s.edit.sp.menu_open = true;
}

fn popover(s: &App, k: &Kit, joined: bool) -> Popover {
    let open = s.edit.sp.menu_open;
    let trigger = crate::tools::arrow_button(k, "stamps-arrow", t::stamps_help(), open, joined, open_menu);
    // Closed for a stamp picked, the New Stamp dialog or Edit ▸ Stamp…, focus doesn't go back to
    // the ▾ (`start_placing`): the pages, or the dialog, have it.
    let back = s.edit.sp.placing.is_none() && s.edit.sp.create.is_none() && s.edit.st.open.is_none();
    Popover::new("stamps-menu").label(t::stamps_library()).trigger(trigger).open(open).placement(Placement::BottomStart).focus_return(back).on_close(|s: &mut App| s.edit.sp.menu_open = false)
}

/// Stamp's ▾ in the toolbar.
pub fn arrow(s: &App, k: &Kit, joined: bool) -> El {
    popover(s, k, joined).build(k, &mut Vec::new())
}

fn paper_box(key: String, k: &Kit) -> El {
    let paper = crate::chrome::kit(false);
    el().key(key).radius(k.radius.md).fill(paper.c.bg_base).border(1.0, k.c.border_base)
}

/// Cell `i` of `count`, two to a row: a click (or Return) places it; the arrows go between
/// cells; Delete forgets one of the person's own.
fn cell(c: &Cell, i: usize, count: usize, k: &Kit) -> El {
    let which = c.which.clone();
    let mine = match &c.which {
        Which::Mine(id) => Some(id.clone()),
        Which::Standard(_) => None,
    };
    let mut b = paper_box(format!("stamps-cell-{i}"), k)
        .role("button")
        .label(c.label.clone())
        .help(t::stamps_place())
        .focusable(true)
        .press_on_return()
        .size(CELL[0], CELL[1])
        .center()
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut App, tx: &mut Tx| start_placing(s, which.clone(), tx))
        .on_key(move |s: &mut App, ev: &KeyEvent, tx: &mut Tx| {
            let to = match ev.key {
                Key::Left => i.checked_sub(1),
                Key::Right => Some(i + 1),
                Key::Up => i.checked_sub(2),
                Key::Down => Some(i + 2),
                Key::Backspace | Key::Delete => {
                    if let Some(id) = &mine {
                        remove(s, id);
                        tx.focus(format!("stamps-cell-{}", i.saturating_sub(1)), true);
                    }
                    return mine.is_some();
                }
                _ => return false,
            };
            if let Some(j) = to.filter(|j| *j < count) {
                tx.focus(format!("stamps-cell-{j}"), true);
            }
            true
        });
    if let Some(t) = &c.thumb {
        let [w, h] = fit(t, [CELL[0] - 12.0, CELL[1] - 10.0]);
        b = b.child(el().size(w, h).pixels(&t.0));
    }
    b
}

fn grid(cells: &[Cell], range: std::ops::Range<usize>, k: &Kit) -> El {
    let mut g = col().gap(6.0);
    let idx: Vec<usize> = range.collect();
    for pair in idx.chunks(2) {
        let mut r = row().gap(6.0);
        for &i in pair {
            r = r.child(cell(&cells[i], i, cells.len(), k));
        }
        g = g.child(r);
    }
    g
}

fn menu(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let cells = s.edit.sp.cells.as_ref().map_or(&[][..], |c| &c.0[..]);
    let standard = Standard::ALL.len().min(cells.len());
    let heading = |w: &str| text(w.to_string()).font(k.ty.small).color(k.c.text_muted);
    let mut list = col().gap(8.0).w(CELL[0] * 2.0 + 6.0).child(heading(t::stamps_standard())).child(grid(cells, 0..standard, k));
    if cells.len() > standard {
        list = list.child(heading(t::stamps_mine())).child(grid(cells, standard..cells.len(), k));
    }
    let list = col().max_h(460.0).scroll(rune::ScrollSpec::default()).child(list).scroll_bar(k);
    let new = Button::new(t::stamps_new()).variant(ButtonVariant::Ghost).icon(&ic::PLUS).on_press(open_create).build(k).key("stamps-new");
    // Words on every page: Edit ▸ Stamp…, where people who look for it here miss it.
    let all = Button::new(t::stamps_apply_all()).variant(ButtonVariant::Ghost).icon(&crate::tools::STAMP).on_press(apply_all).build(k).key("stamps-apply-all");
    let _ = popover(s, k, crate::tools::joined_pill(s, k, "stamps")).padding(10.0).child(col().gap(8.0).child(list).child(row().gap(4.0).flex_wrap().child(new).child(all))).build(k, layer);
}

/// Apply to all pages…: the library closed, Edit ▸ Stamp… open.
fn apply_all(s: &mut App, tx: &mut Tx) {
    s.edit.sp.menu_open = false;
    s.edit.sp.placing = None;
    super::stamps::open(s, super::stamps::Kind::Stamp, tx);
}

// ---- The New Stamp dialog ----

fn open_create(s: &mut App) {
    s.edit.sp.menu_open = false;
    s.edit.sp.placing = None;
    s.edit.sp.create = Some(Create::default());
    s.edit.sp.words = TextEdit::new("");
    s.edit.sp.label = TextEdit::new("");
}

/// The dialog's stamp as it stands, if there's one yet.
fn current(s: &App) -> Option<Design> {
    let c = s.edit.sp.create.as_ref()?;
    match c.mode {
        0 => {
            let w = s.edit.sp.words.text.trim();
            (!w.is_empty()).then(|| Design::Words { text: w.to_string(), color: COLORS[c.color % COLORS.len()].0, border: c.border })
        }
        _ => c.image.clone(),
    }
}

fn refresh_preview(s: &mut App) {
    let scale = s.scale.max(1.0);
    let f = fill(s, None, 0, 1);
    let preview = current(s).and_then(|d| thumb(&engine::resolve(&d, &f), 56.0, scale));
    if let Some(c) = s.edit.sp.create.as_mut() {
        c.preview = preview;
    }
}

fn set_error(s: &mut App, e: String) {
    if let Some(c) = s.edit.sp.create.as_mut() {
        c.error = Some(e);
    }
}

/// Date, Name or Page put at the end of the words, filled in when placed.
fn add_field(s: &mut App, field: &str) {
    let w = &s.edit.sp.words.text;
    let gap = if w.is_empty() || w.ends_with([' ', '\n']) { "" } else { " " };
    let text = format!("{w}{gap}{{{field}}}");
    s.edit.sp.words = TextEdit::new(&text);
    refresh_preview(s);
}

fn use_image(s: &mut App, bytes: Vec<u8>, name: String) {
    if let Some(c) = s.edit.sp.create.as_mut() {
        c.source = Some((bytes, name));
    }
    remake_image(s);
}

/// The image's design made again from what was read (the background taken out or kept).
fn remake_image(s: &mut App) {
    let Some(c) = s.edit.sp.create.as_mut() else { return };
    let Some((bytes, name)) = &c.source else { return };
    match engine::image_design(name, bytes, c.paper_out, c.opacity) {
        Ok(d) => {
            (c.image, c.error) = (Some(d), None);
            let stem = std::path::Path::new(name).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if s.edit.sp.label.text.trim().is_empty() && name != "clipboard.png" {
                s.edit.sp.label = TextEdit::new(&stem);
            }
        }
        Err(e) => (c.image, c.error) = (None, Some(t::stamps_cant_use(name.clone(), e))),
    }
    refresh_preview(s);
}

fn set_new_opacity(s: &mut App, v: f32) {
    if let Some(c) = s.edit.sp.create.as_mut() {
        c.opacity = v;
        if let Some(Design::Image { opacity, .. }) = c.image.as_mut() {
            *opacity = v;
        }
    }
    refresh_preview(s);
}

fn choose_file(_s: &mut App, tx: &mut Tx) {
    let options = FileDialogOptions { title: t::stamps_choose_title().into(), ..Default::default() }.filter(t::images_filter(), &["png", "jpg", "jpeg", "pdf"]);
    crate::files::ask_open(tx, options, |s: &mut App, paths, _tx| {
        let Some(path) = paths.first() else { return };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = crate::files::read(path);
        crate::files::release(path);
        match bytes {
            Ok(b) => use_image(s, b, name),
            Err(e) => set_error(s, t::stamps_cant_use(name, e)),
        }
    });
}

/// Paste: an image copied, or an image file copied in the Finder or Explorer.
fn paste(_s: &mut App, tx: &mut Tx) {
    tx.read_clipboard(|s: &mut App, content, _tx| {
        if let Some(img) = content.image() {
            return use_image(s, img.png().to_vec(), "clipboard.png".into());
        }
        let file = content.files().iter().find(|p| {
            let is_img = p.extension().is_some_and(|x| ["png", "jpg", "jpeg"].contains(&x.to_string_lossy().to_lowercase().as_str()));
            #[cfg(feature = "fs")]
            let is_pdf = crate::files::is_pdf_file(p);
            #[cfg(not(feature = "fs"))]
            let is_pdf = crate::files::has_pdf_extension(&p.to_string_lossy());
            is_img || is_pdf
        }).cloned();
        match file.map(|p| (std::fs::read(&p), p)) {
            Some((Ok(b), p)) => use_image(s, b, p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            Some((Err(e), p)) => set_error(s, t::stamps_cant_use(p.display().to_string(), e)),
            None => set_error(s, t::stamps_no_image().into()),
        }
    });
}

/// Keep the dialog's stamp in the library, and have it wait to be placed.
fn save(s: &mut App, tx: &mut Tx) {
    let Some(mode) = s.edit.sp.create.as_ref().map(|c| c.mode) else { return };
    let Some(design) = current(s) else {
        set_error(s, if mode == 0 { t::stamps_need_words() } else { t::stamps_need_image() }.into());
        return;
    };
    let mut label = s.edit.sp.label.text.trim().to_string();
    // An image with no name (pasted) is called "Image" in the app's language, as screen readers say it.
    if label.is_empty() && mode == 1 {
        label = t::stamps_image().to_string();
    }
    let added = match lib(s) {
        Some(l) => l.add(&label, design).map_err(t::stamps_cant_keep),
        None => Err(t::sign_no_folder().to_string()),
    };
    match added {
        Ok(id) => {
            s.edit.sp.create = None;
            changed(s);
            start_placing(s, Which::Mine(id), tx);
        }
        Err(e) => set_error(s, e),
    }
}

/// A small heading over a control.
fn labelled(k: &Kit, label: &str, control: El) -> El {
    col().gap(4.0).child(text(label.to_string()).font(k.ty.small).color(k.c.text_muted)).child(control)
}

/// Opacity's slider, `w` wide, its value beside its heading.
fn opacity_slider(key: &str, v: f32, w: f32, k: &Kit, set: impl Fn(&mut App, f32, bool) + 'static) -> El {
    let shown = t::zoom_percent(format_args!("{:.0}", v * 100.0));
    let head = row().w(w).justify_between().child(text(t::stamps_opacity()).font(k.ty.small).color(k.c.text_muted)).child(text(shown.clone()).font(k.ty.small).color(k.c.text_muted).dir(rune::Direction::Auto));
    let s = Slider::new(key, v).range(0.05..=1.0).step(0.05).label(t::stamps_opacity()).hide_label().value_text(shown).width(w).on_change(set);
    col().gap(4.0).child(head).child(s.build(k))
}

fn create_dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(c) = &s.edit.sp.create else { return };
    let modes = SegmentedControl::new(&[t::stamps_text(), t::stamps_image()], Some(c.mode)).width(Some(BODY_W)).label(t::stamps_from()).on_pick(|s: &mut App, i, tx: &mut Tx| {
        if let Some(c) = s.edit.sp.create.as_mut() {
            (c.mode, c.error) = (i, None);
        }
        refresh_preview(s);
        if i == 0 {
            tx.focus_when_shown("stamps-words", false);
        }
    });
    let mut body = col().w_full().px(16.0).gap(12.0).child(modes.build(k).key("stamps-mode"));
    if c.mode == 0 {
        let words = TextArea::new(&s.edit.sp.words).label(t::stamps_words()).placeholder(t::stamps_words_empty()).width(None).auto_grow(2, 4).on_edit(|s: &mut App| &mut s.edit.sp.words).on_change(|s: &mut App, _tx: &mut Tx| refresh_preview(s));
        body = body.child(labelled(k, t::stamps_words(), words.build(k).key("stamps-words")));
        let field = |key: &'static str, label: &'static str, f: &'static str| Button::new(label).variant(ButtonVariant::Outline).control_size(ControlSize::Small).on_press(move |s: &mut App| add_field(s, f)).build(k).key(key);
        body = body.child(
            row()
                .gap(6.0)
                .center_y()
                .child(text(t::stamps_add()).font(k.ty.small).color(k.c.text_muted))
                .child(field("stamps-add-date", t::stamps_field_date(), "date"))
                .child(field("stamps-add-name", t::stamps_field_name(), "name"))
                .child(field("stamps-add-page", t::stamps_field_page(), "page")),
        );
        let mut swatches = row().gap(6.0).center_y().role("radiogroup").label(t::colour());
        for (i, (rgb, name)) in COLORS.iter().enumerate() {
            let on = i == c.color;
            // The stamp's sRGB, as the theme's colours hold it: linear.
            let lin = rgb.map(rune::color::srgb_decode);
            let color = rune::Color { r: lin[0], g: lin[1], b: lin[2], a: 1.0 };
            let swatch = el()
                .key(format!("stamps-colour-{i}"))
                .size(22.0, 22.0)
                .radius(11.0)
                .fill(color)
                .border(if on { 2.0 } else { 1.0 }, if on { k.c.border_focus } else { k.c.border_base })
                .role("radio")
                .label(name())
                .checked(on)
                .focusable(true)
                .press_on_return()
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut App| {
                    if let Some(c) = s.edit.sp.create.as_mut() {
                        c.color = i;
                    }
                    refresh_preview(s);
                });
            swatches = swatches.child(swatch);
        }
        let borders = [Border::None, Border::Box, Border::Double];
        let at = borders.iter().position(|b| *b == c.border);
        let border = SegmentedControl::new(&[t::stamps_border_none(), t::stamps_border_box(), t::stamps_border_double()], at).label(t::stamps_border()).on_pick(move |s: &mut App, i, _tx: &mut Tx| {
            if let Some(c) = s.edit.sp.create.as_mut() {
                c.border = borders[i.min(2)];
            }
            refresh_preview(s);
        });
        body = body.child(row().w_full().justify_between().child(labelled(k, t::colour(), swatches)).child(labelled(k, t::stamps_border(), border.build(k).key("stamps-border"))));
    } else {
        let buttons = row()
            .gap(8.0)
            .child(Button::new(t::stamps_choose_file()).variant(ButtonVariant::Outline).icon(&ic::FOLDER).on_press(choose_file).build(k).key("stamps-choose"))
            .child(Button::new(t::paste()).variant(ButtonVariant::Ghost).on_press(paste).build(k).key("stamps-paste"));
        let background = SegmentedControl::new(&[t::stamps_background_remove(), t::stamps_background_keep()], Some(if c.paper_out { 0 } else { 1 })).label(t::stamps_background()).on_pick(|s: &mut App, i, _tx: &mut Tx| {
            if let Some(c) = s.edit.sp.create.as_mut() {
                c.paper_out = i == 0;
            }
            remake_image(s);
        });
        let opacity = opacity_slider("stamps-new-opacity", c.opacity, 170.0, k, |s: &mut App, v, _done| set_new_opacity(s, v));
        body = body.child(buttons).child(row().w_full().justify_between().child(labelled(k, t::stamps_background(), background.build(k).key("stamps-background"))).child(opacity));
    }
    let mut preview = paper_box("stamps-preview".into(), k).w_full().h(84.0).center();
    preview = match &c.preview {
        Some(p) => {
            let [w, h] = fit(p, [BODY_W - 24.0, 72.0]);
            preview.child(el().size(w, h).pixels(&p.0))
        }
        None => preview.child(text(if c.mode == 0 { t::stamps_words_empty() } else { t::stamps_image_empty() }).font(k.ty.small).color(k.c.text_muted)),
    };
    body = body.child(preview);
    let first = s.edit.sp.words.text.lines().next().unwrap_or("").to_string();
    let label = TextInput::new(&s.edit.sp.label).label(t::stamps_name()).placeholder(if c.mode == 0 && !first.is_empty() { first } else { t::stamps_name().to_string() }).width(None).on_edit(|s: &mut App| &mut s.edit.sp.label).on_submit(save);
    body = body.child(labelled(k, t::stamps_name(), label.build(k).key("stamps-label")));
    if let Some(e) = &c.error {
        body = body.child(crate::chrome::inline_error("stamps-error", e.clone(), k).w_full());
    }
    let foot = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .center_y()
        .child(text(t::sign_kept_here()).font(k.ty.small).color(k.c.text_muted).wrap().grow(1.0).min_w(0.0))
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(|s: &mut App| s.edit.sp.create = None).build(k).key("stamps-cancel"))
        // Return saves it from anywhere in the dialog but the words, where it starts a new line.
        .child(Button::new(t::stamps_save()).variant(ButtonVariant::Submit).shortcut("↩").on_press(save).build(k).key("stamps-save").default_button());
    Dialog::new("new-stamp", t::stamps_new_title()).close_button(false).description(t::stamps_new_about()).width(BODY_W + 32.0).fit().open(true).on_close(|s: &mut App| s.edit.sp.create = None).child(body).child(foot).build(k, layer);
}

/// The library, the opacity slider and the New Stamp dialog, in the window's layer.
pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>) {
    if s.edit.sp.menu_open {
        menu(s, k, layer);
    }
    if s.edit.sp.opacity_open
        && let Some((_, _, _, p)) = picked(s)
    {
        let v = s.edit.sp.opacity.unwrap_or(p.opacity as f32);
        let slider = opacity_slider("stamp-opacity-slider", v, 200.0, k, |s: &mut App, v, done| {
            if done {
                s.edit.sp.opacity = None;
                set_opacity(s, v);
            } else {
                s.edit.sp.opacity = Some(v);
            }
        });
        let _ = opacity_popover(s).padding(12.0).child(slider).build(k, layer);
    }
    create_dialog(s, k, layer);
}

/// A dialog is open (Esc closes it).
pub fn dialog_open(s: &App) -> bool {
    s.edit.sp.create.is_some()
}

// ---- Settings ▸ General ▸ Stamps ----

/// Settings opened: the library read, for its name.
pub fn settings_opened(s: &mut App) {
    lib(s);
}

fn set_name(s: &mut App) {
    let n = s.edit.sp.name.text.trim().to_string();
    if let Some(Err(e)) = lib(s).map(|l| l.set_name(&n)) {
        s.edit.sp.file_note = Some(t::stamps_cant_file(e));
    }
    s.edit.sp.cells = None;
}

fn export(_: &mut App, tx: &mut Tx) {
    let options = FileDialogOptions { title: t::stamps_export_title().into(), file_name: Some(format!("{}.json", t::stamps_file())), ..Default::default() }.filter(t::stamps_file_filter(), &["json"]);
    crate::files::ask_save(tx, options, |s: &mut App, to, _tx| {
        let done = lib(s).map(|l| l.export_bytes().map_err(|e| e.to_string()).and_then(|b| crate::files::write(&to, &b).map_err(|e| format!("couldn't write the stamps: {e}"))));
        s.edit.sp.file_note = Some(match done {
            Some(Ok(())) => t::stamps_exported(crate::files::file_name(&to)),
            Some(Err(e)) => t::stamps_cant_file(e),
            None => t::sign_no_folder().into(),
        });
    });
}

fn import(_: &mut App, tx: &mut Tx) {
    let options = FileDialogOptions { title: t::stamps_import_title().into(), ..Default::default() }.filter(t::stamps_file_filter(), &["json"]);
    crate::files::ask_open(tx, options, |s: &mut App, paths, _tx| {
        let Some(from) = paths.first() else { return };
        let read = crate::files::read(from).map_err(|e| format!("couldn't read the stamps: {e}"));
        crate::files::release(from);
        let done = lib(s).map(|l| read.and_then(|b| l.import_bytes(&b).map_err(|e| e.to_string())));
        s.edit.sp.file_note = Some(match done {
            Some(Ok(n)) => t::stamps_imported(n as u64),
            Some(Err(e)) => t::stamps_cant_file(e),
            None => t::sign_no_folder().into(),
        });
        s.edit.sp.cells = None;
    });
}

/// The Stamps section: the name standard stamps carry, and the library to and from one file.
pub fn settings(s: &App, k: &Kit) -> El {
    use crate::settings::{section, setting};
    let name = TextInput::new(&s.edit.sp.name).label(t::stamps_your_name()).placeholder(t::sign_your_name()).width(Some(220.0)).on_edit(|s: &mut App| &mut s.edit.sp.name).on_change(|s: &mut App, _tx: &mut Tx| set_name(s));
    let files = row()
        .gap(8.0)
        .child(Button::new(t::stamps_export()).variant(ButtonVariant::Neutral).on_press(export).build(k).key("stamps-export"))
        .child(Button::new(t::stamps_import()).variant(ButtonVariant::Neutral).on_press(import).build(k).key("stamps-import"));
    let about = s.edit.sp.file_note.as_deref().unwrap_or(t::stamps_file_about());
    section(k, "stamps", Some(t::stamps_settings()), vec![
        setting(k, "stamps-name", t::stamps_your_name(), Some(t::stamps_your_name_about()), Some(name.build(k).key("stamps-name-input"))),
        setting(k, "stamps-file", t::stamps_file(), Some(about), Some(files)),
    ])
}
