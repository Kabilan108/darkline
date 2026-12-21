//! What a launch brings back, through the real app on Rune's headless Runtime, saving and reading
//! its session as a window does (`READER_SESSION`): Settings ▸ General's Reopen documents on launch
//! (#529) and Keep recent files (#522), flipped by their switches, around tabs opened and closed,
//! quits and crashes, and launches given files (a double-clicked PDF, `reader foo.pdf`). After
//! every step the tabs, the recent files, what the session on disk keeps and the thumbnails in
//! the cache are checked; after a launch, also that each unsaved change a crash left is offered
//! back, whatever the switches say.
//!
//! --plant-bug launches as before the switch: the tabs left open come back even when it's off.

use super::{FRAME, Pdf, WINDOW, page, page_text, settle, stream};
use crate::common;
use reader_desktop::app::App;
use reader_desktop::rune::{Env, Key, KeyEvent, Mods, Runtime};
use reader_ops::Bytes;
use reader_ops::edit::{self, Op, journal::Journal};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

const HOST: &str = "desktop-ui-launch-prefs";
const BUG: &str = "launch-prefs-reopen-ignored";
const NAMES: [&str; 3] = ["one.pdf", "two.pdf", "three.pdf"];
/// The settings this suite turns (config.rs), put back to their defaults around each trial: the
/// settings live in the process, as they do in the app.
const KEYS: [&str; 2] = ["reopen-documents", "recent-files"];

fn fixture(words: &str) -> Vec<u8> {
    let mut p = Pdf::new();
    p.str(1, "<< /Type /Catalog /Pages 2 0 R >>");
    p.str(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    p.str(3, page(600.0, 800.0, 5, 4, &[]));
    p.str(4, stream(&page_text(words), ""));
    p.str(5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
    p.finish()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) enum Action {
    /// A file opened (Open…, a drop): a tab of its own, or its tab again.
    Open(usize),
    /// The tab at this index closed.
    Close(usize),
    /// Settings ▸ General's switches, clicked.
    Reopen,
    Recents,
    /// The app ends, by Quit or a crash (no quit: unsaved changes on one file left in a journal),
    /// and launches again, given these files.
    Relaunch { crash: Option<usize>, files: Vec<usize> },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Model {
    reopen: bool,
    recents: bool,
    tabs: Vec<usize>,
    /// Newest first.
    recent: Vec<usize>,
    /// Files with a crash's unsaved changes waiting.
    journals: Vec<usize>,
    /// The last step was a launch.
    launched: bool,
}

impl Default for Model {
    fn default() -> Self {
        Model { reopen: true, recents: true, tabs: Vec::new(), recent: Vec::new(), journals: Vec::new(), launched: false }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Snap {
    reopen: bool,
    recents: bool,
    tabs: Vec<String>,
    recent: Vec<String>,
    /// What session.json keeps.
    saved_tabs: Vec<String>,
    saved_recent: Vec<String>,
    /// Thumbnails in the cache's `recent` folder (only waited for while the list is off).
    thumbs: usize,
    /// The files whose unsaved changes are offered back, after a launch.
    offered: Vec<String>,
    /// The question about them is open.
    offer: bool,
}

type Rt = Runtime<App>;
type Job = Box<dyn FnOnce(&mut Trial) -> Result<Snap, String> + Send>;

enum Cmd {
    Run(Job, Sender<Result<Snap, String>>),
    Close(Sender<()>),
}

/// The trial's app, relaunched in place.
struct Trial {
    dir: PathBuf,
    rt: Option<Rt>,
    bug: bool,
}

impl Trial {
    fn rt(&mut self) -> Result<&mut Rt, String> {
        self.rt.as_mut().ok_or_else(|| "no app running".to_string())
    }
}

pub(super) struct LaunchApp {
    tx: Sender<Cmd>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl LaunchApp {
    fn start(dir: PathBuf, bug: bool) -> Result<Self, Failure> {
        for (i, n) in NAMES.iter().enumerate() {
            std::fs::write(dir.join(n), fixture(&format!("Document {}", i + 1))).map_err(|e| Failure::assert("fixture", e.to_string()))?;
        }
        let (tx, rx) = channel();
        let (ready, built) = channel();
        let join = std::thread::Builder::new()
            .name(HOST.into())
            .spawn(move || owner(dir, bug, rx, ready))
            .map_err(|e| Failure::assert("launch-prefs/thread", e.to_string()))?;
        built.recv().map_err(|_| Failure::assert("launch-prefs/start", "the app's thread stopped while starting"))??;
        Ok(Self { tx, join: Some(join) })
    }

    fn run<F>(&self, f: F) -> Result<Snap, String>
    where
        F: FnOnce(&mut Trial) -> Result<Snap, String> + Send + 'static,
    {
        let (out, reply) = channel();
        self.tx.send(Cmd::Run(Box::new(f), out)).map_err(|_| "the app's thread is gone".to_string())?;
        reply.recv().map_err(|_| "the app's thread stopped".to_string())?
    }
}

impl Drop for LaunchApp {
    fn drop(&mut self) {
        if let Some(join) = self.join.take() {
            let (out, ack) = channel();
            let _ = self.tx.send(Cmd::Close(out));
            let _ = ack.recv();
            let _ = join.join();
        }
    }
}

/// The settings back to their defaults and the session switch off when the trial ends, however it
/// ends: the next suite in this process starts as it would have.
struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        defaults();
        // SAFETY: tear runs one trial at a time in this host process, and this thread is it.
        unsafe { std::env::remove_var("READER_SESSION") };
    }
}

fn defaults() {
    for k in KEYS {
        reader_desktop::config::set(k, None::<bool>);
    }
}

fn launch() -> Rt {
    let app = reader_desktop::build_headless_app(WINDOW);
    let mut rt = app.headless_runtime(WINDOW, Env::new(false, 1.0));
    rt.frame(FRAME);
    rt
}

fn owner(dir: PathBuf, bug: bool, rx: Receiver<Cmd>, ready: Sender<Result<(), Failure>>) {
    // SAFETY: tear runs one trial at a time in this host process, and this thread is it.
    unsafe {
        std::env::set_var("RUNE_DIRS_ROOT", dir.join("dirs"));
        std::env::set_var("READER_GPU", "0");
        // Headless runs keep a session only when asked: this suite is about it.
        std::env::set_var("READER_SESSION", "1");
    }
    let _restore = Restore;
    reader_desktop::init_headless_process();
    defaults();
    let built = std::panic::catch_unwind(launch);
    let Ok(rt) = built else {
        let _ = ready.send(Err(Failure::assert("launch-prefs/start", "a panic starting the app")));
        return;
    };
    let mut trial = Trial { dir, rt: Some(rt), bug };
    if ready.send(Ok(())).is_err() {
        return;
    }
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Run(job, out) => {
                let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut trial))).unwrap_or_else(|_| Err("a panic in the app".into()));
                let _ = out.send(res);
            }
            Cmd::Close(out) => {
                drop(trial.rt.take());
                let _ = out.send(());
                return;
            }
        }
    }
}

fn file(dir: &Path, i: usize) -> PathBuf {
    let p = dir.join(NAMES[i]);
    std::fs::canonicalize(&p).unwrap_or(p)
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Settings ▸ General, its switch clicked, Settings closed. The question about a crash's unsaved
/// changes, open since the launch, is closed first (Esc), as a person would: they're offered
/// again at the next launch.
fn click(rt: &mut Rt, key: &str) -> Result<(), String> {
    if rt.state.recovery.offer {
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        settle(rt);
        if rt.state.recovery.offer {
            return Err("Esc didn't close the question about unsaved changes".into());
        }
    }
    rt.update(|s, tx| reader_desktop::settings::open_at(s, "general", tx));
    settle(rt);
    rt.try_click(key).map_err(|e| format!("{key}: {e}"))?;
    settle(rt);
    rt.update(|s, tx| {
        if s.settings.open {
            reader_desktop::settings::open(s, tx);
        }
    });
    settle(rt);
    Ok(())
}

/// Unsaved changes to file `i` as a crash leaves them: its journal in the data folder.
fn crash_journal(dir: &Path, i: usize) -> Result<(), String> {
    let path = file(dir, i);
    let mut doc = edit::open(Arc::new(Bytes::open(&path).map_err(|e| e.to_string())?), None, Some(&path)).map_err(|e| e.to_string())?;
    doc.apply(Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).map_err(|e| e.to_string())?;
    let rec = reader_desktop::app::app_dirs().ok_or("no folders")?.data().join("recovery");
    std::fs::create_dir_all(&rec).map_err(|e| e.to_string())?;
    Journal::of(&doc, 0).map_err(|e| e.to_string())?.write(&rec).map_err(|e| e.to_string())?;
    Ok(())
}

fn apply(t: &mut Trial, action: Action, journals: bool) -> Result<Snap, String> {
    let dir = t.dir.clone();
    match action {
        Action::Open(i) => {
            let rt = t.rt()?;
            rt.state.open_path(file(&dir, i));
            settle(rt);
        }
        Action::Close(i) => {
            let rt = t.rt()?;
            rt.state.close_tab(i);
            settle(rt);
        }
        Action::Reopen => click(t.rt()?, "reopen-documents-switch")?,
        Action::Recents => click(t.rt()?, "recent-files-switch")?,
        Action::Relaunch { crash, files } => {
            let rt = t.rt.take().ok_or("no app running")?;
            let left: Vec<PathBuf> = rt.state.tabs.iter().map(|t| t.path.clone()).collect();
            match crash {
                Some(i) => crash_journal(&dir, i)?,
                // Quit, as the window's on_quit does.
                None => {
                    rt.state.save_session(true);
                    reader_desktop::recovery::flush(&rt.state);
                }
            }
            drop(rt);
            let mut rt = launch();
            if t.bug {
                // A launch that ignores the switch: the tabs left open come back.
                for p in left {
                    rt.state.open_path(p);
                }
            }
            // The files the launch was given (its arguments; the system's Open on macOS).
            for i in files {
                rt.state.open_path(file(&dir, i));
            }
            settle(&mut rt);
            // The journals are looked for on a worker once the first page is up.
            if journals {
                for _ in 0..400 {
                    if rt.state.recovery.offer {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    rt.frame(FRAME);
                }
            }
            t.rt = Some(rt);
        }
    }
    snap_of(t)
}

fn thumbs(dir: Option<&Path>) -> usize {
    dir.and_then(|d| std::fs::read_dir(d).ok()).map_or(0, |e| e.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "png")).count())
}

fn snap_of(t: &mut Trial) -> Result<Snap, String> {
    let rt = t.rt()?;
    let s = &rt.state;
    let dirs = reader_desktop::app::app_dirs().ok_or("no folders")?;
    let saved = reader_desktop::session::load(dirs.state()).unwrap_or_default();
    let recents = reader_desktop::recents::enabled();
    let cache = dirs.cache().join("recent");
    // The worker clears the thumbnails after any it's still making.
    let mut n = thumbs(Some(&cache));
    if !recents {
        for _ in 0..400 {
            if n == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            n = thumbs(Some(&cache));
        }
    }
    let mut offered: Vec<String> = s.recovery.found.iter().map(|f| name(f.journal.document_path())).collect();
    offered.sort();
    offered.dedup();
    Ok(Snap {
        reopen: reader_desktop::session::reopens(),
        recents,
        tabs: s.tabs.iter().map(|t| name(&t.path)).collect(),
        recent: s.recent.iter().map(|p| name(p)).collect(),
        saved_tabs: saved.tabs.iter().map(|t| name(&t.path)).collect(),
        saved_recent: saved.recent.iter().map(|p| name(p)).collect(),
        thumbs: n,
        offered,
        offer: s.recovery.offer,
    })
}

pub(super) struct LaunchHost;

impl Host for LaunchHost {
    type App = LaunchApp;
    type Action = (Action, bool);
    type Reply = Snap;
    type Snap = Snap;

    fn open(&self, ctx: &HostCtx) -> Result<LaunchApp, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        LaunchApp::start(dir, ctx.bug.as_deref() == Some(BUG))
    }

    fn act(&self, app: &mut LaunchApp, (action, journals): (Action, bool), _ctx: &HostCtx) -> Result<Snap, Failure> {
        app.run(move |t| apply(t, action, journals)).map_err(|e| Failure::assert(HOST, e))
    }

    fn observe(&self, app: &LaunchApp, _ctx: &HostCtx) -> Option<Snap> {
        app.run(snap_of).ok()
    }
}

pub(super) struct LaunchPrefs;

impl Test for LaunchPrefs {
    type State = Model;
    type Action = (Action, bool);

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("A launch reopens the tabs left open only with Reopen documents on launch on, always opens the files it's given and offers back a crash's unsaved changes; Keep recent files off keeps and shows no recent files".into()),
            max_steps: Some(16),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, LaunchHost)
    }

    fn state(&self) -> Model {
        Model::default()
    }

    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<(Action, bool)>> {
        let m = &*w.state;
        let j = !m.journals.is_empty();
        let mut out = vec![Choice::exact((Action::Reopen, j)).weight(2), Choice::exact((Action::Recents, j)).weight(2)];
        for i in 0..NAMES.len() {
            out.push(Choice::exact((Action::Open(i), j)).weight(3));
        }
        for i in 0..m.tabs.len() {
            out.push(Choice::exact((Action::Close(i), j)).weight(3));
        }
        let given: [&[usize]; 4] = [&[], &[0], &[2], &[1, 0]];
        for files in given {
            out.push(Choice::exact((Action::Relaunch { crash: None, files: files.to_vec() }, j)).weight(2));
        }
        for i in 0..NAMES.len() {
            out.push(Choice::exact((Action::Relaunch { crash: Some(i), files: Vec::new() }, true)).weight(1));
            out.push(Choice::exact((Action::Relaunch { crash: Some(i), files: vec![(i + 1) % NAMES.len()] }, true)).weight(1));
        }
        out
    }

    fn act(&self, w: &mut World<'_, Model>, (action, journals): (Action, bool)) -> Result<(), Failure> {
        let m = &mut *w.state;
        m.launched = false;
        match &action {
            Action::Open(i) => {
                if !m.tabs.contains(i) {
                    m.tabs.push(*i);
                }
            }
            Action::Close(i) => {
                let f = m.tabs.remove(*i);
                if m.recents {
                    m.recent.retain(|r| *r != f);
                    m.recent.insert(0, f);
                }
            }
            Action::Reopen => m.reopen = !m.reopen,
            Action::Recents => {
                m.recents = !m.recents;
                if !m.recents {
                    m.recent.clear();
                }
            }
            Action::Relaunch { crash, files } => {
                if let Some(i) = crash
                    && !m.journals.contains(i)
                {
                    m.journals.push(*i);
                }
                if !m.reopen {
                    m.tabs.clear();
                }
                for f in files {
                    if !m.tabs.contains(f) {
                        m.tabs.push(*f);
                    }
                }
                m.launched = true;
            }
        }
        w.send(HOST, (action, journals));
        Ok(())
    }

    fn check(&self, w: &World<'_, Model>) -> Result<(), Failure> {
        let snap: Snap = serde_json::from_value(w.snapshot(HOST).cloned().unwrap_or(Value::Null)).map_err(|e| Failure::assert("snapshot", e.to_string()))?;
        let m = &*w.state;
        let fail = |name: &str, what: String| Err(Failure::assert(name, format!("{what}; app: {snap:?}")));
        let names = |v: &[usize]| v.iter().map(|i| NAMES[*i].to_string()).collect::<Vec<_>>();
        if (snap.reopen, snap.recents) != (m.reopen, m.recents) {
            return fail("switches", format!("reopen {} and recent files {}", m.reopen, m.recents));
        }
        if snap.tabs != names(&m.tabs) {
            return fail("tabs", format!("the tabs should be {:?}", names(&m.tabs)));
        }
        if snap.recent != names(&m.recent) {
            return fail("recent", format!("the recent files should be {:?}", names(&m.recent)));
        }
        // What stays on disk: no tabs while they don't reopen, no recent files while none are kept.
        if !m.reopen && !snap.saved_tabs.is_empty() {
            return fail("saved-tabs", "the session keeps tabs that won't reopen".into());
        }
        if !m.recents && (!snap.saved_recent.is_empty() || snap.thumbs > 0) {
            return fail("saved-recent", "recent files are left on disk with the list off".into());
        }
        if m.launched && !m.journals.is_empty() {
            let mut want = names(&m.journals);
            want.sort();
            if !snap.offer || snap.offered != want {
                return fail("recovery", format!("the unsaved changes to {want:?} should be offered back"));
            }
        }
        Ok(())
    }
}