//! The CLI's updates, driven on real files (crates/release's `cli`, as `update` and the macOS
//! app's updater call it): releases published, good or not (checksums signed by another key, a
//! file whose SHA-256 isn't the one signed, a tarball holding the CLI as a link or a path out of
//! its folder), an older one replayed, `update` run, the app staging the release's CLI with its
//! own update and swapping it in when it quits, and the person changing the installed CLI
//! meanwhile: by hand, making it read-only, or putting a link (a package manager's) in its place.
//! The installed CLI only ever holds a good release (or what the person put there), `update` never
//! takes an older one than it runs, nor does the app's update, nothing is written through a link, a
//! CLI changed after the app staged its update stays, and no staged copy is left behind.

use reader_release::{cli, tar::pack, transport};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World, expect_eq};

use crate::common;

const HOST: &str = "cli-update";
/// Planted in this host, not in the CLI: a release's checksums and file go unchecked. Proves the
/// release checks can fail.
const BUG: &str = "unsigned-release-installs";
const APP: &str = "app";
const CLI: &str = "cli";
const URL: &str = "https://anoma.ly/release/app/cli/stable.json";
/// What the person writes at the CLI's path by hand, and what the file a link points at holds.
const HAND: &str = "by hand";
const ELSEWHERE: &str = "someone else's";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Good,
    /// SHA256SUMS signed by another key.
    Forged,
    /// The file served isn't the one the signed checksums name.
    Tampered,
    /// The tarball holds the CLI as a link.
    Link,
    /// The tarball holds the CLI at a path out of its folder.
    Escape,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub kind: Kind,
}

impl Release {
    /// The CLI's bytes in this release.
    fn bytes(&self) -> String {
        format!("cli {} {:?}", self.version, self.kind)
    }
}

/// What's at the CLI's path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    #[default]
    Regular,
    ReadOnly,
    /// A link to another file (a package manager's).
    Link,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    /// The service publishes a release.
    Publish { kind: Kind },
    /// `update`: the service serves `release` (the channel's, or an older one replayed).
    Update { release: Release },
    /// The macOS app stages its update of `version`, with the CLI manifest serving `release`.
    AppStage { release: Release, version: String },
    /// The app quits: its update swapped in, and the CLI staged with it.
    AppQuit,
    /// The person puts a CLI of their own at the path (another way of updating it), or makes it
    /// read-only, or puts a link there.
    Place { place: Place },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Reply {
    Updated { installed: Option<String> },
    Staged { staged: bool },
    Quit { swapped: bool },
    Ok,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Snap {
    /// The CLI's bytes, when it's a file.
    pub content: Option<String>,
    pub place: Place,
    /// What the file a link would point at holds.
    pub elsewhere: String,
    /// Staged copies beside the CLI.
    pub leftovers: usize,
    pub pending: bool,
}

pub struct Trial {
    dir: PathBuf,
    path: PathBuf,
    elsewhere: PathBuf,
    key: ed25519_dalek::SigningKey,
    platform: cli::Platform,
    /// The version `update` would find running.
    running: String,
    /// The CLI the app staged, its version and the file it was staged against.
    pending: Option<(cli::Staged, String)>,
    served: u64,
    bug: bool,
}

impl Trial {
    fn public(&self) -> [u8; 32] {
        self.key.verifying_key().to_bytes()
    }

    /// The release service's files for `r`: its manifest's text, SHA256SUMS, its signature, and
    /// the CLI's file as downloaded.
    fn serve(&mut self, r: &Release) -> Result<(String, Vec<u8>, Vec<u8>, PathBuf), String> {
        use ed25519_dalek::Signer;
        self.served += 1;
        let at = self.dir.join(format!("served-{}", self.served));
        fs::create_dir_all(&at).map_err(|e| e.to_string())?;
        let name = self.platform.file_name(CLI, &r.version);
        let bytes = r.bytes();
        let entries: Vec<(&str, u8, &[u8], &str)> = match r.kind {
            Kind::Link => vec![(CLI, pack::SYMLINK, b"", "/etc/passwd")],
            Kind::Escape => vec![("../cli", pack::FILE, bytes.as_bytes(), "")],
            _ => vec![(CLI, pack::FILE, bytes.as_bytes(), "")],
        };
        let tarball = pack::tarball(&entries);
        let file = at.join(&name);
        fs::write(&file, &tarball).map_err(|e| e.to_string())?;
        let sha = transport::sha256_hex(&file)?;
        if r.kind == Kind::Tampered {
            fs::write(&file, pack::tarball(&[(CLI, pack::FILE, b"cli tampered after signing", "")])).map_err(|e| e.to_string())?;
        }
        let sums = format!("{sha}  {name}\n").into_bytes();
        let signer = if r.kind == Kind::Forged { ed25519_dalek::SigningKey::from_bytes(&[9; 32]) } else { self.key.clone() };
        let signature = signer.sign(&sums).to_bytes().to_vec();
        let target = |sha: &str, size: usize, file: &str| json!({ "url": format!("/release/{APP}/files/{sha}/{file}"), "sha256": sha, "size": size });
        let sums_sha = { fs::write(at.join("SHA256SUMS"), &sums).map_err(|e| e.to_string())?; transport::sha256_hex(&at.join("SHA256SUMS"))? };
        let manifest = json!({
            "schema": 1, "app": APP, "artifact": "cli", "channel": "stable", "sequence": self.served, "published_at": "2026-12-22T00:00:00Z",
            "release": { "version": r.version, "rollout_percent": 100, "distributions": [{ "kind": "direct" }], "targets": {
                self.platform.target: target(&sha, tarball.len(), &name),
                "sha256sums": target(&sums_sha, sums.len(), "SHA256SUMS"),
                "sha256sums-sig": target(&"0".repeat(64), 64, "SHA256SUMS.sig"),
            } }
        });
        Ok((manifest.to_string(), sums, signature, file))
    }

    /// A release fetched and checked as `cli::download` and `cli::extract` check one: the CLI's file.
    fn fetch(&mut self, r: &Release, running: &str) -> Result<(String, PathBuf), String> {
        let (manifest, sums, signature, file) = self.serve(r)?;
        let offer = cli::offer(APP, "stable", URL, &manifest, running, self.platform)?;
        if !self.bug {
            cli::verify_release(&offer, CLI, self.platform, &self.public(), &sums, &signature, &file)?;
        }
        Ok((offer.version, cli::extract(&file, CLI, self.platform)?))
    }

    /// As `update` goes.
    fn update(&mut self, r: &Release) -> Result<Option<String>, String> {
        let running = self.running.clone();
        let (manifest, ..) = self.serve(r)?;
        let offer = cli::offer(APP, "stable", URL, &manifest, &running, self.platform)?;
        if offer.version == running || cli::older(&offer.version, &running) {
            return Ok(None);
        }
        let installed = cli::installed(&self.path)?;
        let (version, binary) = self.fetch(r, &running)?;
        let staged = cli::stage(&installed, &binary, &version)?;
        cli::swap(&staged)?;
        // As `update` does: what was staged beside it goes, the app's copy too (its swap would
        // refuse it now: the CLI changed since).
        cli::finish(&installed.path, None);
        self.running = version.clone();
        Ok(Some(version))
    }

    /// As the macOS app's `stage_cli` goes: the CLI of the app's `version`, or nothing. The CLI
    /// says its version there (`cli::version_of`); here it's the one last installed.
    fn app_stage(&mut self, r: &Release, version: &str) -> Result<(cli::Staged, String), String> {
        let installed = cli::installed(&self.path)?;
        if cli::older(version, &self.running) {
            return Err(format!("it's {}, newer than {version}", self.running));
        }
        let (offered, binary) = self.fetch(r, version)?;
        if offered != version {
            return Err(format!("the CLI of {version} isn't published yet"));
        }
        Ok((cli::stage(&installed, &binary, version)?, version.to_owned()))
    }

    /// Puts `place` at the CLI's path: a new file of the person's (renamed in, as an installer
    /// does), the same made read-only, or a link to another file.
    fn place(&self, place: Place) -> std::io::Result<()> {
        if place == Place::ReadOnly && fs::symlink_metadata(&self.path).is_ok_and(|m| m.is_file()) {
            return fs::set_permissions(&self.path, fs::Permissions::from_mode(0o555));
        }
        let new = self.dir.join("bin/.new");
        let _ = fs::remove_file(&new);
        if place == Place::Link {
            symlink(&self.elsewhere, &new)?;
        } else {
            fs::write(&new, HAND)?;
            fs::set_permissions(&new, fs::Permissions::from_mode(if place == Place::ReadOnly { 0o555 } else { 0o755 }))?;
        }
        fs::rename(&new, &self.path)
    }
}

pub struct CliHost;

impl Host for CliHost {
    type App = Trial;
    type Action = Action;
    type Reply = Reply;
    type Snap = Snap;

    fn open(&self, ctx: &HostCtx) -> Result<Trial, Failure> {
        let dir = common::trial_dir(ctx, HOST)?.canonicalize().map_err(|e| Failure::assert("trial-dir", e.to_string()))?;
        let bin = dir.join("bin");
        let setup = || -> std::io::Result<()> {
            fs::create_dir(&bin)?;
            fs::set_permissions(&bin, fs::Permissions::from_mode(0o755))?;
            fs::write(bin.join(CLI), Release { version: "1.0.0".into(), kind: Kind::Good }.bytes())?;
            fs::set_permissions(bin.join(CLI), fs::Permissions::from_mode(0o755))?;
            fs::write(dir.join("elsewhere"), ELSEWHERE)
        };
        common::ok("setup", setup())?;
        let platform = cli::platform().ok_or_else(|| Failure::assert("platform", "no CLI release for this platform"))?;
        Ok(Trial { path: bin.join(CLI), elsewhere: dir.join("elsewhere"), dir, key: ed25519_dalek::SigningKey::from_bytes(&[7; 32]), platform, running: "1.0.0".into(), pending: None, served: 0, bug: ctx.bug.as_deref() == Some(BUG) })
    }

    fn act(&self, t: &mut Trial, action: Action, _ctx: &HostCtx) -> Result<Reply, Failure> {
        Ok(match action {
            Action::Publish { .. } => return Err(Failure::assert("service-action", "the release service's action reached the host")),
            Action::Update { release } => Reply::Updated { installed: t.update(&release).ok().flatten() },
            Action::AppStage { release, version } => {
                // A newer staged update replaces the earlier one, its CLI too (`remove_superseded`).
                if let Some((staged, _)) = t.pending.take() {
                    cli::discard(&staged);
                }
                t.pending = t.app_stage(&release, &version).ok();
                cli::finish(&t.path, t.pending.as_ref().map(|(s, _)| s));
                Reply::Staged { staged: t.pending.is_some() }
            }
            Action::AppQuit => {
                let swapped = t.pending.take().is_some_and(|(staged, version)| {
                    let ok = cli::swap(&staged).is_ok();
                    if ok {
                        t.running = version;
                    }
                    ok
                });
                Reply::Quit { swapped }
            }
            Action::Place { place } => {
                common::ok("place", t.place(place))?;
                Reply::Ok
            }
        })
    }

    fn observe(&self, t: &Trial, _ctx: &HostCtx) -> Option<Snap> {
        let meta = fs::symlink_metadata(&t.path).ok()?;
        let place = if meta.file_type().is_symlink() {
            Place::Link
        } else if meta.permissions().mode() & 0o200 == 0 {
            Place::ReadOnly
        } else {
            Place::Regular
        };
        let leftovers = fs::read_dir(t.dir.join("bin")).map_or(0, |d| d.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(".cli.update-")).count());
        Some(Snap {
            content: (place != Place::Link).then(|| fs::read_to_string(&t.path).unwrap_or_default()),
            place,
            elsewhere: fs::read_to_string(&t.elsewhere).unwrap_or_default(),
            leftovers,
            pending: t.pending.is_some(),
        })
    }
}

/// The service's releases, what's at the CLI's path and what it holds, and the app's staged CLI.
#[derive(Default, Serialize)]
pub struct State {
    published: Vec<Release>,
    place: Place,
    content: Option<String>,
    running: String,
    /// The release the app staged the CLI of, whether the CLI changed since, and whether its staged
    /// copy is still there (`update` removes it).
    pending: Option<(Release, bool, bool)>,
}

impl State {
    fn current(&self) -> Release {
        self.published.last().cloned().unwrap_or(Release { version: "1.0.0".into(), kind: Kind::Good })
    }
}

fn older(a: &str, b: &str) -> bool {
    cli::older(a, b)
}

pub struct CliUpdateTest;

impl Test for CliUpdateTest {
    type State = State;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("The CLI's updates: good and bad releases, replays, update, the macOS app staging and swapping the CLI, and the person changing it meanwhile".into()),
            max_steps: Some(32),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, CliHost)
    }

    fn state(&self) -> State {
        let first = Release { version: "1.0.0".into(), kind: Kind::Good };
        State { content: Some(first.bytes()), published: vec![first], running: "1.0.0".into(), ..State::default() }
    }

    fn choices(&self, w: &World<'_, State>) -> Vec<Choice<Action>> {
        let s = &*w.state;
        let current = s.current();
        let mut c = vec![Choice::exact(Action::Publish { kind: Kind::Good }).weight(6)];
        for kind in [Kind::Forged, Kind::Tampered, Kind::Link, Kind::Escape] {
            c.push(Choice::exact(Action::Publish { kind }).weight(2));
        }
        c.push(Choice::exact(Action::Update { release: current.clone() }).weight(8));
        for old in s.published.iter().filter(|r| r.kind == Kind::Good && r.version != current.version) {
            c.push(Choice::exact(Action::Update { release: old.clone() }));
        }
        c.push(Choice::exact(Action::AppStage { release: current.clone(), version: current.version.clone() }).weight(6));
        c.push(Choice::exact(Action::AppStage { release: current.clone(), version: format!("1.{}.0", s.published.len()) }));
        // An older release replayed to the app, after `update` took the CLI further.
        for old in s.published.iter().filter(|r| r.kind == Kind::Good && r.version != current.version) {
            c.push(Choice::exact(Action::AppStage { release: old.clone(), version: old.version.clone() }));
        }
        if s.pending.is_some() {
            c.push(Choice::exact(Action::AppQuit).weight(6));
        }
        for place in [Place::Regular, Place::ReadOnly, Place::Link] {
            c.push(Choice::exact(Action::Place { place }).weight(if place == Place::Regular { 2 } else { 1 }));
        }
        c
    }

    fn act(&self, w: &mut World<'_, State>, action: Action) -> Result<(), Failure> {
        let s = &mut *w.state;
        match &action {
            Action::Publish { kind } => {
                let version = format!("1.{}.0", s.published.len());
                s.published.push(Release { version, kind: *kind });
                return Ok(());
            }
            Action::Place { place } => {
                if *place == Place::Link {
                    s.content = None;
                } else if !(*place == Place::ReadOnly && s.place != Place::Link) {
                    s.content = Some(HAND.into());
                }
                s.place = *place;
                if let Some((_, changed, _)) = &mut s.pending {
                    *changed = true;
                }
            }
            _ => {}
        }
        w.send(HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, State>, sent: &Sent, reply: Value) -> Result<(), Failure> {
        let s = &mut *w.state;
        let action: Action = sent.decode()?;
        let reply: Reply = serde_json::from_value(reply).map_err(|e| Failure::assert("reply", e.to_string()))?;
        match (action, reply) {
            (Action::Update { release }, Reply::Updated { installed }) => {
                if installed.is_some() && release.kind != Kind::Good {
                    return Err(Failure::assert("installs-only-signed", format!("{release:?}")));
                }
                if installed.is_some() && older(&release.version, &s.running) {
                    return Err(Failure::assert("never-downgrades", format!("{} over {}", release.version, s.running)));
                }
                let expected = release.kind == Kind::Good && s.place == Place::Regular && release.version != s.running && !older(&release.version, &s.running);
                expect_eq!("updates-when-it-may", installed.is_some(), expected);
                if installed.is_some() {
                    s.content = Some(release.bytes());
                    s.running = release.version;
                    if let Some((_, changed, file)) = &mut s.pending {
                        *changed = true;
                        *file = false;
                    }
                }
            }
            (Action::AppStage { release, version }, Reply::Staged { staged }) => {
                if staged && older(&version, &s.running) {
                    return Err(Failure::assert("app-never-takes-the-cli-back", format!("{version} staged over {}", s.running)));
                }
                let expected = release.kind == Kind::Good && s.place == Place::Regular && release.version == version && !older(&version, &s.running);
                expect_eq!("stages-the-apps-version-when-it-may", staged, expected);
                s.pending = staged.then_some((release, false, true));
            }
            (Action::AppQuit, Reply::Quit { swapped }) => {
                let (release, changed, _) = s.pending.take().ok_or_else(|| Failure::assert("quit-with-nothing-staged", ""))?;
                if swapped && changed {
                    return Err(Failure::assert("keeps-what-changed-since-staging", release.version));
                }
                expect_eq!("swaps-what-was-staged", swapped, !changed);
                if swapped {
                    s.content = Some(release.bytes());
                    s.running = release.version;
                }
            }
            (Action::Place { .. }, Reply::Ok) => {}
            (action, reply) => return Err(Failure::assert("reply-to-action", format!("{action:?}: {reply:?}"))),
        }
        Ok(())
    }

    fn check(&self, w: &World<'_, State>) -> Result<(), Failure> {
        let s = &*w.state;
        let snap: Snap = serde_json::from_value(w.snapshot(HOST).cloned().unwrap_or_default()).map_err(|e| Failure::assert("snapshot", e.to_string()))?;
        expect_eq!("never-through-a-link", snap.elsewhere.as_str(), ELSEWHERE);
        expect_eq!("leaves-the-place-as-it-was", snap.place, s.place);
        expect_eq!("holds-what-was-installed", &snap.content, &s.content);
        if let Some(c) = &snap.content
            && c.starts_with("cli ")
            && !c.ends_with("Good")
        {
            return Err(Failure::assert("installs-only-signed", c.clone()));
        }
        expect_eq!("pending-as-staged", snap.pending, s.pending.is_some());
        expect_eq!("no-staged-copy-left-behind", snap.leftovers, usize::from(s.pending.as_ref().is_some_and(|(_, _, file)| *file)));
        Ok(())
    }
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(CliUpdateTest)]
}