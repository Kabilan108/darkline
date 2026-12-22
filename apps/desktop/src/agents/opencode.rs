//! OpenCode's client MCP: the app connects out to a local OpenCode server and serves its tools over
//! a WebSocket, one a project in use (OpenCode's MCP registrations are per project, by design, its
//! author says). The server is found where OpenCode's own clients look (`service.json`), checked
//! to be the registered process running as this user before its password goes to it, and followed
//! through `/api/event` to learn which projects are in use. Nothing is written to OpenCode's
//! config, and nothing here listens.

use super::live::Live;
use reader_mcp::http::Server;
use std::collections::HashMap;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use rune::time::Instant;
use std::time::Duration;

/// The first release with the client MCP route (`/api/experimental/client-mcp`, PRs #57504-5).
const SINCE: (u32, u32, u32) = (2, 3, 1);
/// Projects served at once; the least recently active goes first.
const MAX_PROJECTS: usize = 8;
/// A project with no session activity for this long is let go.
const IDLE: Duration = Duration::from_secs(30 * 60);
/// Recent sessions read when connecting, for the projects already in use.
const SEED: usize = 20;
const ROUTE: &str = "/api/experimental/client-mcp";

/// Where OpenCode is, from its registration.
#[derive(Clone)]
pub struct Service {
    pub url: String,
    pub password: Option<String>,
    pub pid: Option<u32>,
}

/// What Settings shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Not looked yet.
    Unknown,
    NotInstalled,
    /// Installed and not connected.
    Off,
    /// Connected, its server not running: it connects when the server starts.
    NotRunning,
    /// Below the release with client MCP.
    TooOld(String),
    Connected { projects: usize },
    /// The registered port isn't OpenCode's process running as this user.
    NotOurs,
}

/// What the person started from Settings: Update OpenCode (`opencode upgrade`, then the server
/// restarted) or Restart OpenCode server (`opencode service restart`), and how it went. The
/// command's own message when it failed.
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Idle,
    Updating,
    /// `true`: as Update OpenCode's second half.
    Restarting(bool),
    UpdateFailed(String),
    RestartFailed(String),
}

struct State {
    status: Status,
    /// Projects served: when each was last active, and how to close its socket.
    projects: HashMap<PathBuf, Project>,
    /// The event stream's connection, to end it on stop.
    events: Option<TcpStream>,
    /// The installed command's version (`opencode --version`), when it was found: a background
    /// server keeps running its old version after the command is updated.
    installed: Option<String>,
    job: Job,
}

struct Project {
    active: Instant,
    closer: Option<reader_mcp::ws::Closer>,
}

static STATE: std::sync::LazyLock<Mutex<State>> = std::sync::LazyLock::new(|| Mutex::new(State { status: Status::Unknown, projects: HashMap::new(), events: None, installed: None, job: Job::Idle }));
/// Bumped by start and stop: a thread from an older start stops at its next turn.
static GENERATION: AtomicU64 = AtomicU64::new(0);
static NEWS: AtomicBool = AtomicBool::new(false);
/// Sessions whose turn ended since the last poll, newest last, and how: done
/// (`session.execution.succeeded`), failed, or neither (interrupted).
static ENDED: Mutex<Vec<(String, Option<super::Ended>)>> = Mutex::new(Vec::new());

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn set_status(s: Status) {
    let mut st = state();
    if st.status != s {
        tracing::info!("opencode: {:?}", s);
        st.status = s;
        NEWS.store(true, Ordering::Relaxed);
        crate::ocr::wake();
    }
}

/// The sessions whose turn ended since the last call, and how (none: interrupted).
pub fn ended() -> Vec<(String, Option<super::Ended>)> {
    std::mem::take(&mut *ENDED.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Whether what Settings shows changed since the last poll.
pub fn news() -> bool {
    NEWS.swap(false, Ordering::Relaxed)
}

pub fn status() -> Status {
    state().status.clone()
}

/// The installed command's version, when it was found.
pub fn installed_version() -> Option<String> {
    state().installed.clone()
}

pub fn job() -> Job {
    state().job.clone()
}

fn changed() {
    NEWS.store(true, Ordering::Relaxed);
    crate::ocr::wake();
}

fn set_job(j: Job) {
    state().job = j;
    changed();
}

/// Look again, off the UI thread (Settings or its Agents page shown): the installed command's
/// version, and while not connected, the server's (connected, the follower keeps it current).
pub fn refresh() {
    let _ = std::thread::Builder::new().name("opencode-look".into()).spawn(|| {
        let v = binary().and_then(|b| command(&b, &["--version"], Duration::from_secs(10)).ok()).and_then(|out| out.split_whitespace().map(|w| w.trim_start_matches('v')).find(|w| w.starts_with(|c: char| c.is_ascii_digit())).map(str::to_string));
        let news = {
            let mut st = state();
            let news = st.installed != v;
            st.installed = v;
            news
        };
        if news {
            changed();
        }
        if super::pref(super::PREF_OPENCODE) {
            return;
        }
        let status = if !installed() {
            Status::NotInstalled
        } else {
            match discover().and_then(|svc| verified(&svc).ok()).and_then(|(server, _)| version(&server).ok()) {
                // Off, so this only tells Settings whether Connect would work.
                Some(v) if !new_enough(&v) => Status::TooOld(v),
                _ => Status::Off,
            }
        };
        // Connected while this looked: the follower's status is the one that holds.
        if !super::pref(super::PREF_OPENCODE) {
            set_status(status);
        }
    });
}

/// Update OpenCode: `opencode upgrade`, then its background server restarted on the new version,
/// then looked at again. Started by the person's press only.
pub fn update() {
    let Some(bin) = start_job(Job::Updating) else { return };
    let _ = std::thread::Builder::new().name("opencode-update".into()).spawn(move || match command(&bin, &["upgrade"], Duration::from_secs(10 * 60)) {
        Ok(_) => restart_with(&bin, true),
        Err(e) => set_job(Job::UpdateFailed(e)),
    });
}

/// Restart OpenCode server: `opencode service restart` (its sessions reconnect), then looked at
/// again. Started by the person's press only.
pub fn restart() {
    let Some(bin) = start_job(Job::Restarting(false)) else { return };
    let _ = std::thread::Builder::new().name("opencode-restart".into()).spawn(move || restart_with(&bin, false));
}

/// The command to run it with, unless a job runs already.
fn start_job(j: Job) -> Option<PathBuf> {
    if matches!(job(), Job::Updating | Job::Restarting(_)) {
        return None;
    }
    let bin = binary()?;
    set_job(j);
    Some(bin)
}

fn restart_with(bin: &Path, after_update: bool) {
    set_job(Job::Restarting(after_update));
    match command(bin, &["service", "restart"], Duration::from_secs(2 * 60)) {
        Ok(_) => {
            set_job(Job::Idle);
            refresh();
            // Connected: follow the new server now rather than at the next retry.
            if super::pref(super::PREF_OPENCODE) {
                start();
            }
        }
        Err(e) => set_job(Job::RestartFailed(e)),
    }
}

/// Run the command, its output read as it comes; what it printed when it succeeded, else its
/// message (plain, on one line).
fn command(bin: &Path, args: &[&str], limit: Duration) -> Result<String, String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut c = Command::new(bin);
    c.args(args).env("NO_COLOR", "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // `opencode` is a console program (bun's `.bun\bin\opencode.exe` is a console shim too): started
    // from the app, which has no console on Windows, it gets a console window of its own, flashing
    // up each time Settings looks at its version.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    let read = |p: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(mut p) = p {
                let _ = p.read_to_string(&mut s);
            }
            s
        })
    };
    let out = read(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err = read(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Ok(s),
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(100)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(format!("{} {} ran over {} s", bin.display(), args.join(" "), limit.as_secs()));
            }
            Err(e) => break Err(e.to_string()),
        }
    };
    let text = format!("{}\n{}", out.join().unwrap_or_default(), err.join().unwrap_or_default());
    match status? {
        s if s.success() => Ok(text),
        s => Err(Some(plain(&text)).filter(|m| !m.is_empty()).unwrap_or_else(|| s.to_string())),
    }
}

/// A command's output for a line in Settings: terminal escapes gone, on one line, its end kept.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            // CSI: ESC [ ... a final letter.
            if chars.next_if_eq(&'[').is_some() {
                while chars.next().is_some_and(|c| !c.is_ascii_alphabetic()) {}
            }
            continue;
        }
        out.push(c);
    }
    let one = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = one.chars().count();
    if n > 400 { format!("…{}", one.chars().skip(n - 400).collect::<String>()) } else { one }
}

/// Connect: follow OpenCode while it runs, and serve its projects.
pub fn start() {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = std::thread::Builder::new().name("opencode".into()).spawn(move || run(generation));
}

/// Connect pressed: what's known of OpenCode forgotten, so the dialog (`connect`) waits for what
/// this connection finds, then followed again from now (a follower waiting out its backoff is
/// replaced).
pub fn connect() {
    set_status(Status::Unknown);
    start();
}

/// Disconnect: close every socket; OpenCode drops the tools at once.
pub fn stop() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    let mut st = state();
    for (_, p) in st.projects.drain() {
        if let Some(c) = p.closer {
            c.close();
        }
    }
    if let Some(e) = st.events.take() {
        let _ = e.shutdown(std::net::Shutdown::Both);
    }
    drop(st);
    set_status(if installed() { Status::Off } else { Status::NotInstalled });
}

fn current(generation: u64) -> bool {
    GENERATION.load(Ordering::SeqCst) == generation
}

/// The follower: find the server, check it, seed the projects, follow the events; again with
/// backoff when it goes (OpenCode quit, restarted, updated).
fn run(generation: u64) {
    let mut wait = Duration::from_secs(1);
    while current(generation) {
        match follow(generation) {
            Ok(()) => wait = Duration::from_secs(1),
            Err((status, why)) => {
                tracing::debug!("opencode: {status:?}: {why}");
                // A follower replaced while it looked (Try again) says nothing over the new one.
                if !current(generation) {
                    return;
                }
                set_status(status);
            }
        }
        if !current(generation) {
            return;
        }
        // The server went (or isn't there yet): look again, less often the longer it's away.
        std::thread::sleep(wait);
        wait = (wait * 2).min(Duration::from_secs(30));
    }
}

/// Follow OpenCode until it goes; why not, with what Settings says.
fn follow(generation: u64) -> Result<(), (Status, String)> {
    let svc = discover().ok_or_else(|| (if installed() { Status::NotRunning } else { Status::NotInstalled }, "no registration".to_string()))?;
    let (server, _) = verified(&svc).map_err(|s| (s, format!("the listener at {} isn't the registered process", svc.url)))?;
    let v = version(&server).map_err(|e| (Status::NotRunning, format!("/api/info: {e}")))?;
    if !new_enough(&v) {
        return Err((Status::TooOld(v.clone()), format!("version {v}")));
    }
    // The projects in use now: the latest sessions' folders.
    if let Ok(body) = server.get(&format!("/api/session?limit={SEED}"), 4 << 20, Duration::from_secs(5))
        && let Ok(v) = serde_json::from_slice::<serde_json::Value>(&body)
    {
        let mut seen = Vec::new();
        for s in v["data"].as_array().into_iter().flatten() {
            if let Some(d) = s["location"]["directory"].as_str()
                && !seen.contains(&d)
                && seen.len() < 4
            {
                seen.push(d);
                active(&server, Path::new(d), generation);
            }
        }
    }
    // Counted first: the state's lock must be let go before set_status takes it.
    let projects = state().projects.len();
    set_status(Status::Connected { projects });
    let stream = server.connect(None).map_err(|e| (Status::NotRunning, format!("/api/event: {e}")))?;
    state().events = stream.try_clone().ok();
    let r = server.events_on(stream, "/api/event", |data| {
        if !current(generation) {
            return false;
        }
        let Ok(e) = serde_json::from_str::<serde_json::Value>(data) else { return true };
        // Sessions starting, running or speaking in a project: it's in use.
        let kind = e["type"].as_str().unwrap_or("");
        if kind.starts_with("session.")
            && let Some(d) = e["location"]["directory"].as_str()
        {
            active(&server, Path::new(d), generation);
        }
        // A session's turn ended: done, failed, or interrupted (by the person, or by what they
        // asked next).
        let how = match kind {
            "session.execution.succeeded" => Some(Some(super::Ended::Done)),
            "session.execution.failed" => Some(Some(super::Ended::Failed)),
            "session.execution.interrupted" => Some(None),
            _ => None,
        };
        if let Some(how) = how
            && let Some(id) = e["data"]["sessionID"].as_str()
        {
            let mut f = ENDED.lock().unwrap_or_else(|e| e.into_inner());
            // Every project's sessions come here; only the latest few can matter to a poll.
            if f.len() >= 16 {
                f.remove(0);
            }
            f.push((id.to_string(), how));
            drop(f);
            crate::ocr::wake();
        }
        true
    });
    state().events = None;
    for (_, p) in state().projects.drain() {
        if let Some(c) = p.closer {
            c.close();
        }
    }
    if current(generation) {
        set_status(Status::NotRunning);
    }
    r.map_err(|e| (Status::NotRunning, format!("/api/event: {e}")))
}

/// A project in use: served if it isn't yet (the least active one let go past the limit), and
/// idle ones let go.
fn active(server: &Server, dir: &Path, generation: u64) {
    let mut st = state();
    let now = Instant::now();
    if let Some(p) = st.projects.get_mut(dir) {
        p.active = now;
        return;
    }
    let idle: Vec<PathBuf> = st.projects.iter().filter(|(_, p)| now.duration_since(p.active) > IDLE).map(|(k, _)| k.clone()).collect();
    for k in idle {
        if let Some(c) = st.projects.remove(&k).and_then(|p| p.closer) {
            c.close();
        }
    }
    if st.projects.len() >= MAX_PROJECTS
        && let Some(oldest) = st.projects.iter().min_by_key(|(_, p)| p.active).map(|(k, _)| k.clone())
        && let Some(c) = st.projects.remove(&oldest).and_then(|p| p.closer)
    {
        c.close();
    }
    st.projects.insert(dir.to_path_buf(), Project { active: now, closer: None });
    let n = st.projects.len();
    drop(st);
    set_status(Status::Connected { projects: n });
    let (server, dir) = (server.clone(), dir.to_path_buf());
    let _ = std::thread::Builder::new().name("opencode-project".into()).spawn(move || serve_project(&server, &dir, generation));
}

/// One project's socket: serve until it closes; again with backoff while the project is wanted.
fn serve_project(server: &Server, dir: &Path, generation: u64) {
    let path = format!("{ROUTE}?name={}&location%5Bdirectory%5D={}", client_name(), encode(&dir.to_string_lossy()));
    let mut wait = Duration::from_millis(500);
    while current(generation) && state().projects.contains_key(dir) {
        match reader_mcp::ws::Socket::connect(server, &path) {
            Ok(socket) => {
                if let Some(p) = state().projects.get_mut(dir) {
                    p.closer = Some(socket.closer());
                }
                wait = Duration::from_millis(500);
                let live = Live::opencode(dir.to_path_buf());
                reader_mcp::serve(&live, socket, &reader_mcp::Limits::default());
            }
            Err(e) => tracing::debug!("opencode: {} for {}: {e}", ROUTE, dir.display()),
        }
        if !current(generation) {
            return;
        }
        std::thread::sleep(wait);
        wait = (wait * 2).min(Duration::from_secs(10));
    }
}

/// The name OpenCode shows our tools under (`<name>_<tool>`, `tools.<name>.*` in Code Mode).
pub fn client_name() -> String {
    crate::brand::NAME.to_ascii_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect()
}

fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The server, once its port is checked to be the registered process running as this user.
fn verified(svc: &Service) -> Result<(Server, String), Status> {
    let auth = svc.password.as_ref().map(|p| {
        use base64::Engine;
        format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("opencode:{p}")))
    });
    let server = Server::loopback(&svc.url, auth).ok_or(Status::NotOurs)?;
    if !super::peer::listener_is_ours(server.port, svc.pid) {
        // Nothing there (OpenCode quit and its file stayed) reads as not running; a listener
        // that isn't its process isn't sent anything.
        return Err(if std::net::TcpStream::connect(("127.0.0.1", server.port)).is_ok() { Status::NotOurs } else { Status::NotRunning });
    }
    Ok((server, svc.url.clone()))
}

fn version(server: &Server) -> Result<String, String> {
    let body = server.get("/api/info", 1 << 20, Duration::from_secs(5))?;
    let v: serde_json::Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    Ok(v["version"].as_str().unwrap_or("").to_string())
}

/// At least [`SINCE`]; a version that doesn't read as a release (a local/dev build, including
/// `0.0.0` and `0.0.0-*`) is taken as new.
pub fn new_enough(v: &str) -> bool {
    let mut n = v.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map(|p| p.parse::<u32>());
    match (n.next(), n.next(), n.next()) {
        (Some(Ok(0)), Some(Ok(0)), Some(Ok(0))) => true,
        (Some(Ok(a)), Some(Ok(b)), Some(Ok(c))) => (a, b, c) >= SINCE,
        _ => true,
    }
}

/// OpenCode on this machine: its command, its config folder, or a registration.
pub fn installed() -> bool {
    binary().is_some() || home().is_some_and(|h| h.join(".config/opencode").is_dir()) || discover().is_some()
}

/// The `opencode` command: on the PATH, else where its installers put it (an app opened from the
/// Finder or a launcher gets a short PATH without them).
pub fn binary() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "opencode.exe" } else { "opencode" };
    let path: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let usual = home().into_iter().flat_map(|h| [h.join(".opencode/bin"), h.join(".local/bin"), h.join(".bun/bin")]).chain(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    path.into_iter().chain(usual).map(|d| d.join(exe)).find(|p| p.is_file())
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|h| !h.is_empty()).map(PathBuf::from)
}

/// The registration, where OpenCode's clients look (OpenCode desktop's `local_service.rs`):
/// `<state>/opencode/service.json` (`<state>` is `XDG_STATE_HOME`, else `~/.local/state` on
/// every platform), `service-local.json` there for its desktop's local channel, then the CLI's
/// own config (`OPENCODE_CONFIG_DIR`, else `<config>/opencode/service.json`).
pub fn discover() -> Option<Service> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = home();
    let state = var("XDG_STATE_HOME").or_else(|| home.as_ref().map(|h| h.join(".local").join("state")));
    let config = var("XDG_CONFIG_HOME").or_else(|| home.as_ref().map(|h| h.join(".config")));
    let local = std::env::var("OPENCODE_DESKTOP_SERVER_CHANNEL").is_ok_and(|c| c == "local");
    let candidates = [
        state.map(|d| d.join("opencode").join(if local { "service-local.json" } else { "service.json" })),
        var("OPENCODE_CONFIG_DIR").map(|d| d.join("service.json")),
        config.map(|d| d.join("opencode").join("service.json")),
    ];
    candidates.into_iter().flatten().find_map(|p| parse(&std::fs::read_to_string(p).ok()?))
}

/// A registration (`url`, `password`, `pid`) or the CLI's config (`hostname`, `port`).
fn parse(text: &str) -> Option<Service> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let url = match v["url"].as_str() {
        Some(u) => u.to_string(),
        None => format!("http://{}:{}", v["hostname"].as_str().unwrap_or("127.0.0.1"), v["port"].as_u64()?),
    };
    let password = v["password"].as_str().map(str::trim).filter(|p| !p.is_empty()).map(str::to_string);
    Some(Service { url, password, pid: v["pid"].as_u64().map(|p| p as u32) })
}

#[cfg(test)]
mod tests {
    use super::new_enough;

    #[test]
    fn accepts_dev_local_and_supported_versions_and_rejects_older_releases() {
        for ok in [
            "0.0.0-dev-1493",
            "0.0.0",
            "v0.0.0-dev-1",
            "0.0.0-local",
            "0.0.0+abc123",
            "dev",
            "local",
            "",
            "2.3.1",
            "v2.3.1",
            "2.3.1-beta.1",
            "2.5.1",
            "v2.5.1",
            "3.0.0",
        ] {
            assert!(new_enough(ok), "expected {ok:?} to be accepted");
        }
        for old in ["0.0.1", "0.9.0", "1.2.3", "2.3.0", "v2.3.0", "2.3.0-rc.1"] {
            assert!(!new_enough(old), "expected {old:?} to be rejected");
        }
    }
}
