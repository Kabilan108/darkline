//! Property-based scroll bar tests driving the real `reader_desktop` app through Rune's headless
//! `Runtime`: hover reveal, strip widening, thumb drag (on-strip, off-strip, outside the window),
//! outer 8 pt window-edge gutter (Fitts's law on Windows maximized windows), track-click jump and
//! continued drag, wheel scrolling over pages/strip/gutter, drag cancellation (`WM_CAPTURECHANGED`),
//! fractional DPI scales (1.0x, 1.25x, 1.5x, 2.0x), system "Always" vs overlay scroll-bar modes,
//! corner non-overlap when both axes overflow, tiny overflows, and sidebar scroll bars.
//!
//! `--plant-bug` leaves `bar_press` stuck after a cancelled drag; the checks must catch it.

use crate::common;
use reader_desktop::app::App;
use reader_desktop::rune::{Cursor, Env, Runtime, ScrollBars, WheelEvent};
use reader_desktop::tab::{BAR_W_HOT, BarTrack};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World};

const BUG: &str = "scrollbar-stuck-press";
const HOST: &str = "scrollbar";
const MAX_STEPS: u32 = 24;
const WINDOW: (f32, f32) = (960.0, 640.0);
const FRAME: f64 = 1.0 / 60.0;
const PAGES: usize = 24;

fn pdf_bytes(n: usize) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut at = Vec::new();
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", i + 3)).collect();
    let mut objs = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_string(), format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" "))];
    objs.extend((0..n).map(|_| "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>".to_string()));
    for (i, o) in objs.iter().enumerate() {
        at.push(out.len());
        out.extend_from_slice(format!("{} 0 obj {o} endobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).as_bytes());
    for off in at {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer << /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HoverZone {
    Center,
    RevealRight,
    StripRight,
    EdgeRight,
    StripBottom,
    EdgeBottom,
    Leave,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    Hover { zone: HoverZone, frac_q: u8 },
    DragThumb { axis: u8, from_edge: bool, end_frac_q: i8, off_strip: bool, release_outside: bool },
    TrackClickDrag { axis: u8, from_edge: bool, down_frac_q: u8, drag_frac_q: i8 },
    DragCancel { axis: u8, from_edge: bool },
    Wheel { zone: HoverZone, notches: i8, shift: bool },
    SetZoom { zoom_pct: u16 },
    SetSystemBars { always: bool },
    SetScale { scale_pct: u16 },
    Resize { w: u16, h: u16 },
    ToggleSidebar,
    ToggleNotes,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackSnap {
    pub start: f32,
    pub len: f32,
    pub at: f32,
    pub thumb: f32,
    pub max: f32,
    pub scroll_at_start: f32,
    pub scroll_at_end: f32,
    pub scroll_roundtrip: f32,
}

impl TrackSnap {
    fn from_track(t: BarTrack) -> Self {
        Self {
            start: t.start,
            len: t.len,
            at: t.at,
            thumb: t.thumb,
            max: t.max,
            scroll_at_start: t.scroll_at(t.start),
            scroll_at_end: t.scroll_at(t.start + (t.len - t.thumb).max(0.0)),
            scroll_roundtrip: t.scroll_at(t.start + t.at),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snap {
    pub window: [f32; 2],
    pub viewport: [f32; 2],
    pub canvas_at: [f32; 2],
    pub scroll: [f32; 2],
    pub content: [f32; 2],
    pub bars: [[f32; 4]; 2],
    pub bars_shown: f32,
    pub bar_near: bool,
    pub bar_hover: Option<usize>,
    pub bar_press: bool,
    pub has_selection: bool,
    pub cursor_default: bool,
    pub track_x: Option<TrackSnap>,
    pub track_y: Option<TrackSnap>,
    pub sidebar: bool,
    pub sidebar_has_bar: bool,
    pub notes: bool,
    pub always: bool,
    pub scale: f32,
}

type Rt = Runtime<App>;

enum Cmd {
    Run(Box<dyn FnOnce(&mut Rt) -> Result<Snap, String> + Send>, Sender<Result<Snap, String>>),
    Close(Sender<()>),
}

pub struct ScrollbarApp {
    tx: Sender<Cmd>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl ScrollbarApp {
    fn start(dir: PathBuf) -> Result<Self, Failure> {
        let (tx, rx) = channel();
        let (ready_tx, ready_rx) = channel();
        let join = std::thread::Builder::new()
            .name("tear-scrollbar".into())
            .spawn(move || owner(dir, rx, ready_tx))
            .map_err(|e| Failure::assert("scrollbar/spawn", e.to_string()))?;
        ready_rx.recv().map_err(|_| Failure::assert("scrollbar/start", "thread died"))??;
        Ok(Self { tx, join: Some(join) })
    }

    fn run<F>(&self, f: F) -> Result<Snap, String>
    where
        F: FnOnce(&mut Rt) -> Result<Snap, String> + Send + 'static,
    {
        let (out, reply) = channel();
        self.tx.send(Cmd::Run(Box::new(f), out)).map_err(|_| "thread gone".to_string())?;
        reply.recv().map_err(|_| "thread stopped".to_string())?
    }
}

impl Drop for ScrollbarApp {
    fn drop(&mut self) {
        if let Some(join) = self.join.take() {
            let (out, ack) = channel();
            let _ = self.tx.send(Cmd::Close(out));
            let _ = ack.recv();
            let _ = join.join();
        }
    }
}

fn owner(dir: PathBuf, rx: Receiver<Cmd>, ready: Sender<Result<(), Failure>>) {
    // SAFETY: tear runs one trial at a time in this process.
    unsafe {
        std::env::set_var("RUNE_DIRS_ROOT", dir.join("dirs"));
        std::env::set_var("READER_GPU", "0");
    }
    reader_desktop::init_headless_process();
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let doc = reader_core::Document::from_bytes(pdf_bytes(PAGES), None).expect("open 24-page pdf");
        let sizes = std::sync::Arc::new(doc.page_sizes_quick(&[]).0);
        let mut state = reader_desktop::app::init();
        let vp = reader_desktop::chrome::viewport_in(WINDOW, false, false, false);
        (state.viewport, state.canvas, state.scale) = (vp, vp, 1.0);
        let mut tab = reader_desktop::tab::Tab::new(1, dir.join("pages24.pdf"));
        tab.doc = Some(doc);
        tab.view.layout = reader_desktop::layout::Layout::new(sizes, 1.0, vp, 1.0);
        (tab.view.placed, tab.view.viewport) = (true, vp);
        tab.view.apply_scroll(vp, 1.0);
        state.tabs = vec![tab];
        state.active = 0;
        let mut rt = Runtime::new(state, reader_desktop::view, WINDOW, Env::new(false, 1.0));
        rt.frame(0.0);
        rt.frame(FRAME);
        rt.frame(FRAME);
        rt
    }));
    let mut rt = match built {
        Ok(rt) => rt,
        Err(_) => {
            let _ = ready.send(Err(Failure::assert("scrollbar/start", "panic starting runtime")));
            return;
        }
    };
    if ready.send(Ok(())).is_err() {
        return;
    }
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Run(job, out) => {
                let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut rt))).unwrap_or_else(|_| Err("panic during step".into()));
                let _ = out.send(res);
            }
            Cmd::Close(out) => {
                drop(rt);
                let _ = out.send(());
                return;
            }
        }
    }
}

fn step(rt: &mut Rt) {
    rt.frame(FRAME);
}

fn snap(rt: &Rt) -> Snap {
    let s = &rt.state;
    let tab = s.tab().expect("active tab");
    let v = &tab.view;
    let vp = s.viewport;
    let win = rt.viewport();
    Snap {
        window: [win.0, win.1],
        viewport: vp,
        canvas_at: s.canvas_at,
        scroll: v.scroll,
        content: [v.layout.width, v.layout.height],
        bars: [v.bars[0].get(), v.bars[1].get()],
        bars_shown: v.bars_shown.get(),
        bar_near: v.bar_near,
        bar_hover: v.bar_hover,
        bar_press: v.bar_press.is_some(),
        has_selection: v.selection.is_some(),
        cursor_default: rt.cursor() == Cursor::Default,
        track_x: v.bar_track(0, vp).map(TrackSnap::from_track),
        track_y: v.bar_track(1, vp).map(TrackSnap::from_track),
        sidebar: s.sidebar,
        sidebar_has_bar: rt.presented("scroll-bar").is_some(),
        notes: s.edit.nt.open,
        always: rt.system_scroll_bars() == ScrollBars::Always,
        scale: s.scale,
    }
}

fn zone_point(rt: &Rt, zone: HoverZone, frac_q: u8) -> Option<(f32, f32)> {
    let s = &rt.state;
    let [cx, cy] = s.canvas_at;
    let [vw, vh] = s.viewport;
    let (ww, wh) = rt.viewport();
    let f = (f32::from(frac_q) / 10.0).clamp(0.05, 0.95);
    match zone {
        HoverZone::Center => Some((cx + vw * 0.5, cy + vh * 0.5)),
        HoverZone::RevealRight => Some((cx + vw - 17.0, cy + vh * f)),
        HoverZone::StripRight => Some((cx + vw - 5.0, cy + vh * f)),
        HoverZone::EdgeRight => Some((ww - 0.5, cy + vh * f)),
        HoverZone::StripBottom => Some((cx + vw * f, cy + vh - 5.0)),
        HoverZone::EdgeBottom => Some((cx + vw * f, wh - 0.5)),
        HoverZone::Leave => None,
    }
}

fn apply(rt: &mut Rt, action: &Action, bug: Option<&str>) -> Result<Snap, String> {
    match *action {
        Action::Hover { zone, frac_q } => {
            if let Some((x, y)) = zone_point(rt, zone, frac_q) {
                rt.pointer_move(x, y);
            } else {
                rt.pointer_leave();
            }
            step(rt);
        }
        Action::DragThumb { axis, from_edge, end_frac_q, off_strip, release_outside } => {
            let a = usize::from(axis.min(1));
            let [cx, cy] = rt.state.canvas_at;
            let [vw, vh] = rt.state.viewport;
            let (ww, wh) = rt.viewport();
            let bar = rt.state.tab().and_then(|t| t.view.bar_track(a, [vw, vh]));
            if let Some(t) = bar {
                let mid_along = t.start + t.at + t.thumb * 0.5;
                let (x0, y0) = if a == 1 {
                    let x = if from_edge && !rt.state.edit.nt.open { ww - 0.5 } else { cx + vw - 5.0 };
                    (x, cy + mid_along.clamp(1.0, vh - 1.0))
                } else {
                    let y = if from_edge { wh - 0.5 } else { cy + vh - 5.0 };
                    (cx + mid_along.clamp(1.0, vw - 1.0), y)
                };
                let target_f = f32::from(end_frac_q) / 10.0;
                let (x1, y1) = if a == 1 {
                    let x = if release_outside { -120.0 } else if off_strip { cx + vw * 0.35 } else { x0 };
                    (x, cy + target_f * vh)
                } else {
                    let y = if release_outside { -120.0 } else if off_strip { cy + vh * 0.35 } else { y0 };
                    (cx + target_f * vw, y)
                };
                rt.pointer_move(x0, y0);
                step(rt);
                rt.pointer_down(x0, y0);
                step(rt);
                rt.pointer_move(x1, y1);
                step(rt);
                rt.pointer_up(x1, y1);
                step(rt);
            }
        }
        Action::TrackClickDrag { axis, from_edge, down_frac_q, drag_frac_q } => {
            let a = usize::from(axis.min(1));
            let [cx, cy] = rt.state.canvas_at;
            let [vw, vh] = rt.state.viewport;
            let (ww, wh) = rt.viewport();
            if rt.state.tab().and_then(|t| t.view.bar_track(a, [vw, vh])).is_some() {
                let f0 = (f32::from(down_frac_q) / 10.0).clamp(0.05, 0.95);
                let f1 = f32::from(drag_frac_q) / 10.0;
                let (x0, y0, x1, y1) = if a == 1 {
                    let x = if from_edge && !rt.state.edit.nt.open { ww - 0.5 } else { cx + vw - 5.0 };
                    (x, cy + vh * f0, x, cy + vh * f1)
                } else {
                    let y = if from_edge { wh - 0.5 } else { cy + vh - 5.0 };
                    (cx + vw * f0, y, cx + vw * f1, y)
                };
                rt.pointer_move(x0, y0);
                step(rt);
                rt.pointer_down(x0, y0);
                step(rt);
                rt.pointer_move(x1, y1);
                step(rt);
                rt.pointer_up(x1, y1);
                step(rt);
            }
        }
        Action::DragCancel { axis, from_edge } => {
            let a = usize::from(axis.min(1));
            let [cx, cy] = rt.state.canvas_at;
            let [vw, vh] = rt.state.viewport;
            let (ww, wh) = rt.viewport();
            if rt.state.tab().and_then(|t| t.view.bar_track(a, [vw, vh])).is_some() {
                let (x0, y0, x1, y1) = if a == 1 {
                    let x = if from_edge && !rt.state.edit.nt.open { ww - 0.5 } else { cx + vw - 5.0 };
                    (x, cy + vh * 0.25, x, cy + vh * 0.65)
                } else {
                    let y = if from_edge { wh - 0.5 } else { cy + vh - 5.0 };
                    (cx + vw * 0.25, y, cx + vw * 0.65, y)
                };
                rt.pointer_move(x0, y0);
                step(rt);
                rt.pointer_down(x0, y0);
                step(rt);
                rt.pointer_move(x1, y1);
                step(rt);
                rt.cancel_pointer();
                step(rt);
                if bug == Some(BUG)
                    && let Some(t) = rt.state.tab_mut()
                {
                    t.view.bar_press = Some((a, 0.0));
                }
            }
        }
        Action::Wheel { zone, notches, shift } => {
            if let Some((x, y)) = zone_point(rt, zone, 5) {
                rt.pointer_move(x, y);
                step(rt);
                let dy = f32::from(notches) * 100.0;
                let ev = if shift { WheelEvent::new(dy, 0.0).at(x, y) } else { WheelEvent::new(0.0, dy).at(x, y) };
                rt.wheel_event(ev);
                step(rt);
            }
        }
        Action::SetZoom { zoom_pct } => {
            let z = f32::from(zoom_pct) / 100.0;
            rt.update(move |s, _| s.set_zoom(z, None));
            step(rt);
            step(rt);
        }
        Action::SetSystemBars { always } => {
            rt.set_system_scroll_bars(if always { ScrollBars::Always } else { ScrollBars::WhenScrolling });
            step(rt);
        }
        Action::SetScale { scale_pct } => {
            let sc = f32::from(scale_pct) / 100.0;
            let vp = rt.viewport();
            rt.set_viewport(vp, sc);
            rt.update(move |s, _| {
                s.scale = sc;
                s.relayout();
            });
            step(rt);
            step(rt);
        }
        Action::Resize { w, h } => {
            let sc = rt.state.scale;
            rt.set_viewport((f32::from(w), f32::from(h)), sc);
            step(rt);
            step(rt);
        }
        Action::ToggleSidebar => {
            rt.update(|s, _| s.sidebar = !s.sidebar);
            step(rt);
            step(rt);
        }
        Action::ToggleNotes => {
            rt.update(|s, _| s.edit.nt.open = !s.edit.nt.open);
            step(rt);
            step(rt);
        }
    }
    Ok(snap(rt))
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Model {
    pub steps: u32,
    pub booted: bool,
    pub last: Snap,
}

fn check_state(after: &Snap, ctx: &str) -> Result<(), Failure> {
    // 1. Finite, bounded scroll offsets on both axes.
    for a in 0..2 {
        let max = (after.content[a] - after.viewport[a]).max(0.0);
        if !after.scroll[a].is_finite() || after.scroll[a] < -0.5 || after.scroll[a] > max + 0.5 {
            return Err(Failure::assert("scroll-bounds", format!("axis {a}: scroll={} out of [0, {max}] ({ctx})", after.scroll[a])));
        }
    }

    // 2. BarTrack exact geometry and roundtrip invariants.
    for (a, tr) in [(0, &after.track_x), (1, &after.track_y)] {
        if let Some(t) = tr {
            let travel = t.len - t.thumb;
            if t.thumb < 24.0_f32.min(t.len) - 0.01 || t.thumb > t.len + 0.01 {
                return Err(Failure::assert("thumb-size", format!("axis {a}: invalid thumb {t:?} ({ctx})")));
            }
            if t.at < -0.01 || t.at > travel + 0.01 {
                return Err(Failure::assert("thumb-pos", format!("axis {a}: at out of range {t:?} ({ctx})")));
            }
            if t.scroll_at_start.abs() > 0.01 {
                return Err(Failure::assert("scroll-at-start", format!("axis {a}: start gave {} ({ctx})", t.scroll_at_start)));
            }
            if travel > 1e-4 && (t.scroll_at_end - t.max).abs() > 0.5 {
                return Err(Failure::assert("scroll-at-end", format!("axis {a}: end {} != max {} ({ctx})", t.scroll_at_end, t.max)));
            }
            if travel > 1e-4 && (t.scroll_roundtrip - after.scroll[a]).abs() > 1.0 {
                return Err(Failure::assert("scroll-roundtrip", format!("axis {a}: roundtrip {} != scroll {} ({ctx})", t.scroll_roundtrip, after.scroll[a])));
            }
        }
    }

    // 3. Corner non-overlap when both axes overflow (even when widened to BAR_W_HOT).
    if let (Some(tx), Some(ty)) = (&after.track_x, &after.track_y) {
        if ty.start + ty.len > after.viewport[1] - BAR_W_HOT - 1.9 {
            return Err(Failure::assert("corner-overlap-y", format!("vertical track {} overlaps hot horizontal bar in vh={} ({ctx})", ty.start + ty.len, after.viewport[1])));
        }
        if tx.start + tx.len > after.viewport[0] - BAR_W_HOT - 1.9 {
            return Err(Failure::assert("corner-overlap-x", format!("horizontal track {} overlaps hot vertical bar in vw={} ({ctx})", tx.start + tx.len, after.viewport[0])));
        }
    }

    // 4. Never creates accidental PDF text selection during scrollbar interactions.
    if after.has_selection {
        return Err(Failure::assert("accidental-selection", format!("scrollbar interaction created a page selection ({ctx})")));
    }

    // 5. bar_press is ALWAYS cleared after every completed drag or cancel.
    if after.bar_press {
        return Err(Failure::assert("stuck-bar-press", format!("bar_press remained stuck ({ctx})")));
    }

    Ok(())
}

fn check_action(action: &Action, before: &Snap, after: &Snap) -> Result<(), Failure> {
    check_state(after, &format!("{action:?}"))?;

    match *action {
        Action::Hover { zone: HoverZone::EdgeRight, .. } if !after.notes && after.track_y.is_some() => {
            if !after.bar_near || after.bar_hover != Some(1) || !after.cursor_default {
                return Err(Failure::assert(
                    "edge-right-hover",
                    format!("right edge gutter did not hover vertical bar: near={} hover={:?} cur_default={}", after.bar_near, after.bar_hover, after.cursor_default),
                ));
            }
            if (after.bars[0][2] - BAR_W_HOT).abs() > 0.01 {
                return Err(Failure::assert("edge-right-widen", format!("thumb width {} != {BAR_W_HOT}", after.bars[0][2])));
            }
        }
        Action::Hover { zone: HoverZone::EdgeBottom, .. } if after.track_x.is_some() => {
            if !after.bar_near || after.bar_hover != Some(0) || !after.cursor_default {
                return Err(Failure::assert(
                    "edge-bottom-hover",
                    format!("bottom edge gutter did not hover horizontal bar: near={} hover={:?} cur_default={}", after.bar_near, after.bar_hover, after.cursor_default),
                ));
            }
        }
        Action::Hover { zone: HoverZone::Leave, .. } => {
            if after.bar_near || after.bar_hover.is_some() {
                return Err(Failure::assert("leave-clears-bar", format!("leave left bar hot: near={} hover={:?}", after.bar_near, after.bar_hover)));
            }
        }
        Action::DragThumb { axis: 1, end_frac_q, .. } if before.track_y.is_some() => {
            let max = after.track_y.as_ref().map_or(0.0, |t| t.max);
            if end_frac_q >= 13 && (after.scroll[1] - max).abs() > 2.0 {
                return Err(Failure::assert("drag-to-end", format!("drag past bottom ended at {} of {max}", after.scroll[1])));
            }
            if end_frac_q <= -3 && after.scroll[1] > 2.0 {
                return Err(Failure::assert("drag-to-start", format!("drag past top ended at {}", after.scroll[1])));
            }
        }
        Action::ToggleSidebar if after.sidebar && after.always => {
            if !after.sidebar_has_bar {
                return Err(Failure::assert("sidebar-scroll-bar", "thumbnails sidebar missing kit scroll bar"));
            }
        }
        _ => {}
    }

    Ok(())
}

pub struct ScrollbarTest;

impl Test for ScrollbarTest {
    type State = Model;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("Desktop document and sidebar scroll bars: hover reveal, outer 8 pt window-edge Fitts's law gutter, thumb drag, track jump, cancel, DPI scaling, corner clearance and bounds".into()),
            max_steps: Some(MAX_STEPS),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, ScrollbarHost)
    }

    fn state(&self) -> Model {
        Model::default()
    }

    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<Action>> {
        use Action::*;
        if w.state.steps >= MAX_STEPS {
            return Vec::new();
        }
        let mut c = Vec::new();
        for z in [HoverZone::Center, HoverZone::RevealRight, HoverZone::StripRight, HoverZone::EdgeRight, HoverZone::StripBottom, HoverZone::EdgeBottom, HoverZone::Leave] {
            c.push(Choice::exact(Hover { zone: z, frac_q: 5 }).weight(2));
        }
        for &(axis, from_edge, end_frac_q, off_strip, release_outside) in &[
            (1, false, 14, false, false),
            (1, true, 14, true, true),
            (1, true, -4, false, true),
            (1, false, 5, true, false),
            (0, false, 14, false, false),
            (0, true, 14, true, true),
            (0, true, -4, false, false),
        ] {
            c.push(Choice::exact(DragThumb { axis, from_edge, end_frac_q, off_strip, release_outside }).weight(3));
        }
        for &(axis, from_edge, down_frac_q, drag_frac_q) in &[
            (1, false, 5, 8),
            (1, true, 3, 9),
            (1, true, 7, 1),
            (0, false, 5, 8),
            (0, true, 4, 9),
        ] {
            c.push(Choice::exact(TrackClickDrag { axis, from_edge, down_frac_q, drag_frac_q }).weight(3));
        }
        for &(axis, from_edge) in &[(1, false), (1, true), (0, true)] {
            c.push(Choice::exact(DragCancel { axis, from_edge }).weight(3));
        }
        for &(zone, notches, shift) in &[
            (HoverZone::Center, -3, false),
            (HoverZone::StripRight, -2, false),
            (HoverZone::EdgeRight, -3, false),
            (HoverZone::EdgeRight, 2, false),
            (HoverZone::EdgeBottom, -2, true),
        ] {
            c.push(Choice::exact(Wheel { zone, notches, shift }).weight(2));
        }
        for zoom_pct in [60_u16, 100, 150, 250] {
            c.push(Choice::exact(SetZoom { zoom_pct }).weight(2));
        }
        c.push(Choice::exact(SetSystemBars { always: true }).weight(2));
        c.push(Choice::exact(SetSystemBars { always: false }).weight(2));
        for scale_pct in [100_u16, 125, 150, 200] {
            c.push(Choice::exact(SetScale { scale_pct }).weight(2));
        }
        for (w, h) in [(720_u16, 520_u16), (960, 640), (1280, 720)] {
            c.push(Choice::exact(Resize { w, h }).weight(1));
        }
        c.push(Choice::exact(ToggleSidebar).weight(1));
        c.push(Choice::exact(ToggleNotes).weight(1));
        c
    }

    fn act(&self, w: &mut World<'_, Model>, action: Action) -> Result<(), Failure> {
        w.state.steps = w.state.steps.wrapping_add(1);
        w.send(HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, Model>, sent: &Sent, reply: Value) -> Result<(), Failure> {
        let a: Action = sent.decode()?;
        let s: Snap = serde_json::from_value(reply).map_err(|e| Failure::assert("scrollbar/reply", e.to_string()))?;
        if w.state.booted {
            check_action(&a, &w.state.last, &s)?;
        } else {
            check_state(&s, &format!("first:{a:?}"))?;
        }
        w.state.booted = true;
        w.state.last = s;
        Ok(())
    }

    fn check(&self, w: &World<'_, Model>) -> Result<(), Failure> {
        let live = w.snapshot(HOST).ok_or_else(|| Failure::assert("scrollbar/check", "no snapshot"))?;
        let s: Snap = serde_json::from_value(live.clone()).map_err(|e| Failure::assert("scrollbar/check", e.to_string()))?;
        check_state(&s, "final")
    }
}

pub struct ScrollbarHost;

impl Host for ScrollbarHost {
    type App = ScrollbarApp;
    type Action = Action;
    type Reply = Snap;
    type Snap = Snap;

    fn open(&self, ctx: &HostCtx) -> Result<ScrollbarApp, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        ScrollbarApp::start(dir)
    }

    fn act(&self, app: &mut ScrollbarApp, action: Action, ctx: &HostCtx) -> Result<Snap, Failure> {
        let bug = ctx.bug.as_deref().filter(|b| *b == BUG).map(str::to_string);
        app.run(move |rt| apply(rt, &action, bug.as_deref())).map_err(|e| Failure::assert(HOST, e))
    }

    fn observe(&self, app: &ScrollbarApp, _ctx: &HostCtx) -> Option<Snap> {
        app.run(|rt| Ok(snap(rt))).ok()
    }
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(ScrollbarTest)]
}