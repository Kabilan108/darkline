//! macOS: an app bundle this user can replace updates itself (Hex's `macos.rs` and
//! `staging.rs`). The update's zip is unpacked beside the installed bundle (same volume), its code
//! signature must satisfy Anomaly's notarized Developer ID requirement for the bundle id, and when
//! the app quits (Restart to update, or any quit) the two bundles swap atomically (`renamex_np`
//! with `RENAME_SWAP`). The old bundle stays beside it until the new version launches and removes
//! it. A read-only or translocated location links to the DMG instead of escalating.
//! Administrators turn updates off with `DisableUpdates` in the app's defaults domain.
//!
//! The CLI `install.sh` put beside the app (`~/.local/bin/<cli>`, its default) follows the app:
//! staging an update also stages the same release's CLI beside it, verified as `update` verifies
//! one (`reader_release::cli`: the release key's signature over the checksums, Anomaly's notarized
//! Developer ID for `<id>.cli`, this Mac's architecture), and the swap at quit renames it over the
//! installed one. Only when that's a regular file of this user's, signed as Anomaly's CLI: never a
//! link (Homebrew's), never another program of that name. Anything in the way (no CLI there, not
//! this user's, newer than the app's update, its release not published yet, a check failing) leaves
//! the CLI as it is and the app's update goes on: `update` brings the CLI up to date on its own.

use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use reader_release::cli;

use super::{Fetch, Method, Why, protocol::Target};
use crate::brand::{BUNDLE_ID, NAME};

/// Both targets are the same universal zip (`release-service.sh`).
#[cfg(target_arch = "aarch64")]
pub const TARGET: &str = "macos-arm64";
#[cfg(not(target_arch = "aarch64"))]
pub const TARGET: &str = "macos-x64";

pub fn download_target() -> Option<&'static str> {
    Some(if cfg!(target_arch = "aarch64") { "macos-arm64-dmg" } else { "macos-x64-dmg" })
}

/// Anomaly's Apple team, whose Developer ID signs the releases (as Hex's
/// `app/update-requirement.txt` names it).
const TEAM: &str = cli::macos::TEAM;

/// A Developer ID application from Anomaly's team, with this bundle id, notarized.
fn requirement() -> String {
    format!("anchor apple generic and identifier \"{BUNDLE_ID}\" and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"{TEAM}\" and notarized")
}

/// What an unpacked update's folder beside the installed bundle is called; only this prefix is
/// ever removed.
fn prefix() -> String {
    format!(".{NAME}-update-")
}

/// An unpacked, verified bundle and the installed bundle it replaces, and the same release's CLI
/// staged beside the installed one, when there is one to keep up.
#[derive(Clone, Debug)]
pub struct Staged {
    update: PathBuf,
    installed: PathBuf,
    cli: Option<cli::Staged>,
}

#[cfg(test)]
impl Staged {
    pub fn dummy() -> Self {
        Self { update: PathBuf::new(), installed: PathBuf::new(), cli: None }
    }
}

/// Where `install.sh` puts the CLI by default (`READER_INSTALL`, `~/.local/bin`), under the name
/// the release gives it: the app's, as the release service's (`release-service.sh`).
fn cli_path() -> Option<PathBuf> {
    std::env::home_dir().map(|home| home.join(".local/bin").join(super::app()))
}

/// The release's CLI of `version`, verified and staged beside the installed CLI, when there's one
/// this user may replace and it's Anomaly's. Never an error: the app's update goes on without it.
fn stage_cli(fetch: &Fetch, version: &str) -> Option<cli::Staged> {
    let path = cli_path()?;
    // No CLI installed there: nothing to keep up.
    std::fs::symlink_metadata(&path).ok()?;
    let staged = cli::installed(&path)
        .and_then(|installed| {
            cli::macos::signed(&installed.path, &cli::macos::requirement(&format!("{BUNDLE_ID}.cli"))).map_err(|e| format!("{} isn't this app's CLI: {e}", installed.path.display()))?;
            // `update` may have taken it past the app: never back.
            if let Some(current) = cli::version_of(&installed.path)
                && cli::older(version, &current)
            {
                return Err(format!("it's {current}, newer than {version}"));
            }
            let platform = cli::platform().ok_or("there's no CLI for this Mac")?;
            let (url, _, manifest) = fetch.manifest(cli::ARTIFACT)?;
            let offer = cli::offer(&super::app(), fetch.channel, &url, &manifest, version, platform)?;
            // The CLI is published just after the app: until then, this update goes without it.
            if offer.version != version {
                return Err(format!("the CLI of {version} isn't published yet"));
            }
            let key = reader_release::sums::release_key().ok_or("the release key doesn't read")?;
            let progress = |_, _| {};
            let get = cli::Fetch { user_agent: fetch.user_agent, dir: fetch.dir, canceled: fetch.canceled, progress: &progress };
            let download = cli::download(&get, &offer, &super::app(), platform, &key)?;
            let binary = cli::unpack(&download, &super::app(), BUNDLE_ID, platform)?;
            cli::stage(&installed, &binary, version)
        })
        .inspect_err(|e| tracing::info!("the CLI at {} stays as it is with this update: {e}", path.display()))
        .ok()?;
    tracing::info!(version, "staged the CLI at {} with the app", staged.installed.path.display());
    Some(staged)
}

/// The running bundle, when this executable is inside one.
fn installed_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let bundle = exe.parent()?.parent()?.parent()?;
    (bundle.extension().is_some_and(|e| e == "app") && bundle.join("Contents/Info.plist").is_file()).then(|| bundle.to_path_buf())
}

pub fn method() -> Method {
    match installed_bundle() {
        Some(b) if replaceable(&b) => Method::Direct,
        _ => Method::DownloadOnly(Why::ReadOnly),
    }
}

/// The bundle is replaced by renaming inside its folder, so both must be writable by this user,
/// on a writable volume, and not a Gatekeeper App Translocation copy.
fn replaceable(bundle: &Path) -> bool {
    #[allow(unsafe_code)]
    // SAFETY: access has no side effects, and the string is NUL-terminated.
    let writable = |p: &Path| CString::new(p.as_os_str().as_bytes()).is_ok_and(|p| unsafe { libc::access(p.as_ptr(), libc::W_OK) } == 0);
    !bundle.components().any(|c| c.as_os_str() == "AppTranslocation") && bundle.parent().is_some_and(writable) && writable(bundle)
}

pub fn updates_disabled_by_policy() -> bool {
    use objc2_foundation::{NSString, NSUserDefaults};
    NSUserDefaults::standardUserDefaults().boolForKey(&NSString::from_str("DisableUpdates"))
}

/// Removes every unpacked update beside `bundle` but `keep`: directories in its folder whose
/// name starts with the prefix, never the bundle itself nor a symlink.
fn remove_beside(bundle: &Path, keep: Option<&Path>) {
    let Some(folder) = bundle.parent().and_then(|f| f.canonicalize().ok()) else { return };
    let Ok(entries) = fs::read_dir(&folder) else { return };
    let prefix = prefix();
    let keep = keep.and_then(Path::file_name);
    for entry in entries.flatten() {
        let name = entry.file_name();
        if entry.file_type().is_ok_and(|t| t.is_dir())
            && name.to_str().is_some_and(|n| n.starts_with(&prefix))
            && Some(name.as_os_str()) != keep
            && Some(name.as_os_str()) != bundle.file_name()
            && !bundle.starts_with(entry.path())
            && let Err(e) = fs::remove_dir_all(entry.path())
        {
            tracing::warn!("can't remove an earlier update {}: {e}", entry.path().display());
        }
    }
}

/// Removes what an earlier update left beside the bundle: the replaced bundle once this (new)
/// version runs, or an unpacked update never installed.
pub fn finish_on_launch() {
    if let Some(bundle) = installed_bundle() {
        remove_beside(&bundle, None);
    }
    if let Some(path) = cli_path() {
        cli::finish(&path, None);
    }
}

/// The signature is checked on the unpacked bundle (`stage`).
pub fn check_signed(_: &Fetch, _url: &str, _target: &Target, _version: &str) -> Result<(), String> {
    Ok(())
}

pub fn stage(fetch: &Fetch, archive: &Path, version: &str) -> Result<Staged, String> {
    let installed = installed_bundle().ok_or_else(|| format!("{NAME} isn't running from {NAME}.app"))?;
    let parent = installed.parent().ok_or("the app has no folder")?;
    let staging = parent.join(format!("{}{version}", prefix()));
    if staging.exists() {
        fs::remove_dir_all(&staging).map_err(|e| e.to_string())?;
    }
    fs::create_dir(&staging).map_err(|e| e.to_string())?;
    let unpacked = Command::new("/usr/bin/ditto").arg("-x").arg("-k").arg(archive).arg(&staging).stdin(Stdio::null()).status();
    let update = staging.join(format!("{NAME}.app"));
    let result = match unpacked {
        Ok(s) if s.success() => verify_bundle(&update, version, &requirement()),
        Ok(s) => Err(format!("can't unpack the update ({s})")),
        Err(e) => Err(format!("can't run ditto: {e}")),
    };
    if let Err(e) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }
    Ok(Staged { update, installed, cli: stage_cli(fetch, version) })
}

/// Checks the unpacked bundle's identity, version and code signature against `requirement`
/// before anything runs from it.
fn verify_bundle(bundle: &Path, version: &str, requirement: &str) -> Result<(), String> {
    let plist = bundle.join("Contents/Info.plist");
    let value = |key: &str| -> Result<String, String> {
        let out = Command::new("/usr/libexec/PlistBuddy").arg("-c").arg(format!("Print :{key}")).arg(&plist).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!("the update's Info.plist has no {key}"));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    if value("CFBundleIdentifier")? != BUNDLE_ID {
        return Err(format!("the update is not {BUNDLE_ID}"));
    }
    if value("CFBundleShortVersionString")? != version {
        return Err(format!("the update is not version {version}"));
    }
    let out = Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict"]).arg(format!("-R={requirement}")).arg(bundle).stdin(Stdio::null()).output().map_err(|e| format!("can't run codesign: {e}"))?;
    if !out.status.success() {
        return Err(format!("the update's code signature is not Anomaly's notarized Developer ID: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

/// A newer staged release replaces the earlier one: only its folder (and its CLI) stays.
pub fn remove_superseded(staged: &Staged) {
    remove_beside(&staged.installed, staged.update.parent());
    if let Some(path) = cli_path() {
        cli::finish(&path, staged.cli.as_ref());
    }
}

/// An unpacked update that won't be used: a quit installed another first.
pub fn discard(staged: &Staged) {
    if let Some(folder) = staged.update.parent() {
        let _ = fs::remove_dir_all(folder);
    }
    if let Some(c) = &staged.cli {
        cli::discard(c);
    }
}

/// Swaps the two bundles in one step: the installed path holds the update, the staging folder
/// the version that was running (removed when the update launches).
fn swap(staged: &Staged) -> Result<(), String> {
    let from = CString::new(staged.update.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let to = CString::new(staged.installed.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    #[allow(unsafe_code)]
    // SAFETY: both paths are NUL-terminated and outlive the call.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_SWAP) } != 0 {
        return Err(format!("can't swap in the updated app: {}", std::io::Error::last_os_error()));
    }
    Ok(())
}

/// At quit: swaps in the update, then its CLI (a failure there leaves the CLI as it was), and with
/// `relaunch` opens it once this process has gone.
pub fn install(staged: &Staged, relaunch: bool) -> Result<(), String> {
    if let Err(e) = swap(staged) {
        if let Some(c) = &staged.cli {
            cli::discard(c);
        }
        return Err(e);
    }
    if let Some(c) = &staged.cli {
        match cli::swap(c) {
            Ok(()) => tracing::info!("updated the CLI at {} with the app", c.installed.path.display()),
            Err(e) => {
                tracing::warn!("the CLI stays as it is: {e}");
                cli::discard(c);
            }
        }
    }
    if relaunch {
        Command::new("/bin/sh")
            .args(["-c", "while kill -0 \"$READER_PID\" 2>/dev/null; do sleep 0.2; done; exec /usr/bin/open \"$READER_BUNDLE\""])
            .env("READER_PID", std::process::id().to_string())
            .env("READER_BUNDLE", &staged.installed)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("can't open the updated app: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal ad-hoc signed bundle with `identifier` and `version`.
    fn bundle(root: &Path, identifier: &str, version: &str) -> PathBuf {
        let bundle = root.join(format!("{NAME}.app"));
        fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
        fs::copy("/usr/bin/true", bundle.join("Contents/MacOS").join(NAME)).unwrap();
        let plist = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{identifier}</string><key>CFBundleExecutable</key><string>{NAME}</string><key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>");
        fs::write(bundle.join("Contents/Info.plist"), plist).unwrap();
        assert!(Command::new("/usr/bin/codesign").args(["--force", "--sign", "-", "--identifier", identifier]).arg(&bundle).status().unwrap().success());
        bundle
    }

    /// Only Anomaly's notarized Developer ID, this bundle id and the offered version install
    /// (a security check: the manifest isn't signed).
    #[test]
    fn only_the_expected_signature_identity_and_version_pass() {
        let root = std::env::temp_dir().join(format!("reader-macos-update-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let app = bundle(&root, BUNDLE_ID, "9.9.9");
        let plain = format!("identifier \"{BUNDLE_ID}\"");
        verify_bundle(&app, "9.9.9", &plain).unwrap();
        // An ad-hoc signature never satisfies the Developer ID requirement.
        assert!(verify_bundle(&app, "9.9.9", &requirement()).unwrap_err().contains("code signature"));
        assert!(verify_bundle(&app, "9.9.8", &plain).is_err());
        let other = bundle(&root.join("other"), "com.example.other", "9.9.9");
        assert!(verify_bundle(&other, "9.9.9", "identifier \"com.example.other\"").is_err());
        fs::write(app.join("Contents/MacOS").join(NAME), b"tampered").unwrap();
        assert!(verify_bundle(&app, "9.9.9", &plain).is_err());
        assert!(!replaceable(&root.join(format!("AppTranslocation/x/{NAME}.app"))));
        let _ = fs::remove_dir_all(root);
    }
}
