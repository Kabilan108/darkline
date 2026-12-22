//! Windows: the setup's install updates itself with the release's setup. Hex stages its executable
//! in a version folder of its own; this app's setup already replaces an install in place, so the
//! update is that setup. The app is the setup's when it runs from the folder the setup's Apps &
//! features entry names (`apps/setup`'s `register.rs`); the portable app, or a copy elsewhere,
//! links to its download. The setup, after its size and SHA-256, must carry a valid Authenticode
//! signature from Anomaly's certificate (Azure Artifact Signing's, as Hex checks it) and be the
//! offered version's. When the app quits (Restart to update, or any quit), a hidden PowerShell
//! waits for it to exit and runs the setup silently over the install (`--silent --dir`: it puts
//! the new files in place and registers the new version), then with Restart to update opens the
//! updated app again. If setup fails the watcher shows why instead. Administrators turn checks off with the
//! `DisableUpdates` policy value.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{Fetch, Method, Why, protocol::Target};
use crate::brand::BUNDLE_ID;

/// The release's per-user setup (`release-service.sh`): what an install downloads, and the target
/// that stands for this build, which is identified by its version anyway.
#[cfg(target_arch = "aarch64")]
pub const TARGET: &str = "windows-arm64-setup";
#[cfg(not(target_arch = "aarch64"))]
pub const TARGET: &str = "windows-x64-setup";

pub fn download_target() -> Option<&'static str> {
    let arm = cfg!(target_arch = "aarch64");
    Some(match (crate::portable::on(), arm) {
        (true, true) => "windows-arm64-portable",
        (true, false) => "windows-x64-portable",
        (false, true) => "windows-arm64-setup",
        (false, false) => "windows-x64-setup",
    })
}

/// The organization (and common name) on the certificate Azure Artifact Signing issues to Anomaly,
/// which Hex checks too; a setup signed by anyone else isn't run.
const SIGNER: &str = "Anomaly Innovations, Inc https://anoma.ly/";

/// A verified setup, and the install folder it updates as the Apps & features entry names it.
#[derive(Clone, Debug)]
pub struct Staged {
    setup: PathBuf,
    root: PathBuf,
}

#[cfg(test)]
impl Staged {
    pub fn dummy() -> Self {
        Self { setup: PathBuf::new(), root: PathBuf::new() }
    }
}

/// The install folder the setup's Apps & features entry names (in `HKCU`: this user's install),
/// when this executable runs from it and isn't the portable app.
fn install_root() -> Option<PathBuf> {
    if crate::portable::on() {
        return None;
    }
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{BUNDLE_ID}");
    let root = PathBuf::from(windows_registry::CURRENT_USER.open(key).and_then(|k| k.get_string("InstallLocation")).ok()?);
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    (exe.parent() == root.canonicalize().ok().as_deref()).then_some(root)
}

pub fn method() -> Method {
    if install_root().is_some() { Method::Direct } else { Method::DownloadOnly(Why::NotInstalled) }
}

/// `HKLM` (or `HKCU`) `\SOFTWARE\Policies\Anomaly\<name>`, value `DisableUpdates`.
pub fn updates_disabled_by_policy() -> bool {
    let key = format!(r"SOFTWARE\Policies\Anomaly\{}", crate::brand::NAME);
    [windows_registry::LOCAL_MACHINE, windows_registry::CURRENT_USER].into_iter().any(|hive| hive.open(&key).and_then(|k| k.get_u32("DisableUpdates")).is_ok_and(|v| v != 0))
}

pub fn finish_on_launch() {}

/// The signature is checked on the downloaded setup (`stage`).
pub fn check_signed(_: &Fetch, _url: &str, _target: &Target, _version: &str) -> Result<(), String> {
    Ok(())
}

pub fn stage(_: &Fetch, setup: &Path, version: &str) -> Result<Staged, String> {
    let root = install_root().ok_or("this install's Apps & features entry no longer names it")?;
    verify_setup(setup, version)?;
    Ok(Staged { setup: setup.to_path_buf(), root })
}

/// Whether `setup` carries Anomaly's valid Authenticode signature and is `version`'s: the manifest
/// isn't signed, so an older signed setup mustn't pass for the new one.
fn verify_setup(setup: &Path, version: &str) -> Result<(), String> {
    crate::portable::signed_by(setup, SIGNER).map_err(|e| format!("the update isn't signed by Anomaly: {e}"))?;
    match product_version(setup) {
        Some(v) if v == version => Ok(()),
        other => Err(format!("the update is the setup of {}, not of {version}", other.as_deref().unwrap_or("no version"))),
    }
}

/// The `ProductVersion` in `file`'s version resource: the setup's is the release's version, in the
/// English (US), Unicode block its build.rs writes.
#[allow(unsafe_code)]
fn product_version(file: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let path = wide(file.as_os_str());
    let query = wide(r"\StringFileInfo\040904B0\ProductVersion".as_ref());
    // SAFETY: `path` and `query` are NUL-terminated and outlive the calls; the block is the size
    // Windows asked for, and the value it points into lies inside the block, `chars` UTF-16 units.
    unsafe {
        let len = GetFileVersionInfoSizeW(path.as_ptr(), std::ptr::null_mut());
        let mut block = vec![0u8; len as usize];
        if len == 0 || GetFileVersionInfoW(path.as_ptr(), 0, len, block.as_mut_ptr().cast()) == 0 {
            return None;
        }
        let (mut value, mut chars) = (std::ptr::null_mut(), 0u32);
        if VerQueryValueW(block.as_ptr().cast(), query.as_ptr(), &mut value, &mut chars) == 0 || value.is_null() {
            return None;
        }
        let text = std::slice::from_raw_parts(value.cast::<u16>(), chars as usize);
        Some(String::from_utf16_lossy(text).trim_end_matches('\0').to_owned())
    }
}

/// The download's folder is the only one the check keeps (`transport::prune`).
pub fn remove_superseded(_: &Staged) {}

/// A verified setup that won't run: its download's folder.
pub fn discard(staged: &Staged) {
    if let Some(folder) = staged.setup.parent().filter(|f| !f.as_os_str().is_empty()) {
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// At quit: starts the hidden PowerShell that installs the update once this process has gone, and
/// with `relaunch` opens the app again. Its working folder is the temporary one: the setup renames
/// the install folder, which a process working in it would hold (the Start menu's shortcut starts
/// the app there). Paths reach the script only through the environment, so none is ever parsed
/// as script.
pub fn install(staged: &Staged, relaunch: bool) -> Result<(), String> {
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let system = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("System32");
    let title = reader_i18n::t::setup_title(crate::brand::NAME);
    let mut c = Command::new(system.join(r"WindowsPowerShell\v1.0\powershell.exe"));
    c.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &watcher(std::process::id())])
        .env("READER_UPDATE_SETUP", &staged.setup)
        .env("READER_UPDATE_DIR", &staged.root)
        .env("READER_UPDATE_LOG", staged.setup.with_file_name("setup.log"))
        .env("READER_UPDATE_TITLE", &title)
        .env("READER_UPDATE_BUSY", reader_i18n::t::setup_still_running(crate::brand::NAME))
        .env_remove("READER_UPDATE_OPEN")
        // A PowerShell 7 parent's module path breaks Windows PowerShell's own modules (Hex).
        .env_remove("PSModulePath")
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if relaunch {
        c.env("READER_UPDATE_OPEN", std::env::current_exe().map_err(|e| e.to_string())?);
    }
    // A console of its own that's never shown, not none: Windows PowerShell started without a
    // console (DETACHED_PROCESS, as Hex starts its watcher) exits 0 without running its command
    // (Windows 11 26100). Out of any job the app runs in, so the job's end doesn't take the watcher
    // with it; a job that forbids breaking away keeps it.
    let flags = CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW;
    c.creation_flags(flags | CREATE_BREAKAWAY_FROM_JOB).spawn().or_else(|_| c.creation_flags(flags).spawn()).map(drop).map_err(|e| {
        use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
        use windows::core::HSTRING;
        // SAFETY: both strings live through the synchronous dialog; the app window is closing.
        #[allow(unsafe_code)]
        unsafe { MessageBoxW(None, &HSTRING::from(reader_i18n::t::setup_failed(e.to_string())), &HSTRING::from(title), MB_ICONERROR) };
        e.to_string()
    })
}

/// Waits on its own handle to the app's process, never looking its id up again after (Hex's
/// `restart_script`: a lookup found the exited process its handle kept listed), at most 5
/// minutes; then runs the setup, and opens the app in the home folder as its shortcut would.
fn watcher(pid: u32) -> String {
    format!(
        "try {{ \
         $old = Get-Process -Id {pid} -ErrorAction SilentlyContinue; \
         if ($old -and -not $old.WaitForExit(300000)) {{ throw $env:READER_UPDATE_BUSY }}; \
         $quote = {{ param($p) '\"' + $p.TrimEnd('\\') + '\"' }}; \
         $setup = Start-Process -FilePath $env:READER_UPDATE_SETUP -ArgumentList '--silent', '--dir', (& $quote $env:READER_UPDATE_DIR), '--log', (& $quote $env:READER_UPDATE_LOG) -Wait -PassThru -ErrorAction Stop; \
         if ($setup.ExitCode -ne 0) {{ \
           $line = Get-Content -LiteralPath $env:READER_UPDATE_LOG -Encoding UTF8 -Tail 1 -ErrorAction SilentlyContinue; \
           if ($line -and $line.StartsWith('[setup ' + $setup.Id + '] ')) {{ throw $line.Split(']', 2)[1].Trim() }}; \
           throw $env:READER_UPDATE_LOG }} \
         }} catch {{ \
           $message = $_.Exception.Message; \
           Add-Type -AssemblyName System.Windows.Forms; \
           [void][System.Windows.Forms.MessageBox]::Show($message, $env:READER_UPDATE_TITLE, 'OK', 'Error'); \
           exit 1 }}; \
         if ($env:READER_UPDATE_OPEN) {{ \
           $cwd = if ($env:USERPROFILE) {{ $env:USERPROFILE }} else {{ $env:READER_UPDATE_DIR }}; \
           Start-Process -FilePath $env:READER_UPDATE_OPEN -WorkingDirectory $cwd }}; \
         exit $setup.ExitCode"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only a setup with Anomaly's valid Authenticode signature, of the offered version, is run (a
    /// security check: the manifest isn't signed). An unsigned program is refused, and so is
    /// Windows' own (signed in a catalog, not by Anomaly); a version is read from the resource.
    #[test]
    fn only_anomalys_signature_passes() {
        let unsigned = std::env::current_exe().unwrap();
        assert!(verify_setup(&unsigned, "9.9.9").unwrap_err().contains("signed"));
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        assert!(verify_setup(&windows, "9.9.9").unwrap_err().contains("signed"));
        assert!(product_version(&windows).is_some_and(|v| v.starts_with("10.")));
    }
}
