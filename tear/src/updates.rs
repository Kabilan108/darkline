//! The desktop updater's decisions, driven headless: the release protocol's client rules and the
//! updater's state (crates/release's protocol.rs and apps/desktop/src/updater's state.rs, included
//! as they are),
//! called as its worker, the window and the quit call them, against releases published on the
//! stable and dev channels (and a channel rolled back to the running build, a bad release pulled). Checks fetch, decide, download (or fail to) and stage; the person picks
//! the channel, automatic downloads and when to install, picks Update now, Restart to update or
//! confirms a switch, and quits, relaunching into what was installed (or into a launch that never
//! checks). The test keeps what was published, what the person chose and agreed to, and checks
//! that the app takes nothing more: another channel's release only once the person confirms it, a
//! download with automatic downloads off only once they ask for it, and what Update now asked for
//! installed once it's staged, and a release pulled (the channel rolled back to the running build)
//! dropped at the next check, installed neither at a quit nor by Restart to update.

#[path = "../../crates/release/src/protocol.rs"]
#[allow(dead_code)]
mod protocol;
#[path = "../../apps/desktop/src/updater/state.rs"]
#[allow(dead_code)]
mod state;

/// The app's platform module, as the state sees it: a staged update is a handle the test needn't
/// open.
mod platform {
    #[derive(Clone, Debug)]
    pub struct Staged;

    #[cfg(test)]
    impl Staged {
        pub fn dummy() -> Self {
            Self
        }
    }
}


use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use state::{Available, CHANNELS, Core, Off, Phase, Plan, Restart, StagedUpdate, Status, UpdateNow, build_channel, channel_setting_value, follow_channel, resolve_channel};
use std::collections::{BTreeMap, BTreeSet};
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World, expect_eq};

/// Planted in this host, not in the app: a switch offered is taken as if confirmed. Proves the
/// consent checks can fail.
const BUG: &str = "unconfirmed-switch";
const HOST: &str = "updater";
/// The service's name for the app, as the manifests carry it (the app's is its product name).
const APP: &str = "app";
const TARGET: &str = "macos-arm64";
/// This install's rollout bucket: a release rolled out to 0 % defers it, to 100 % reaches it.
const BUCKET: u64 = 50;
/// Starting dev sequence, well ahead of stable (sequence 1), mirroring launch-day dev installs.
const FIRST_DEV_SEQUENCE: u64 = 319;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub channel: String,
    pub version: String,
    pub sha: String,
    pub required: bool,
    pub rollout: u64,
    /// The service's ordering, which the client's floor is compared with.
    #[serde(default)]
    pub sequence: u64,
}

/// The build installed first: a launch-day dev build (`0.0.0-dev-319`, sequence 319) with an
/// earlier dev release (`0.0.0-dev-318`, sequence 318) available to replay and `stable` `1.0.0`
/// (sequence 1) ready for automatic graduation.
fn first_build() -> Build {
    Build { version: format!("0.0.0-dev-{FIRST_DEV_SEQUENCE}"), sha: format!("{:064x}", 2) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// Install updates when quitting or restarting (the default).
    #[default]
    Quit,
    Ask,
    Now,
}

/// What the release service answers a manifest request with.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Answer {
    /// It doesn't answer.
    Down,
    /// 404: the channel has no release yet.
    NotFound,
    Manifest(String),
}

/// What happens next: the release service changes, the updater's worker moves, or the person acts.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    /// The service publishes a release.
    Publish { channel: String, required: bool, rollout: u64 },
    /// The service rolls the build's own channel back to the running build (a bad release pulled).
    Rollback { channel: String },
    /// The service stops answering, or answers again.
    Down { down: bool },
    /// The worker wakes (its interval, or a request) and starts a check.
    Wake,
    /// The service's answer to the check's manifest request arrives and the check decides.
    Fetched { answer: Answer },
    /// The download ends, checked and staged, or failing.
    Downloaded { ok: bool },
    /// Settings: the channel, automatic downloads, when to install.
    Channel { channel: String },
    AutoDownload { on: bool },
    InstallWhen { mode: Mode },
    CheckNow,
    ConfirmSwitch,
    /// Update now, wherever it's picked (Restart to update once it's staged).
    UpdateNow,
    /// A document gets unsaved changes, or is saved.
    Edit { unsaved: bool },
    /// The window's poll: Restart to update's outcome, Update now's install, Install right away.
    Poll,
    Quit,
    /// The app is opened again, into what the quit installed; `off`: a launch that never checks.
    Launch { off: bool },
}

/// A build: what runs, what's staged, what a quit installs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Build {
    pub version: String,
    pub sha: String,
}

/// What a check decided, as the app went on from it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Decided {
    Download(Build),
    Phase(String),
    Failed(String),
    /// A plan a direct install never makes.
    Other(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Reply {
    Ok,
    Woke { channel: String, restarting: bool, confirmed: Option<String>, dropped: Option<String> },
    /// The check's decision; restarting: Restart to update still waits for its final check.
    Decided { decided: Decided, restarting: bool, status: String, staged: Option<String> },
    Downloaded { adopted: bool, abandoned: bool },
    /// Whether the setting or request starts a check.
    Checks(bool),
    Confirmed { offered: Option<String>, confirmed: bool },
    UpdateNow { now: String, asked: Option<String>, switch: bool },
    /// The poll found Restart to update failed.
    RestartFailed(String),
    /// due: what's staged when it's staged and no restart runs; took: Update now's install taken.
    Polled { due: Option<String>, took: bool, restart: bool },
    Quit { installed: Option<Build>, relaunch: bool },
    Launched { running: Build, off: bool },
}

/// Where the worker's check is.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub enum Worker {
    /// Waiting for its interval or a request.
    #[default]
    Waiting,
    /// Fetching `channel`'s manifest (the channel read as the check began).
    Fetching { restarting: bool, confirmed: Option<String>, channel: String },
    /// Downloading a release, from a check of `channel`.
    Downloading { restarting: bool, channel: String, build: Build, sequence: u64 },
}

/// The updater as the app runs it (updater/mod.rs): its core, the settings it reads, its worker,
/// the build running and what its last quit installed.
pub struct Updater {
    core: Core,
    /// What the check saw staged when it began, as the worker holds it.
    staged: Option<StagedUpdate>,
    running: Build,
    setting: Option<String>,
    auto: bool,
    mode: Mode,
    unsaved: bool,
    worker: Worker,
    off: bool,
    quit: Option<Option<Build>>,
    bug: bool,
}

impl Updater {
    fn built(&self) -> &'static str {
        build_channel(&self.running.version)
    }

    /// The channel checked: the setting, else `stable` (including on `0.0.0-dev-*`).
    fn chosen(&self) -> &'static str {
        resolve_channel(self.setting.as_deref())
    }

    /// The channel this install follows without confirmation.
    fn follow(&self) -> &'static str {
        follow_channel(&self.running.version, self.setting.as_deref())
    }

    fn status(&self) -> String {
        format!("{:?}", self.core.status((0, 0)))
    }

    fn staged(&self) -> Option<Build> {
        self.core.staged.as_ref().map(|u| Build { version: u.version.clone(), sha: u.sha256.clone() })
    }

    /// The quit: installs what's staged unless Install updates is Ask me (Restart to update
    /// installs anyway).
    fn quit(&mut self, relaunch: bool) -> Reply {
        let install = relaunch || self.mode != Mode::Ask;
        // As `on_quit` goes: a switch gone back on isn't installed.
        self.core.drop_abandoned_switch(self.chosen(), self.follow());
        let installed = self.core.quit(install).map(|u| Build { version: u.version, sha: u.sha256 });
        self.quit = Some(installed.clone());
        // A check still fetching ends with the process; a download may still finish (and be refused).
        if !matches!(self.worker, Worker::Downloading { .. }) {
            self.worker = Worker::Waiting;
        }
        Reply::Quit { installed, relaunch }
    }

    /// As `check` goes on from the manifest: decide, then download, or finish.
    fn fetched(&mut self, answer: Answer) -> Result<Reply, Failure> {
        let Worker::Fetching { restarting, confirmed, channel } = std::mem::take(&mut self.worker) else { return Err(Failure::assert("fetched-while-fetching", "no check")) };
        let now_channel = self.chosen();
        let now_follow = self.follow();
        if channel != now_channel && channel != now_follow {
            self.core.drop_abandoned_switch(now_channel, now_follow);
            let next = if self.core.staged.is_some() { Phase::Staged } else { Phase::Idle };
            let shown = format!("{next:?}");
            self.core.finish(Ok(next), restarting);
            self.staged = None;
            return Ok(Reply::Decided { decided: Decided::Phase(shown), restarting: self.core.restarting(), status: self.status(), staged: self.staged().map(|b| b.sha) });
        }
        let (decided, sequence) = match answer {
            Answer::Down => (Err("the service didn't answer".to_string()), None),
            Answer::NotFound => (Err(format!("there's no {channel} release yet")), None),
            Answer::Manifest(text) => {
                let sequence = protocol::parse_manifest(&text).map(|m| m.sequence());
                let install = protocol::Install { version: self.running.version.clone(), target: TARGET.into(), distribution: "direct".into(), rollout_bucket: BUCKET, sha256: None, channel: Some(now_follow.into()), highest_sequence: self.core.floor(&channel) };
                let decision = protocol::decide(APP, "desktop", &channel, &text, &install);
                if let Some(seq) = sequence {
                    self.core.anchor_home_floor(&channel, self.built(), &decision, seq);
                }
                // The channel back on this build drops what's staged.
                if self.core.drop_rolled_back(&decision).is_some() {
                    self.staged = None;
                }
                let mut plan = state::plan(decision.clone(), self.staged.as_ref(), &channel, None, self.auto, restarting, confirmed.as_deref());
                if self.bug
                    && let Ok(Plan::Phase(Phase::Available(Available::Switch { sha256, .. }))) = &plan
                {
                    let sha = sha256.clone();
                    plan = state::plan(decision, self.staged.as_ref(), &channel, None, self.auto, restarting, Some(&sha));
                }
                (plan, sequence)
            }
        };
        let decided = match decided {
            Ok(Plan::Download { version, target }) => {
                let Some(sequence) = sequence else { return Err(Failure::assert("download-has-a-sequence", version)) };
                self.core.start_download(&version);
                let build = Build { version, sha: target.sha256 };
                self.worker = Worker::Downloading { restarting, channel, build: build.clone(), sequence };
                Decided::Download(build)
            }
            Ok(Plan::Phase(phase)) => {
                let shown = format!("{phase:?}");
                self.core.finish(Ok(phase), restarting);
                self.staged = None;
                Decided::Phase(shown)
            }
            Ok(other) => Decided::Other(format!("{other:?}")),
            Err(why) => {
                self.core.finish(Err(why.clone()), restarting);
                self.staged = None;
                Decided::Failed(why)
            }
        };
        Ok(Reply::Decided { decided, restarting: self.core.restarting(), status: self.status(), staged: self.staged().map(|b| b.sha) })
    }
}

/// What the window shows and what's staged, at quiet.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snap {
    pub status: String,
    /// The release's channel, when the status is a switch.
    pub switch: Option<String>,
    pub downloading: bool,
    pub ready: Option<String>,
    pub failed: Option<String>,
    /// What's staged, and the channel of the check that staged it.
    pub staged: Option<(Build, String)>,
    pub running: Build,
    pub quit: bool,
}

pub struct UpdaterHost;

impl Host for UpdaterHost {
    type App = Updater;
    type Action = Action;
    type Reply = Reply;
    type Snap = Snap;

    fn open(&self, ctx: &HostCtx) -> Result<Updater, Failure> {
        // T07-001: seed the fresh install's build channel with first_build()'s own published
        // sequence (319 on dev), mirroring READER_RELEASE_SEQUENCE in apps/desktop/src/updater/mod.rs.
        let running = first_build();
        let floors = BTreeMap::from([(build_channel(&running.version).to_owned(), FIRST_DEV_SEQUENCE)]);
        Ok(Updater { core: Core::with_floors(Phase::Idle, floors), staged: None, running, setting: None, auto: true, mode: Mode::Quit, unsaved: false, worker: Worker::Waiting, off: false, quit: None, bug: ctx.bug.as_deref() == Some(BUG) })
    }

    fn act(&self, app: &mut Updater, action: Action, _ctx: &HostCtx) -> Result<Reply, Failure> {
        let reply = match action {
            Action::Publish { .. } | Action::Rollback { .. } | Action::Down { .. } => return Err(Failure::assert("service-action", "the release service's action reached the app")),
            Action::Wake => {
                // As `check` begins: what's staged, unless it's another channel's the person went
                // back on, and the channel to fetch.
                let (restarting, staged, confirmed) = app.core.begin_check();
                let channel = app.chosen().to_owned();
                let dropped = app.core.drop_abandoned_switch(&channel, app.follow());
                app.staged = if dropped.is_some() { None } else { staged };
                app.worker = Worker::Fetching { restarting, confirmed: confirmed.clone(), channel: channel.clone() };
                Reply::Woke { channel, restarting, confirmed, dropped: dropped.map(|u| u.version) }
            }
            Action::Fetched { answer } => app.fetched(answer)?,
            Action::Downloaded { ok } => {
                let Worker::Downloading { restarting, channel, build, sequence } = std::mem::take(&mut app.worker) else { return Err(Failure::assert("downloaded-while-downloading", "no download")) };
                let abandoned = channel != app.chosen() && channel != app.follow();
                let mut adopted = false;
                let result = if !ok {
                    Err("the download failed".to_string())
                } else if abandoned {
                    Ok(if app.core.staged.is_some() { Phase::Staged } else { Phase::Idle })
                } else if app.core.adopt(StagedUpdate { staged: platform::Staged, sha256: build.sha, version: build.version, sequence, channel }) {
                    adopted = true;
                    Ok(Phase::Staged)
                } else {
                    Ok(Phase::Applied)
                };
                app.core.finish(result, restarting);
                app.staged = None;
                Reply::Downloaded { adopted, abandoned }
            }
            Action::Channel { channel } => {
                // Stable is the universal default (left unset); Dev is always persisted.
                app.setting = channel_setting_value(&channel);
                Reply::Checks(app.core.request_check())
            }
            Action::AutoDownload { on } => {
                app.auto = on;
                Reply::Checks(app.core.request_check())
            }
            Action::InstallWhen { mode } => {
                app.mode = mode;
                Reply::Ok
            }
            Action::CheckNow => Reply::Checks(app.core.request_check()),
            Action::ConfirmSwitch => {
                let offered = match &app.core.phase {
                    Phase::Available(Available::Switch { sha256, .. }) => Some(sha256.clone()),
                    _ => None,
                };
                Reply::Confirmed { offered, confirmed: app.core.confirm_switch() }
            }
            Action::UpdateNow => {
                let asked = match &app.core.phase {
                    Phase::Available(Available::Update { sha256, .. } | Available::Switch { sha256, .. }) => Some(sha256.clone()),
                    _ => None,
                };
                let switch = matches!(app.core.phase, Phase::Available(Available::Switch { .. }));
                let now = app.core.update_now();
                if now == UpdateNow::Restart {
                    app.core.request_restart();
                }
                Reply::UpdateNow { now: format!("{now:?}"), asked, switch }
            }
            Action::Edit { unsaved } => {
                app.unsaved = unsaved;
                Reply::Ok
            }
            Action::Poll => {
                // As the window polls (updater/view.rs): Restart to update's final check done quits
                // (the person saves or discards what's unsaved); an update Update now asked for, once
                // staged, restarts; with Install right away, a staged update restarts when nothing's
                // unsaved.
                match app.core.take_restart() {
                    Some(Ok(())) => return Ok(app.quit(true)),
                    Some(Err(why)) => return Ok(Reply::RestartFailed(why)),
                    None => {}
                }
                let core = &mut app.core;
                let due = (matches!(core.phase, Phase::Staged) && matches!(core.restart, Restart::Idle)).then(|| core.staged.as_ref().map(|u| u.sha256.clone())).flatten();
                let took = core.take_install();
                let ready = matches!(core.status((0, 0)), Status::Ready { .. });
                let restart = (took || (ready && app.mode == Mode::Now && !app.unsaved && !core.restarting())) && core.request_restart();
                Reply::Polled { due, took, restart }
            }
            Action::Quit => app.quit(false),
            Action::Launch { off } => {
                if let Some(Some(b)) = app.quit.take() {
                    app.running = b;
                }
                app.quit = None;
                app.off = off;
                app.worker = Worker::Waiting;
                // The floors outlive the process, as the app keeps them in its state folder.
                let floors = std::mem::take(&mut app.core.floors);
                app.core = Core::with_floors(if off { Phase::Off(Off::Disabled) } else { Phase::Idle }, floors);
                app.staged = None;
                Reply::Launched { running: app.running.clone(), off }
            }
        };
        Ok(reply)
    }

    fn observe(&self, app: &Updater, _ctx: &HostCtx) -> Option<Snap> {
        let status = app.core.status((0, 0));
        Some(Snap {
            status: format!("{status:?}"),
            switch: match &status {
                Status::Switch { channel, .. } => Some(channel.clone()),
                _ => None,
            },
            downloading: matches!(status, Status::Downloading { .. }),
            ready: match &status {
                Status::Ready { version } => Some(version.clone()),
                _ => None,
            },
            failed: match &status {
                Status::Failed(why) => Some(why.clone()),
                _ => None,
            },
            staged: app.core.staged.as_ref().map(|u| (Build { version: u.version.clone(), sha: u.sha256.clone() }, u.channel.clone())),
            running: app.running.clone(),
            quit: app.quit.is_some(),
        })
    }
}

/// The release service, and what the person chose and agreed to; the worker as the replies show it.
#[derive(Default, Serialize)]
pub struct State {
    /// The build running.
    pub running: Release,
    /// The channel setting; none defaults to `stable`.
    pub setting: Option<String>,
    pub auto: bool,
    pub mode: Mode,
    /// A document has unsaved changes.
    pub unsaved: bool,
    /// Each channel's releases, the current one last.
    pub published: BTreeMap<String, Vec<Release>>,
    /// Per-channel monotonic sequence counter (`dev` runs far ahead of `stable`).
    pub channel_seq: BTreeMap<String, u64>,
    /// Expected per-channel anti-rollback floors held by the app.
    pub floors: BTreeMap<String, u64>,
    pub down: bool,
    pub worker: Worker,
    /// This launch never checks.
    pub off: bool,
    /// Other channels' releases the person agreed to switch to.
    pub consented: BTreeSet<String>,
    /// Releases that were permitted when downloaded during this launch (before a later channel
    /// toggle has been cleaned up by the next check or quit).
    pub permitted_staged: BTreeSet<String>,
    /// The release Update now asked for, until the app restarts into it.
    pub asked: Option<String>,
    /// Whether an update is currently staged (weights Quit higher so trials exercise relaunch).
    pub has_staged: bool,
    /// The app quit, and what it installed.
    pub quit: Option<Option<Release>>,
    pub releases: u32,
}

impl State {
    fn built(&self) -> &'static str {
        build_channel(&self.running.version)
    }
    /// The channel checked: the setting, else `stable`.
    fn chosen(&self) -> &'static str {
        resolve_channel(self.setting.as_deref())
    }
    /// The channel this install follows without confirmation.
    fn follow(&self) -> &'static str {
        follow_channel(&self.running.version, self.setting.as_deref())
    }
    fn current(&self, channel: &str) -> Option<&Release> {
        self.published.get(channel).and_then(|r| r.last())
    }
    /// An older non-running release on `channel` whose sequence is strictly below this install's
    /// floor, used to exercise anti-rollback protection on both `dev` and `stable`.
    fn replayed_older(&self, channel: &str) -> Option<&Release> {
        let floor = *self.floors.get(channel)?;
        self.published.get(channel)?.iter().find(|r| r.sequence < floor && r.sha != self.running.sha)
    }
    /// The published release `sha` names; `name` fails it when there's none.
    fn release(&self, sha: &str, name: &str) -> Result<Release, Failure> {
        self.published.values().flatten().find(|r| r.sha == sha).cloned().ok_or_else(|| Failure::assert(name, sha.to_owned()))
    }
    /// Whether the app may take `r` right now on `channel`: a release of the channel this install
    /// follows without confirmation, or of `channel` when the person explicitly confirmed the switch.
    fn allowed_now(&self, r: &Release, channel: &str) -> bool {
        r.channel == self.follow() || (r.channel == channel && self.consented.contains(&r.sha))
    }
    fn publish(&mut self, channel: &str, required: bool, rollout: u64) -> Release {
        self.releases += 1;
        let next_seq = {
            let entry = self.channel_seq.entry(channel.into()).or_insert_with(|| if channel == "dev" { FIRST_DEV_SEQUENCE - 2 } else { 0 });
            *entry += 1;
            *entry
        };
        let version = if channel == "dev" { format!("0.0.0-dev-{next_seq}") } else { format!("1.0.{}", next_seq - 1) };
        let r = Release { channel: channel.into(), version, sha: format!("{:064x}", self.releases), required, rollout, sequence: next_seq };
        self.published.entry(channel.into()).or_default().push(r.clone());
        r
    }
    /// What the service answers a request for `channel`'s manifest.
    fn answer(&self, channel: &str) -> Answer {
        match (self.down, self.current(channel)) {
            (true, _) => Answer::Down,
            (false, None) => Answer::NotFound,
            (false, Some(r)) => Answer::Manifest(manifest(channel, r)),
        }
    }
}

/// The channel's manifest as the release service writes it.
fn manifest(channel: &str, r: &Release) -> String {
    let mut targets = serde_json::Map::new();
    targets.insert(TARGET.into(), json!({ "url": format!("/release/{APP}/files/{}/app.zip", r.sha), "sha256": r.sha, "size": 1 }));
    json!({
        "schema": 1, "app": APP, "artifact": "desktop", "channel": channel, "sequence": r.sequence, "published_at": "2026-12-04T00:00:00Z",
        "release": { "version": r.version, "rollout_percent": r.rollout, "required": r.required, "distributions": [{ "kind": "direct" }], "targets": targets }
    })
    .to_string()
}

fn decode<T: serde::de::DeserializeOwned>(what: &str, v: Value) -> Result<T, Failure> {
    serde_json::from_value(v).map_err(|e| Failure::assert(what, format!("the {what} doesn't decode: {e}")))
}

pub struct UpdatesTest;

impl Test for UpdatesTest {
    type State = State;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: "updates".into(),
            description: Some("The desktop updater's decisions: releases on two channels, checks, downloads, settings, Update now, switches, restarts and quits".into()),
            max_steps: Some(48),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, UpdaterHost)
    }

    fn state(&self) -> State {
        let mut s = State { auto: true, ..State::default() };
        // Publish an earlier dev release (318) before the running build (319) so dev rollback
        // replay is testable from step 0, and stable 1.0.0 (sequence 1) for launch graduation.
        s.publish("dev", false, 100);
        s.running = s.publish("dev", false, 100);
        s.floors.insert("dev".into(), s.running.sequence);
        s.publish("stable", false, 100);
        s
    }

    fn choices(&self, w: &World<'_, State>) -> Vec<Choice<Action>> {
        let s = &*w.state;
        let mut c = Vec::new();
        for ch in CHANNELS {
            c.push(Choice::exact(Action::Publish { channel: ch.into(), required: false, rollout: 100 }).weight(3));
            c.push(Choice::exact(Action::Publish { channel: ch.into(), required: false, rollout: 0 }));
            c.push(Choice::exact(Action::Publish { channel: ch.into(), required: true, rollout: 0 }));
        }
        let built = s.built();
        if s.current(built).is_some_and(|r| r.sha != s.running.sha) {
            c.push(Choice::exact(Action::Rollback { channel: built.into() }).weight(3));
        }
        c.push(Choice::exact(Action::Down { down: !s.down }));
        if s.quit.is_some() {
            if let Worker::Downloading { .. } = s.worker {
                c.push(Choice::exact(Action::Downloaded { ok: true }).weight(2));
            }
            c.push(Choice::exact(Action::Launch { off: false }).weight(6));
            c.push(Choice::exact(Action::Launch { off: true }));
            return c;
        }
        match &s.worker {
            Worker::Waiting if !s.off => c.push(Choice::exact(Action::Wake).weight(10)),
            Worker::Fetching { channel, .. } => {
                c.push(Choice::exact(Action::Fetched { answer: s.answer(channel) }).weight(12));
                if let Some(old) = s.replayed_older(channel) {
                    c.push(Choice::exact(Action::Fetched { answer: Answer::Manifest(manifest(channel, old)) }).weight(3));
                }
            }
            Worker::Downloading { .. } => {
                c.push(Choice::exact(Action::Downloaded { ok: true }).weight(10));
                c.push(Choice::exact(Action::Downloaded { ok: false }).weight(2));
            }
            Worker::Waiting => {}
        }
        for ch in CHANNELS {
            let weight = if ch == "dev" && s.built() == "stable" && s.setting.is_none() { 6 } else { 3 };
            c.push(Choice::exact(Action::Channel { channel: ch.into() }).weight(weight));
        }
        c.push(Choice::exact(Action::AutoDownload { on: !s.auto }).weight(2));
        for mode in [Mode::Quit, Mode::Ask, Mode::Now] {
            if mode != s.mode {
                c.push(Choice::exact(Action::InstallWhen { mode }));
            }
        }
        c.push(Choice::exact(Action::CheckNow).weight(2));
        c.push(Choice::exact(Action::ConfirmSwitch).weight(4));
        c.push(Choice::exact(Action::UpdateNow).weight(4));
        c.push(Choice::exact(Action::Edit { unsaved: !s.unsaved }));
        c.push(Choice::exact(Action::Poll).weight(6));
        c.push(Choice::exact(Action::Quit).weight(if s.has_staged { 6 } else { 2 }));
        c
    }

    fn act(&self, w: &mut World<'_, State>, action: Action) -> Result<(), Failure> {
        let s = &mut *w.state;
        match &action {
            // The service's own changes reach the app only through what it answers.
            Action::Publish { channel, required, rollout } => {
                s.publish(channel, *required, *rollout);
                return Ok(());
            }
            Action::Rollback { channel } => {
                let running = s.running.clone();
                s.published.entry(channel.clone()).or_default().push(running);
                return Ok(());
            }
            Action::Down { down } => {
                s.down = *down;
                return Ok(());
            }
            Action::Channel { channel } => s.setting = channel_setting_value(channel),
            Action::AutoDownload { on } => s.auto = *on,
            Action::InstallWhen { mode } => s.mode = *mode,
            Action::Edit { unsaved } => s.unsaved = *unsaved,
            _ => {}
        }
        w.send(HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, State>, sent: &Sent, reply: Value) -> Result<(), Failure> {
        let s = &mut *w.state;
        let action: Action = sent.decode()?;
        match decode::<Reply>("reply", reply)? {
            Reply::Ok => {}
            Reply::Woke { channel, restarting, confirmed, dropped: _ } => {
                expect_eq!("checks-the-chosen-channel", channel.as_str(), s.chosen());
                s.worker = Worker::Fetching { restarting, confirmed, channel };
            }
            Reply::Decided { decided, restarting: restarting_now, status, staged } => {
                let Worker::Fetching { restarting, confirmed, channel } = std::mem::take(&mut s.worker) else { return Err(Failure::assert("fetched-while-fetching", "no check")) };
                let served = match &action {
                    Action::Fetched { answer: Answer::Manifest(text) } => protocol::parse_manifest(text)
                        .and_then(|m| m.release.target(TARGET).map(|t| (m.sequence(), t.sha256.clone())))
                        .and_then(|(seq, sha)| s.published.get(&channel)?.iter().find(|r| r.sha == sha && r.sequence == seq).cloned()),
                    _ => None,
                };
                match decided {
                    Decided::Download(b) => {
                        let r = served.unwrap_or_default();
                        if let Some(&floor) = s.floors.get(&channel)
                            && r.sequence < floor
                        {
                            return Err(Failure::assert("rollback-never-downloads", format!("{channel} {} seq {} < floor {floor}", r.version, r.sequence)));
                        }
                        expect_eq!("downloads-the-served-release", (&b.version, &b.sha), (&r.version, &r.sha));
                        if !s.allowed_now(&r, &channel) {
                            return Err(Failure::assert("switches-only-when-confirmed", format!("{} {}, {} running", r.channel, b.version, s.running.version)));
                        }
                        if !(s.auto || restarting || confirmed.as_deref() == Some(r.sha.as_str())) {
                            return Err(Failure::assert("downloads-only-when-asked", format!("{} with automatic downloads off", b.version)));
                        }
                        s.permitted_staged.insert(r.sha.clone());
                        s.worker = Worker::Downloading { restarting, channel, build: b, sequence: r.sequence };
                    }
                    Decided::Phase(_) => {
                        let rolled_back = served.as_ref().is_some_and(|r| r.sha == s.running.sha);
                        if rolled_back && s.quit.is_none() {
                            if let Some(u) = staged {
                                return Err(Failure::assert("rolled-back-drops-the-staged-update", u));
                            }
                            // Restart to update pressed mid-check: its final check comes next.
                            if !restarting_now {
                                expect_eq!("rolled-back-is-up-to-date", status, format!("{:?}", Status::Current { checked: true }));
                            }
                        }
                    }
                    Decided::Failed(_) => {}
                    Decided::Other(plan) => return Err(Failure::assert("direct-install-plans", plan)),
                }
            }
            Reply::Downloaded { adopted, abandoned } => {
                let Worker::Downloading { channel, build, sequence, .. } = std::mem::take(&mut s.worker) else { return Err(Failure::assert("downloaded-while-downloading", "no download")) };
                let ok = matches!(action, Action::Downloaded { ok: true });
                if adopted {
                    let floor = s.floors.entry(channel).or_default();
                    *floor = (*floor).max(sequence);
                    s.has_staged = true;
                }
                if ok && !abandoned && !adopted && s.quit.is_none() {
                    return Err(Failure::assert("adopts-until-installed", build.version));
                }
            }
            Reply::Checks(checks) => {
                let name = match action {
                    Action::Channel { .. } => "channel-change-checks",
                    Action::AutoDownload { .. } => "setting-checks",
                    _ => "check-now-checks",
                };
                expect_eq!(name, checks, !s.off);
            }
            Reply::Confirmed { offered, confirmed } => {
                expect_eq!("confirms-only-an-offered-switch", confirmed, offered.is_some());
                s.consented.extend(offered);
            }
            Reply::UpdateNow { now, asked, switch } => {
                if s.off && now != format!("{:?}", UpdateNow::Nothing) {
                    return Err(Failure::assert("off-updates-nothing", now));
                }
                if let Some(sha) = asked {
                    if switch {
                        s.consented.insert(sha.clone());
                    }
                    s.asked = Some(sha);
                }
            }
            Reply::RestartFailed(_) => {}
            Reply::Polled { due, took, restart: _ } => {
                if due.is_some() && due == s.asked && !took {
                    return Err(Failure::assert("update-now-installs-once-staged", format!("{:?}", s.asked)));
                }
                if took {
                    s.asked = None;
                }
            }
            Reply::Quit { installed, relaunch } => {
                let install = relaunch || s.mode != Mode::Ask;
                let installed = installed.map(|b| s.release(&b.sha, "installed-was-published")).transpose()?;
                if let Some(r) = &installed {
                    if !install {
                        return Err(Failure::assert("ask-installs-nothing-at-quit", r.version.clone()));
                    }
                    if !s.allowed_now(r, s.chosen()) {
                        return Err(Failure::assert("installs-only-what-was-agreed", format!("{} {} with {} chosen, {} running", r.channel, r.version, s.chosen(), s.running.version)));
                    }
                }
                s.quit = Some(installed);
                s.has_staged = false;
                s.asked = None;
                if !matches!(s.worker, Worker::Downloading { .. }) {
                    s.worker = Worker::Waiting;
                }
            }
            Reply::Launched { running, off } => {
                if let Some(Some(r)) = s.quit.take() {
                    s.running = r;
                }
                expect_eq!("relaunches-into-what-was-installed", (&running.version, &running.sha), (&s.running.version, &s.running.sha));
                s.quit = None;
                s.has_staged = false;
                s.off = off;
                s.worker = Worker::Waiting;
                s.asked = None;
                s.permitted_staged.clear();
            }
        }
        Ok(())
    }

    fn check(&self, w: &World<'_, State>) -> Result<(), Failure> {
        let s = &*w.state;
        let snap: Snap = decode("snapshot", w.snapshot(HOST).cloned().unwrap_or_default())?;
        expect_eq!("runs-the-build", (&snap.running.version, &snap.running.sha), (&s.running.version, &s.running.sha));
        expect_eq!("quit-when-quit", snap.quit, s.quit.is_some());
        if s.quit.is_some() {
            return Ok(());
        }
        if s.off {
            expect_eq!("off-never-checks", &snap.status, &format!("{:?}", Status::Off(Off::Disabled)));
            expect_eq!("off-stages-nothing", snap.staged.is_some(), false);
        }
        if let Some(channel) = &snap.switch
            && channel == s.follow()
        {
            return Err(Failure::assert("switch-to-another-channel", channel.clone()));
        }
        if snap.downloading && !matches!(s.worker, Worker::Downloading { .. }) {
            return Err(Failure::assert("downloading-while-it-downloads", format!("{:?}", s.worker)));
        }
        if let Some(version) = &snap.ready {
            expect_eq!("ready-is-staged", Some(version), snap.staged.as_ref().map(|(b, _)| &b.version));
        }
        if let (Some(why), Some(_)) = (&snap.failed, &snap.staged) {
            return Err(Failure::assert("failed-keeps-the-staged-update", why.clone()));
        }
        // What's staged is a published release the person agreed to, on the check that staged it.
        if let Some((b, channel)) = &snap.staged {
            let r = s.release(&b.sha, "staged-was-published")?;
            if !s.allowed_now(&r, channel) && !(r.channel == *channel && s.permitted_staged.contains(&r.sha)) {
                return Err(Failure::assert("stages-only-what-was-agreed", format!("{} {} staged after a check of {channel}, {} running", r.channel, r.version, s.running.version)));
            }
        }
        Ok(())
    }
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(UpdatesTest)]
}
