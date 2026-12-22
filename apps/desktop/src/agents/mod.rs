//! Agents working in the window: OpenCode's agent, and other apps' (Claude, Cursor, Codex) through
//! a local MCP server. They get the same tools (`live`), whose effects run on the UI thread
//! between frames, and reach the app over a transport for `reader-mcp`'s core: `opencode`
//! connects out to a local OpenCode (its client MCP, one socket a project), `local` listens on a
//! private same-user socket that the app's own binary relays to as a stdio server (`--mcp`).
//!
//! Nothing here runs before the first frame, or at all unless the person connected OpenCode or
//! switched the local server on. Idle while connected: threads blocked on reads.

pub mod connect;
pub mod grid;
pub mod live;
pub mod local;
pub mod opencode;
mod peer;
pub mod view;

use crate::app::App;
use std::collections::HashMap;
use std::sync::Mutex;
use rune::time::Instant;
use std::time::Duration;

/// Settings' Agents page.
pub const SETTINGS: crate::settings::Page = crate::settings::Page { id: "agents", title: reader_i18n::t::agents_section, icon: &rune_theme_opencode::icons::MCP, shown: |_| true, view: view::page };

/// Who's calling: one session of an agent host. Stop, and one session per document, go by it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Session {
    pub host: Host,
    /// OpenCode's session id, or the local connection's number.
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Host {
    OpenCode,
    /// A local client, by the name it gave (`clientInfo.name`).
    Local(String),
}

impl Session {
    /// The agent's name as the person knows it.
    pub fn name(&self) -> String {
        match &self.host {
            Host::OpenCode => "OpenCode".into(),
            Host::Local(n) => {
                let l = n.to_ascii_lowercase();
                // The names the well-known clients send, as their apps call themselves.
                let known = [("claude", "Claude"), ("cursor", "Cursor"), ("codex", "Codex"), ("opencode", "OpenCode"), ("windsurf", "Windsurf"), ("zed", "Zed")];
                known.iter().find(|(k, _)| l.contains(k)).map_or_else(|| if n.is_empty() { "An agent".into() } else { n.clone() }, |(_, v)| (*v).into())
            }
        }
    }
}

/// The app's agent state, on the UI thread.
#[derive(Default)]
pub struct Agents {
    /// Sessions the person stopped: their calls are refused until Resume.
    pub stopped: Vec<Session>,
    /// Which session works in which tab (by tab id): one at a time, until it goes quiet there.
    pub owners: HashMap<u64, Owner>,
    /// What the pill says: the session, its tab, and the agent's own words.
    pub working: Option<Working>,
    /// The working agent has made no call for `IDLE`: its pill shows just its name and Stop.
    pub idle: bool,
    /// The working agent's latest call was less than `ACT` ago: its grid plays the call's figure.
    pub acting: bool,
    /// The window can't be seen (hidden, minimised, covered whole or on another desktop, as
    /// `Tx::window_visible` says): the grid holds still and a new step lands at once. Seen but not
    /// in front, beside the agent's terminal say, it is as alive as in front.
    pub unseen: bool,
    /// Just stopped: the pose its grid was moving in, fading away over the stop square, and when.
    pub fading: Option<(grid::Pose, Instant)>,
    /// Rectangles an agent points at (`show`): its tab, page and rectangles (page points). Not saved.
    pub pointers: Option<(u64, usize, Vec<[f32; 4]>)>,
    /// The pill left before its agent had been quiet for `QUIET`: what it points at stays until then.
    unpoint: Option<Instant>,
    /// The pill's step as a screen reader last heard it.
    said: Option<String>,
    /// Each tab's edits made by agents, as history ranges: Undo names them, an agent undoes its own.
    pub steps: HashMap<u64, Vec<Step>>,
    /// Opens waiting for their document, answered once it's in (`poll`), at the page asked for.
    pub(crate) opening: Vec<(u64, Option<usize>, live::Reply)>,
    /// Undo's title in the menus, while the top of the history is an agent's.
    undo_title: Option<String>,
    /// An agent's request for a file's password, in the password dialog until it's answered.
    pub password: Option<PasswordAsk>,
    /// A session's scan: where its pages go (a tab, from this history index), and the scan row's
    /// page count before it.
    pub(crate) scanning: Option<Scanning>,
    /// Connect OpenCode's dialog, from the press until it's closed.
    pub connect: Option<connect::Dialog>,
}

pub(crate) struct Scanning {
    pub session: Session,
    pub tab: Option<u64>,
    pub from: usize,
    pub count: usize,
    /// Blank pages the row had left out before.
    pub blanks: usize,
}

pub struct PasswordAsk {
    pub(crate) id: u64,
    pub session: Session,
    pub path: std::path::PathBuf,
    pub(crate) reply: live::Reply,
    /// The dialog's field has had the keyboard (again after a wrong password).
    pub focused: bool,
    pub wrong: bool,
}

pub struct Owner {
    pub session: Session,
    /// Its latest call in the tab: past `QUIET` the tab is free, whichever session the pill shows.
    pub at: Instant,
}

pub struct Working {
    pub session: Session,
    pub tab: u64,
    pub message: Option<String>,
    pub at: Instant,
    /// What its latest call did, for the grid.
    pub figure: grid::Figure,
    /// Its turn ended (OpenCode says so of its sessions), how and when: the grid's check or its
    /// exclamation mark, and the pill leaves.
    pub ended: Option<(Ended, Instant)>,
    /// An edit of its just landed (which, counted) and when: the grid rings once (`grid::RING`).
    pub landed: Option<(u32, Instant)>,
}

/// How an agent's turn ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Done,
    Failed,
}

pub struct Step {
    pub start: usize,
    pub end: usize,
    pub label: String,
    pub session: Session,
}

/// How long after an agent's last call the pill stays, and its document stays its own.
pub(crate) const QUIET: Duration = Duration::from_secs(12);
/// How long after its last call the pill keeps the agent's latest action.
const IDLE: Duration = Duration::from_secs(5);
/// How long a call's figure plays before the grid breathes: a loop or two of it. A call takes
/// milliseconds; this is the person's time to see what it did.
const ACT: Duration = Duration::from_millis(2500);
/// How long the pill says Done before it leaves: time to read one word.
const DONE: Duration = Duration::from_millis(1800);

/// Calls' work for the UI thread, from the transports' workers.
static QUEUE: Mutex<Vec<live::Request>> = Mutex::new(Vec::new());

pub(crate) fn submit(r: live::Request) {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner()).push(r);
    crate::ocr::wake();
}

/// In the settings file: OpenCode connected, the local server on (both off unless set).
pub(crate) const PREF_OPENCODE: &str = "agents.opencode";
pub(crate) const PREF_LOCAL: &str = "agents.local";

pub fn pref(key: &str) -> bool {
    crate::config::switch(key).unwrap_or(false)
}

pub fn set_pref(key: &str, on: bool) {
    crate::config::set(key, on.then_some(true));
}

/// After the first frame: what the person switched on last time, on its own thread (reading
/// OpenCode's registration and the prefs touch the disk).
pub fn start() {
    let _ = std::thread::Builder::new().name("agents-start".into()).spawn(|| {
        if pref(PREF_OPENCODE) {
            opencode::start();
        }
        if pref(PREF_LOCAL) {
            local::start();
        }
    });
}

/// Connect OpenCode (remembered), or disconnect it.
pub fn set_opencode(on: bool) {
    set_pref(PREF_OPENCODE, on);
    if on { opencode::start() } else { opencode::stop() }
}

/// Switch the local server on (remembered) or off.
pub fn set_local(on: bool) {
    set_pref(PREF_LOCAL, on);
    if on { local::start() } else { local::stop() }
}

/// Requests waiting for the UI thread, and the pill's times (its figure, its words, its leaving);
/// true when the view changed.
pub fn poll(s: &mut App, tx: &mut rune::Tx) -> bool {
    let shown = view::line(s);
    let mut changed = opencode::news() | local::news();
    changed |= connect::poll(s, tx);
    // Rune polls once as the window goes out of sight and once as it comes back.
    let unseen = !tx.window_visible();
    changed |= std::mem::replace(&mut s.agents.unseen, unseen) != unseen;
    let requests = std::mem::take(&mut *QUEUE.lock().unwrap_or_else(|e| e.into_inner()));
    for r in requests {
        live::run(s, r);
        changed = true;
    }
    changed |= live::opened(s);
    for (id, how) in opencode::ended() {
        let ours = |x: &Session| x.host == Host::OpenCode && x.id == id;
        match how {
            Some(how) => {
                if let Some(w) = s.agents.working.as_mut().filter(|w| ours(&w.session) && w.ended.is_none()) {
                    w.ended = Some((how, Instant::now()));
                    changed = true;
                }
            }
            // Interrupted (stopped in OpenCode, or asked something else): nothing to say, so its
            // pill goes. One stopped here stays, with Undo its changes.
            None => {
                if s.agents.working.as_ref().is_some_and(|w| ours(&w.session) && !s.agents.stopped.contains(&w.session)) {
                    leave(s);
                    changed = true;
                }
            }
        }
        // Its turn is over, so its documents are free: the person's next request, often a new
        // session, works in them at once rather than being refused until the pill goes quiet.
        s.agents.owners.retain(|_, o| !ours(&o.session));
    }
    let now = Instant::now();
    // When the pill leaves, and when it next changes before that (its figure, its words). Done, it
    // leaves soon; failed or quiet, after `QUIET`; stopped or waiting for the person, it stays.
    let times = s.agents.working.as_ref().filter(|w| !s.agents.stopped.contains(&w.session)).map(|w| {
        let leaves = match w.ended {
            Some((Ended::Done, at)) => Some(at + DONE),
            Some((Ended::Failed, at)) => Some(at + QUIET),
            None if asking(s, w) => None,
            None => Some(w.at + QUIET),
        };
        (leaves, [ACT, IDLE].into_iter().map(|d| w.at + d).chain(leaves).filter(|at| *at > now).min())
    });
    match times {
        Some((Some(at), _)) if at <= now => {
            leave(s);
            changed = true;
        }
        Some((_, Some(next))) => tx.wake_after(next - now),
        _ => {}
    }
    let idle = s.agents.working.as_ref().is_some_and(|w| w.at.elapsed() >= IDLE);
    changed |= std::mem::replace(&mut s.agents.idle, idle) != idle;
    let acting = s.agents.working.as_ref().is_some_and(|w| w.at.elapsed() < ACT);
    changed |= std::mem::replace(&mut s.agents.acting, acting) != acting;
    if let Some((_, at)) = s.agents.fading {
        match grid::FADE.checked_sub(at.elapsed()).filter(|left| !left.is_zero()) {
            Some(left) => tx.wake_after(left),
            // Faded: its loops go too, so the stopped grid draws nothing more.
            None => {
                s.agents.fading = None;
                changed = true;
            }
        }
    }
    if let Some((_, at)) = s.agents.working.as_ref().and_then(|w| w.landed) {
        match grid::RING.checked_sub(at.elapsed()).filter(|left| !left.is_zero()) {
            Some(left) => tx.wake_after(left),
            // Rung: its dots go.
            None => {
                if let Some(w) = &mut s.agents.working {
                    w.landed = None;
                }
                changed = true;
            }
        }
    }
    if let Some(at) = s.agents.unpoint {
        match at.checked_duration_since(now).filter(|left| !left.is_zero()) {
            Some(left) => tx.wake_after(left),
            None => {
                s.agents.unpoint = None;
                s.agents.pointers = None;
                changed = true;
            }
        }
    }
    crate::sounds::agent(s, tx);
    changed |= undo_title(s);
    let line = view::line(s);
    // No input caused this, so it would all land at once: the pill's width glides to a new
    // step's words, and it leaves fading (`view::pill`). It still appears whole. Out of sight
    // nothing moves: a new step is there whole when the window shows again.
    if shown.is_some() && shown != line && !s.agents.unseen {
        tx.animated();
    }
    // A screen reader hears each new step, never the grid's frames.
    let step = line.as_ref().and_then(view::spoken);
    if step != s.agents.said {
        if let Some(words) = &step {
            tx.announce(words.clone(), rune::LiveRegion::Polite);
        }
        s.agents.said = step;
    }
    changed
}

/// The pill goes: its agent isn't shown working, its documents are free, and what it points at
/// stays as long as it would have (`QUIET` from its last call).
pub(crate) fn leave(s: &mut App) {
    let Some(w) = s.agents.working.take() else { return };
    s.agents.fading = None;
    s.agents.owners.retain(|_, o| o.session != w.session);
    s.agents.unpoint = s.agents.pointers.as_ref().map(|_| w.at + QUIET);
    s.mark_dirty();
}

/// An agent has control of a window: working, not stopped, its turn not over (Edit ▸ Stop the
/// agent, Esc, its sounds).
pub fn working(s: &App) -> bool {
    s.agents.working.as_ref().is_some_and(|w| w.ended.is_none() && !s.agents.stopped.contains(&w.session))
}

/// The working agent waits for the person: for a file's password.
pub(crate) fn asking(s: &App, w: &Working) -> bool {
    s.agents.password.as_ref().is_some_and(|p| p.session == w.session)
}

/// The strip's agent is stopped (Edit ▸ Resume the agent).
pub fn stopped_now(s: &App) -> bool {
    s.agents.working.as_ref().is_some_and(|w| s.agents.stopped.contains(&w.session))
}

/// Stop a session: its later calls are refused until [`resume`]; the strip says so.
pub fn stop(s: &mut App) {
    // Its turn over, there's nothing to stop.
    let Some(w) = s.agents.working.as_ref().filter(|w| w.ended.is_none()) else { return };
    // What its grid was moving in fades away over the stop square (`grid::grid`).
    let from = view::pose(s, w);
    if matches!(from, grid::Pose::Acting(_) | grid::Pose::Breathing) {
        s.agents.fading = Some((from, Instant::now()));
    }
    let Some(w) = &mut s.agents.working else { return };
    if !s.agents.stopped.contains(&w.session) {
        s.agents.stopped.push(w.session.clone());
    }
    w.at = Instant::now();
    let session = w.session.clone();
    s.agents.pointers = None;
    // Its scan stops (the pages so far kept).
    if s.agents.scanning.as_ref().is_some_and(|sc| sc.session == session) {
        crate::scan::agent_stop(s);
    }
    // A password it waits for isn't asked any more.
    if s.agents.password.as_ref().is_some_and(|p| p.session == session) {
        live::decline_password(s);
    }
    s.mark_dirty();
}

pub fn resume(s: &mut App) {
    let Some(w) = &s.agents.working else { return };
    let session = w.session.clone();
    s.agents.stopped.retain(|x| *x != session);
    s.agents.working = None;
    s.agents.fading = None;
    s.mark_dirty();
}

/// A host disconnected: its agent can't call any more, so it isn't shown working, a password it
/// waits for isn't asked, and the documents it held are free (else the pill stays until `QUIET`).
pub fn let_go(s: &mut App, host: &Host) {
    if s.agents.password.as_ref().is_some_and(|p| p.session.host == *host) {
        live::decline_password(s);
    }
    if s.agents.working.as_ref().is_some_and(|w| w.session.host == *host) {
        s.agents.working = None;
        s.agents.pointers = None;
        s.agents.fading = None;
    }
    s.agents.owners.retain(|_, o| o.session.host != *host);
    s.agents.stopped.retain(|x| x.host != *host);
    s.mark_dirty();
}

/// Undo the stopped session's edits in its document, all of them that are still on top.
pub fn undo_stopped(s: &mut App) {
    let Some(w) = &s.agents.working else { return };
    let (session, tab) = (w.session.clone(), w.tab);
    while live::undo_own(s, tab, &session).is_ok() {}
    s.mark_dirty();
}

/// The menus' Undo names an agent's edit while one is on top of the shown document's history.
fn undo_title(s: &mut App) -> bool {
    let title = s.tab().and_then(|t| {
        let len = t.edit.editor.as_ref()?.doc.history().len();
        let step = s.agents.steps.get(&t.id)?.last().filter(|st| st.end == len)?;
        Some(reader_i18n::t::agents_undo_title(step.session.name(), &step.label))
    });
    if title == s.agents.undo_title {
        return false;
    }
    s.agents.undo_title = title.clone();
    *UNDO_TITLE.lock().unwrap_or_else(|e| e.into_inner()) = title;
    crate::menu::refresh();
    true
}

static UNDO_TITLE: Mutex<Option<String>> = Mutex::new(None);

/// Undo's title when an agent's edit is next (`menu.rs`).
pub fn undo_title_now() -> Option<String> {
    UNDO_TITLE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[cfg(test)]
mod tests {
    /// Every program the agents start that can run on Windows (any but an absolute Unix path) has
    /// no console window: a console program (`opencode --version`, run when Settings opens) started
    /// from the app, which has none, gets a window of its own that flashes up. The function that
    /// makes the command sets `CREATE_NO_WINDOW`, or `DETACHED_PROCESS` (no console at all).
    #[test]
    fn windows_commands_open_no_console_window() {
        // Spelled apart, so this file's own needle isn't a command.
        let needle = concat!("Command", "::new(");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/agents");
        let mut files = Vec::new();
        let mut dirs = vec![dir.clone()];
        while let Some(d) = dirs.pop() {
            for entry in std::fs::read_dir(&d).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    files.push(path);
                }
            }
        }
        let is_fn = |l: &str| {
            let words: Vec<&str> = l.split_whitespace().collect();
            words.iter().position(|w| *w == "fn").is_some_and(|at| words[..at].iter().all(|w| w.starts_with("pub") || ["async", "unsafe", "const", "extern", "\"C\"", "\"system\""].contains(w)))
        };
        let mut checked = 0;
        for path in files {
            let text = std::fs::read_to_string(&path).unwrap();
            let lines: Vec<&str> = text.lines().filter(|l| !l.trim_start().starts_with("//")).collect();
            for (i, line) in lines.iter().enumerate() {
                if line.match_indices(needle).all(|(at, _)| line[at + needle.len()..].starts_with("\"/")) {
                    continue;
                }
                let start = (0..=i).rev().find(|&j| is_fn(lines[j])).unwrap_or_else(|| panic!("{}:{}: not in a function", path.display(), i + 1));
                let indent = &lines[start][..lines[start].len() - lines[start].trim_start().len()];
                let end = (i..lines.len()).find(|&j| lines[j] == format!("{indent}}}")).unwrap_or(lines.len() - 1);
                let flagged = lines[start..=end].iter().any(|l| l.contains("creation_flags(") && (l.contains("CREATE_NO_WINDOW") || l.contains("DETACHED_PROCESS")));
                assert!(flagged, "{}: {} starts a program with a console window on Windows", path.display(), line.trim());
                checked += 1;
            }
        }
        assert!(checked > 0, "no commands found under {}", dir.display());
    }
}
