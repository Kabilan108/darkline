//! A mouse wheel's notches gliding (#491) through the real app on Rune's headless Runtime, on its
//! frame clock: a notch moves a quarter of the way on its own frame and glides a frame at a time,
//! never past where it goes, landing exactly there within its 0.24 s (16 frames at 60 Hz);
//! notches in a row add up and a turn goes back from where the view is. A trackpad, a jump to a
//! page, a zoom or a press ends a glide where it is, and nothing moves the view after; under
//! Reduce Motion a notch lands at once. A synced split's other pane keeps following every frame.
//!
//! --plant-bug sends the wheel's notches as plain line steps, as the desktop had them before
//! #491: they jump instead of gliding.

use super::{Desktop, FRAME, MULTI, finish_tiles, name, primary_mod, settle, snap, write_fixtures};
use crate::common;
use reader_desktop::app::App;
use reader_desktop::rune::{Key, KeyEvent, Runtime, WheelEvent};
use reader_desktop::split;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

const HOST: &str = "desktop-ui-wheel-glide";
const BUG: &str = "wheel-notch-jumps";
/// Frames a glide may take at 60 Hz: its 0.24 s, and one for the frame it lands on.
const LANDS_IN: u32 = 16;
/// Rune's run of wheel deltas (`RUN_IDLE`): a notch within it of a precision touchpad's last
/// delta is that run's, and lands 1:1 as the touchpad's do (as Chromium has it).
const RUN_IDLE: f64 = 0.5;

type Rt = Runtime<App>;

pub(super) struct WheelGlide;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Action {
    /// One wheel event of `n` notches, down the pages or up.
    Notch { down: bool, n: u8 },
    Frames { n: u8 },
    /// A precision touchpad's scroll.
    Trackpad { dy: i16 },
    Jump { page: u8 },
    Zoom { up: bool },
    /// A press beside the pages, let go without a click.
    Press,
    /// The system's Reduce Motion.
    Reduce { on: bool },
    /// Once any glide lands: the same document split beside itself, synced.
    Split,
}

/// Where the glide on its way goes, and the frames since its last notch; when the last delta of
/// a precision touchpad's run came (the runtime's clock).
#[derive(Default)]
struct Track {
    goal: Option<f32>,
    since: u32,
    reduced: bool,
    precise_at: Option<f64>,
}

pub(super) struct Glide {
    app: Desktop,
    track: Arc<Mutex<Track>>,
}

fn y(rt: &Rt) -> f32 {
    rt.state.tab().map_or(0.0, |t| t.view.scroll[1])
}

fn gliding(rt: &Rt) -> bool {
    rt.state.tab().is_some_and(|t| t.view.notching())
}

fn size(rt: &Rt) -> [f32; 2] {
    rt.state.tab().map_or([0.0; 2], |t| [t.view.layout.width, t.view.layout.height])
}

fn bottom(rt: &Rt) -> f32 {
    rt.state.tab().map_or(0.0, |t| (t.view.layout.height - rt.state.viewport[1]).max(0.0))
}

/// The middle of the focused pane's pages.
fn middle(rt: &Rt) -> Result<(f32, f32), String> {
    let key = match &rt.state.split {
        Some(sp) if split::two(&rt.state) => format!("pane-body-{}", sp.focus),
        _ => "canvas".to_string(),
    };
    let r = rt.presented(&key).ok_or(format!("no {key}"))?.0;
    Ok((r[0] + r[2] * 0.5, r[1] + r[3] * 0.5))
}

/// How far a synced split's other pane is from where the focused one's place puts it, and
/// where that is.
fn off_sync(rt: &Rt) -> Option<(f32, f32)> {
    let s = &rt.state;
    let sp = s.split.as_ref().filter(|_| split::two(s))?;
    let (lock, tab, (_, other)) = (sp.sync?, s.tab()?, split::other_view(s)?);
    let lead = split::pos(&tab.view.layout, tab.view.scroll, s.viewport)?;
    let want = split::scroll_for(&other.layout, split::follow(lead, lock, sp.focus), other.viewport);
    Some(((want[1] - other.scroll[1]).abs(), want[1]))
}

/// A wheel's step or glide frame keeps a synced pane that followed following.
fn followed(rt: &Rt, was: Option<(f32, f32)>) -> Result<(), String> {
    if let (Some((before, _)), Some((now, want))) = (was, off_sync(rt))
        && before <= 1.0
        && now > 1.0
    {
        let at = split::other_view(&rt.state).map_or(0.0, |(_, v)| v.scroll[1]);
        return Err(format!("the synced pane stayed at {at} while the focused one's place puts it at {want}"));
    }
    Ok(())
}

/// One frame: a glide moves only toward where it goes and lands exactly there in time; with
/// none, nothing moves.
fn frame(rt: &mut Rt, t: &mut Track) -> Result<(), String> {
    let (was, synced) = (y(rt), off_sync(rt));
    rt.frame(FRAME);
    if t.goal.is_some() {
        followed(rt, synced)?;
    }
    framed(rt, t, was)
}

/// The view after a frame that began at `was`.
fn framed(rt: &Rt, t: &mut Track, was: f32) -> Result<(), String> {
    let now = y(rt);
    match t.goal {
        Some(g) => {
            t.since += 1;
            if now < was.min(g) - 0.5 || now > was.max(g) + 0.5 {
                return Err(format!("a glide from {was} to {g} went to {now}"));
            }
            if !gliding(rt) {
                if (now - g).abs() > 0.5 {
                    return Err(format!("a glide to {g} landed at {now}"));
                }
                t.goal = None;
            } else if t.since > LANDS_IN {
                return Err(format!("still gliding {} frames after its notch, at {now} for {g}", t.since));
            }
        }
        None if now != was => return Err(format!("the view moved by itself from {was} to {now}")),
        None if gliding(rt) => return Err("a glide with no notch".into()),
        None => {}
    }
    Ok(())
}

/// After something that isn't a notch: no glide carries on.
fn ended(rt: &Rt, t: &mut Track, what: &str) -> Result<(), String> {
    if gliding(rt) {
        return Err(format!("a glide carried on after {what}"));
    }
    t.goal = None;
    Ok(())
}

fn notch(rt: &mut Rt, t: &mut Track, down: bool, n: u8, planted: bool) -> Result<(), String> {
    let (x, yy) = middle(rt)?;
    let before = y(rt);
    let d = f32::from(n) * if down { 100.0 } else { -100.0 };
    let bottom = bottom(rt);
    let flying = t.goal.filter(|_| gliding(rt));
    let synced = off_sync(rt);
    // The frame that takes it starts it, on its clock; one on its way steps a frame first.
    rt.pointer_move(x, yy);
    rt.wheel_event(WheelEvent::new(0.0, -d).at(x, yy).notch(!planted));
    rt.frame(FRAME);
    let after = y(rt);
    followed(rt, synced)?;
    // In a precision touchpad's run (a frame either side of its end: either).
    let idle = t.precise_at.map(|at| rt.clock() - at);
    if idle.is_some_and(|i| i <= RUN_IDLE + 2.0 * FRAME) {
        let whole = (before + d).clamp(0.0, bottom);
        if !gliding(rt) && (after - whole).abs() <= 0.5 {
            t.precise_at = Some(rt.clock());
            t.goal = None;
            return Ok(());
        }
        if idle.is_some_and(|i| i <= RUN_IDLE - 2.0 * FRAME) {
            return Err(format!("a notch in a touchpad's run from {before} went to {after}, gliding {}, not 1:1 to {whole}", gliding(rt)));
        }
    }
    t.precise_at = None;
    // Under Reduce Motion it lands at once: where it goes is where the view is.
    let to = if t.reduced { Some(after) } else { rt.state.tab().and_then(|tab| tab.view.notch_to()).map(|to| to[1]) };
    let goal = match (flying, to) {
        // On from where the last was going.
        (Some(g), _) if (g - before) * d >= 0.0 => (g + d).clamp(0.0, bottom),
        // Back from where the view was, somewhere on the way it was going.
        (Some(g), Some(to)) => {
            let from = to - d;
            let edge = to <= 0.5 || to >= bottom - 0.5;
            if !edge && (from < before.min(g) - 0.5 || from > before.max(g) + 0.5) {
                return Err(format!("a notch back on the way from {before} to {g} goes to {to}, not {d} from where the view was"));
            }
            to
        }
        _ => (before + d).clamp(0.0, bottom),
    };
    if t.reduced {
        if gliding(rt) || (after - goal).abs() > 0.5 {
            return Err(format!("under Reduce Motion a notch from {before} to {goal} went to {after}, gliding {}", gliding(rt)));
        }
        t.goal = None;
        return Ok(());
    }
    if let Some(to) = to
        && (to - goal).abs() > 0.01
    {
        return Err(format!("a notch from {before} goes to {to}, not {goal}"));
    }
    // A quarter of what's left on its own frame: exactly, from rest.
    let first = before + (goal - before) * 0.25;
    if flying.is_none() && (after - first).abs() > 1.0 {
        return Err(format!("a notch from {before} to {goal} went to {after} on its frame, not a quarter of the way ({first})"));
    }
    // On a glide, its frame steps the old one first: a quarter of what's left from there, a
    // place on the old glide's way.
    if let Some(g) = flying {
        let mid = (after - goal * 0.25) / 0.75;
        if mid < before.min(g) - 1.0 || mid > before.max(g) + 1.0 {
            return Err(format!("a notch on a glide from {before} to {g} went to {after} on its frame, not a quarter of the way to {goal} from a place on that glide ({mid})"));
        }
    }
    if gliding(rt) {
        (t.goal, t.since) = (Some(goal), 0);
    } else if (after - goal).abs() > 0.5 {
        return Err(format!("a notch to {goal} stopped at {after}"));
    } else {
        t.goal = None;
    }
    Ok(())
}

fn apply(rt: &mut Rt, t: &mut Track, action: Action, planted: bool) -> Result<(), String> {
    match action {
        Action::Notch { down, n } => notch(rt, t, down, n, planted)?,
        Action::Frames { n } => {
            for _ in 0..n {
                frame(rt, t)?;
            }
        }
        Action::Trackpad { dy } => {
            let (x, yy) = middle(rt)?;
            rt.pointer_move(x, yy);
            rt.wheel_event(WheelEvent::new(0.0, f32::from(dy)).at(x, yy).precise(true));
            rt.frame(FRAME);
            t.precise_at = Some(rt.clock());
            ended(rt, t, "a trackpad's scroll")?;
        }
        Action::Jump { page } => {
            rt.state.go_to_page(usize::from(page), None);
            rt.invalidate();
            ended(rt, t, "a jump to a page")?;
        }
        Action::Zoom { up } => {
            let (was, laid) = (y(rt), size(rt));
            rt.key(KeyEvent { key: Key::Text(if up { "+" } else { "-" }.into()), mods: primary_mod() });
            rt.frame(FRAME);
            // A zoom at its end of the ladder leaves the layout, and a glide in it, be.
            if size(rt) != laid {
                ended(rt, t, "a zoom")?;
            } else {
                framed(rt, t, was)?;
            }
        }
        Action::Press => {
            // Beside the pages, clear of their links.
            let (_, yy) = middle(rt)?;
            let x = rt.presented("canvas").ok_or("no canvas")?.0[0] + 2.0;
            rt.pointer_move(x, yy);
            rt.pointer_down(x, yy);
            rt.frame(FRAME);
            ended(rt, t, "a press")?;
            rt.cancel_pointer();
            frame(rt, t)?;
        }
        Action::Reduce { on } => {
            rt.set_system_reduced_motion(on);
            rt.invalidate();
            frame(rt, t)?;
            if rt.state.reduced_motion.get() != on {
                return Err(format!("the app didn't see Reduce Motion turn {}", if on { "on" } else { "off" }));
            }
            t.reduced = on;
        }
        Action::Split => {
            while t.goal.is_some() {
                frame(rt, t)?;
            }
            split::separate(&mut rt.state);
            split::toggle(&mut rt.state);
            split::pick_this(&mut rt.state);
            if !split::synced(&rt.state) {
                split::toggle_sync(&mut rt.state);
            }
            settle(rt);
            if !split::synced(&rt.state) {
                return Err("the split didn't sync".into());
            }
        }
    }
    Ok(())
}

impl Host for WheelGlide {
    type App = Glide;
    type Action = Action;
    type Reply = ();
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Glide, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        write_fixtures(&dir)?;
        let app = Desktop::start(dir.clone())?;
        app.run(move |rt| {
            rt.state.open_path(dir.join(name(MULTI)));
            settle(rt);
            finish_tiles(&mut rt.state)?;
            settle(rt);
            Ok(snap(rt))
        })
        .map_err(|e| Failure::assert(HOST, e))?;
        Ok(Glide { app, track: Arc::default() })
    }

    fn act(&self, app: &mut Glide, action: Action, ctx: &HostCtx) -> Result<(), Failure> {
        let planted = ctx.bug.as_deref() == Some(BUG);
        let track = app.track.clone();
        app.app
            .run(move |rt| {
                let mut t = track.lock().map_err(|_| "the track is poisoned".to_string())?;
                apply(rt, &mut t, action, planted)?;
                Ok(snap(rt))
            })
            .map(drop)
            .map_err(|e| Failure::assert(HOST, e))
    }
}

impl Test for WheelGlide {
    type State = usize;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("A mouse wheel's notches glide to exactly where they go, add up, turn back, end on a trackpad, a key, a jump, a zoom or a press, land at once under Reduce Motion, and a synced pane follows every frame".into()),
            max_steps: Some(24),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, WheelGlide)
    }

    fn state(&self) -> usize {
        0
    }

    fn choices(&self, _: &World<'_, usize>) -> Vec<Choice<Action>> {
        use Action::*;
        let mut c = Vec::new();
        for down in [true, false] {
            c.push(Choice::exact(Notch { down, n: 1 }).weight(if down { 10 } else { 5 }));
            c.push(Choice::exact(Notch { down, n: 3 }).weight(2));
            c.push(Choice::exact(Zoom { up: down }).weight(1));
            c.push(Choice::exact(Reduce { on: down }).weight(1));
        }
        for n in [1, 3, 8, 20] {
            c.push(Choice::exact(Frames { n }).weight(5));
        }
        c.push(Choice::exact(Trackpad { dy: -40 }).weight(2));
        c.push(Choice::exact(Jump { page: 3 }).weight(2));
        c.push(Choice::exact(Jump { page: 0 }).weight(1));
        c.push(Choice::exact(Press).weight(2));
        c.push(Choice::exact(Split).weight(1));
        c
    }

    fn act(&self, w: &mut World<'_, usize>, action: Action) -> Result<(), Failure> {
        *w.state += 1;
        w.send(HOST, action);
        Ok(())
    }
}
