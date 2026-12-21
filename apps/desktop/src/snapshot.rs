//! Take a snapshot: drag a box on a page, then copy the region as a PNG image or save it.
//!
//! The mode is a box like Crop's (a new box, the box moved, its edges and corners pulled) with
//! eight handles, the page around it dimmed and its output pixel size at the chosen scale. The
//! bar floats at the top of the pages; Copy and Save render the region synchronously at the
//! picked scale (72, 144 or 288 dpi, 2× by default) so the browser clipboard gets the image inside
//! the user gesture.

use crate::app::App;
use crate::chrome::{self, Countdown};
use reader_core::{CancelToken, Point};
use reader_export::images::{PageImageFormat, render_page_image};
use reader_i18n::t;
use rune::{Color, Cursor, Drag, El, FileDialogOptions, Phase, Tx, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit, SegmentedControl, SegmentedMetrics};
use rune_theme_opencode::icons as ic;
use std::cell::RefCell;
use std::time::Duration;
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
use rune::time::Instant;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
use rune::time::Instant;

/// The capture scales and their short labels: 1× (72 dpi), 2× (144 dpi), 4× (288 dpi).
pub const SCALES: [(f32, &str); 3] = [(1.0, "1×"), (2.0, "2×"), (4.0, "4×")];
/// The default scale index: 2×, 144 dpi.
const DEFAULT_SCALE: usize = 1;
/// How near a handle or edge a press must land, in screen points.
const GRAB: f64 = 7.0;
/// The smallest box, in page points.
const MIN: f64 = 4.0;
/// How long a copied or saved confirmation stays, unless the pointer rests on it.
const SHOWN: Duration = Duration::from_secs(3);
/// The unit suffix of the output size badge (a unit, not a translatable word).
const PIXELS: &str = "px";

thread_local! {
    /// The running countdown of the confirmation hint. Kept outside `State` so its `Tween`
    /// survives frames and hover can pause it.
    static HINT: RefCell<Option<(Instant, Countdown)>> = const { RefCell::new(None) };
}

/// What a press on the box took hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    /// A new box from this point.
    New([f64; 2]),
    /// The whole box, from where the press was.
    Move([f64; 2], [f64; 4]),
    /// Edges: left, top, right, bottom (which move), and the box as it was.
    Edges([bool; 4], [f64; 4]),
}

impl Grab {
    fn word(self) -> &'static str {
        match self {
            Grab::New(_) => "new",
            Grab::Move(..) => "move",
            Grab::Edges(..) => "edges",
        }
    }
}

pub struct State {
    pub on: bool,
    /// The page the box is on, and the box (page space: points from the page's top-left).
    pub page: usize,
    pub rect: Option<[f64; 4]>,
    grab: Option<Grab>,
    pub scale_idx: usize,
    pub error: Option<String>,
    pub copy_failed: bool,
    pub hint: Option<(String, Instant)>,
}

impl Default for State {
    fn default() -> Self {
        State {
            on: false,
            page: 0,
            rect: None,
            grab: None,
            scale_idx: DEFAULT_SCALE,
            error: None,
            copy_failed: false,
            hint: None,
        }
    }
}

/// Whether the snapshot mode is on.
pub fn active(s: &App) -> bool {
    s.snapshot.on
}

/// Take snapshot: leaves crop mode, puts markup's tool down and opens the mode with no box.
pub fn open(s: &mut App) {
    if s.edit.cr.on {
        crate::edit::crop::close(s);
    }
    crate::edit::markup::set_tool(s, crate::edit::markup::Tool::Select);
    let sn = &mut s.snapshot;
    sn.on = true;
    sn.rect = None;
    sn.grab = None;
    sn.error = None;
    sn.copy_failed = false;
}

/// Leave the mode without copying or saving.
pub fn close(s: &mut App) {
    let sn = &mut s.snapshot;
    sn.on = false;
    sn.rect = None;
    sn.grab = None;
    sn.error = None;
    sn.copy_failed = false;
}

fn page_point(s: &App, page: usize, d: &Drag) -> Option<[f64; 2]> {
    let tab = s.tab()?;
    let l = &tab.view.layout;
    let sz = l.sizes.get(page)?;
    let x = ((tab.view.scroll[0] + d.x - l.lefts[page]) / l.zoom).clamp(0.0, sz.w);
    let y = ((tab.view.scroll[1] + d.y - l.tops[page]) / l.zoom).clamp(0.0, sz.h);
    Some([x as f64, y as f64])
}

/// Which edges of `r` a point at `p` grabs (within `slack` page points), if any.
fn edges_at(r: [f64; 4], p: [f64; 2], slack: f64) -> Option<[bool; 4]> {
    let inside_x = p[0] > r[0] - slack && p[0] < r[2] + slack;
    let inside_y = p[1] > r[1] - slack && p[1] < r[3] + slack;
    let e = [
        inside_y && (p[0] - r[0]).abs() <= slack,
        inside_x && (p[1] - r[1]).abs() <= slack,
        inside_y && (p[0] - r[2]).abs() <= slack,
        inside_x && (p[1] - r[3]).abs() <= slack,
    ];
    e.iter().any(|x| *x).then_some(e)
}

/// Whether `r` already covers the entire page `sz`, so dragging inside draws a new box instead
/// of moving a no-op box.
fn covers_page(r: [f64; 4], sz: reader_core::Size) -> bool {
    r[0] <= 0.5 && r[1] <= 0.5 && r[2] >= f64::from(sz.w) - 0.5 && r[3] >= f64::from(sz.h) - 0.5
}

/// The viewer's drag while taking a snapshot: a new box, the box moved, or its edges and corners
/// pulled.
pub fn on_drag(s: &mut App, d: &mut Drag) -> bool {
    if !s.snapshot.on {
        return false;
    }
    let Some(tab) = s.tab() else { return false };
    if tab.view.layout.is_empty() || tab.view.pinch != 1.0 {
        return true;
    }
    let zoom = tab.view.layout.zoom as f64;
    if d.phase == Phase::Down {
        let (page, _) = tab.view.layout.to_page(Point::new(tab.view.scroll[0] + d.x, tab.view.scroll[1] + d.y));
        let Some(pt) = page_point(s, page, d) else { return true };
        let sz = s.tab().and_then(|t| t.view.layout.sizes.get(page).copied());
        let sn = &mut s.snapshot;
        let same = page == sn.page;
        sn.page = page;
        sn.error = None;
        sn.copy_failed = false;
        sn.grab = Some(match sn.rect.filter(|_| same) {
            Some(r) => match edges_at(r, pt, GRAB / zoom) {
                Some(e) => Grab::Edges(e, r),
                None if !sz.is_some_and(|size| covers_page(r, size)) && pt[0] > r[0] && pt[0] < r[2] && pt[1] > r[1] && pt[1] < r[3] => Grab::Move(pt, r),
                None => Grab::New(pt),
            },
            None => Grab::New(pt),
        });
        return true;
    }
    let page = s.snapshot.page;
    let Some(pt) = page_point(s, page, d) else { return true };
    let Some(sz) = s.tab().and_then(|t| t.view.layout.sizes.get(page).copied()) else { return true };
    let (w, h) = (sz.w as f64, sz.h as f64);
    let sn = &mut s.snapshot;
    match sn.grab {
        Some(Grab::New(a)) => {
            if (pt[0] - a[0]).abs() >= MIN || (pt[1] - a[1]).abs() >= MIN {
                sn.rect = Some([a[0].min(pt[0]), a[1].min(pt[1]), a[0].max(pt[0]), a[1].max(pt[1])]);
            }
        }
        Some(Grab::Move(from, r)) => {
            let dx = (pt[0] - from[0]).clamp(-r[0], w - r[2]);
            let dy = (pt[1] - from[1]).clamp(-r[1], h - r[3]);
            sn.rect = Some([r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy]);
        }
        Some(Grab::Edges(e, r)) => {
            let mut n = r;
            if e[0] {
                n[0] = pt[0].min(r[2] - MIN);
            }
            if e[1] {
                n[1] = pt[1].min(r[3] - MIN);
            }
            if e[2] {
                n[2] = pt[0].max(r[0] + MIN);
            }
            if e[3] {
                n[3] = pt[1].max(r[1] + MIN);
            }
            sn.rect = Some(n);
        }
        None => {}
    }
    if d.phase == Phase::Up {
        let how = s.snapshot.grab.take();
        if s.trace {
            eprintln!("trace: snapshot box on page {}: {:?} after {:?}", s.snapshot.page + 1, s.snapshot.rect.map(|r| r.map(|v| v.round())), how.map(|g| g.word()));
        }
    }
    true
}

fn cursor_for_edges(e: [bool; 4]) -> Cursor {
    if (e[0] || e[2]) && !(e[1] || e[3]) {
        Cursor::ResizeColumn
    } else if (e[1] || e[3]) && !(e[0] || e[2]) {
        Cursor::ResizeRow
    } else {
        Cursor::Crosshair
    }
}

/// The pointer over the pages while snapshotting: resize over an edge, move inside the box, a
/// crosshair everywhere else.
pub fn cursor(s: &App, x: f32, y: f32) -> Option<Cursor> {
    let sn = &s.snapshot;
    if !sn.on {
        return None;
    }
    if let Some(g) = sn.grab {
        return Some(match g {
            Grab::Move(..) => Cursor::Move,
            Grab::Edges(e, _) => cursor_for_edges(e),
            Grab::New(_) => Cursor::Crosshair,
        });
    }
    if let Some(r) = sn.rect
        && let Some(tab) = s.tab()
    {
        let l = &tab.view.layout;
        if !l.is_empty() {
            let (page, _) = l.to_page(Point::new(tab.view.scroll[0] + x, tab.view.scroll[1] + y));
            if page == sn.page
                && let (Some(left), Some(top)) = (l.lefts.get(page), l.tops.get(page))
            {
                let zoom = l.zoom as f64;
                let pt = [((tab.view.scroll[0] + x - *left) / l.zoom) as f64, ((tab.view.scroll[1] + y - *top) / l.zoom) as f64];
                if let Some(e) = edges_at(r, pt, GRAB / zoom) {
                    return Some(cursor_for_edges(e));
                }
                if pt[0] > r[0] && pt[0] < r[2] && pt[1] > r[1] && pt[1] < r[3] {
                    return Some(Cursor::Move);
                }
            }
        }
    }
    Some(Cursor::Crosshair)
}

/// The box on page `page` (at zoom `z`): the rest of the page dimmed, the box's edge and its eight
/// handles.
pub fn overlay(s: &App, page: usize, z: f32, k: &Kit, mut e: El) -> El {
    let sn = &s.snapshot;
    if !sn.on || sn.page != page {
        return e;
    }
    let (Some(r), Some(sz)) = (sn.rect, s.tab().and_then(|t| t.view.layout.sizes.get(page).copied())) else { return e };
    let (w, h) = (sz.w * z, sz.h * z);
    let [x0, y0, x1, y1] = r.map(|v| v as f32 * z);
    let dim = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.35 };
    for (key, x, y, ww, hh) in [("snapshot-dim-top", 0.0, 0.0, w, y0), ("snapshot-dim-bottom", 0.0, y1, w, h - y1), ("snapshot-dim-left", 0.0, y0, x0, y1 - y0), ("snapshot-dim-right", x1, y0, w - x1, y1 - y0)] {
        if ww > 0.0 && hh > 0.0 {
            e = e.child(el().key(key).absolute(x, y).size(ww, hh).fill(dim));
        }
    }
    e = e.child(el().key("snapshot-box").absolute(x0, y0).size(x1 - x0, y1 - y0).border(1.5, k.c.border_focus));
    let hs = 7.0;
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    for (n, (hx, hy)) in [(x0, y0), (mx, y0), (x1, y0), (x1, my), (x1, y1), (mx, y1), (x0, y1), (x0, my)].into_iter().enumerate() {
        e = e.child(el().key(format!("snapshot-handle-{n}")).absolute(hx - hs / 2.0, hy - hs / 2.0).size(hs, hs).fill(Color::WHITE).border(1.5, k.c.border_focus));
    }
    e
}

/// The floating capsule bar at the top of the pages while the mode is on.
pub fn bar(s: &App, k: &Kit) -> Option<El> {
    if !s.snapshot.on {
        return None;
    }
    let mut ck = chrome::capsule_kit(k.dark).clone();
    let base_seg = ck.metrics.segmented.unwrap_or_else(|| SegmentedMetrics::kit(&ck));
    ck.metrics.segmented = Some(SegmentedMetrics {
        height: 28.0,
        radius: 14.0,
        inset: 2.0,
        ..base_seg
    });
    let labels: [&str; 3] = SCALES.map(|(_, label)| label);
    let scale = SegmentedControl::new(&labels, Some(s.snapshot.scale_idx.min(SCALES.len() - 1)))
        .label(t::scan_resolution())
        .fit()
        .help(0, t::snapshot_dpi_72())
        .help(1, t::snapshot_dpi_144())
        .help(2, t::snapshot_dpi_288())
        .on_pick(|s: &mut App, i, _tx: &mut Tx| {
            if i < SCALES.len() {
                s.snapshot.scale_idx = i;
            }
        })
        .build(&ck)
        .key("snapshot-scale");
    let mut items = Vec::new();
    let status = if let Some(r) = s.snapshot.rect {
        let scale = SCALES.get(s.snapshot.scale_idx).map_or(SCALES[DEFAULT_SCALE].0, |(scale, _)| *scale);
        let pw = ((r[2] - r[0]) * scale as f64).round().max(0.0) as u32;
        let ph = ((r[3] - r[1]) * scale as f64).round().max(0.0) as u32;
        let size = format!("{pw} × {ph} {PIXELS}");
        text(size).font(ck.ty.small.features(chrome::TNUM)).color(ck.c.text_muted)
    } else {
        text(t::snapshot_prompt()).font(ck.ty.small_medium).color(ck.c.text_muted)
    };
    items.push(row().key("snapshot-prompt").w(156.0).min_h(28.0).px(8.0).center_y().child(status));
    items.push(scale);
    items.push(el().w(1.0).h(16.0).mx(2.0).fill(ck.c.border_muted));
    items.push(Button::new(t::snapshot_save()).variant(ButtonVariant::Ghost).control_size(ControlSize::Large).on_press(save).build(&ck).key("snapshot-save").preserve_focus_on_press(true));
    items.push(Button::new(t::snapshot_copy()).variant(ButtonVariant::Submit).control_size(ControlSize::Large).shortcut("↩").on_press(copy).build(&ck).key("snapshot-copy").preserve_focus_on_press(true));
    items.push(
        IconButton::new(&ic::CLOSE)
            .variant(IconButtonVariant::GhostMuted)
            .control_size(ControlSize::Large)
            .help(t::snapshot_close())
            .label(t::snapshot_close())
            .shortcut(crate::i18n::keycap("Esc"))
            .on_press(close)
            .build(&ck)
            .key("snapshot-close")
            .preserve_focus_on_press(true),
    );
    let capsule = row()
        .key("snapshot-capsule")
        .min_h(28.0)
        .px(4.0)
        .py(4.0)
        .gaps(4.0, 2.0)
        .center_y()
        .shrink()
        .min_w(0.0)
        .radius(18.0)
        .fill(ck.c.bg_base)
        .border(1.0, ck.c.border_base)
        .hit()
        .children(items);
    Some(row().key("snapshot-bar").pin(Some(chrome::INSET), Some(chrome::INSET), Some(chrome::INSET), None).justify_center().child(k.elevate(capsule, &k.elevation.floating)))
}

/// Render the snapshot region as a PNG at the selected scale: bytes and pixel size.
fn render(s: &App) -> Result<(Vec<u8>, u32, u32), ()> {
    let sn = &s.snapshot;
    let rect = sn.rect.ok_or(())?;
    let tab = s.tab().ok_or(())?;
    let doc = tab.doc.as_ref().ok_or(())?;
    let scale = SCALES.get(sn.scale_idx).map_or(SCALES[DEFAULT_SCALE].0, |(scale, _)| *scale);
    let dpi = 72.0 * scale;
    let region = rect.map(|v| v as f32);
    render_page_image(doc, sn.page, dpi, Some(region), PageImageFormat::Png, 100, &CancelToken::new()).map_err(|_| ())
}

/// Copy the snapshot as a PNG image, inside the user gesture so the browser clipboard accepts it.
pub fn copy(s: &mut App, tx: &mut Tx) {
    if s.snapshot.rect.is_none() {
        s.snapshot.error = Some(t::crop_needs_box().to_string());
        s.snapshot.copy_failed = false;
        return;
    }
    let (png, w, h) = match render(s) {
        Ok(rendered) => rendered,
        Err(()) => {
            s.snapshot.error = Some(t::snapshot_copy_failed().to_string());
            s.snapshot.copy_failed = true;
            return;
        }
    };
    let Some(image) = rune::ClipboardImage::from_png(png) else {
        s.snapshot.error = Some(t::snapshot_copy_failed().to_string());
        s.snapshot.copy_failed = true;
        return;
    };
    s.snapshot.error = None;
    s.snapshot.copy_failed = false;
    // The snapshot is what's copied now, not an image kept for a paste (edit/picture.rs).
    s.edit.pi.clip = None;
    tx.copy_rich_then(rune::ClipboardContent::default().with_image(image), move |s: &mut App, result, _tx| match result {
        Ok(()) => {
            s.snapshot.error = None;
            s.snapshot.copy_failed = false;
            s.snapshot.hint = Some((t::snapshot_copied(w, h), Instant::now()));
        }
        Err(_) => {
            s.snapshot.error = Some(t::snapshot_copy_failed().to_string());
            s.snapshot.copy_failed = true;
        }
    });
}

/// Save the snapshot as a PNG file through the platform save dialog.
pub fn save(s: &mut App, tx: &mut Tx) {
    if s.snapshot.rect.is_none() {
        s.snapshot.error = Some(t::crop_needs_box().to_string());
        return;
    }
    let (png, _, _) = match render(s) {
        Ok(rendered) => rendered,
        Err(()) => {
            s.snapshot.error = Some(t::snapshot_save_failed().to_string());
            s.snapshot.copy_failed = false;
            return;
        }
    };
    let page = s.snapshot.page;
    let stem = s.tab().and_then(|t| t.path.file_stem()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let title = t::snapshot_save().trim_end_matches('…').trim_end().to_string();
    let options = FileDialogOptions { title, file_name: Some(format!("{stem} – page {} snapshot.png", page + 1)), ..Default::default() }
        .filter(PageImageFormat::Png.filter_name(), &[PageImageFormat::Png.extension()]);
    crate::files::ask_save(tx, options, move |_s: &mut App, target, _tx| {
        crate::files::write_target(&target, png, move |s: &mut App, result| match result {
            Ok(()) => {
                s.snapshot.error = None;
                s.snapshot.copy_failed = false;
                s.snapshot.hint = Some((t::snapshot_saved().to_string(), Instant::now()));
            }
            Err(_) => {
                s.snapshot.error = Some(t::snapshot_save_failed().to_string());
                s.snapshot.copy_failed = false;
                s.snapshot.hint = None;
            }
        });
    });
}

/// The copied or saved confirmation: a neutral hint pill with its time left along the foot;
/// hover pauses it.
pub fn pill(s: &App, k: &Kit) -> Option<El> {
    let (words, started) = s.snapshot.hint.as_ref()?;
    let started = *started;
    let width = rune::text::measure(words, &[], k.ty.small_medium, None).0.ceil() + 20.0;
    let line = HINT.with(|h| {
        let mut h = h.borrow_mut();
        if h.as_ref().is_none_or(|(at, _)| *at != started) {
            *h = Some((started, Countdown::new(SHOWN, started)));
        }
        h.as_ref().expect("hint timer just set").1.line("snapshot-pill-time", width, 12.0, k)
    });
    let note = chrome::note("snapshot-pill".into(), words, k).role("status").child(line).on_hover_change(|s: &mut App, over: bool, tx: &mut Tx| {
        let Some(started) = s.snapshot.hint.as_ref().map(|(_, at)| *at) else { return };
        HINT.with(|h| {
            let mut h = h.borrow_mut();
            if h.as_ref().is_none_or(|(at, _)| *at != started) {
                *h = Some((started, Countdown::new(SHOWN, started)));
            }
            if let Some((_, c)) = h.as_mut() {
                c.hover(over, tx);
            }
        });
    });
    Some(chrome::lifted(note, k).key("snapshot-pill-row").pin(Some(chrome::INSET), None, Some(chrome::INSET), Some(20.0)))
}

/// An action that failed (copy or save), in an error pill; a failed copy offers Save… as its fix.
pub fn error_pill(s: &App, k: &Kit) -> Option<El> {
    let sn = &s.snapshot;
    let error = sn.error.clone().filter(|_| sn.on && !s.tabs.is_empty())?;
    let fix = sn.copy_failed.then(|| chrome::fix("snapshot-error-save", t::snapshot_save(), save, k));
    Some(chrome::error_pill(
        chrome::Failed {
            key: "snapshot-error",
            title: error,
            about: None,
            fix,
            details: None,
            close: |s: &mut App| {
                s.snapshot.error = None;
                s.snapshot.copy_failed = false;
            },
        },
        k,
    ))
}

/// Drop the hint once its time is up (or paused by hover); true when it changed.
pub fn poll(s: &mut App) -> bool {
    let Some(started) = s.snapshot.hint.as_ref().map(|(_, at)| *at) else {
        HINT.with(|h| *h.borrow_mut() = None);
        return false;
    };
    let now = Instant::now();
    let expired = HINT.with(|h| {
        let mut h = h.borrow_mut();
        if h.as_ref().is_none_or(|(at, _)| *at != started) {
            *h = Some((started, Countdown::new(SHOWN, started)));
        }
        h.as_ref().and_then(|(_, c)| c.until).is_some_and(|until| now >= until)
    });
    if expired {
        s.snapshot.hint = None;
        HINT.with(|h| *h.borrow_mut() = None);
        true
    } else {
        false
    }
}
