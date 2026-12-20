//! Installing and uninstalling, shared by the window and `--silent`.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use reader_i18n::t;

pub const NAME: &str = env!("SETUP_NAME");
pub const ID: &str = env!("SETUP_ID");
pub const VERSION: &str = env!("SETUP_VERSION");
pub const MAKER: &str = env!("SETUP_MAKER");
pub const WEBSITE: &str = env!("SETUP_WEBSITE");

/// The app (see `build.rs`).
static PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.zst"));

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_SUSPENDED: u32 = 0x0000_0004;
const DETACHED_PROCESS: u32 = 0x0000_0008;
/// How long a running copy has to close when asked.
const GRACE: Duration = Duration::from_secs(10);

/// The app's exe in the install folder (`<lower>-desktop.exe`, as releases name it).
pub fn app_exe() -> String {
    format!("{}-desktop.exe", NAME.to_lowercase())
}

pub struct Args {
    pub silent: bool,
    pub uninstall: bool,
    pub dir: Option<PathBuf>,
}

static LOG: OnceLock<Option<PathBuf>> = OnceLock::new();

/// A line in `--log`'s file, if one was asked for.
pub fn log(line: &str) {
    let Some(Some(path)) = LOG.get() else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = std::io::Write::write_all(&mut f, format!("[setup {}] {line}\n", std::process::id()).as_bytes());
    }
}

pub fn main() -> i32 {
    let mut args = Args { silent: false, uninstall: false, dir: None };
    let mut log_file = None;
    let (mut snap, mut state, mut dark, mut scale) = (None, String::from("idle"), false, 1.0f32);
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--silent" | "/S" => args.silent = true,
            "--uninstall" => args.uninstall = true,
            "--dir" => args.dir = it.next().map(PathBuf::from),
            "--log" => log_file = it.next().map(PathBuf::from),
            "--snap" => snap = it.next().map(PathBuf::from),
            "--state" => state = it.next().unwrap_or_default(),
            "--dark" => dark = true,
            "--scale" => scale = it.next().and_then(|s| s.parse().ok()).filter(|s: &f32| (0.5..=4.0).contains(s)).unwrap_or(1.0),
            _ => {}
        }
    }
    let _ = LOG.set(log_file);
    // READER_LANGUAGE=de chooses the language, as for the app (captures and checks).
    let forced = std::env::var("READER_LANGUAGE").ok().and_then(|tag| reader_i18n::Language::from_tag(&tag));
    forced.unwrap_or_else(|| reader_i18n::pick(reader_i18n::system_languages().iter().map(String::as_str))).set();
    if let Some(png) = snap {
        return match crate::window::snap(&png, &state, dark, scale) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }
    let Some(root) = args.dir.clone().or_else(default_root) else {
        log("no folder to install in");
        return 1;
    };
    if !args.silent {
        return crate::window::run(&root, args.uninstall);
    }
    let r = if args.uninstall { uninstall(&root, &|_| {}) } else { install(&root, &|_| {}) };
    if args.uninstall && r.is_ok() {
        remove_later(&root);
    }
    match r {
        Ok(()) => 0,
        Err(e) => {
            log(&e.message());
            1
        }
    }
}

/// `%LOCALAPPDATA%\Programs\<Name>`: per user, where Windows puts programs installed for one user.
/// Falls back to Win32 `FOLDERID_LocalAppData` (creating it if missing) and
/// `%USERPROFILE%\AppData\Local` when `LOCALAPPDATA` is unset or empty.
pub fn default_root() -> Option<PathBuf> {
    resolve_local_app_data(
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
        || crate::register::known_folder(&windows::Win32::UI::Shell::FOLDERID_LocalAppData, true),
        std::env::var_os("USERPROFILE").map(PathBuf::from),
    )
    .map(|d| d.join("Programs").join(NAME))
}

fn resolve_local_app_data(local_appdata: Option<PathBuf>, known: impl FnOnce() -> Option<PathBuf>, userprofile: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(dir) = local_appdata.filter(|p| !p.as_os_str().is_empty()) {
        return Some(dir);
    }
    if let Some(dir) = known().filter(|p| !p.as_os_str().is_empty()) {
        return Some(dir);
    }
    userprofile.filter(|p| !p.as_os_str().is_empty()).map(|p| p.join("AppData").join("Local"))
}

/// A step the window shows: what's happening, and how far along the whole install is.
#[derive(Clone, Copy, PartialEq)]
pub enum Step {
    Closing,
    /// The app's files, written: how much of them.
    Copying(f32),
    /// Registering it, and Windows Defender's first check of it (seconds on a slow laptop:
    /// 4.7 s for the app on an i5-10210U), whose length isn't known.
    Finishing,
    Removing,
}

impl Step {
    /// The words in the bar, `secs` into the step.
    pub fn words(self, secs: f32) -> String {
        match self {
            Step::Closing => t::setup_closing(NAME),
            Step::Copying(f) => t::setup_installing((f * 100.0).round() as u32),
            // Defender's check takes most of it, 40 s on a slow laptop: said, after a while.
            Step::Finishing if secs >= 8.0 => t::setup_checking(NAME),
            Step::Finishing => t::setup_finishing(NAME),
            Step::Removing => t::setup_removing(NAME),
        }
    }

    /// How full the bar is, when that's known.
    pub fn fraction(self) -> Option<f32> {
        match self {
            Step::Copying(f) => Some(f),
            _ => None,
        }
    }
}

pub enum Failure {
    StillRunning,
    Empty,
    Install(String),
    Remove(String),
}

impl Failure {
    pub fn message(&self) -> String {
        match self {
            Failure::StillRunning => t::setup_still_running(NAME),
            Failure::Empty => t::setup_empty().to_string(),
            Failure::Install(why) => t::setup_failed(why),
            Failure::Remove(why) => t::setup_remove_failed(why),
        }
    }
}

/// Installs the app at `root` and registers it, telling `step` how far it is.
pub fn install(root: &Path, step: &dyn Fn(Step)) -> Result<(), Failure> {
    if PAYLOAD.is_empty() {
        return Err(Failure::Empty);
    }
    let started = Instant::now();
    log(&format!("installing {NAME} {VERSION} into {}", root.display()));
    let roots = [root.to_path_buf()];
    if !crate::running::under(&roots).is_empty() {
        step(Step::Closing);
        let t = Instant::now();
        if !crate::running::close(&roots, GRACE, Some(&root.join(app_exe()))) {
            return Err(Failure::StillRunning);
        }
        log(&format!("checked the running copies in {} ms", t.elapsed().as_millis()));
    }
    let fail = |e: String| Failure::Install(e);
    let parent = root.parent().ok_or_else(|| fail("the install folder has no parent folder".into()))?;
    std::fs::create_dir_all(parent).map_err(|e| fail(format!("{}: {e}", parent.display())))?;
    let staging = beside(root, &format!("setup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&staging);
    let total = env!("SETUP_PAYLOAD_BYTES").parse::<u64>().unwrap_or(1).max(1);
    let mut shown = u32::MAX;
    step(Step::Copying(0.0));
    let unpacked = crate::archive::unpack(PAYLOAD, &staging, &mut |done| {
        let percent = (done * 100 / total) as u32;
        if percent != shown {
            shown = percent;
            step(Step::Copying(percent as f32 / 100.0));
        }
    });
    // Said of the install folder, not the hidden one beside it, and without Windows' error number.
    let plain = |e: String| {
        let e = e.replace(&staging.display().to_string(), &root.display().to_string());
        fail(e.split(" (os error").next().unwrap_or(&e).to_string())
    };
    let unpacked = unpacked.map_err(plain).and_then(|()| {
        let pids = crate::running::under(&roots);
        if !pids.is_empty() {
            if !crate::running::windowless(&pids, &root.join(app_exe())) {
                return Err(Failure::StillRunning);
            }
            return swap_programs(root, &staging).map_err(|e| plain(format!("{}: {e}", root.display())));
        }
        // Text recognition's models, which the app downloads into its folder, move with it.
        let models = root.join("ocr-models");
        let staged_models = staging.join("ocr-models");
        let moved_models = models.is_dir() && !staged_models.exists() && std::fs::rename(&models, &staged_models).is_ok();
        match swap(root, &staging) {
            Ok(()) => Ok(()),
            Err(e) => {
                // Swap restored the previous install at `root`; put its OCR models back before
                // `staging` is removed below.
                if moved_models && staged_models.is_dir() && root.is_dir() && !models.exists() {
                    let _ = rename(&staged_models, &models);
                }
                Err(plain(e))
            }
        }
    });
    let _ = std::fs::remove_dir_all(&staging);
    unpacked?;
    let copied = started.elapsed();
    step(Step::Finishing);
    let flushed = flush(root);
    crate::register::register(root).map_err(fail)?;
    first_start(root);
    log(&format!("installed in {} ms ({} ms to put the files in place, {flushed} programs written to disk)", started.elapsed().as_millis(), copied.as_millis()));
    Ok(())
}

/// Removes the install at `root`: its registrations, then its files. Settings stay. When this is
/// the install's own `uninstall.exe` it stays until it exits; `remove_later` takes it and the folder.
pub fn uninstall(root: &Path, step: &dyn Fn(Step)) -> Result<(), Failure> {
    let roots = [root.to_path_buf()];
    if !crate::running::under(&roots).is_empty() {
        step(Step::Closing);
        if !crate::running::close(&roots, GRACE, None) {
            return Err(Failure::StillRunning);
        }
    }
    step(Step::Removing);
    for e in crate::register::unregister(root) {
        log(&e);
    }
    let me = std::env::current_exe().ok();
    let mut last = None;
    for _ in 0..40 {
        match remove_all_but(root, me.as_deref()) {
            Ok(()) => {
                log(&format!("removed {}", root.display()));
                return Ok(());
            }
            Err(e) => last = Some(e),
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(Failure::Remove(format!("{}: {}", root.display(), last.map(|e| e.to_string()).unwrap_or_default())))
}

/// Everything in `dir` but `keep` (the running uninstaller), and `dir` itself when it's empty.
fn remove_all_but(dir: &Path, keep: Option<&Path>) -> std::io::Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for e in entries.flatten() {
        let p = e.path();
        if keep.is_some_and(|k| k.eq(&p)) {
            continue;
        }
        if e.file_type()?.is_dir() { remove_all_but(&p, keep)? } else { std::fs::remove_file(&p)? }
    }
    if keep.is_none_or(|k| !k.starts_with(dir)) {
        std::fs::remove_dir(dir)?;
    }
    Ok(())
}

/// After uninstalling from the install's own `uninstall.exe`: once this process has exited, a
/// command removes it and the folder (Windows won't delete a running program). Run in place: a
/// copy of itself in the temporary folder waited 9.7 s for Windows Defender's verdict on a new
/// program there before its window showed.
pub fn remove_later(root: &Path) {
    let Ok(me) = std::env::current_exe() else { return };
    if !me.starts_with(root) {
        return;
    }
    let _ = removal(root).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// The folder reaches cmd.exe only through the environment, read with delayed expansion
/// (`!R!`), whose result cmd doesn't parse again: `%VAR%`, `&` or `!` in a folder's name stay
/// its name. And cmd.exe is System32's, not one beside this program.
fn removal(root: &Path) -> Command {
    let system = std::env::var_os("SystemRoot").filter(|v| !v.is_empty()).map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("System32");
    let mut c = Command::new(system.join("cmd.exe"));
    c.args(["/d", "/v:on", "/c"]).raw_arg(r#"ping -n 3 127.0.0.1 >nul & rmdir /s /q "!READER_SETUP_REMOVE!""#).env("READER_SETUP_REMOVE", root);
    c
}

/// A stdio bridge can hold the install folder as its working directory. Windows still lets
/// us rename the running executable. Replace the staged entries only, leaving OCR models
/// in place. A still-mapped image stays in its backup until a later install can remove it.
fn swap_programs(root: &Path, staging: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(root)?.flatten() {
        if crate::running::backup(&entry.path()) && entry.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = std::fs::remove_file(entry.path().join(app_exe()));
            let _ = std::fs::remove_dir(entry.path());
        }
    }
    let old = root.join(format!(".old-{}", std::process::id()));
    std::fs::create_dir(&old)?;
    let mut moved = Vec::new();
    let mut move_one = |from: PathBuf, to: PathBuf| {
        rename(&from, &to)?;
        moved.push((from, to));
        Ok::<_, std::io::Error>(())
    };
    let result = std::fs::read_dir(staging)?.try_for_each(|entry| {
        let entry = entry?;
        let dest = root.join(entry.file_name());
        if dest.exists() {
            move_one(dest.clone(), old.join(entry.file_name()))?;
        }
        move_one(entry.path(), dest)
    });
    if let Err(e) = result {
        for (from, to) in moved.into_iter().rev() {
            rename(&to, &from)?;
        }
        let _ = std::fs::remove_dir(&old);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(old);
    Ok(())
}

/// Puts `app` at `root` with renames on one volume; an installed version goes aside first and
/// comes back if the new one can't take its place.
fn swap(root: &Path, app: &Path) -> Result<(), String> {
    if !root.exists() {
        return rename(app, root).map_err(|e| format!("{}: {e}", root.display()));
    }
    let old = beside(root, &format!("old-{}", std::process::id()));
    rename(root, &old).map_err(|e| format!("{}: {e}", root.display()))?;
    if let Err(e) = rename(app, root) {
        let _ = rename(&old, root);
        return Err(format!("{}: {e}", root.display()));
    }
    log("replaced the installed version");
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut last = None;
    // A virus scanner may hold a new file for a moment.
    for _ in 0..40 {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(last.unwrap_or_else(|| std::io::Error::other("rename failed")))
}

/// `<parent>\.<folder>.<what>`, beside the install.
fn beside(root: &Path, what: &str) -> PathBuf {
    let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    root.parent().unwrap_or(root).join(format!(".{name}.{what}"))
}

/// Has Windows write the install's programs to the disk now, while the bar shows: Windows doesn't
/// map a file as a program while bytes of it are only in its cache, so the app's first start
/// would wait for that instead (OpenCode (Rune)'s setup measured 775-1,481 ms against 26-29 ms).
fn flush(root: &Path) -> usize {
    [root.to_path_buf(), root.join("bin")]
        .iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe") || x.eq_ignore_ascii_case("dll")))
        .filter(|p| std::fs::OpenOptions::new().write(true).open(p).and_then(|f| f.sync_all()).is_ok())
        .count()
}

/// Makes a process from each of the install's programs that start from a click (the app, and the
/// uninstaller Apps & features runs) and ends it before a line of it runs: Windows Defender checks
/// a new program inside the first `CreateProcess` of it, and keeps the answer, so their first
/// starts don't wait for it. The two at once: the app's check is the long one (4.7 s here).
fn first_start(root: &Path) {
    std::thread::scope(|s| {
        for exe in [root.join(app_exe()), root.join("uninstall.exe")] {
            s.spawn(move || check(&exe));
        }
    });
}

fn check(exe: &Path) {
    let t = Instant::now();
    match Command::new(exe).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW).spawn() {
        Ok(mut child) => {
            let _ = child.kill();
            let _ = child.wait();
            log(&format!("Windows checked {} in {} ms", exe.display(), t.elapsed().as_millis()));
        }
        Err(e) => log(&format!("couldn't check {} ahead: {e}", exe.display())),
    }
}

/// Starts the installed app as its Start menu shortcut would: in the home folder, and without the
/// compatibility layer Windows gives a setup (a process started with `__COMPAT_LAYER` runs every
/// module through the shim engine).
pub fn launch(root: &Path) {
    let exe = root.join(app_exe());
    let home = std::env::var_os("USERPROFILE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| crate::register::known_folder(&windows::Win32::UI::Shell::FOLDERID_Profile, false))
        .unwrap_or_else(|| root.to_path_buf());
    match Command::new(&exe).current_dir(home).env_remove("__COMPAT_LAYER").creation_flags(DETACHED_PROCESS).spawn() {
        Ok(child) => log(&format!("started {} (pid {})", exe.display(), child.id())),
        Err(e) => log(&format!("couldn't start {}: {e}", exe.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Security (H-2): the folder to remove reaches cmd.exe only as data. Formatted into its
    /// command line, cmd expanded `%VAR%` in it: uninstalling from a folder named
    /// `a%USERNAME%b` removed the folder `arootkb` beside it instead.
    #[test]
    fn the_folder_to_remove_is_never_part_of_the_shell_command() {
        let root = Path::new(r"C:\Users\a%USERNAME%b&x\Programs\App");
        let c = removal(root);
        assert!(c.get_args().all(|a| !a.to_string_lossy().contains("%USERNAME%")), "{:?}", c.get_args().collect::<Vec<_>>());
        assert!(c.get_envs().any(|(_, v)| v == Some(root.as_os_str())));
    }

    #[test]
    fn local_app_data_falls_back_when_env_is_missing_or_empty() {
        let env_dir = PathBuf::from(r"C:\Users\alice\AppData\Local");
        let known_dir = PathBuf::from(r"D:\Profiles\alice\AppData\Local");
        let profile = PathBuf::from(r"C:\Users\alice");

        // LOCALAPPDATA wins when set and non-empty without invoking the Win32 fallback.
        assert_eq!(
            resolve_local_app_data(Some(env_dir.clone()), || panic!("known folder should not be called"), Some(profile.clone())),
            Some(env_dir)
        );

        // Missing or empty LOCALAPPDATA falls back to FOLDERID_LocalAppData.
        assert_eq!(resolve_local_app_data(None, || Some(known_dir.clone()), Some(profile.clone())), Some(known_dir.clone()));
        assert_eq!(resolve_local_app_data(Some(PathBuf::new()), || Some(known_dir.clone()), Some(profile.clone())), Some(known_dir));

        // When both LOCALAPPDATA and known folder fail, falls back to USERPROFILE\AppData\Local.
        assert_eq!(resolve_local_app_data(None, || None, Some(profile.clone())), Some(profile.join("AppData").join("Local")));
        assert_eq!(resolve_local_app_data(Some(PathBuf::new()), || Some(PathBuf::new()), Some(profile.clone())), Some(profile.join("AppData").join("Local")));

        // Nothing available returns None.
        assert_eq!(resolve_local_app_data(None, || None, None), None);
        assert_eq!(resolve_local_app_data(Some(PathBuf::new()), || None, Some(PathBuf::new())), None);
    }
}
