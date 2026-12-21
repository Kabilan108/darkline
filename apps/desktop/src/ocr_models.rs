//! Text recognition's models on Windows and Linux (PP-OCRv6 small, 31 MB), fetched by the app the
//! first time a scanned page needs them, or from Settings, rather than by the setup or the package.
//! Until they're here, Windows' own recognizer reads the page (reader-ocr's order); Linux has none
//! of its own. Each file comes from Anomaly's release service over the system's curl (Windows'
//! own `curl.exe`), is checked against the SHA-256 crates/ocr/scripts/fetch-models.sh pins
//! (`build.rs`), and only then moved into place. On Windows that's beside the app (`ocr-models`,
//! where `ocr::bundled_dirs` and the CLI look, and which uninstalling takes), or reader-ocr's own
//! folder when the app's isn't writable; on Linux always reader-ocr's own folder
//! (`~/.cache/reader-ocr/models`): the app's is the package's, or a read-only AppImage.
//! Models a package already carries (`<prefix>/share/<BUNDLE_ID>/ocr-models`) are used as they are.

#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use reader_core::OcrEngine;
use reader_i18n::t;
use sha2::{Digest, Sha256};

include!(concat!(env!("OUT_DIR"), "/ocr_models.rs"));

/// The four files' bytes, for the percentage.
const TOTAL: u64 = 31_191_354;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, PartialEq)]
pub enum Status {
    Missing,
    /// Bytes so far.
    Downloading(u64),
    Failed(String),
    Ready,
}

impl Status {
    pub fn percent(bytes: u64) -> u32 {
        (bytes * 100 / TOTAL).min(99) as u32
    }
}

static STATUS: Mutex<Option<Status>> = Mutex::new(None);
/// The status changed on a worker (`poll` asks, so the view is built again).
static NEWS: AtomicBool = AtomicBool::new(false);

/// Whether the status changed since the last poll.
pub fn news() -> bool {
    NEWS.swap(false, Ordering::Relaxed)
}

fn tell() {
    NEWS.store(true, Ordering::Relaxed);
    crate::ocr::wake();
}
type Engine = Arc<Mutex<Option<Result<OcrEngine, String>>>>;
static ENGINE: OnceLock<Engine> = OnceLock::new();

/// The recognisers' engine, built again once the models are here.
pub fn set_engine(engine: Engine) {
    let _ = ENGINE.set(engine);
}

/// reader-ocr's own folder. Asked of reader-ocr itself, so the app's download and the
/// recogniser's lookup can never disagree on it.
fn own_folder() -> PathBuf {
    reader_ocr::default_models_dir()
}

fn here(dir: &Path) -> bool {
    FILES.iter().all(|(model, file, _, _)| dir.join(model).join(file).is_file())
}

/// The first of `dirs` that holds every model file.
fn first_with_models(dirs: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    dirs.into_iter().find(|d| here(d))
}

/// The folder the recogniser loads the models from: one the app or a package carries, else
/// reader-ocr's own, whichever holds all of them first. `None` until they're here.
pub fn found() -> Option<PathBuf> {
    first_with_models(crate::ocr::bundled_dirs().into_iter().chain([own_folder()]))
}

pub fn status() -> Status {
    STATUS.lock().unwrap().get_or_insert_with(|| if found().is_some() { Status::Ready } else { Status::Missing }).clone()
}

/// A scanned page needs recognising: fetch the models if they're missing (not again after a
/// failure: Settings tries again).
pub fn needed() {
    if status() == Status::Missing {
        start();
    }
}

/// Fetch the models on a thread of their own, unless they're here or coming.
pub fn start() {
    {
        let mut s = STATUS.lock().unwrap();
        if matches!(*s, Some(Status::Downloading(_) | Status::Ready)) {
            return;
        }
        *s = Some(Status::Downloading(0));
    }
    tell();
    let worker = std::thread::Builder::new()
        .name("ocr-models".into())
        .spawn(|| {
            let t = rune::time::now();
            let r = fetch();
            match &r {
                Ok(dir) => tracing::info!("text recognition's models fetched into {} in {:.1} s", dir.display(), t.elapsed().as_secs_f32()),
                Err(e) => tracing::warn!("couldn't fetch text recognition's models: {e}"),
            }
            let arrived = r.is_ok();
            *STATUS.lock().unwrap() = Some(match r {
                Ok(_) => Status::Ready,
                Err(e) => Status::Failed(e),
            });
            // Here: the recogniser is built again with them, and the pages that found none try again.
            if arrived {
                if let Some(engine) = ENGINE.get() {
                    *engine.lock().unwrap() = None;
                }
                crate::ocr::notify_models_changed();
            }
            tell();
        });
    if let Err(e) = worker {
        // Nothing will report back: say why rather than leave Settings on 0% for good, so it
        // offers the retry.
        tracing::warn!("couldn't start fetching text recognition's models: {e}");
        *STATUS.lock().unwrap() = Some(Status::Failed(e.to_string()));
        tell();
    }
}

/// Where the models go on Windows: beside the app when it can write there.
#[cfg(windows)]
fn target() -> PathBuf {
    if let Some(dir) = crate::ocr::bundled_dirs().into_iter().next()
        && std::fs::create_dir_all(&dir).is_ok()
        && std::fs::write(dir.join(".probe"), b"").is_ok()
    {
        let _ = std::fs::remove_file(dir.join(".probe"));
        return dir;
    }
    own_folder()
}

/// Where the models go on Linux: reader-ocr's own folder, the user's.
#[cfg(not(windows))]
fn target() -> PathBuf {
    own_folder()
}

/// The system's curl: Windows' own (System32, never one earlier on the PATH), else the PATH's.
fn curl() -> PathBuf {
    #[cfg(windows)]
    return std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join(r"System32\curl.exe");
    #[cfg(not(windows))]
    PathBuf::from("curl")
}

/// curl's arguments to fetch `url` into `part`: over HTTPS only, redirects included; at most
/// 64 MiB (the largest file is under 16) and 5 minutes, connecting within 15 s.
fn curl_args(part: &Path, url: &str) -> Vec<std::ffi::OsString> {
    let flags = ["-fsSL", "--retry", "2", "--proto", "=https", "--proto-redir", "=https", "--max-filesize", "67108864", "--connect-timeout", "15", "--max-time", "300", "-o"];
    let mut a: Vec<std::ffi::OsString> = flags.map(Into::into).into();
    a.push(part.into());
    a.push(url.into());
    a
}

fn fetch() -> Result<PathBuf, String> {
    let dir = target();
    let curl = curl();
    let mut done = 0u64;
    for (model, file, sha, remote) in FILES {
        let to = dir.join(model).join(file);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let part = to.with_file_name(format!("{file}.part"));
        let url = format!("{BASE}/{sha}/{remote}");
        let mut command = std::process::Command::new(&curl);
        command.args(curl_args(&part, &url)).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);
        let mut child = command.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => t::ocr_models_no_curl().to_string(),
            _ => format!("{}: {e}", curl.display()),
        })?;
        let exit = loop {
            if let Some(exit) = child.try_wait().map_err(|e| e.to_string())? {
                break exit;
            }
            let n = std::fs::metadata(&part).map_or(0, |m| m.len());
            *STATUS.lock().unwrap() = Some(Status::Downloading(done + n));
            tell();
            std::thread::sleep(std::time::Duration::from_millis(150));
        };
        if !exit.success() {
            let _ = std::fs::remove_file(&part);
            // curl: 6 and 7 no address or connection, 28 timed out.
            return Err(match exit.code() {
                Some(6 | 7 | 28) => t::ocr_models_offline().to_string(),
                c => t::ocr_models_stopped(c.unwrap_or(-1)),
            });
        }
        let bytes = std::fs::read(&part).map_err(|e| e.to_string())?;
        let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        if got != sha {
            let _ = std::fs::remove_file(&part);
            return Err(t::ocr_models_damaged().to_string());
        }
        std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
        done += bytes.len() as u64;
    }
    Ok(dir)
}

/// The note in the pill row while they come, or why they didn't.
/// Only what's known: a view doesn't look on disk (`status` does, the first time).
pub fn pill() -> Option<String> {
    match STATUS.lock().unwrap().clone() {
        Some(Status::Downloading(n)) => Some(t::ocr_models_downloading(Status::percent(n))),
        Some(Status::Failed(why)) => Some(t::ocr_models_failed(why)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    /// Security (L-1): the models come over HTTPS only, redirects included, and a hostile or
    /// stalled server can't fill the disk or hold the download forever (the SHA-256 is checked
    /// before a file is used).
    #[test]
    fn curl_is_held_to_https_and_bounded() {
        let a: Vec<String> = super::curl_args(std::path::Path::new("m.part"), "https://h/m").iter().map(|s| s.to_string_lossy().into_owned()).collect();
        let has = |flag: &str, value: Option<&str>| a.windows(2).any(|w| w[0] == flag && value.is_none_or(|v| w[1] == v));
        for (flag, value) in [("--proto", Some("=https")), ("--proto-redir", Some("=https")), ("--max-filesize", None), ("--max-time", None), ("--connect-timeout", None)] {
            assert!(has(flag, value), "{flag} {value:?} in {a:?}");
        }
    }

    /// A package's folder that's there but empty, or holds only some of the files, doesn't hide
    /// the models fetched into reader-ocr's own (Linux), and a complete one is used as it is.
    #[test]
    fn the_models_load_from_the_first_folder_that_holds_them_all() {
        let root = std::env::temp_dir().join(format!("reader-ocr-models-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let fill = |dir: &std::path::Path, files: &[(&str, &str, &str, &str)]| {
            for (model, file, _, _) in files {
                std::fs::create_dir_all(dir.join(model)).unwrap();
                std::fs::write(dir.join(model).join(file), b"").unwrap();
            }
        };
        let (package, half, own) = (root.join("share/ocr-models"), root.join("half"), root.join("cache/models"));
        std::fs::create_dir_all(&package).unwrap();
        fill(&half, &super::FILES[..2]);
        fill(&own, &super::FILES);
        assert_eq!(super::first_with_models([package.clone(), half.clone(), own.clone()]), Some(own.clone()));
        assert_eq!(super::first_with_models([package.clone(), half.clone()]), None);
        fill(&package, &super::FILES);
        assert_eq!(super::first_with_models([package.clone(), half, own]), Some(package));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The policy's On-device models: each file comes from Anomaly's release service over HTTPS,
    /// addressed by its SHA-256 (build.rs takes the base and the published names from
    /// crates/ocr/scripts/fetch-models.sh), never from a third-party model hub.
    #[test]
    fn model_urls_are_release_service_urls_by_hash() {
        for (_, _, sha, remote) in super::FILES {
            let url = format!("{}/{sha}/{remote}", super::BASE);
            assert!(url.starts_with("https://anoma.ly/release/"), "{url}");
            assert!(url.contains("/files/"), "{url}");
            assert!(!url.contains("huggingface"), "{url}");
            assert!(url.ends_with(&format!("/{sha}/{remote}")), "{url}");
        }
    }
}