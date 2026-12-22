//! Linux: the install the installer receipts updates itself. `install.sh` puts the app and its CLI
//! in a folder of the person's (`~/.local/bin` by default) and writes `install.json` in the app's
//! data folder (`$XDG_DATA_HOME/<id>/install.json`) naming that folder: Hex's receipt, there
//! beside Hex's own versions folder, here beside the folder `install.sh` chose. Only a receipted
//! install running from that folder, which this user owns and no one else can write, replaces
//! itself; a package's, an AppImage, or a copy put there by hand links to the download.
//!
//! Linux has no OS code signature, and the release's executables carry no signature of their own
//! (Hex's do, `<target>-sig`): what's signed is the release's `SHA256SUMS`, by the release key
//! `install.sh` checks too (`.github/release/signing.pub`, published beside the CLI). So before
//! the tarball is fetched, `SHA256SUMS` must carry that key's ed25519 signature and name the
//! tarball, for this version and platform, with the manifest's SHA-256 (`reader_release::sums`).
//! Staged, it waits unpacked beside the download; installing (at a quit, or Restart to update)
//! renames its executables over the installed ones, the app last, and Restart to update starts it
//! once this process has gone. The CLI beside it is left as it is when it's newer than the update
//! (`update` took it ahead of the app) or changed since the update was staged.

use std::fs;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use reader_release::{cli, sums};

use super::{Fetch, Method, Why, protocol::Target};

#[cfg(target_arch = "x86_64")]
pub const TARGET: &str = "linux-x64";
#[cfg(not(target_arch = "x86_64"))]
pub const TARGET: &str = "linux-arm64";

/// None: Download update opens the website, whose page has the packages (`.deb`, `.rpm`,
/// AppImage) this install may have come from.
pub fn download_target() -> Option<&'static str> {
    None
}

/// An unpacked, verified release: its folder, the install's folder and the app's name there, and
/// the CLI beside it as it was when the update was staged, unless it's to stay as it is.
#[derive(Clone, Debug)]
pub struct Staged {
    unpacked: PathBuf,
    root: PathBuf,
    app: std::ffi::OsString,
    cli: Option<Option<cli::Identity>>,
}

#[cfg(test)]
impl Staged {
    pub fn dummy() -> Self {
        Self { unpacked: PathBuf::new(), root: PathBuf::new(), app: Default::default(), cli: None }
    }
}

/// The folder the installer's receipt names, when this executable runs from it, this user owns
/// it and no one else can write it: not the world, and its group only when that's this user's
/// own (the private group Debian and Ubuntu give each user, whose umask 002 leaves folders
/// group-writable).
fn install_root() -> Option<PathBuf> {
    #[derive(serde::Deserialize)]
    struct Receipt {
        app: String,
        artifact: String,
        channel: String,
        method: String,
        root: PathBuf,
    }
    #[allow(unsafe_code)]
    // SAFETY: geteuid and getegid have no preconditions.
    let (user, group) = unsafe { (libc::geteuid(), libc::getegid()) };
    if user == 0 {
        return None;
    }
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let data = crate::app::app_dirs()?.data().to_path_buf();
    let receipt: Receipt = serde_json::from_slice(&fs::read(data.join("install.json")).ok()?).ok()?;
    let root = receipt.root.canonicalize().ok()?;
    let owned = |p: &Path| fs::metadata(p).is_ok_and(|m| m.uid() == user && m.mode() & 0o002 == 0 && (m.mode() & 0o020 == 0 || m.gid() == group));
    (receipt.app == super::app()
        && receipt.artifact == super::ARTIFACT
        && receipt.method == "direct"
        && super::CHANNELS.contains(&receipt.channel.as_str())
        && exe.parent() == Some(root.as_path())
        && owned(&root)
        && owned(&exe))
    .then_some(root)
}

pub fn method() -> Method {
    if install_root().is_some() { Method::Direct } else { Method::DownloadOnly(Why::NotInstalled) }
}

pub fn updates_disabled_by_policy() -> bool {
    false
}

pub fn finish_on_launch() {}

/// Before the tarball is fetched: the release's signed SHA256SUMS (the CLI's manifest, the same
/// release, publishes it) names it, for this version and platform, with the manifest's SHA-256.
pub fn check_signed(fetch: &Fetch, url: &str, target: &Target, version: &str) -> Result<(), String> {
    let name = url.rsplit('/').next().unwrap_or_default();
    if !name.ends_with(&format!("-{version}-{TARGET}.tar.gz")) {
        return Err(format!("the update {name} isn't the {TARGET} tarball of {version}"));
    }
    let (cli_url, release, _) = fetch.manifest(cli::ARTIFACT)?;
    // The CLI is published just after the app: until then its checksums aren't there.
    if release.release.version != version {
        return Err(format!("the checksums of {version} aren't published yet"));
    }
    let checksums = release.release.target("sha256sums").ok_or("the release has no SHA256SUMS")?;
    let sig = release.release.target("sha256sums-sig").filter(|t| t.size == 64).ok_or("the release's SHA256SUMS isn't signed")?;
    let checksums = fs::read(fetch.file(&cli_url, checksums)?).map_err(|e| e.to_string())?;
    let sig = fs::read(fetch.file(&cli_url, sig)?).map_err(|e| e.to_string())?;
    sums::signed(&sums::release_key().ok_or("the release key doesn't read")?, &checksums, &sig, name, &target.sha256)
}

/// Unpacks the tarball beside it, to install at a quit or Restart to update.
pub fn stage(_: &Fetch, archive: &Path, version: &str) -> Result<Staged, String> {
    let root = install_root().ok_or("this install's receipt no longer matches it")?;
    let app = std::env::current_exe().ok().and_then(|p| p.file_name().map(ToOwned::to_owned)).ok_or("the app has no name")?;
    let unpacked = archive.with_file_name("unpacked");
    let _ = fs::remove_dir_all(&unpacked);
    fs::create_dir(&unpacked).map_err(|e| e.to_string())?;
    let status = Command::new("tar").arg("-xzf").arg(archive).arg("-C").arg(&unpacked).stdin(Stdio::null()).status().map_err(|e| format!("can't run tar: {e}"))?;
    if !status.success() || !unpacked.join(&app).is_file() {
        let _ = fs::remove_dir_all(&unpacked);
        return Err(format!("can't unpack the update ({status}), or it has no {}", app.to_string_lossy()));
    }
    let installed = root.join(super::app());
    let newer = cli::version_of(&installed).is_some_and(|current| cli::older(version, &current));
    let cli = (!newer).then(|| cli::Identity::of(&installed));
    Ok(Staged { unpacked, root, app, cli })
}

/// Renames the release's executables over the installed ones, the app last, so a failure leaves
/// the app that was running. The CLI stays when it isn't the file it was at staging.
fn activate(staged: &Staged) -> Result<(), String> {
    let cli = std::ffi::OsString::from(super::app());
    let mut files: Vec<_> = fs::read_dir(&staged.unpacked)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && e.metadata().is_ok_and(|m| m.mode() & 0o111 != 0))
        .map(|e| e.file_name())
        .collect();
    files.sort_by_key(|f| *f == staged.app);
    for name in files {
        if name == cli && staged.cli.as_ref() != Some(&cli::Identity::of(&staged.root.join(&name))) {
            tracing::info!("the CLI is newer than the update, or changed since it was staged (updated on its own): left as it is");
            continue;
        }
        let partial = staged.root.join(format!(".{}.partial", name.to_string_lossy()));
        let _ = fs::remove_file(&partial);
        let copied = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o755)
            .open(&partial)
            .and_then(|mut to| std::io::copy(&mut fs::File::open(staged.unpacked.join(&name))?, &mut to).and_then(|_| to.sync_all()))
            .and_then(|()| fs::rename(&partial, staged.root.join(&name)));
        if let Err(e) = copied {
            let _ = fs::remove_file(&partial);
            return Err(format!("can't install {}: {e}", name.to_string_lossy()));
        }
    }
    fs::File::open(&staged.root).and_then(|d| d.sync_all()).map_err(|e| e.to_string())
}

/// Unpacked beside the download, which the next check prunes.
pub fn remove_superseded(_: &Staged) {}
pub fn discard(_: &Staged) {}

/// At quit: installs the update, and with `relaunch` starts it once this process has gone.
pub fn install(staged: &Staged, relaunch: bool) -> Result<(), String> {
    activate(staged)?;
    if !relaunch {
        return Ok(());
    }
    use std::os::unix::process::CommandExt;
    Command::new("/bin/sh")
        .args(["-c", "while kill -0 \"$READER_PID\" 2>/dev/null; do sleep 0.2; done; exec \"$READER_APP\""])
        .env("READER_PID", std::process::id().to_string())
        .env("READER_APP", staged.root.join(&staged.app))
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|e| format!("can't start the updated app: {e}"))
}

