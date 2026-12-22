//! The in-app updater, a client of Anomaly's release service (https://anoma.ly/release), ported
//! from Hex's (`anomalyco/hex` `src/updater.rs`, `docs/plans/release-service.md`). One worker polls
//! the channel's manifest (`<app>/desktop/<channel>.json`) 10 seconds after the first page is up,
//! then hourly (the dev channel every 10 minutes) or on Check for updates, and decides with the
//! protocol's client rules (`protocol.rs`). For an install that can replace itself it downloads the
//! target (at once, or when the person picks Update now with automatic downloads off), checks its
//! size and SHA-256 against the manifest and its signature (macOS: Anomaly's notarized Developer
//! ID; Linux: the release key's signature over the release's SHA256SUMS; Windows: Anomaly's
//! Authenticode signature on the release's setup), and stages it. It
//! installs when the person says (Install updates: when they quit or restart, when asked, or right
//! away when nothing's unsaved), and never over unsaved work: the quit asks first. Checks go on while an update waits, so a newer release
//! replaces it, and Restart to update checks once more before the app quits into it. Versions are
//! display text and never compared: whenever the channel's current release isn't this version,
//! the app takes it, and another channel only once the person confirms the switch.
//!
//! Where Hex differs, this app doesn't need it yet: no package managers (it ships through none), no
//! beta channel, no old clients to migrate, no dev notes (the release notes are in a private
//! repository). Source builds (no `READER_VERSION` stamp), `READER_DISABLE_UPDATES=1`
//! and installs whose administrator set `DisableUpdates` never check.

mod state;
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(all(unix, not(target_os = "macos")), path = "linux.rs")]
mod platform;
pub mod view;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use reader_release::{protocol, transport};
use state::{Available, Core, Phase, Plan, StagedUpdate, build_channel as build_channel_of, channel_setting_value, follow_channel, resolve_channel};
pub use state::{CHANNELS, Off, Status, UpdateNow, Why};

const ARTIFACT: &str = "desktop";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// build.rs: set when the Release workflow stamped this build's version (`READER_VERSION`). A
/// build from a checkout has none, and never checks.
const RELEASE_BUILD: bool = option_env!("READER_RELEASE_BUILD").is_some();
/// build.rs: the manifest `sequence` this release was published with (`READER_RELEASE_SEQUENCE`),
/// giving a fresh release install its home-channel rollback floor at birth (T07-001).
const RELEASE_SEQUENCE: Option<&str> = option_env!("READER_RELEASE_SEQUENCE");
/// Whether this build ever checks, for the menus: a release build.
pub const BUILT: bool = RELEASE_BUILD;
const STARTUP_DELAY: Duration = Duration::from_secs(10);
const CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);
/// Dev builds land on every push to dev, so the dev channel checks often.
const DEV_CHECK_INTERVAL: Duration = Duration::from_secs(10 * 60);
/// Failed checks back off, but never past hourly: the service counts a running install from at
/// least one check an hour.
const MAX_BACKOFF: Duration = CHECK_INTERVAL;
const MANIFEST_TIMEOUT: Duration = Duration::from_secs(60);
/// Restart to update's final check: an unreachable service mustn't hold the restart for long.
const RESTART_MANIFEST_TIMEOUT: Duration = Duration::from_secs(15);
/// How long quitting waits for the worker to stop a download.
const STOP_WAIT: Duration = Duration::from_secs(1);
/// The setting naming the channel to follow (`stable` or `dev`); unset, `stable`.
pub const CHANNEL_SETTING: &str = "updates.channel";
/// Whether a new release downloads by itself (on unless set off).
pub const DOWNLOAD_SETTING: &str = "updates.download";
/// When a staged update installs: §quit§ (the default), §ask§ or §now§ (§Install§).
pub const INSTALL_SETTING: &str = "updates.install";

/// When a staged update installs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Install {
    /// At any quit, or Restart to update.
    Quit,
    /// Only when the person says: Update now or Restart to update. A quit leaves it staged.
    Ask,
    /// As soon as it's staged and no document has unsaved changes (the app restarts into it).
    Now,
}

impl Install {
    pub const ALL: [Install; 3] = [Install::Quit, Install::Ask, Install::Now];

    pub fn id(self) -> &'static str {
        match self {
            Install::Quit => "quit",
            Install::Ask => "ask",
            Install::Now => "now",
        }
    }

    pub fn setting() -> Install {
        let id = crate::config::string(INSTALL_SETTING);
        Install::ALL.into_iter().find(|i| Some(i.id()) == id.as_deref()).unwrap_or(Install::Quit)
    }
}

/// Whether a new release downloads by itself.
pub fn auto_download() -> bool {
    crate::config::switch(DOWNLOAD_SETTING).unwrap_or(true)
}

/// The service's name for the app, as the Release workflow publishes it (`release-service.sh`).
fn app() -> String {
    crate::brand::NAME.to_lowercase()
}

/// How this install receives updates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    /// The app downloads, checks and stages updates itself.
    Direct,
    /// An update links to its download, and why.
    DownloadOnly(Why),
}

struct Shared {
    core: Mutex<Core>,
    signal: Condvar,
    /// Set when quitting, so a download stops at once.
    canceled: AtomicBool,
    /// The running download's bytes so far and its size.
    progress: (AtomicU64, AtomicU64),
    method: Method,
    worker_done: Mutex<bool>,
    worker_done_signal: Condvar,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

fn shared() -> &'static Arc<Shared> {
    SHARED.get_or_init(|| {
        let off = if !RELEASE_BUILD {
            Some(Off::Source)
        } else if std::env::var_os(crate::brand::env_var("DISABLE_UPDATES")).is_some_and(|v| v == "1") {
            Some(Off::Disabled)
        } else if platform::updates_disabled_by_policy() {
            Some(Off::Managed)
        } else {
            None
        };
        let method = if off.is_some() { Method::DownloadOnly(Why::NotInstalled) } else { platform::method() };
        tracing::info!(?off, ?method, version = VERSION, "updates");
        Arc::new(Shared {
            core: Mutex::new(Core::with_floors(off.map_or(Phase::Idle, Phase::Off), sequence_floors())),
            signal: Condvar::new(),
            canceled: AtomicBool::new(false),
            progress: (AtomicU64::new(0), AtomicU64::new(0)),
            method,
            worker_done: Mutex::new(true),
            worker_done_signal: Condvar::new(),
        })
    })
}

static WAKER: Mutex<Option<rune::Waker>> = Mutex::new(None);
/// The status changed on the worker (`news` tells the window to build again).
static NEWS: AtomicBool = AtomicBool::new(false);

pub fn set_waker(w: rune::Waker) {
    *lock(&WAKER) = Some(w);
}

fn tell() {
    NEWS.store(true, Ordering::Release);
    if let Some(w) = lock(&WAKER).as_ref() {
        w();
    }
}

/// Whether the status changed since the last poll.
pub fn news() -> bool {
    NEWS.swap(false, Ordering::AcqRel)
}

/// Starts the worker, once: after the first page is up (DESIGN.md: slow work starts after the
/// first frame), and it waits 10 seconds more before it looks.
pub fn start() {
    static STARTED: AtomicBool = AtomicBool::new(false);
    let shared = shared().clone();
    if matches!(lock(&shared.core).phase, Phase::Off(_)) || STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    *lock(&shared.worker_done) = false;
    let worker = shared.clone();
    let spawned = std::thread::Builder::new().name("updater".into()).spawn(move || {
        platform::finish_on_launch();
        run(&worker);
        *lock(&worker.worker_done) = true;
        worker.worker_done_signal.notify_all();
    });
    if let Err(e) = spawned {
        tracing::error!("can't start the updater: {e}");
        *lock(&shared.worker_done) = true;
        lock(&shared.core).phase = Phase::Error(e.to_string());
    }
}

pub fn status() -> Status {
    status_of(shared())
}

fn status_of(s: &Shared) -> Status {
    let progress = (s.progress.0.load(Ordering::Relaxed), s.progress.1.load(Ordering::Relaxed));
    lock(&s.core).status(progress)
}

/// The status, once something asked for it (§status§ looks at the install first).
pub fn peek() -> Option<Status> {
    SHARED.get().map(|s| status_of(s))
}

/// Whether Restart to update is under way (its final check, then the quit).
pub fn restarting() -> bool {
    lock(&shared().core).restarting()
}

/// Whether this copy checks (not built from source, nor turned off).
pub fn checks() -> bool {
    !matches!(status(), Status::Off(_))
}

fn wake_if(asked: bool) {
    if asked {
        shared().signal.notify_all();
        tell();
    }
}

/// Checks now instead of at the next interval.
pub fn check_now() {
    wake_if(lock(&shared().core).request_check());
}

/// The person agreed to switch to the other channel's release: download and stage it now.
pub fn confirm_switch() {
    wake_if(lock(&shared().core).confirm_switch());
}

/// Update now: downloads and checks the update if it isn't yet, then `take_install` says to
/// restart into it.
pub fn update_now() -> UpdateNow {
    let now = lock(&shared().core).update_now();
    wake_if(now == UpdateNow::Wait);
    now
}

/// Update now was picked and the update is now staged: once, true.
pub fn take_install() -> bool {
    lock(&shared().core).take_install()
}

/// Whether this install replaces itself (the download and install settings apply).
pub fn updates_itself() -> bool {
    !checks_off() && shared().method == Method::Direct
}

fn checks_off() -> bool {
    matches!(lock(&shared().core).phase, Phase::Off(_))
}

/// The channel setting changed: look at once.
pub fn channel_changed() {
    check_now();
}

/// Restart to update: the worker checks the channel once more, so a release published since this
/// one was staged replaces it, then `take_restart` says the app may quit into it.
pub fn restart() {
    wake_if(lock(&shared().core).request_restart());
}

/// Restart to update's outcome, once: `Ok` when the app should quit now, into the update.
pub fn take_restart() -> Option<Result<(), String>> {
    lock(&shared().core).take_restart()
}

/// The app is quitting: stop the worker, and install what's staged (unless Install updates is
/// Ask me), opening it once this process has gone when `relaunch` (Restart to update).
pub fn on_quit(relaunch: bool) {
    let install = relaunch || Install::setting() != Install::Ask;
    let s = shared();
    s.canceled.store(true, Ordering::Release);
    lock(&s.core).stop = true;
    s.signal.notify_all();
    {
        let done = lock(&s.worker_done);
        let _ = s.worker_done_signal.wait_timeout_while(done, STOP_WAIT, |d| !*d);
    }
    // Installed under the lock, so no check adopts another update meanwhile. A switch gone back on
    // since it was staged (mid-download, the check after it hasn't run) isn't installed.
    let mut core = lock(&s.core);
    let setting = channel_setting();
    let ch = resolve_channel(setting.as_deref());
    let follow = follow_channel(VERSION, setting.as_deref());
    if let Some(gone) = core.drop_abandoned_switch(ch, follow) {
        tracing::info!(version = gone.version, channel = gone.channel, "the staged update's channel isn't followed any more: not installed");
        platform::discard(&gone.staged);
    }
    match core.quit(install) {
        Some(update) => match platform::install(&update.staged, relaunch) {
            Ok(()) => tracing::info!(version = update.version, relaunch, "installed the update at quit"),
            Err(e) => tracing::warn!("can't install the update at quit: {e}"),
        },
        None if !install => {
            if let Some(update) = &core.staged {
                tracing::info!(version = update.version, "the staged update waits: Install updates is Ask me");
            }
        }
        None => {}
    }
}

/// Waits `delay` or until woken; true when the worker should stop.
fn wait(shared: &Shared, delay: Duration) -> bool {
    let mut core = lock(&shared.core);
    let deadline = std::time::Instant::now() + delay;
    while !core.check_requested && !core.stop {
        let now = std::time::Instant::now();
        if now >= deadline {
            break;
        }
        core = shared.signal.wait_timeout(core, deadline - now).unwrap_or_else(|e| e.into_inner()).0;
    }
    core.check_requested = false;
    core.stop
}

fn check_interval(channel: &str) -> Duration {
    if channel == "dev" { DEV_CHECK_INTERVAL } else { CHECK_INTERVAL }
}

fn run(shared: &Shared) {
    let mut cache = transport::ManifestCache::default();
    let mut failures = 0;
    if wait(shared, STARTUP_DELAY) {
        return;
    }
    loop {
        let (restarting, staged, confirmed) = lock(&shared.core).begin_check();
        tell();
        let result = check(shared, &mut cache, staged.as_ref(), restarting, confirmed.as_deref());
        let delay = {
            let mut core = lock(&shared.core);
            let interval = core.last_channel.as_deref().map_or(CHECK_INTERVAL, check_interval);
            let delay = match &result {
                Ok(_) => {
                    failures = 0;
                    interval
                }
                Err(why) => {
                    tracing::warn!("update check failed: {why}");
                    failures = (failures + 1).min(8);
                    (interval * 2u32.pow(failures)).min(MAX_BACKOFF)
                }
            };
            core.finish(result, restarting);
            delay
        };
        tell();
        if wait(shared, delay) {
            return;
        }
    }
}

/// The channel this build was published on: `dev` for a dev build (`0.0.0-dev-<run>`), else
/// `stable`. Used for build-sequence floor seeding and `User-Agent`.
fn build_channel() -> &'static str {
    build_channel_of(VERSION)
}

/// The user's explicit `updates.channel` setting, if valid.
fn channel_setting() -> Option<String> {
    crate::config::string(CHANNEL_SETTING).filter(|c| CHANNELS.contains(&c.as_str()))
}

/// The channel to check: the explicit setting, else `stable` (including on `0.0.0-dev-*` builds so
/// launch-day installs graduate onto `stable` automatically).
pub fn channel() -> String {
    resolve_channel(channel_setting().as_deref()).to_owned()
}

/// `READER_RELEASE_BASE_URL` (HTTPS only) points a build at another service origin, for tests
/// against a fixture service.
fn manifest_url(artifact: &str, channel: &str) -> String {
    let origin = std::env::var(crate::brand::env_var("RELEASE_BASE_URL")).ok();
    reader_release::manifest_url(origin.as_deref(), &app(), artifact, channel)
}

/// What the platform's checks need to fetch more of the release (Linux: its signed checksums;
/// macOS: the CLI of the same release).
pub(crate) struct Fetch<'a> {
    pub user_agent: &'a str,
    pub dir: &'a Path,
    pub channel: &'a str,
    pub canceled: &'a AtomicBool,
}

impl Fetch<'_> {
    /// The current manifest of another of the app's artifacts on this channel, and its text.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn manifest(&self, artifact: &str) -> Result<(String, protocol::Manifest, String), String> {
        let url = manifest_url(artifact, self.channel);
        let text = transport::ManifestCache::default().fetch(&url, self.user_agent, self.dir, MANIFEST_TIMEOUT)?;
        let manifest = protocol::parse_manifest(&text).ok_or_else(|| format!("the {artifact} manifest was rejected: malformed"))?;
        Ok((url, manifest, text))
    }

    /// A target of `manifest` (at `url`), checked against its size and SHA-256.
    #[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
    pub fn file(&self, url: &str, target: &protocol::Target) -> Result<PathBuf, String> {
        let at = protocol::resolve_url(url, &target.url).ok_or_else(|| format!("the URL {} is not usable", target.url))?;
        transport::download(&at, self.user_agent, target, self.dir, &|_| {}, self.canceled)
    }
}

fn check(shared: &Shared, cache: &mut transport::ManifestCache, staged: Option<&StagedUpdate>, restarting: bool, confirmed_switch: Option<&str>) -> Result<Phase, String> {
    let updates = updates_dir()?;
    // Read at each check, so a change in Settings or the file applies at the next.
    let built = build_channel();
    let setting = channel_setting();
    let channel = resolve_channel(setting.as_deref()).to_owned();
    let follow = follow_channel(VERSION, setting.as_deref());
    let user_agent = transport::user_agent(&app(), built, VERSION);
    let abandoned = {
        let mut core = lock(&shared.core);
        core.last_channel = Some(channel.clone());
        core.drop_abandoned_switch(&channel, follow)
    };
    let staged = match &abandoned {
        Some(gone) => {
            tracing::info!(version = gone.version, channel = gone.channel, "the staged update's channel isn't followed any more: dropped");
            platform::discard(&gone.staged);
            None
        }
        None => staged,
    };
    let url = manifest_url(ARTIFACT, &channel);
    let timeout = if restarting { RESTART_MANIFEST_TIMEOUT } else { MANIFEST_TIMEOUT };
    let manifest = cache.fetch(&url, &user_agent, &updates, timeout).map_err(|e| if e == transport::NOT_FOUND { format!("there's no {channel} release yet") } else { e })?;
    // If the channel setting changed mid-fetch so this channel is no longer followed, drop any
    // abandoned staged update and abort before deciding or downloading; the next check runs right away.
    let now_setting = channel_setting();
    let now_channel = resolve_channel(now_setting.as_deref());
    let now_follow = follow_channel(VERSION, now_setting.as_deref());
    if channel != now_channel && channel != now_follow {
        let (gone, has_staged) = {
            let mut core = lock(&shared.core);
            (core.drop_abandoned_switch(now_channel, now_follow), core.staged.is_some())
        };
        if let Some(gone) = gone {
            tracing::info!(version = gone.version, channel = gone.channel, "the staged update's channel isn't followed any more: dropped");
            platform::discard(&gone.staged);
        }
        return Ok(if has_staged { Phase::Staged } else { Phase::Idle });
    }
    let install = protocol::Install {
        version: VERSION.into(),
        target: platform::TARGET.into(),
        // An install that can't replace itself is still the direct distribution: its update is
        // the platform's download (Hex's DownloadOnly).
        distribution: "direct".into(),
        rollout_bucket: rollout_bucket()?,
        // The targets are archives (a zipped bundle, a tarball), which the running build can't
        // reproduce, so it's identified by its exact version.
        sha256: None,
        channel: Some(now_follow.into()),
        highest_sequence: lock(&shared.core).floor(&channel),
    };
    let decision = protocol::decide(&app(), ARTIFACT, &channel, &manifest, &install);
    tracing::info!(?decision, "update decision");
    // T07-001: for an unstamped fresh install that started without READER_RELEASE_SEQUENCE, anchor
    // its build-channel floor once the running build is confirmed up_to_date so later replayed
    // manifests cannot roll it back.
    if let Some(seq) = protocol::parse_manifest(&manifest).map(|m| m.sequence())
        && lock(&shared.core).anchor_home_floor(&channel, built, &decision, seq)
    {
        let _ = remember_sequence(&channel, seq);
    }
    // Dropped under the lock before its files go (and the download folder it's unpacked in is
    // pruned), so a quit installs all of it or none of it.
    let staged = match lock(&shared.core).drop_rolled_back(&decision) {
        Some(gone) => {
            tracing::info!(version = gone.version, "the channel's release is this build again: the staged update is dropped");
            platform::discard(&gone.staged);
            None
        }
        None => staged,
    };
    let download_only = match shared.method {
        Method::DownloadOnly(why) => Some(why),
        Method::Direct => None,
    };
    match state::plan(decision, staged, &channel, download_only, auto_download(), restarting, confirmed_switch)? {
        Plan::Phase(phase) => {
            if matches!(phase, Phase::Idle) {
                transport::prune(&updates, None);
            }
            Ok(phase)
        }
        Plan::Website { version, why } => Ok(Phase::Available(Available::Download { version, url: crate::brand::WEBSITE.into(), why })),
        Plan::Link { version, why } => {
            let link = platform::download_target().and_then(|name| protocol::parse_manifest(&manifest)?.release.target(name).and_then(|t| protocol::resolve_url(&url, &t.url)));
            let link = link.unwrap_or_else(|| crate::brand::WEBSITE.into());
            tracing::info!(?why, %link, "this install can't update itself: Update now opens the download");
            Ok(Phase::Available(Available::Download { version, url: link, why }))
        }
        Plan::Download { version, target } => {
            let at = protocol::resolve_url(&url, &target.url).ok_or_else(|| format!("the update URL {} is not usable", target.url))?;
            lock(&shared.core).start_download(&version);
            shared.progress.0.store(0, Ordering::Relaxed);
            shared.progress.1.store(target.size, Ordering::Relaxed);
            tell();
            transport::prune(&updates, Some(&target.sha256));
            let fetch = Fetch { user_agent: &user_agent, dir: &updates, channel: &channel, canceled: &shared.canceled };
            platform::check_signed(&fetch, &at, &target, &version)?;
            let shown = AtomicU64::new(u64::MAX);
            let progress = |done: u64| {
                shared.progress.0.store(done, Ordering::Relaxed);
                // The window builds again only when the percentage changes.
                let percent = done * 100 / target.size.max(1);
                if shown.swap(percent, Ordering::Relaxed) != percent {
                    tell();
                }
            };
            let file = transport::download(&at, &user_agent, &target, &updates, &progress, &shared.canceled)?;
            let sequence = protocol::parse_manifest(&manifest).map(|m| m.sequence()).ok_or_else(|| "the update manifest was rejected: malformed".to_string())?;
            let staged = platform::stage(&fetch, &file, &version).map_err(|e| format!("can't stage {} {version}: {e}", crate::brand::NAME))?;
            let kept = staged.clone();
            // If the channel setting changed mid-download so this channel is no longer followed,
            // discard immediately instead of adopting and flashing Ready before the next check.
            let now_setting = channel_setting();
            let now_channel = resolve_channel(now_setting.as_deref());
            let now_follow = follow_channel(VERSION, now_setting.as_deref());
            if channel != now_channel && channel != now_follow {
                tracing::info!(version, channel, "the downloaded update's channel isn't followed any more: discarded");
                platform::discard(&kept);
                let has_staged = lock(&shared.core).staged.is_some();
                return Ok(if has_staged { Phase::Staged } else { Phase::Idle });
            }
            if !lock(&shared.core).adopt(StagedUpdate { staged, sha256: target.sha256, version, sequence, channel: channel.clone() }) {
                platform::discard(&kept);
                return Ok(Phase::Applied);
            }
            remember_sequence(&channel, sequence)?;
            platform::remove_superseded(&kept);
            Ok(Phase::Staged)
        }
    }
}

fn updates_dir() -> Result<PathBuf, String> {
    let dirs = crate::app::app_dirs().ok_or("there's no folder for downloads")?;
    let updates = dirs.cache().join("updates");
    std::fs::create_dir_all(&updates).map_err(|e| format!("can't make {}: {e}", updates.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&updates, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    }
    Ok(updates)
}

/// This install's rollout bucket, 0–99: drawn once and kept with the machine's state. It never
/// leaves the device. The standard library's hasher keys come from the OS's random source.
fn rollout_bucket() -> Result<u64, String> {
    use std::hash::{BuildHasher, Hasher};
    let dirs = crate::app::app_dirs().ok_or("there's no folder for the app's state")?;
    let path = dirs.state().join("update-bucket");
    if let Some(n) = std::fs::read_to_string(&path).ok().and_then(|t| t.trim().parse::<u32>().ok()) {
        return Ok(u64::from(n) % 100);
    }
    let n = std::collections::hash_map::RandomState::new().build_hasher().finish() as u32;
    std::fs::create_dir_all(dirs.state()).map_err(|e| e.to_string())?;
    let partial = path.with_extension("partial");
    std::fs::write(&partial, format!("{n}\n")).and_then(|()| std::fs::rename(&partial, &path)).map_err(|e| e.to_string())?;
    Ok(u64::from(n) % 100)
}

/// Merges persisted per-channel floors with this build's own stamped manifest sequence for its
/// home channel (T07-001: a fresh release install starts with a non-empty home-channel floor so a
/// replayed older manifest is refused before the first update is ever staged). Never lowers a
/// higher persisted floor.
fn initial_floors(
    mut persisted: std::collections::BTreeMap<String, u64>,
    home: &str,
    build_sequence: Option<u64>,
) -> std::collections::BTreeMap<String, u64> {
    if let Some(seq) = build_sequence {
        let floor = persisted.entry(home.to_owned()).or_default();
        *floor = (*floor).max(seq);
    }
    persisted
}

/// Each channel's highest manifest `sequence` this install has taken, kept in the state folder
/// beside its rollout bucket, seeded with this build's own `READER_RELEASE_SEQUENCE` on its home
/// channel. It outlives the process, so a replayed older manifest is still a rollback after a
/// restart (the manifest isn't signed and its versions aren't ordered).
fn sequence_floors() -> std::collections::BTreeMap<String, u64> {
    let persisted = CHANNELS.iter().filter_map(|channel| sequence_floor(channel).map(|floor| ((*channel).to_owned(), floor))).collect();
    initial_floors(persisted, build_channel(), RELEASE_SEQUENCE.and_then(protocol::parse_sequence))
}

fn sequence_floor(channel: &str) -> Option<u64> {
    if !protocol::is_name(channel) {
        return None;
    }
    let path = crate::app::app_dirs()?.state().join(format!("update-sequence-{channel}"));
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// Raises the channel's persisted floor to `sequence`, never lowering it.
fn remember_sequence(channel: &str, sequence: u64) -> Result<(), String> {
    if !protocol::is_name(channel) {
        return Err(format!("not a channel: {channel}"));
    }
    let dirs = crate::app::app_dirs().ok_or("there's no folder for the app's state")?;
    let path = dirs.state().join(format!("update-sequence-{channel}"));
    if sequence_floor(channel).is_some_and(|floor| floor >= sequence) {
        return Ok(());
    }
    std::fs::create_dir_all(dirs.state()).map_err(|e| e.to_string())?;
    let partial = path.with_extension("partial");
    std::fs::write(&partial, format!("{sequence}\n")).and_then(|()| std::fs::rename(&partial, &path)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::Decision;
    use state::{Restart, plan, replaces_staged};

    fn manifest(channel: &str, version: &str, sha: char) -> String {
        let sha = sha.to_string().repeat(64);
        serde_json::json!({
            "schema": 1, "app": app(), "artifact": "desktop", "channel": channel, "sequence": 1,
            "published_at": "2026-12-04T00:00:00Z",
            "release": {
                "version": version, "rollout_percent": 100, "distributions": [{ "kind": "direct" }],
                "targets": { "linux-x64": { "url": format!("/release/{}/files/{sha}/app.tar.gz", app()), "sha256": sha, "size": 1 } }
            }
        })
        .to_string()
    }

    fn install(version: &str, channel: &str) -> protocol::Install {
        protocol::Install { version: version.into(), target: "linux-x64".into(), distribution: "direct".into(), rollout_bucket: 50, sha256: None, channel: Some(channel.into()), highest_sequence: None }
    }

    /// The decisions this app acts on: the channel's release when it isn't this version; another
    /// channel's only as a switch the person confirms; a staged update replaced only by a
    /// different release this install takes by itself.
    #[test]
    fn decisions_and_what_replaces_a_staged_update() {
        let dev = manifest("dev", "0.0.0-dev-45", 'b');
        let update = protocol::decide(&app(), "desktop", "dev", &dev, &install("0.0.0-dev-44", "dev"));
        assert!(matches!(&update, Decision::Install { reason: protocol::Reason::Update, version, .. } if version == "0.0.0-dev-45"));
        assert!(matches!(protocol::decide(&app(), "desktop", "dev", &dev, &install("0.0.0-dev-45", "dev")), Decision::None { reason: "up_to_date" }));
        let stable = manifest("stable", "0.2.0", 'c');
        let switch = protocol::decide(&app(), "desktop", "stable", &stable, &install("0.0.0-dev-45", "dev"));
        assert!(matches!(switch, Decision::Install { reason: protocol::Reason::Switch, .. }));
        assert!(matches!(protocol::decide(&app(), "desktop", "stable", &dev, &install("0.0.0-dev-44", "dev")), Decision::Reject { reason: "wrong_channel" }));
        assert!(matches!(protocol::decide("hex", "desktop", "dev", &dev, &install("0.0.0-dev-44", "dev")), Decision::Reject { reason: "wrong_app" }));

        assert!(replaces_staged(&update, &"a".repeat(64)));
        assert!(!replaces_staged(&update, &"b".repeat(64)));
        assert!(!replaces_staged(&switch, &"a".repeat(64)));
        assert!(!replaces_staged(&Decision::None { reason: "up_to_date" }, &"a".repeat(64)));
    }

    fn core(phase: Phase) -> Core {
        Core::with_floors(phase, std::collections::BTreeMap::new())
    }

    /// A switch, or an update with automatic downloads off, downloads nothing until it's
    /// confirmed, and then only the release confirmed; Restart to update needs a staged update and
    /// checks once more first.
    #[test]
    fn switches_wait_for_the_person_and_restarts_check_first() {
        let mut c = core(Phase::Idle);
        assert!(!c.confirm_switch());
        c.phase = Phase::Available(Available::Switch { channel: "stable".into(), version: "0.2.0".into(), sha256: "c".repeat(64) });
        assert!(c.confirm_switch());
        assert!(matches!(c.begin_check(), (false, None, Some(sha)) if sha == "c".repeat(64)));
        // The confirmation is for that one check.
        assert!(matches!(c.begin_check(), (false, None, None)));
        // Update now on an update not downloaded: that release, then install once staged.
        c.phase = Phase::Available(Available::Update { version: "0.0.0-dev-45".into(), sha256: "b".repeat(64) });
        assert_eq!(c.update_now(), UpdateNow::Wait);
        assert!(c.install_requested && matches!(c.begin_check(), (false, None, Some(sha)) if sha == "b".repeat(64)));

        let mut c = core(Phase::Idle);
        assert!(!c.request_restart());
        c.staged = Some(StagedUpdate { staged: platform::Staged::dummy(), sha256: "b".repeat(64), version: "0.0.0-dev-45".into(), sequence: 1, channel: "dev".into() });
        c.phase = Phase::Staged;
        assert!(c.request_restart() && c.check_requested && c.restarting());
        assert!(matches!(c.status((0, 0)), Status::Ready { .. }));
        c.finish(Ok(Phase::Idle), true);
        assert!(matches!(c.restart, Restart::Done(Ok(()))) && matches!(c.phase, Phase::Staged));
        // Installed at quit: nothing staged later replaces it.
        c.phase = Phase::Applied;
        assert!(!c.adopt(StagedUpdate { staged: platform::Staged::dummy(), sha256: "d".repeat(64), version: "0.0.0-dev-46".into(), sequence: 2, channel: "dev".into() }));
    }

    /// A switch confirmed, then gone back on: a dev build staged stable's release, and the setting
    /// is back on dev, the build's own (so it's unset). The next check, or the quit if it comes
    /// first, drops the staged release, so the quit installs nothing and the app stays on dev. A
    /// dev update staged before a switch to stable that isn't confirmed yet stays.
    #[test]
    fn a_switch_gone_back_on_is_not_installed() {
        let update = |version: &str, sha: char, channel: &str| StagedUpdate { staged: platform::Staged::dummy(), sha256: sha.to_string().repeat(64), version: version.into(), sequence: 1, channel: channel.into() };
        let mut c = core(Phase::Staged);
        c.staged = Some(update("0.0.0-dev-45", 'b', "dev"));
        assert!(c.drop_abandoned_switch("stable", "dev").is_none() && c.staged.is_some());

        c.staged = Some(update("0.2.0", 'c', "stable"));
        assert!(c.drop_abandoned_switch("stable", "dev").is_none());
        // As `check` goes: what's staged as the check begins, unless dropped for the channel checked.
        let (restarting, staged, confirmed) = c.begin_check();
        let staged = if c.drop_abandoned_switch("dev", "dev").is_some() { None } else { staged };
        let current = protocol::decide(&app(), "desktop", "dev", &manifest("dev", "0.0.0-dev-45", 'b'), &install("0.0.0-dev-45", "dev"));
        let Ok(Plan::Phase(next)) = plan(current, staged.as_ref(), "dev", None, true, restarting, confirmed.as_deref()) else { panic!("a check with nothing to download") };
        c.finish(Ok(next), restarting);
        assert_eq!(c.status((0, 0)), Status::Current { checked: true });
        assert!(c.quit(true).is_none());

        // Gone back on while stable's release downloaded: staged after, and the quit comes before
        // the check that follows. As `on_quit` goes.
        let mut c = core(Phase::Staged);
        c.staged = Some(update("0.2.0", 'c', "stable"));
        assert!(c.drop_abandoned_switch("dev", "dev").is_some());
        assert!(c.quit(true).is_none());
    }
    /// A bad release pulled: dev's current release is this build again while the pulled one is
    /// staged. The next check drops it, so neither the quit nor Restart to update installs it, and
    /// the status is up to date. A quit that already installed it isn't undone.
    #[test]
    fn a_release_rolled_back_is_not_installed() {
        let pulled = StagedUpdate { staged: platform::Staged::dummy(), sha256: "c".repeat(64), version: "0.0.0-dev-46".into(), sequence: 1, channel: "dev".into() };
        let rolled_back = || protocol::decide(&app(), "desktop", "dev", &manifest("dev", "0.0.0-dev-45", 'b'), &install("0.0.0-dev-45", "dev"));
        // As `check` goes, then `run`.
        let check = |c: &mut Core| {
            let (restarting, staged, confirmed) = c.begin_check();
            let current = rolled_back();
            let staged = if c.drop_rolled_back(&current).is_some() { None } else { staged };
            let Ok(Plan::Phase(next)) = plan(current, staged.as_ref(), "dev", None, true, restarting, confirmed.as_deref()) else { panic!("a check with nothing to download") };
            c.finish(Ok(next), restarting);
        };

        let mut c = core(Phase::Staged);
        c.staged = Some(pulled.clone());
        check(&mut c);
        assert_eq!(c.status((0, 0)), Status::Current { checked: true });
        assert!(c.quit(true).is_none());

        // Restart to update: its final check finds the rollback, and the app doesn't quit into it.
        let mut c = core(Phase::Staged);
        c.staged = Some(pulled.clone());
        assert!(c.request_restart());
        check(&mut c);
        assert_eq!(c.take_restart(), Some(Err("no update is ready".into())));
        assert_eq!(c.status((0, 0)), Status::Current { checked: true });
        assert!(c.quit(true).is_none());

        // Installed at quit before the check got to it: it stays installed.
        let mut c = core(Phase::Staged);
        c.staged = Some(pulled);
        assert!(c.quit(true).is_some());
        assert!(c.drop_rolled_back(&rolled_back()).is_none());
    }

    /// A version the service withdraws is refused, and dropped from what's staged, so a quit
    /// never installs it whatever its signature says.
    #[test]
    fn a_revoked_release_is_not_installed() {
        let mut raw: serde_json::Value = serde_json::from_str(&manifest("dev", "0.0.0-dev-46", 'c')).unwrap();
        raw["release"]["revoked_versions"] = serde_json::json!(["0.0.0-dev-46"]);
        let revoked = raw.to_string();
        let decision = protocol::decide(&app(), "desktop", "dev", &revoked, &install("0.0.0-dev-45", "dev"));
        assert!(matches!(decision, Decision::None { reason: "revoked" }));

        let mut c = core(Phase::Staged);
        c.staged = Some(StagedUpdate { staged: platform::Staged::dummy(), sha256: "c".repeat(64), version: "0.0.0-dev-46".into(), sequence: 1, channel: "dev".into() });
        assert!(c.drop_rolled_back(&decision).is_some());
        assert!(c.quit(true).is_none());
    }

    /// T07-001: a fresh install that has never staged an update must still hold a rollback floor
    /// on its home channel so a replayed older manifest is refused rather than installed.
    #[test]
    fn t07_001_fresh_install_refuses_replayed_older_manifest() {
        let mut raw_cur: serde_json::Value = serde_json::from_str(&manifest("dev", "0.0.0-dev-45", 'b')).unwrap();
        raw_cur["sequence"] = serde_json::json!(45);
        let cur_manifest = raw_cur.to_string();

        let mut raw_old: serde_json::Value = serde_json::from_str(&manifest("dev", "0.0.0-dev-44", 'a')).unwrap();
        raw_old["sequence"] = serde_json::json!(44);
        let old_manifest = raw_old.to_string();

        // 1. Fresh release install with build-stamped READER_RELEASE_SEQUENCE=45: rejects replayed
        // sequence 44 immediately, accepts sequence 46, and keeps other channels independent.
        let seeded = Core::with_floors(Phase::Idle, initial_floors(std::collections::BTreeMap::new(), "dev", protocol::parse_sequence("45")));
        assert_eq!(seeded.floor("dev"), Some(45));
        assert_eq!(seeded.floor("stable"), None);
        let mut inst = install("0.0.0-dev-45", "dev");
        inst.highest_sequence = seeded.floor("dev");
        let replay = protocol::decide(&app(), "desktop", "dev", &old_manifest, &inst);
        assert!(matches!(replay, Decision::None { reason: "rollback" }), "replayed lower-sequence manifest must be rejected as rollback, got {replay:?}");

        let mut raw_new: serde_json::Value = serde_json::from_str(&manifest("dev", "0.0.0-dev-46", 'c')).unwrap();
        raw_new["sequence"] = serde_json::json!(46);
        let newer = protocol::decide(&app(), "desktop", "dev", &raw_new.to_string(), &inst);
        assert!(matches!(newer, Decision::Install { reason: protocol::Reason::Update, .. }));

        // Persisted higher floor is never lowered by the build stamp.
        let higher = initial_floors(std::collections::BTreeMap::from([("dev".to_owned(), 50)]), "dev", protocol::parse_sequence("45"));
        assert_eq!(higher.get("dev"), Some(&50));

        // 2. Unstamped fresh install: observing up_to_date on home channel anchors its floor so a
        // subsequent replayed older manifest is refused as rollback.
        let mut c = core(Phase::Idle);
        let mut inst = install("0.0.0-dev-45", "dev");
        inst.highest_sequence = c.floor("dev");
        let cur = protocol::decide(&app(), "desktop", "dev", &cur_manifest, &inst);
        assert!(matches!(cur, Decision::None { reason: "up_to_date" }));
        assert!(c.anchor_home_floor("dev", "dev", &cur, 45));
        assert_eq!(c.floor("dev"), Some(45));

        inst.highest_sequence = c.floor("dev");
        let replay = protocol::decide(&app(), "desktop", "dev", &old_manifest, &inst);
        assert!(matches!(replay, Decision::None { reason: "rollback" }), "replayed lower-sequence manifest must be rejected as rollback, got {replay:?}");
    }

    /// Launch-day `0.0.0-dev-*` installs (unset `CHANNEL_SETTING`) graduate automatically onto
    /// `stable` `1.0.0+` despite `dev`'s much higher sequence floor, explicit `dev` opt-in persists
    /// and stays on `dev`, rollback floors hold on both channels, and `stable -> dev` still requires
    /// switch confirmation.
    #[test]
    fn launch_dev_graduates_to_stable_while_preserving_explicit_dev_floors_and_switch_consent() {
        let sequenced_manifest = |channel: &str, version: &str, sha: char, sequence: u64| -> String {
            let mut raw: serde_json::Value = serde_json::from_str(&manifest(channel, version, sha)).unwrap();
            raw["sequence"] = serde_json::json!(sequence);
            raw.to_string()
        };

        // 1. Unset CHANNEL_SETTING on 0.0.0-dev-325 resolves to stable and stages stable 1.0.0
        // (sequence 1) even when dev already holds a high sequence floor (325).
        assert_eq!(build_channel_of("0.0.0-dev-325"), "dev");
        assert_eq!(resolve_channel(None), "stable");
        assert_eq!(follow_channel("0.0.0-dev-325", None), "stable");
        let mut c = Core::with_floors(
            Phase::Idle,
            initial_floors(std::collections::BTreeMap::from([("dev".to_owned(), 319)]), build_channel_of("0.0.0-dev-325"), protocol::parse_sequence("325")),
        );
        assert_eq!(c.floor("dev"), Some(325));
        assert_eq!(c.floor("stable"), None);

        let stable_v1 = sequenced_manifest("stable", "1.0.0", '1', 1);
        let mut inst = install("0.0.0-dev-325", follow_channel("0.0.0-dev-325", None));
        inst.highest_sequence = c.floor("stable");
        let dec = protocol::decide(&app(), "desktop", "stable", &stable_v1, &inst);
        assert!(matches!(&dec, Decision::Install { reason: protocol::Reason::Update, version, .. } if version == "1.0.0"), "got {dec:?}");
        assert!(matches!(plan(dec.clone(), None, "stable", None, true, false, None), Ok(Plan::Download { version, .. }) if version == "1.0.0"));
        assert!(matches!(
            plan(dec, None, "stable", None, false, false, None),
            Ok(Plan::Phase(Phase::Available(Available::Update { version, .. }))) if version == "1.0.0"
        ));
        assert!(c.adopt(StagedUpdate { staged: platform::Staged::dummy(), sha256: "1".repeat(64), version: "1.0.0".into(), sequence: 1, channel: "stable".into() }));
        assert_eq!(c.floor("stable"), Some(1));
        assert_eq!(c.floor("dev"), Some(325));
        assert!(c.drop_abandoned_switch(resolve_channel(None), follow_channel("0.0.0-dev-325", None)).is_none());

        // 2. Explicitly picking "dev" in Settings persists Some("dev"), picking "stable" clears to
        // None; switching to "dev" drops any staged stable graduation and keeps following dev.
        assert_eq!(channel_setting_value("dev").as_deref(), Some("dev"));
        assert_eq!(channel_setting_value("stable"), None);
        assert_eq!(resolve_channel(Some("dev")), "dev");
        assert_eq!(follow_channel("0.0.0-dev-325", Some("dev")), "dev");
        assert!(c.drop_abandoned_switch(resolve_channel(Some("dev")), follow_channel("0.0.0-dev-325", Some("dev"))).is_some());
        assert!(c.staged.is_none());

        let dev_next = sequenced_manifest("dev", "0.0.0-dev-326", 'd', 326);
        let mut dev_inst = install("0.0.0-dev-325", follow_channel("0.0.0-dev-325", Some("dev")));
        dev_inst.highest_sequence = c.floor("dev");
        let dev_dec = protocol::decide(&app(), "desktop", "dev", &dev_next, &dev_inst);
        assert!(matches!(&dev_dec, Decision::Install { reason: protocol::Reason::Update, version, .. } if version == "0.0.0-dev-326"));

        // 3. Anti-rollback floor protection remains enforced on BOTH dev and stable.
        let dev_old = sequenced_manifest("dev", "0.0.0-dev-319", 'a', 319);
        assert!(matches!(protocol::decide(&app(), "desktop", "dev", &dev_old, &dev_inst), Decision::None { reason: "rollback" }));

        assert!(c.adopt(StagedUpdate { staged: platform::Staged::dummy(), sha256: "2".repeat(64), version: "1.0.1".into(), sequence: 2, channel: "stable".into() }));
        assert_eq!(c.floor("stable"), Some(2));
        let mut stable_inst = install("1.0.1", follow_channel("1.0.1", None));
        stable_inst.highest_sequence = c.floor("stable");
        assert!(matches!(protocol::decide(&app(), "desktop", "stable", &stable_v1, &stable_inst), Decision::None { reason: "rollback" }));

        // 4. Explicit switch stable -> dev still requires user confirmation (Status::Switch).
        assert_eq!(resolve_channel(Some("dev")), "dev");
        assert_eq!(follow_channel("1.0.1", Some("dev")), "stable");
        let mut switch_inst = install("1.0.1", follow_channel("1.0.1", Some("dev")));
        switch_inst.highest_sequence = c.floor("dev");
        let switch_dec = protocol::decide(&app(), "desktop", "dev", &dev_next, &switch_inst);
        assert!(matches!(&switch_dec, Decision::Install { reason: protocol::Reason::Switch, version, .. } if version == "0.0.0-dev-326"));
        assert!(matches!(
            plan(switch_dec, None, "dev", None, true, false, None),
            Ok(Plan::Phase(Phase::Available(Available::Switch { channel, version, .. }))) if channel == "dev" && version == "0.0.0-dev-326"
        ));
    }
}
