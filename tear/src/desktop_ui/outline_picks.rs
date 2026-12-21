//! Outline entries picked together, as file managers pick them, through the real app on Rune's
//! headless Runtime: plain, Ctrl (⌘) and Shift clicks on the rows, ⇧↑ and ⇧↓, Esc, right-clicks and
//! their menus, Delete, drags, folding, the filter, undo and redo, and a second document's tab.
//! The model names entries by title (each document's are unique) and keeps the picks, the
//! anchor and whose tab they're on. After every step: what's picked is exactly the model's and
//! only ever rows listed (never one folded into a closed entry or filtered out), another tab
//! shows none of them, picking never moves the view, a delete or a drag is one undo step, a
//! drag moves every row picked with its children and lands them together in their order, and
//! undo and redo bring the entries back.
//!
//! --plant-bug keeps the rows picked when their parent folds, as the first version of this did:
//! a Delete then takes entries the reader can't see.

use super::{FRAME, Pdf, WINDOW, settle};
use crate::common;
use reader_desktop::app::App;
use reader_desktop::edit::{self, bookmarks};
use reader_desktop::rune::{Env, Key, KeyEvent, Mods, PhysicalInput, Runtime, TextEdit};
use reader_desktop::{commands, outline, own_menu};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

const HOST: &str = "desktop-ui-outline-picks";
const BUG: &str = "outline-picks-folded-kept";
const NAMES: [&str; 2] = ["outline-a.pdf", "outline-b.pdf"];
/// Both documents' entries, depth-first, with their depths: the same titles, so a pick that
/// leaked from one tab to the other would show on the same rows.
const ENTRIES: [(&str, usize); 7] = [("One", 0), ("Two", 0), ("Two-x", 1), ("Two-x-y", 2), ("Two-z", 1), ("Six", 0), ("Six-x", 1)];
const NEEDLES: [&str; 3] = ["x", "z", "o"];

/// Three pages and the outline above, every entry open.
fn outline_pdf() -> Vec<u8> {
    let mut p = Pdf::new();
    p.str(1, "<< /Type /Catalog /Pages 2 0 R /Outlines 10 0 R /PageMode /UseOutlines >>");
    p.str(2, "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>");
    for (i, at) in [3, 4, 5].into_iter().enumerate() {
        p.str(at, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Resources << /Font << /F1 9 0 R >> >> /Contents {} 0 R >>", 6 + i));
        p.str(6 + i, super::stream(&super::page_text(&format!("Page {}", i + 1)), ""));
    }
    p.str(9, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
    p.str(10, "<< /Type /Outlines /First 11 0 R /Last 16 0 R /Count 7 >>");
    p.str(11, "<< /Title (One) /Parent 10 0 R /Next 12 0 R /Dest [3 0 R /Fit] >>");
    p.str(12, "<< /Title (Two) /Parent 10 0 R /Prev 11 0 R /Next 16 0 R /First 13 0 R /Last 15 0 R /Count 3 /Dest [4 0 R /Fit] >>");
    p.str(13, "<< /Title (Two-x) /Parent 12 0 R /Next 15 0 R /First 14 0 R /Last 14 0 R /Count 1 /Dest [4 0 R /XYZ 0 500 0] >>");
    p.str(14, "<< /Title (Two-x-y) /Parent 13 0 R /Dest [5 0 R /Fit] >>");
    p.str(15, "<< /Title (Two-z) /Parent 12 0 R /Prev 13 0 R /Dest [5 0 R /Fit] >>");
    p.str(16, "<< /Title (Six) /Parent 10 0 R /Prev 12 0 R /First 17 0 R /Last 17 0 R /Count 1 /Dest [5 0 R /XYZ 0 400 0] >>");
    p.str(17, "<< /Title (Six-x) /Parent 16 0 R /Dest [5 0 R /Fit] >>");
    p.finish()
}

type Rows = Vec<(String, usize)>;

fn fixture_rows() -> Rows {
    ENTRIES.iter().map(|&(t, d)| (t.to_string(), d)).collect()
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Action {
    /// A plain click on listed row \`i\`: it alone, and its page.
    Click(u8),
    /// Ctrl (⌘) click.
    Ctrl(u8),
    Shift(u8),
    CtrlShift(u8),
    /// A right-click; its menu closed, or its Delete picked.
    Right(u8),
    RightDelete(u8),
    /// ⇧↓ or ⇧↑, the keyboard on the outline.
    ShiftKey { down: bool },
    Escape,
    /// Bookmarks ▸ Delete bookmark.
    Delete,
    /// Listed row \`from\` dropped where listed row \`to\` is.
    Drag { from: u8, to: u8 },
    /// Listed row \`i\`'s disclosure arrow.
    Fold(u8),
    Filter(u8),
    FilterClear,
    /// The other document's tab.
    Switch,
    Undo,
    Redo,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Snap {
    active: usize,
    rows: Rows,
    listed: Vec<String>,
    /// The rows picked together, in row order.
    picks: Vec<String>,
    /// The entry Delete and ⇧↑/⇧↓ act on with none picked, and the row it shows on.
    target: Option<String>,
    highlight: Option<String>,
    page: usize,
    /// The entry last pressed is still pinned on this page (the highlight hasn't followed it).
    pinned: bool,
    /// Edits made and undone on the active tab's document.
    steps: usize,
    redo: bool,
    filtering: bool,
    /// The items of a menu a right-click opened in this step.
    menu: Option<Vec<String>>,
    error: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Model {
    active: usize,
    started: bool,
    rows: [Rows; 2],
    undo: [Vec<Rows>; 2],
    redo: [Vec<Rows>; 2],
    /// The picks, where a Shift run starts, and the tab they're on.
    owner: Option<usize>,
    picks: BTreeSet<String>,
    anchor: Option<String>,
    filter: Option<String>,
    /// The keyboard is on an outline row (while filtering, the filter's field keeps it).
    focus: bool,
    /// From the last snapshot: the rows listed, the entry acted on and the one highlighted, the page.
    listed: Vec<String>,
    target: Option<String>,
    highlight: Option<String>,
    page: usize,
    pinned: bool,
    /// What this step's check holds the app to besides the model.
    expect: Expect,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Expect {
    /// The page stays (picking never moves the view).
    page: Option<usize>,
    target: Option<String>,
    menu: Option<Vec<String>>,
    /// A drag: the entries before it, the rows it moves (titles of each moved subtree's top),
    /// whether it moves several, and the row dragged.
    drag: Option<(Rows, Vec<String>, bool, String)>,
}

impl Model {
    fn index(&self, title: &str) -> Option<usize> {
        self.rows[self.active].iter().position(|(t, _)| t == title)
    }
    fn picks_here(&self) -> BTreeSet<String> {
        if self.owner == Some(self.active) { self.picks.clone() } else { BTreeSet::new() }
    }
    /// The anchor while it's what's highlighted (rows picked, or its pin still on the page), as
    /// listed: one folded away is the closed entry it's in.
    fn anchor_here(&self) -> Option<String> {
        let live = !self.picks_here().is_empty() || self.pinned;
        self.anchor.as_deref().filter(|_| live && self.owner == Some(self.active)).and_then(|a| self.listed_at(a))
    }
    /// The listed row at or above entry `t`.
    fn listed_at(&self, t: &str) -> Option<String> {
        let ti = self.index(t)?;
        self.listed.iter().rfind(|l| self.index(l).is_some_and(|li| li <= ti)).cloned()
    }
    fn set_picks(&mut self, picks: BTreeSet<String>, anchor: Option<String>) {
        (self.picks, self.anchor, self.owner) = (picks, anchor, Some(self.active));
    }
    /// The run of listed rows between two entries, by their rows.
    fn run(&self, a: &str, b: &str) -> BTreeSet<String> {
        let (Some(x), Some(y)) = (self.index(a), self.index(b)) else { return BTreeSet::new() };
        let (lo, hi) = (x.min(y), x.max(y));
        self.listed.iter().filter(|t| self.index(t).is_some_and(|i| (lo..=hi).contains(&i))).cloned().collect()
    }
    /// A press with Ctrl or Shift (or both) on \`r\`, as \`outline::press\`.
    fn press(&mut self, r: &str, cmd: bool, shift: bool) {
        let from = self.highlight.clone();
        let anchor = self.anchor_here().or(from.clone()).unwrap_or(r.to_string());
        let mut picks = self.picks_here();
        if picks.is_empty() {
            picks.extend(from);
        }
        if shift {
            let run = self.run(&anchor, r);
            if cmd { picks.extend(run) } else { picks = run }
        } else if !picks.remove(r) {
            picks.insert(r.to_string());
        }
        let shown = if picks.contains(r) { Some(r.to_string()) } else { picks.iter().max_by_key(|t| self.index(t)).cloned() };
        self.expect.target = shown;
        self.set_picks(picks, Some(if shift { anchor } else { r.to_string() }));
        self.expect.page = Some(self.page);
    }
    /// One entry alone, as a click or a right-click picks it.
    fn pick_one(&mut self, r: &str) {
        self.set_picks(BTreeSet::new(), Some(r.to_string()));
        self.expect.target = Some(r.to_string());
    }
    /// An edit to the entries: the old ones kept for undo; picks and the anchor go.
    fn edited(&mut self, rows: Rows) {
        let t = self.active;
        if rows != self.rows[t] {
            let old = std::mem::replace(&mut self.rows[t], rows);
            self.undo[t].push(old);
            self.redo[t].clear();
            self.entries_changed();
        }
    }
    fn entries_changed(&mut self) {
        if self.owner == Some(self.active) {
            self.picks.clear();
            self.anchor = None;
        }
    }
    /// The entries without \`gone\` and everything under them.
    fn without(&self, gone: &BTreeSet<String>) -> Rows {
        let mut out = Vec::new();
        let mut skip: Option<usize> = None;
        for (t, d) in &self.rows[self.active] {
            if skip.is_some_and(|s| *d > s) {
                continue;
            }
            skip = None;
            if gone.contains(t) {
                skip = Some(*d);
                continue;
            }
            out.push((t.clone(), *d));
        }
        out
    }
    fn delete(&mut self, gone: BTreeSet<String>) {
        if !gone.is_empty() {
            let rows = self.without(&gone);
            self.edited(rows);
        }
    }
}

type Rt = Runtime<App>;
type Job = Box<dyn FnOnce(&mut Rt) -> Result<Snap, String> + Send>;

enum Cmd {
    Run(Job, Sender<Result<Snap, String>>),
    Close(Sender<()>),
}

pub(super) struct PicksApp {
    tx: Sender<Cmd>,
    join: Option<std::thread::JoinHandle<()>>,
    bug: bool,
    /// The menu the last step's right-click opened, for the snapshot after it.
    menu: std::cell::RefCell<Option<Vec<String>>>,
}

impl PicksApp {
    fn start(dir: PathBuf, bug: bool) -> Result<Self, Failure> {
        for n in NAMES {
            std::fs::write(dir.join(n), outline_pdf()).map_err(|e| Failure::assert("fixture", e.to_string()))?;
        }
        let (tx, rx) = channel();
        let (ready, built) = channel();
        let join = std::thread::Builder::new().name(HOST.into()).spawn(move || owner(dir, rx, ready)).map_err(|e| Failure::assert("outline-picks/thread", e.to_string()))?;
        built.recv().map_err(|_| Failure::assert("outline-picks/start", "the app's thread stopped while starting"))??;
        Ok(Self { tx, join: Some(join), bug, menu: Default::default() })
    }

    fn run<F>(&self, f: F) -> Result<Snap, String>
    where
        F: FnOnce(&mut Rt) -> Result<Snap, String> + Send + 'static,
    {
        let (out, reply) = channel();
        self.tx.send(Cmd::Run(Box::new(f), out)).map_err(|_| "the app's thread is gone".to_string())?;
        reply.recv().map_err(|_| "the app's thread stopped".to_string())?
    }
}

impl Drop for PicksApp {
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
    // SAFETY: tear runs one trial at a time in this host process, and this thread is it.
    unsafe {
        std::env::set_var("RUNE_DIRS_ROOT", dir.join("dirs"));
        std::env::set_var("READER_GPU", "0");
    }
    reader_desktop::init_headless_process();
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let app = reader_desktop::build_headless_app(WINDOW);
        let mut rt = app.headless_runtime(WINDOW, Env::new(false, 1.0));
        rt.frame(FRAME);
        for n in NAMES {
            rt.state.open_path(dir.join(n));
        }
        rt.state.activate(0);
        rt.state.sidebar = true;
        edit::show_panel(&mut rt.state, edit::Panel::Outline);
        settle(&mut rt);
        rt
    }));
    let Ok(mut rt) = built else {
        let _ = ready.send(Err(Failure::assert("outline-picks/start", "a panic starting the app")));
        return;
    };
    if ready.send(Ok(())).is_err() {
        return;
    }
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Run(job, out) => {
                let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut rt))).unwrap_or_else(|_| Err("a panic in the app".into()));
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

fn snap_of(rt: &mut Rt, menu: Option<Vec<String>>) -> Result<Snap, String> {
    let s = &rt.state;
    let t = s.tab().ok_or("no tab")?;
    let title = |r: usize| t.outline.get(r).map(|o| o.title.clone());
    let target = bookmarks::target(s);
    Ok(Snap {
        active: s.active,
        rows: t.outline.iter().map(|o| (o.title.clone(), o.depth)).collect(),
        listed: t.ov.shown.iter().filter_map(|&r| title(r as usize)).collect(),
        picks: outline::picks(s).iter().filter_map(|&r| title(r)).collect(),
        target: target.and_then(title),
        highlight: target.and_then(|p| t.ov.listed_at(p)).and_then(|i| t.ov.shown.get(i)).and_then(|&r| title(r as usize)),
        page: t.view.vis.current,
        pinned: s.edit.ol.selected_at == Some((t.id, t.view.vis.current)),
        steps: t.edit.editor.as_ref().map_or(0, |e| e.doc.history().len()),
        redo: edit::can_redo(s),
        filtering: outline::filtering(s),
        menu,
        error: s.edit.error.clone(),
    })
}

/// Holds \`mods\` for \`f\`, as a person holds a key while clicking or typing.
fn holding(rt: &mut Rt, mods: Mods, f: impl FnOnce(&mut Rt) -> Result<(), String>) -> Result<(), String> {
    rt.physical_with_fallback(PhysicalInput::Modifiers(mods), None);
    let r = f(rt);
    rt.physical_with_fallback(PhysicalInput::Modifiers(Mods::default()), None);
    r
}

fn primary() -> Mods {
    if cfg!(target_os = "macos") { Mods { cmd: true, ..Mods::default() } } else { Mods { cmd: true, ctrl: true, ..Mods::default() } }
}

fn row_at(rt: &Rt, i: u8) -> Result<(f32, f32), String> {
    rt.find(&format!("o{i}")).ok_or_else(|| format!("listed row {i} isn't shown"))
}

fn click(rt: &mut Rt, i: u8, mods: Mods) -> Result<(), String> {
    holding(rt, mods, |rt| {
        let (x, y) = row_at(rt, i)?;
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(FRAME);
        Ok(())
    })
}

fn right(rt: &mut Rt, i: u8) -> Result<Vec<String>, String> {
    let (x, y) = row_at(rt, i)?;
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    rt.frame(FRAME);
    let menu = rt.state.own_menu.as_ref().ok_or("a right-click on a row opened no menu")?;
    Ok(menu.item_ids().into_iter().map(String::from).collect())
}

/// The row listed \`i\`th, as the app lists it now.
fn listed_row(rt: &Rt, i: u8) -> Result<usize, String> {
    rt.state.tab().and_then(|t| t.ov.shown.get(i as usize)).map(|&r| r as usize).ok_or_else(|| format!("no listed row {i}"))
}

fn apply(rt: &mut Rt, action: Action, bug: bool) -> Result<Snap, String> {
    let mut menu = None;
    match action {
        Action::Click(i) => {
            click(rt, i, Mods::default())?;
            // A second plain click on the row just clicked is a double-click, which renames it:
            // put away, as clicking elsewhere would (renaming is another suite's).
            if rt.state.edit.ol.renaming.is_some() {
                bookmarks::rename_cancel(&mut rt.state);
            }
        }
        Action::Ctrl(i) => click(rt, i, primary())?,
        Action::Shift(i) => click(rt, i, Mods { shift: true, ..Mods::default() })?,
        Action::CtrlShift(i) => click(rt, i, Mods { shift: true, ..primary() })?,
        Action::Right(i) => {
            menu = Some(right(rt, i)?);
            rt.state.own_menu = None;
        }
        Action::RightDelete(i) => {
            menu = Some(right(rt, i)?);
            if !rt.state.own_menu.as_ref().is_some_and(|o| o.has_item("delete")) {
                return Err("the row's menu has no Delete".into());
            }
            rt.update(|s, tx| {
                own_menu::Open::select(s, "delete", tx);
            });
        }
        Action::ShiftKey { down } => holding(rt, Mods { shift: true, ..Mods::default() }, |rt| {
            rt.key(KeyEvent { key: if down { Key::Down } else { Key::Up }, mods: Mods { shift: true, ..Mods::default() } });
            rt.frame(FRAME);
            Ok(())
        })?,
        Action::Escape => {
            rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
            rt.frame(FRAME);
        }
        Action::Delete => {
            let c = commands::by_id("delete-bookmark").ok_or("no Bookmarks ▸ Delete bookmark")?;
            if c.is_enabled(&rt.state) {
                rt.update(|s, tx| c.run(s, tx));
            }
        }
        Action::Drag { from, to } => rt.update(|s, _| bookmarks::drop_row(s, from as usize, to as usize)),
        Action::Fold(i) => {
            let r = listed_row(rt, i)?;
            let kept = rt.state.edit.ol.picks.clone();
            rt.update(|s, _| outline::toggle(s, r, false));
            if bug {
                // The planted fault: the picks stay on rows the fold hid.
                rt.state.edit.ol.picks = kept;
            }
        }
        Action::Filter(n) => rt.update(|s, tx| {
            outline::filter_open(s, tx);
            s.edit.ol.filter = TextEdit::new(NEEDLES[n as usize % NEEDLES.len()]);
            outline::filter_changed(s);
        }),
        Action::FilterClear => rt.update(outline::filter_close),
        Action::Switch => {
            if outline::filtering(&rt.state) {
                rt.update(outline::filter_close);
            }
            let to = 1 - rt.state.active;
            rt.state.activate(to);
        }
        Action::Undo => rt.update(|s, _| edit::undo(s)),
        Action::Redo => rt.update(|s, _| edit::redo(s)),
    }
    settle(rt);
    snap_of(rt, menu)
}

pub(super) struct OutlinePicksHost;

impl Host for OutlinePicksHost {
    type App = PicksApp;
    type Action = Action;
    type Reply = Snap;
    type Snap = Snap;

    fn open(&self, ctx: &HostCtx) -> Result<PicksApp, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        PicksApp::start(dir, ctx.bug.as_deref() == Some(BUG))
    }

    fn act(&self, app: &mut PicksApp, action: Action, _ctx: &HostCtx) -> Result<Snap, Failure> {
        let bug = app.bug;
        let snap = app.run(move |rt| apply(rt, action, bug)).map_err(|e| Failure::assert(HOST, e))?;
        *app.menu.borrow_mut() = snap.menu.clone();
        Ok(snap)
    }

    fn observe(&self, app: &PicksApp, _ctx: &HostCtx) -> Option<Snap> {
        let menu = app.menu.borrow().clone();
        app.run(move |rt| snap_of(rt, menu)).ok()
    }
}

fn snapshot(w: &World<'_, Model>) -> Option<Snap> {
    w.snapshot(HOST).cloned().and_then(|v| serde_json::from_value(v).ok())
}

pub(super) struct OutlinePicks;

impl Test for OutlinePicks {
    type State = Model;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("Outline entries picked together with Ctrl (⌘) and Shift, as file managers pick them: only rows listed, per tab, deleted and dragged as one undoable edit".into()),
            max_steps: Some(30),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, OutlinePicksHost)
    }

    fn state(&self) -> Model {
        Model { rows: [fixture_rows(), fixture_rows()], listed: ENTRIES.iter().map(|e| e.0.to_string()).collect(), ..Model::default() }
    }

    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<Action>> {
        let m = &*w.state;
        // The rows listed now: the last step's, as the app showed them.
        let n = snapshot(w).map_or(m.listed.len(), |s| s.listed.len()) as u8;
        let mut out = vec![Choice::exact(Action::Switch).weight(1), Choice::exact(Action::Delete).weight(2), Choice::exact(Action::Undo).weight(2), Choice::exact(Action::Redo).weight(1)];
        for i in 0..n {
            out.push(Choice::exact(Action::Click(i)).weight(2));
            out.push(Choice::exact(Action::Ctrl(i)).weight(3));
            out.push(Choice::exact(Action::Shift(i)).weight(2));
            out.push(Choice::exact(Action::CtrlShift(i)).weight(1));
            out.push(Choice::exact(Action::Right(i)).weight(1));
            out.push(Choice::exact(Action::RightDelete(i)).weight(1));
            if m.filter.is_none() {
                out.push(Choice::exact(Action::Fold(i)).weight(1));
                for to in (0..n).filter(|&to| to != i) {
                    out.push(Choice::exact(Action::Drag { from: i, to }).weight(1));
                }
            }
        }
        if m.focus {
            out.push(Choice::exact(Action::ShiftKey { down: true }).weight(2));
            out.push(Choice::exact(Action::ShiftKey { down: false }).weight(2));
            out.push(Choice::exact(Action::Escape).weight(2));
        }
        if m.filter.is_some() {
            out.push(Choice::exact(Action::FilterClear).weight(1));
        } else {
            for i in 0..NEEDLES.len() as u8 {
                out.push(Choice::exact(Action::Filter(i)).weight(1));
            }
        }
        out
    }

    fn act(&self, w: &mut World<'_, Model>, action: Action) -> Result<(), Failure> {
        let snap = snapshot(w);
        let m = &mut *w.state;
        // What the app showed after the last step (checked against the model then): the rows a
        // drag left, the rows listed, the entry acted on, the page.
        if let Some(s) = snap {
            let t = m.active;
            if let Some((before, _, many, f)) = m.expect.drag.take()
                && s.steps > m.undo[t].len()
            {
                // One edit: several rows picked stay picked, the row dragged the anchor; one row
                // alone leaves entries that are other rows.
                let changed = s.rows != before;
                m.undo[t].push(before);
                m.redo[t].clear();
                if many {
                    m.anchor = Some(f);
                } else if changed {
                    m.entries_changed();
                }
            }
            m.rows[t] = s.rows;
            // A fold or the filter dropped the picks it hid (checked then).
            if m.owner == Some(t) {
                m.picks.retain(|p| s.listed.contains(p));
            }
            (m.listed, m.target, m.highlight, m.page, m.pinned) = (s.listed, s.target, s.highlight, s.page, s.pinned);
        }
        m.expect = Expect::default();
        let title = |m: &Model, i: u8| m.listed.get(i as usize).cloned().ok_or_else(|| Failure::assert("listed", format!("no listed row {i}")));
        match action {
            Action::Click(i) => {
                let r = title(m, i)?;
                m.pick_one(&r);
                m.focus = m.filter.is_none();
            }
            Action::Ctrl(i) => {
                m.press(&title(m, i)?, true, false);
                m.focus = m.filter.is_none();
            }
            Action::Shift(i) => {
                m.press(&title(m, i)?, false, true);
                m.focus = m.filter.is_none();
            }
            Action::CtrlShift(i) => {
                m.press(&title(m, i)?, true, true);
                m.focus = m.filter.is_none();
            }
            Action::Right(i) | Action::RightDelete(i) => {
                let r = title(m, i)?;
                let picks = m.picks_here();
                let many = picks.len() > 1 && picks.contains(&r);
                m.expect.menu = Some(if many { vec!["delete".into()] } else { vec!["rename".into(), "retarget".into(), "delete".into()] });
                if !many {
                    m.pick_one(&r);
                }
                m.focus = false;
                if matches!(action, Action::RightDelete(_)) {
                    m.expect.target = None;
                    m.delete(if many { picks } else { [r].into() });
                } else {
                    m.expect.page = Some(m.page);
                }
            }
            Action::ShiftKey { down } => {
                // From the entry acted on, as listed: the row before or after it.
                let end = m.target.clone().and_then(|t| m.listed_at(&t)).and_then(|l| m.listed.iter().position(|x| *x == l));
                let to = end.and_then(|e| if down { e.checked_add(1) } else { e.checked_sub(1) }).and_then(|j| m.listed.get(j).cloned());
                match to {
                    Some(r) => m.press(&r, false, true),
                    None => m.expect.page = Some(m.page),
                }
            }
            Action::Escape => {
                if !m.picks_here().is_empty() {
                    m.picks.clear();
                }
                m.expect.page = Some(m.page);
            }
            Action::Delete => {
                let picks = m.picks_here();
                let gone = if picks.is_empty() { m.target.clone().into_iter().collect() } else { picks };
                m.delete(gone);
                m.focus = false;
            }
            Action::Drag { from, to } => {
                let f = title(m, from)?;
                title(m, to)?;
                let picks = m.picks_here();
                let many = picks.len() > 1 && picks.contains(&f);
                let moved: BTreeSet<String> = if many { picks } else { [f.clone()].into() };
                // The tops of the subtrees moved: a row under another one moved goes with it.
                let rows = &m.rows[m.active];
                let mut tops = Vec::new();
                let mut under: Option<usize> = None;
                for (t, d) in rows {
                    if under.is_some_and(|u| *d > u) {
                        continue;
                    }
                    under = None;
                    if moved.contains(t) {
                        tops.push(t.clone());
                        under = Some(*d);
                    }
                }
                m.expect.drag = Some((rows.clone(), tops, many, f));
                m.focus = false;
            }
            Action::Fold(_) => {
                m.expect.page = Some(m.page);
                m.focus = false;
            }
            Action::Filter(n) => {
                m.filter = Some(NEEDLES[n as usize % NEEDLES.len()].to_string());
                m.focus = false;
                m.expect.page = Some(m.page);
            }
            Action::FilterClear => {
                m.filter = None;
                m.focus = false;
                m.expect.page = Some(m.page);
            }
            Action::Switch => {
                m.filter = None;
                m.active = 1 - m.active;
                m.focus = false;
            }
            Action::Undo | Action::Redo => {
                let t = m.active;
                let (from, to) = if matches!(action, Action::Undo) { (&mut m.undo[t], &mut m.redo[t]) } else { (&mut m.redo[t], &mut m.undo[t]) };
                if let Some(rows) = from.pop() {
                    let old = std::mem::replace(&mut m.rows[t], rows);
                    let changed = old != m.rows[t];
                    to.push(old);
                    if changed {
                        m.entries_changed();
                    }
                }
                m.focus = false;
            }
        }
        w.send(HOST, action);
        Ok(())
    }

    fn check(&self, w: &World<'_, Model>) -> Result<(), Failure> {
        let snap: Snap = serde_json::from_value(w.snapshot(HOST).cloned().unwrap_or(Value::Null)).map_err(|e| Failure::assert("snapshot", e.to_string()))?;
        let m = &*w.state;
        let fail = |name: &str, what: String| Err(Failure::assert(name, format!("{what}; app: {snap:?}")));
        if let Some(e) = &snap.error {
            return fail("no-error", format!("an edit failed: {e}"));
        }
        if snap.active != m.active {
            return fail("active-tab", format!("tab {} should show", m.active));
        }
        let picks: BTreeSet<String> = snap.picks.iter().cloned().collect();
        if let Some(hidden) = snap.picks.iter().find(|p| !snap.listed.contains(p)) {
            return fail("only-listed", format!("{hidden:?} is picked but not listed (folded away or filtered out)"));
        }
        if let Some(n) = &m.filter {
            let want = filtered(&snap.rows, n);
            if snap.listed != want {
                return fail("filter", format!("the filter {n:?} should list {want:?}"));
            }
        }
        if let Some(p) = m.expect.page
            && snap.page != p
        {
            return fail("view-stays", format!("picking moved the view from page {p}"));
        }
        if m.expect.menu.is_some() && snap.menu != m.expect.menu {
            return fail("menu", format!("the right-click menu should offer {:?}", m.expect.menu));
        }
        let t = m.active;
        if let Some((before, tops, many, _)) = &m.expect.drag {
            // Refused (nothing changed), or one edit that moved the subtrees together.
            if snap.rows == *before {
                if snap.steps != m.undo[t].len() && snap.steps != m.undo[t].len() + 1 {
                    return fail("drag-steps", "a drag is one edit at most".into());
                }
            } else {
                if snap.steps != m.undo[t].len() + 1 {
                    return fail("drag-steps", "a drag is one undo step".into());
                }
                drag_moved(before, &snap.rows, tops).map_err(|e| Failure::assert("drag", format!("{e}; app: {snap:?}")))?;
            }
            // Several picked stay picked where they land; one row moved alone leaves none.
            let want = if *many || snap.rows == *before { m.picks_here() } else { BTreeSet::new() };
            if picks != want {
                return fail("drag-picks", format!("after the drag the picks should be {want:?}"));
            }
            return Ok(());
        }
        if snap.rows != m.rows[t] {
            return fail("entries", format!("the entries should be {:?}", m.rows[t]));
        }
        if snap.steps != m.undo[t].len() || snap.redo != !m.redo[t].is_empty() {
            return fail("undo-redo", format!("{} edits to undo and redo {}", m.undo[t].len(), !m.redo[t].is_empty()));
        }
        // A fold or a filter keeps the picks still listed and drops the rest.
        let want: BTreeSet<String> = m.picks_here().into_iter().filter(|p| snap.listed.contains(p)).collect();
        if picks != want {
            return fail("picks", format!("the picks should be {want:?}"));
        }
        if let Some(target) = &m.expect.target
            && snap.target.as_ref() != Some(target)
        {
            return fail("highlight", format!("{target:?} should be the entry acted on"));
        }
        Ok(())
    }
}

/// The rows a filter lists: those whose titles have \`needle\` (any case), and their parents.
fn filtered(rows: &Rows, needle: &str) -> Vec<String> {
    let mut keep = vec![false; rows.len()];
    let mut stack: Vec<usize> = Vec::new();
    for (i, (t, d)) in rows.iter().enumerate() {
        while stack.last().is_some_and(|&s| rows[s].1 >= *d) {
            stack.pop();
        }
        if t.to_lowercase().contains(needle) {
            keep[i] = true;
            for &s in &stack {
                keep[s] = true;
            }
        }
        stack.push(i);
    }
    rows.iter().zip(keep).filter(|(_, k)| *k).map(|((t, _), _)| t.clone()).collect()
}

/// A subtree: its rows from its top, depths from it.
fn subtree(rows: &Rows, top: &str) -> Option<Vec<(String, usize)>> {
    let i = rows.iter().position(|(t, _)| t == top)?;
    let d = rows[i].1;
    Some(std::iter::once(&rows[i]).chain(rows[i + 1..].iter().take_while(|(_, e)| *e > d)).map(|(t, e)| (t.clone(), e - d)).collect())
}

/// What a drag of the subtrees \`tops\` must leave: the same entries, each moved subtree whole, the
/// moved tops one after another under one parent in their order, and the rest as they were.
fn drag_moved(before: &Rows, after: &Rows, tops: &[String]) -> Result<(), String> {
    let mut a: Vec<&String> = before.iter().map(|(t, _)| t).collect();
    let mut b: Vec<&String> = after.iter().map(|(t, _)| t).collect();
    a.sort();
    b.sort();
    if a != b {
        return Err("the drag lost or doubled entries".into());
    }
    for top in tops {
        if subtree(before, top) != subtree(after, top) {
            return Err(format!("{top:?} didn't move with exactly its children"));
        }
    }
    // Together, in order: each top right after the previous one's subtree, at the same depth.
    let at = |t: &str| after.iter().position(|(x, _)| x == t);
    for pair in tops.windows(2) {
        let (Some(i), Some(j)) = (at(&pair[0]), at(&pair[1])) else { return Err("a moved entry is gone".into()) };
        let k = subtree(after, &pair[0]).map_or(1, |s| s.len());
        if j != i + k || after[i].1 != after[j].1 {
            return Err(format!("{:?} and {:?} didn't land together in their order", pair[0], pair[1]));
        }
    }
    // The entries not moved keep their order.
    let moved: BTreeSet<String> = tops.iter().flat_map(|t| subtree(before, t).unwrap_or_default()).map(|(x, _)| x).collect();
    fn rest<'a>(rows: &'a Rows, moved: &BTreeSet<String>) -> Vec<&'a str> {
        rows.iter().map(|(t, _)| t.as_str()).filter(|t| !moved.contains(*t)).collect()
    }
    if rest(before, &moved) != rest(after, &moved) {
        return Err("the entries not moved changed their order".into());
    }
    Ok(())
}
