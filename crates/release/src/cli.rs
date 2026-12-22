//! Replacing an installed CLI with a release's, verified: the CLI's `update`, and the macOS app's
//! updater, which keeps the CLI `install.sh` put in `~/.local/bin` at the app's version (Linux's
//! and Windows' app updates carry the CLI already: the tarball and the setup hold both).
//!
//! A release's CLI is the cli manifest's target for this platform (`release-service.sh`). Before
//! it's used, `SHA256SUMS` must carry the release key's signature and name the file, for this
//! version and platform, with the manifest's SHA-256 (`sums`), and the download must match it;
//! then the platform's own check: on macOS Anomaly's Developer ID for `<id>.cli`, notarized, for
//! this Mac's architecture; on Windows Anomaly's Authenticode signature; on Linux an executable for
//! this architecture. It's copied beside the installed one (its folder, so its volume) and renamed
//! over it in one step; on Windows, which can't replace a running executable, the installed one is
//! renamed aside first (`<cli>.old`, which the next run removes).
//!
//! Only a CLI this user may replace is: a regular file (never a link to one, as a package
//! manager's are), this user's own and writable, in a folder that is this user's own and no one
//! else can write, and not in a package manager's tree. Between the check and the rename nothing
//! is trusted but that folder: no one else can put anything in it. The swap checks the file is
//! still the one checked (an update since, by the other way, stays).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

use crate::protocol::{self, Decision, Target};
use crate::{sums, tar, transport};

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(windows)]
pub mod windows;

/// The release service's name for the CLI's artifact.
pub const ARTIFACT: &str = "cli";

/// This build's CLI as the release names it (`release-service.sh`, `scripts/package-cli.sh`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Platform {
    /// The cli manifest's target.
    pub target: &'static str,
    /// The platform in the file's name.
    name: &'static str,
    /// A gzip'd tarball; else the executable itself (Windows').
    tarball: bool,
    /// The tarball holds the CLI alone (glibc Linux's holds the app beside it).
    alone: bool,
}

impl Platform {
    /// `<cli>-<version>-<platform>.tar.gz`, or Windows' `.exe`.
    pub fn file_name(&self, cli: &str, version: &str) -> String {
        format!("{cli}-{version}-{}{}", self.name, if self.tarball { ".tar.gz" } else { ".exe" })
    }
}

/// This build's platform, when the release has one.
pub fn platform() -> Option<Platform> {
    let p = |target, name, tarball, alone| Some(Platform { target, name, tarball, alone });
    let arm = cfg!(target_arch = "aarch64");
    if cfg!(not(any(target_arch = "aarch64", target_arch = "x86_64"))) {
        None
    } else if cfg!(target_os = "macos") {
        if arm { p("macos-arm64", "darwin-arm64", true, true) } else { p("macos-x64", "darwin-x64", true, true) }
    } else if cfg!(windows) {
        if arm { p("windows-arm64", "windows-arm64", false, true) } else { p("windows-x64", "windows-x64", false, true) }
    } else if cfg!(all(target_os = "linux", target_env = "musl")) {
        if arm { p("linux-arm64-musl", "linux-arm64-musl", true, true) } else { p("linux-x64-musl", "linux-x64-musl", true, true) }
    } else if cfg!(target_os = "linux") {
        if arm { p("linux-arm64", "linux-arm64", true, false) } else { p("linux-x64", "linux-x64", true, false) }
    } else {
        None
    }
}

/// A channel's CLI release: its version, and where its file and signed checksums are.
#[derive(Clone, Debug)]
pub struct Offer {
    pub version: String,
    manifest_url: String,
    file: Target,
    sums: Target,
    signature: Target,
}

/// The channel's CLI release from its manifest: refused unless it's `app`'s cli manifest for
/// `channel`, with a file for `platform`, a release not withdrawn and rolled out (an `update` asked
/// for takes it from the first percent, as the website's download does), and checksums with their
/// signature. `running` is the version running, which the release may be.
pub fn offer(app: &str, channel: &str, manifest_url: &str, manifest: &str, running: &str, platform: Platform) -> Result<Offer, String> {
    let install = protocol::Install {
        version: running.into(),
        target: platform.target.into(),
        distribution: "direct".into(),
        rollout_bucket: 0,
        sha256: None,
        channel: Some(channel.into()),
        highest_sequence: None,
    };
    match protocol::decide(app, ARTIFACT, channel, manifest, &install) {
        Decision::Install { .. } | Decision::None { reason: "up_to_date" } => {}
        Decision::None { reason: "no_target" } => return Err(format!("the {channel} release has no CLI for {}", platform.target)),
        Decision::None { reason: "rollout_deferred" } => return Err(format!("the {channel} release isn't rolled out yet")),
        Decision::None { reason: "revoked" } => return Err(format!("the {channel} release was withdrawn")),
        Decision::None { reason } | Decision::Reject { reason } => return Err(format!("the {channel} CLI manifest was refused ({reason})")),
        Decision::Notify { .. } => return Err(format!("the {channel} CLI manifest names no file to install")),
    }
    let release = protocol::parse_manifest(manifest).ok_or("the CLI manifest is malformed")?.release;
    // The checksums' signature names no channel: a release of the other channel's kind, replayed
    // as this one's, would pass for it (an old dev build on stable), and `older` can't order the two.
    let wanted = match channel {
        "dev" => Kind::Dev,
        "stable" => Kind::Stable,
        _ => return Err(format!("{channel} isn't a channel")),
    };
    if key(&release.version).map(|(kind, _)| kind) != Some(wanted) {
        return Err(format!("the {channel} release's version, {}, isn't a {channel} version", release.version));
    }
    let target = |name: &str| release.target(name).cloned().ok_or_else(|| format!("the {channel} release has no {name}"));
    let signature = target("sha256sums-sig")?;
    if signature.size != 64 {
        return Err(format!("the {channel} release's SHA256SUMS isn't signed"));
    }
    Ok(Offer { version: release.version.clone(), manifest_url: manifest_url.into(), file: target(platform.target)?, sums: target("sha256sums")?, signature })
}

/// Whether `offered` is older than `running`, when both are the same kind of version: stable's
/// `x.y.z`, or dev's `0.0.0-dev-<run>`. The release's checksums are signed but undated, so an
/// older release's, replayed with its manifest, passes every other check; the app's updater
/// refuses one by the manifest's sequence it has taken (`protocol::decide`), and the CLI, which
/// keeps no state, by its own version.
pub fn older(offered: &str, running: &str) -> bool {
    matches!((key(offered), key(running)), (Some((a, x)), Some((b, y))) if a == b && x < y)
}

/// A version's kind, which is its channel's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Dev,
    Stable,
}

/// A version's kind and order: dev's `0.0.0-dev-<run>`, stable's `x.y.z` (digits only).
fn key(v: &str) -> Option<(Kind, [u64; 3])> {
    let number = |p: &str| (!p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse::<u64>().ok()).flatten();
    if let Some(run) = v.strip_prefix("0.0.0-dev-") {
        return Some((Kind::Dev, [number(run)?, 0, 0]));
    }
    let mut parts = v.split('.').map(number);
    let key = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some((Kind::Stable, key))
}

/// The version an installed CLI says it is (`<cli> --version` prints `<cli> <version>`), when it
/// runs and says one: the app's update leaves a CLI newer than its own alone.
pub fn version_of(path: &Path) -> Option<String> {
    let out = std::process::Command::new(path).arg("--version").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let version = text.lines().next()?.split_whitespace().nth(1)?;
    (out.status.success() && protocol::is_version_name(version)).then(|| version.to_owned())
}

/// What fetching a release needs: the requests' User-Agent, a folder of this user's alone for the
/// downloads, a stop switch, and the CLI download's progress (bytes so far, of its size).
pub struct Fetch<'a> {
    pub user_agent: &'a str,
    pub dir: &'a Path,
    pub canceled: &'a AtomicBool,
    pub progress: &'a dyn Fn(u64, u64),
}

/// Downloads the offer's CLI once the release key's signature over its checksums is proven, and
/// checks it against them; `key` is the release key (`sums::release_key`).
pub fn download(fetch: &Fetch, offer: &Offer, cli: &str, platform: Platform, key: &[u8; 32]) -> Result<PathBuf, String> {
    let name = platform.file_name(cli, &offer.version);
    let url = |t: &Target| protocol::resolve_url(&offer.manifest_url, &t.url).ok_or_else(|| format!("the URL {} is not usable", t.url));
    let file_url = url(&offer.file)?;
    if file_url.rsplit('/').next() != Some(name.as_str()) {
        return Err(format!("the release's CLI for {} isn't {name}", platform.target));
    }
    let get = |t: &Target| transport::download(&url(t)?, fetch.user_agent, t, fetch.dir, &|_| {}, fetch.canceled).and_then(|p| fs::read(&p).map_err(|e| e.to_string()));
    sums::signed(key, &get(&offer.sums)?, &get(&offer.signature)?, &name, &offer.file.sha256)?;
    let size = offer.file.size;
    transport::download(&file_url, fetch.user_agent, &offer.file, fetch.dir, &|done| (fetch.progress)(done, size), fetch.canceled)
}

/// What `download` checks, of a release fetched already: the release key's signature over its
/// checksums, which name the CLI's file for this platform and version with the manifest's SHA-256,
/// and the file against the manifest's size and SHA-256.
pub fn verify_release(offer: &Offer, cli: &str, platform: Platform, key: &[u8; 32], sums: &[u8], signature: &[u8], file: &Path) -> Result<(), String> {
    sums::signed(key, sums, signature, &platform.file_name(cli, &offer.version), &offer.file.sha256)?;
    transport::verify(file, &offer.file)
}

/// The CLI out of its verified download, as `<cli>` in the download's folder, checked as this
/// platform checks code (`id` is the app's bundle id; the CLI's is `<id>.cli`).
pub fn unpack(download: &Path, cli: &str, id: &str, platform: Platform) -> Result<PathBuf, String> {
    let binary = extract(download, cli, platform)?;
    if let Err(e) = verify(&binary, id) {
        let _ = fs::remove_file(&binary);
        return Err(e);
    }
    Ok(binary)
}

/// The CLI out of its download (the tarball's, or Windows' executable itself), as `<cli>` in the
/// download's folder: `unpack` without the platform's code check.
pub fn extract(download: &Path, cli: &str, platform: Platform) -> Result<PathBuf, String> {
    let to = download.with_file_name(format!("{cli}{}", std::env::consts::EXE_SUFFIX));
    if fs::symlink_metadata(&to).is_ok() {
        fs::remove_file(&to).map_err(|e| format!("can't remove {}: {e}", to.display()))?;
    }
    if platform.tarball {
        tar::extract(download, cli, &to, platform.alone)?;
    } else {
        copy_new(download, &to, false)?;
    }
    Ok(to)
}

/// The platform's check of a release's CLI, beyond the signed checksums: Anomaly's notarized
/// Developer ID for `<id>.cli`, for this Mac's architecture.
#[cfg(target_os = "macos")]
pub fn verify(binary: &Path, id: &str) -> Result<(), String> {
    macos::verify(binary, &format!("{id}.cli"))
}

/// The platform's check of a release's CLI, beyond the signed checksums: Anomaly's Authenticode.
#[cfg(windows)]
pub fn verify(binary: &Path, _id: &str) -> Result<(), String> {
    windows::signed_by(binary, windows::SIGNER).map_err(|e| format!("the CLI isn't signed by Anomaly: {e}"))
}

/// The platform's check of a release's CLI, beyond the signed checksums: Linux has no code
/// signature, so an executable for this machine.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn verify(binary: &Path, _id: &str) -> Result<(), String> {
    native_elf(binary)
}

/// An ELF executable for this machine's architecture (the release's Linux CLI is one).
#[cfg(not(any(target_os = "macos", windows)))]
fn native_elf(binary: &Path) -> Result<(), String> {
    use std::io::Read;
    let mut head = [0u8; 20];
    fs::File::open(binary).and_then(|mut f| f.read_exact(&mut head)).map_err(|e| format!("can't read the CLI: {e}"))?;
    let machine = u16::from_le_bytes([head[18], head[19]]);
    let wanted = if cfg!(target_arch = "aarch64") { 183 } else { 62 };
    if &head[..4] == b"\x7fELF" && head[4] == 2 && head[5] == 1 && machine == wanted { Ok(()) } else { Err(format!("the CLI isn't a {} executable", std::env::consts::ARCH)) }
}

/// What identifies a file: replaced, or written, since, and it's another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    len: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    node: (u64, u64),
}

impl Identity {
    /// The regular file at `path` (a link isn't one).
    pub fn of(path: &Path) -> Option<Self> {
        let meta = fs::symlink_metadata(path).ok().filter(|m| m.file_type().is_file())?;
        #[cfg(unix)]
        let node = {
            use std::os::unix::fs::MetadataExt;
            (meta.dev(), meta.ino())
        };
        Some(Self {
            len: meta.len(),
            modified: meta.modified().ok(),
            #[cfg(unix)]
            node,
        })
    }
}

/// An installed CLI this user may replace, at its path in its folder's real place.
#[derive(Clone, Debug)]
pub struct Installed {
    pub path: PathBuf,
    identity: Identity,
}

/// The CLI at `path`, when this user may replace it; else why not, in words that say what to do.
pub fn installed(path: &Path) -> Result<Installed, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.file_type().is_symlink() {
        let to = fs::read_link(path).map(|t| t.display().to_string()).unwrap_or_default();
        return Err(format!("{} is a link to {to}: update it the way it was installed (its package manager's update, or install.sh again)", path.display()));
    }
    if !meta.is_file() {
        return Err(format!("{} isn't a file", path.display()));
    }
    let name = path.file_name().ok_or_else(|| format!("{} has no name", path.display()))?;
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
    let real = folder.join(name);
    if managed(&real) {
        return Err(format!("{} is in a package manager's folder: update it with its package manager", real.display()));
    }
    let identity = Identity::of(&real).ok_or_else(|| format!("{} isn't a file", real.display()))?;
    if Identity::of(path).as_ref() != Some(&identity) {
        return Err(format!("{} changed while it was checked", path.display()));
    }
    replaceable(&real, &folder)?;
    Ok(Installed { path: real, identity })
}

#[cfg(unix)]
#[allow(unsafe_code)]
fn replaceable(file: &Path, folder: &Path) -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::MetadataExt;
    // SAFETY: geteuid and getegid have no preconditions.
    let (user, group) = unsafe { (libc::geteuid(), libc::getegid()) };
    let private = private_group(user, group);
    // No one else may write it: not the world, and its group only when that's this user's alone
    // (the private group Debian and Ubuntu give each user, whose umask 002 leaves files
    // group-writable).
    let closed = |m: &fs::Metadata| m.mode() & 0o002 == 0 && (m.mode() & 0o020 == 0 || (m.gid() == group && private));
    let owned = |m: &fs::Metadata| m.uid() == user && closed(m);
    let meta = fs::symlink_metadata(file).map_err(|e| e.to_string())?;
    if !owned(&meta) {
        return Err(format!("{} isn't this user's own, or others may change it: update it as its owner", file.display()));
    }
    if meta.mode() & 0o200 == 0 {
        return Err(format!("{} is read-only: make it writable (chmod u+w) to update it", file.display()));
    }
    if !fs::metadata(folder).is_ok_and(|m| owned(&m)) {
        return Err(format!("its folder {} isn't this user's own, or others may change it: update it as its owner", folder.display()));
    }
    // Nor may anyone else rename a folder above it (the swap's two paths are looked up apart, so
    // a folder swapped in between could send the rename elsewhere): each is this user's or the
    // system's, and closed, or sticky (as /tmp is: only an entry's owner may rename it).
    for above in folder.ancestors().skip(1) {
        let m = fs::metadata(above).map_err(|e| format!("{}: {e}", above.display()))?;
        if !((m.uid() == user || m.uid() == 0) && (closed(&m) || m.mode() & 0o1000 != 0)) {
            return Err(format!("{} isn't this user's or the system's, or others may change it: update the CLI where only you can", above.display()));
        }
    }
    let c = std::ffi::CString::new(folder.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    // SAFETY: access has no side effects, and the string is NUL-terminated.
    if unsafe { libc::access(c.as_ptr(), libc::W_OK) } != 0 {
        return Err(format!("its folder {} is read-only", folder.display()));
    }
    Ok(())
}

/// Whether `group` is `user`'s alone: named as the user, with no other members (Debian's and
/// Ubuntu's user private groups). Never on macOS, where every user's primary group is `staff`.
#[cfg(unix)]
#[allow(unsafe_code)]
fn private_group(user: libc::uid_t, group: libc::gid_t) -> bool {
    if cfg!(target_os = "macos") {
        return false;
    }
    let mut size = 1024;
    loop {
        let mut pw_buf = vec![0 as libc::c_char; size];
        let mut gr_buf = vec![0 as libc::c_char; size];
        // SAFETY: all zeroes is the empty value of these C structs, which the calls fill in.
        let (mut pw, mut gr): (libc::passwd, libc::group) = unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
        let (mut pw_out, mut gr_out) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: each buffer is `size` long and outlives the reads of what the calls point into it.
        let (a, b) = unsafe { (libc::getpwuid_r(user, &mut pw, pw_buf.as_mut_ptr(), size, &mut pw_out), libc::getgrgid_r(group, &mut gr, gr_buf.as_mut_ptr(), size, &mut gr_out)) };
        if a == libc::ERANGE || b == libc::ERANGE {
            size *= 2;
            continue;
        }
        if a != 0 || b != 0 || pw_out.is_null() || gr_out.is_null() {
            return false;
        }
        // SAFETY: both names are NUL-terminated strings in the buffers; the member list is a
        // NULL-terminated array of them, or NULL.
        return unsafe { std::ffi::CStr::from_ptr(pw.pw_name) == std::ffi::CStr::from_ptr(gr.gr_name) && (gr.gr_mem.is_null() || (*gr.gr_mem).is_null()) };
    }
}

/// Windows: no reparse point (a link), not read-only; whether the folder takes a new file is
/// found when the update is staged in it.
#[cfg(windows)]
fn replaceable(file: &Path, _folder: &Path) -> Result<(), String> {
    use std::os::windows::fs::MetadataExt;
    const READONLY: u32 = 0x1;
    const REPARSE_POINT: u32 = 0x400;
    let attributes = fs::symlink_metadata(file).map_err(|e| e.to_string())?.file_attributes();
    if attributes & REPARSE_POINT != 0 {
        return Err(format!("{} is a link: update it the way it was installed", file.display()));
    }
    if attributes & READONLY != 0 {
        return Err(format!("{} is read-only: clear that to update it", file.display()));
    }
    Ok(())
}

/// Whether `path` (its folder's real place) is in a package manager's tree, which updates it
/// itself: Homebrew's cellar and prefix, Nix's store, a snap, Scoop's apps, WinGet's packages,
/// Chocolatey's, the Microsoft Store's apps, or the system's own folders (`/usr` but
/// `/usr/local`, where `install.sh` may put it).
fn managed(path: &Path) -> bool {
    let text = path.to_string_lossy().replace('\\', "/").to_lowercase();
    let text = text.trim_start_matches("//?/");
    ["/cellar/", "/caskroom/", "/linuxbrew/", "/nix/store/", "/snap/", "/scoop/apps/", "/winget/packages/", "/chocolatey/", "/windowsapps/"].iter().any(|m| text.contains(m))
        || ["/opt/homebrew/", "/bin/", "/sbin/", "/system/"].iter().any(|p| text.starts_with(p))
        || (text.starts_with("/usr/") && !text.starts_with("/usr/local/"))
}

/// A verified CLI copied beside the installed one, to rename over it.
#[derive(Clone, Debug)]
pub struct Staged {
    pub installed: Installed,
    file: PathBuf,
}

/// What a staged copy beside `name` is called: only such files are ever removed.
fn staging_prefix(name: &str) -> String {
    format!(".{name}.update-")
}

/// Copies `binary` (`unpack`'s) beside `installed`, as `version`'s. Each copy has a name of its
/// own (this process's, and a count), so `update` never takes the copy the app staged of the
/// same release, nor the app `update`'s.
pub fn stage(installed: &Installed, binary: &Path, version: &str) -> Result<Staged, String> {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if !protocol::is_version_name(version) {
        return Err(format!("{version} isn't a version"));
    }
    let (folder, name) = parts(&installed.path)?;
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = folder.join(format!("{}{version}-{}-{n}", staging_prefix(&name), std::process::id()));
    if fs::symlink_metadata(&file).is_ok() {
        fs::remove_file(&file).map_err(|e| format!("can't remove {}: {e}", file.display()))?;
    }
    copy_new(binary, &file, true)?;
    Ok(Staged { installed: installed.clone(), file })
}

fn parts(path: &Path) -> Result<(&Path, String), String> {
    match (path.parent(), path.file_name().and_then(|n| n.to_str())) {
        (Some(folder), Some(name)) => Ok((folder, name.to_owned())),
        _ => Err(format!("{} has no folder or name", path.display())),
    }
}

/// Copies `from` to `to`, which must not exist (never through a link someone put there), as an
/// executable when `exec`.
fn copy_new(from: &Path, to: &Path, exec: bool) -> Result<(), String> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, if exec { 0o755 } else { 0o700 });
    #[cfg(not(unix))]
    let _ = exec;
    // Only a file this made is removed on a failure.
    let mut out = options.open(to).map_err(|e| format!("can't write {}: {e}", to.display()))?;
    let copied = fs::File::open(from).and_then(|mut from| std::io::copy(&mut from, &mut out)).and_then(|_| out.sync_all());
    copied.map_err(|e| {
        let _ = fs::remove_file(to);
        format!("can't write {}: {e}", to.display())
    })
}

/// Renames the staged copy over the installed CLI, if that's still the file checked and still one
/// this user may replace (not made read-only, nor a link, since); else drops it.
pub fn swap(staged: &Staged) -> Result<(), String> {
    let path = &staged.installed.path;
    match installed(path) {
        Ok(now) if now.identity == staged.installed.identity => {}
        Ok(_) => {
            discard(staged);
            return Err(format!("{} changed since the update was staged: left as it is", path.display()));
        }
        Err(e) => {
            discard(staged);
            return Err(e);
        }
    }
    #[cfg(unix)]
    {
        fs::rename(&staged.file, path).map_err(|e| format!("can't replace {}: {e}", path.display()))?;
        if let Some(folder) = path.parent() {
            let _ = fs::File::open(folder).and_then(|d| d.sync_all());
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        let (folder, name) = parts(path)?;
        let old = folder.join(format!("{name}.old"));
        // An earlier run's, still running, keeps its name: this one goes aside under another.
        let aside = if fs::remove_file(&old).is_ok() || fs::symlink_metadata(&old).is_err() { old } else { folder.join(format!("{name}.old-{}", std::process::id())) };
        fs::rename(path, &aside).map_err(|e| format!("can't move {} aside: {e}", path.display()))?;
        if let Err(e) = fs::rename(&staged.file, path) {
            let _ = fs::rename(&aside, path);
            return Err(format!("can't replace {}: {e}", path.display()));
        }
        Ok(())
    }
}

/// A staged copy that won't be used.
pub fn discard(staged: &Staged) {
    let _ = fs::remove_file(&staged.file);
}

/// Removes what earlier updates left beside the CLI at `path`: staged copies never installed
/// (`.<cli>.update-<version>`) but `keep`, and on Windows the executables renamed aside
/// (`<cli>.old`, `<cli>.old-<pid>`) once nothing runs them. Only files (or links) of those names.
pub fn finish(path: &Path, keep: Option<&Staged>) {
    let Ok((folder, name)) = parts(path) else { return };
    let Ok(entries) = fs::read_dir(folder) else { return };
    let staging = staging_prefix(&name);
    let aside = format!("{name}.old");
    for entry in entries.flatten() {
        let file = entry.file_name();
        let Some(file) = file.to_str() else { continue };
        let ours = file.starts_with(&staging) || (cfg!(windows) && (file == aside || file.strip_prefix(&aside).and_then(|r| r.strip_prefix('-')).is_some_and(|pid| pid.bytes().all(|b| b.is_ascii_digit()))));
        if ours && !entry.file_type().is_ok_and(|t| t.is_dir()) && keep.is_none_or(|k| k.file != entry.path()) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Windows: the executable an update renamed aside (`<cli>.old`), once it's no longer running.
/// A single delete, cheap enough for every run; elsewhere nothing.
pub fn remove_aside(exe: &Path) {
    #[cfg(windows)]
    if let Ok((folder, name)) = parts(exe) {
        let _ = fs::remove_file(folder.join(format!("{name}.old")));
    }
    #[cfg(not(windows))]
    let _ = exe;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reader-release-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn manifest(version: &str, targets: serde_json::Value) -> String {
        serde_json::json!({
            "schema": 1, "app": "app", "artifact": "cli", "channel": "stable", "sequence": 3, "published_at": "2026-12-22T00:00:00Z",
            "release": { "version": version, "rollout_percent": 100, "distributions": [{ "kind": "direct" }], "targets": targets }
        })
        .to_string()
    }

    /// The offer is the channel's cli manifest with this platform's file and signed checksums; an
    /// older release than the running one is told apart (a security check: an older signed release
    /// replayed must not install).
    #[test]
    fn offers_need_the_platforms_file_and_signed_checksums_and_older_is_told_apart() {
        let p = Platform { target: "linux-x64", name: "linux-x64", tarball: true, alone: false };
        let t = |size: u64| serde_json::json!({ "url": format!("/release/app/files/{}/f", "a".repeat(64)), "sha256": "a".repeat(64), "size": size });
        let full = serde_json::json!({ "linux-x64": t(9), "sha256sums": t(9), "sha256sums-sig": t(64) });
        let url = "https://anoma.ly/release/app/cli/stable.json";
        assert_eq!(offer("app", "stable", url, &manifest("1.5.3", full.clone()), "1.5.2", p).unwrap().version, "1.5.3");
        assert!(offer("app", "stable", url, &manifest("1.5.2", full.clone()), "1.5.2", p).is_ok(), "the running release is offered too, for --check");
        assert!(offer("app", "dev", url, &manifest("1.5.3", full.clone()), "1.5.2", p).is_err(), "another channel's manifest");
        assert!(offer("other", "stable", url, &manifest("1.5.3", full.clone()), "1.5.2", p).is_err(), "another app's manifest");
        assert!(offer("app", "stable", url, &manifest("1.5.3", serde_json::json!({ "linux-x64": t(9), "sha256sums": t(9) })), "1.5.2", p).is_err(), "unsigned");
        assert!(offer("app", "stable", url, &manifest("1.5.3", serde_json::json!({ "linux-x64": t(9), "sha256sums": t(9), "sha256sums-sig": t(63) })), "1.5.2", p).is_err());
        assert!(offer("app", "stable", url, &manifest("1.5.3", serde_json::json!({ "sha256sums": t(9), "sha256sums-sig": t(64) })), "1.5.2", p).is_err(), "no file for the platform");
        let mut revoked: serde_json::Value = serde_json::from_str(&manifest("1.5.3", full.clone())).unwrap();
        revoked["release"]["revoked_versions"] = serde_json::json!(["1.5.3"]);
        assert!(offer("app", "stable", url, &revoked.to_string(), "1.5.2", p).is_err(), "withdrawn");

        // A release of the other channel's kind, replayed as this one's: an old dev build on stable.
        assert!(offer("app", "stable", url, &manifest("0.0.0-dev-1", full.clone()), "1.5.2", p).unwrap_err().contains("isn't a stable version"));
        assert!(offer("app", "stable", url, &manifest("1.+5.3", full), "1.5.2", p).is_err());

        assert!(older("1.4.9", "1.5.2") && older("1.5.1", "1.5.2") && older("0.0.0-dev-44", "0.0.0-dev-45"));
        assert!(!older("1.5.2", "1.5.2") && !older("1.10.0", "1.9.9") && !older("0.0.0-dev-46", "0.0.0-dev-45"));
        // A switch between channels isn't a downgrade: the person asked for that channel.
        assert!(!older("1.5.2", "0.0.0-dev-900") && !older("0.0.0-dev-1", "1.5.2"));
    }

    /// Only a regular file this user owns and may write, in a folder of theirs, is replaced; a
    /// link (a package manager's, or planted) is never followed, and a file changed after it was
    /// staged stays (a security check: an update must never write through a link or over a file
    /// it didn't check).
    #[cfg(unix)]
    #[test]
    fn only_a_regular_own_file_is_replaced_and_never_through_a_link() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = temp("installed");
        let bin = dir.join("bin");
        fs::create_dir(&bin).unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
        let cli = bin.join("cli");
        fs::write(&cli, b"old").unwrap();
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();
        let new = dir.join("new");
        fs::write(&new, b"new").unwrap();

        let checked = installed(&cli).unwrap();
        let staged = stage(&checked, &new, "1.5.3").unwrap();
        assert_eq!(fs::metadata(&staged.file).unwrap().permissions().mode() & 0o777, 0o755);
        swap(&staged).unwrap();
        assert_eq!(fs::read(&cli).unwrap(), b"new");
        assert!(!staged.file.exists());

        // Changed after staging (an update the other way): left as it is, and the copy dropped.
        let staged = stage(&installed(&cli).unwrap(), &new, "1.5.4").unwrap();
        fs::write(&cli, b"newer, by hand").unwrap();
        assert!(swap(&staged).unwrap_err().contains("changed"));
        assert_eq!(fs::read(&cli).unwrap(), b"newer, by hand");
        assert!(!staged.file.exists());

        // A link to the real file, planted or a package manager's: refused, the target untouched.
        let target = dir.join("elsewhere");
        fs::write(&target, b"someone else's").unwrap();
        let link = bin.join("linked");
        symlink(&target, &link).unwrap();
        assert!(installed(&link).unwrap_err().contains("link"));
        // A link swapped in for the file between staging and the swap isn't written through.
        let staged = stage(&installed(&cli).unwrap(), &new, "1.5.5").unwrap();
        fs::remove_file(&cli).unwrap();
        symlink(&target, &cli).unwrap();
        assert!(swap(&staged).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"someone else's");
        fs::remove_file(&cli).unwrap();
        fs::write(&cli, b"old").unwrap();

        // Read-only, or a folder others may write: skipped, with what to do.
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o555)).unwrap();
        assert!(installed(&cli).unwrap_err().contains("read-only"));
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(installed(&cli).unwrap_err().contains("others may change"));
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
        // A folder above that others may rename things in (not sticky): refused too.
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(installed(&cli).unwrap_err().contains("others may change"));
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o1777)).unwrap();
        installed(&cli).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        // Not this user's own (the system's): skipped.
        if fs::metadata("/bin/sh").is_ok_and(|m| std::os::unix::fs::MetadataExt::uid(&m) != unsafe_euid()) {
            assert!(installed(Path::new("/bin/sh")).is_err());
        }
        assert!(managed(Path::new("/opt/homebrew/Cellar/app/1.0/bin/app")) && managed(Path::new("/nix/store/abc-app/bin/app")) && managed(Path::new("/usr/bin/app")));
        assert!(!managed(&cli) && !managed(Path::new("/usr/local/bin/app")));

        // What earlier updates left beside it goes; the CLI and other files stay.
        fs::write(bin.join(".cli.update-1.0.0"), b"x").unwrap();
        fs::write(bin.join("other"), b"x").unwrap();
        finish(&cli, None);
        assert!(!bin.join(".cli.update-1.0.0").exists() && bin.join("other").exists() && cli.exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[allow(unsafe_code)]
    fn unsafe_euid() -> u32 {
        // SAFETY: geteuid has no preconditions.
        unsafe { libc::geteuid() }
    }

    /// The release's file is unpacked only out of a signed release: a forged signature, or a
    /// file the checksums don't name with its SHA-256, never reaches the install (as
    /// `sums::signed` checks), and the unpacked CLI must be this platform's executable.
    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "aarch64")))]
    #[test]
    fn unpacking_takes_only_this_platforms_executable() {
        let dir = temp("unpack");
        let p = platform().unwrap();
        let archive = dir.join(p.file_name("cli", "1.5.3"));
        let exe = fs::read(std::env::current_exe().unwrap()).unwrap();
        fs::write(&archive, crate::tar::pack::tarball(&[("cli", crate::tar::pack::FILE, &exe, "")])).unwrap();
        let out = unpack(&archive, "cli", "app.id", p).unwrap();
        assert_eq!(fs::read(&out).unwrap(), exe);
        fs::write(&archive, crate::tar::pack::tarball(&[("cli", crate::tar::pack::FILE, b"#!/bin/sh\necho hi\n", "")])).unwrap();
        assert!(unpack(&archive, "cli", "app.id", p).is_err());
        assert!(!dir.join("cli").exists());
        let _ = fs::remove_dir_all(dir);
    }
}