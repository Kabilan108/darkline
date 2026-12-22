//! HTTPS through the system's curl (`/usr/bin/curl`, Windows' own `curl.exe`, curl on the PATH on
//! Linux, where the installer itself ran through it), as text recognition's models come on
//! Windows (`ocr_models.rs`): the app carries no HTTP or TLS stack of its own, and nothing here
//! trusts the transport beyond HTTPS: every byte is checked against the manifest's size and
//! SHA-256 before it's used, and the platform's signature check follows. Hex's transport
//! (`anomalyco/hex` `src/updater/transport.rs`) does the same over its own client. Requests carry
//! nothing about the install beyond `User-Agent: <app>/<channel>/<version>`.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::protocol::Target;

pub const MAX_MANIFEST_BYTES: u64 = 256 * 1024;
/// How often a running download looks at its progress and whether it was cancelled.
const TICK: Duration = Duration::from_millis(100);

/// What every request names itself to the release service: the app, the channel this build
/// belongs to and its version (`<app>/dev/0.0.0-dev-45`), which the service counts as a running
/// install.
pub fn user_agent(app: &str, channel: &str, version: &str) -> String {
    format!("{app}/{channel}/{version}")
}

fn curl() -> Command {
    #[cfg(target_os = "macos")]
    return Command::new("/usr/bin/curl");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let root = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        let mut c = Command::new(root.join(r"System32\curl.exe"));
        c.creation_flags(CREATE_NO_WINDOW);
        c
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    Command::new("curl")
}

/// curl, HTTPS only (redirects too), TLS 1.2 or later, quiet but for its errors. `--disable` first:
/// no `.curlrc` of the person's turns certificate checks off (`insecure`) or fills the error pipe
/// a download only reads at its end (`verbose`). `--globoff`: a manifest's `[` or `{` in a URL is
/// a character, never a range of requests.
fn https(user_agent: &str, max_time: Duration) -> Command {
    let mut c = curl();
    c.args(["--disable", "--globoff", "--proto", "=https", "--proto-redir", "=https", "--tlsv1.2", "--silent", "--show-error", "--location", "--max-redirs", "10"])
        .arg("--max-time")
        .arg(max_time.as_secs().max(1).to_string())
        .arg("--user-agent")
        .arg(user_agent)
        .stdin(Stdio::null());
    c
}

/// curl's own words for a failure ("Could not resolve host: anoma.ly"), without its name.
fn failure(stderr: &[u8], status: std::process::ExitStatus) -> String {
    let text = String::from_utf8_lossy(stderr);
    let line = text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().trim();
    let line = line.strip_prefix("curl: ").unwrap_or(line);
    let line = line.split_once(") ").filter(|(code, _)| code.starts_with('(')).map_or(line, |(_, words)| words);
    if line.is_empty() { format!("curl exited with {status}") } else { line.to_owned() }
}

/// The last manifest the service sent, revalidated with its ETag.
#[derive(Default)]
pub struct ManifestCache {
    /// The manifest the ETag and body belong to; switching channels changes it.
    url: Option<String>,
    etag: Option<String>,
    body: Option<String>,
}

/// A manifest that isn't there (HTTP 404): a channel with no release yet.
pub const NOT_FOUND: &str = "not found";

impl ManifestCache {
    /// Fetches `url`, returning the manifest text: the cached one when the service answers 304.
    /// `scratch` holds curl's headers and body while it runs.
    pub fn fetch(&mut self, url: &str, user_agent: &str, scratch: &Path, max_time: Duration) -> Result<String, String> {
        if self.url.as_deref() != Some(url) {
            *self = Self { url: Some(url.to_owned()), ..Self::default() };
        }
        let headers = scratch.join("manifest.headers");
        let body = scratch.join("manifest.body");
        let _ = fs::remove_file(&headers);
        let _ = fs::remove_file(&body);
        let mut c = https(user_agent, max_time);
        c.arg("--max-filesize").arg(MAX_MANIFEST_BYTES.to_string()).arg("--dump-header").arg(&headers).arg("--output").arg(&body).args(["--write-out", "%{http_code}"]);
        if let (Some(etag), Some(_)) = (&self.etag, &self.body) {
            c.arg("--header").arg(format!("If-None-Match: {etag}"));
        }
        let out = c.arg(url).output().map_err(|e| format!("can't run curl: {e}"))?;
        let status = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        let result = match status.as_str() {
            _ if !out.status.success() => Err(failure(&out.stderr, out.status)),
            "304" => self.body.clone().ok_or_else(|| "the update service sent 304 for nothing cached".to_owned()),
            "200" => {
                let mut text = String::new();
                let read = fs::File::open(&body).and_then(|f| f.take(MAX_MANIFEST_BYTES + 1).read_to_string(&mut text));
                match read {
                    Err(_) => Err("the update manifest is not UTF-8".to_owned()),
                    Ok(_) if text.len() as u64 > MAX_MANIFEST_BYTES => Err("the update manifest is too large".to_owned()),
                    Ok(_) => {
                        self.etag = fs::read_to_string(&headers).ok().and_then(|h| etag(&h));
                        self.body = Some(text.clone());
                        Ok(text)
                    }
                }
            }
            "404" => Err(NOT_FOUND.into()),
            status => Err(format!("the update manifest request failed with HTTP {status}")),
        };
        let _ = fs::remove_file(&headers);
        let _ = fs::remove_file(&body);
        result
    }
}

/// The ETag of the last response in curl's headers (redirects write one block each).
fn etag(headers: &str) -> Option<String> {
    let last = headers.rsplit("\r\n\r\n").find(|b| !b.trim().is_empty()).unwrap_or(headers);
    last.lines()
        .find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("etag")).map(|(_, v)| v.trim().to_owned()))
        .filter(|e| !e.is_empty() && !e.chars().any(char::is_control))
}

/// Downloads `target` from `url` into `directory`, resuming an earlier partial download of the
/// same bytes, and returns the verified file, named after the URL's last segment. `progress`
/// hears the bytes so far; `canceled` stops it (the app is quitting).
pub fn download(url: &str, user_agent: &str, target: &Target, directory: &Path, progress: &dyn Fn(u64), canceled: &AtomicBool) -> Result<PathBuf, String> {
    let name = url.rsplit('/').next().filter(|n| valid_file_name(n)).ok_or("the update file name is not usable")?;
    let folder = directory.join(&target.sha256);
    let file = folder.join(name);
    if file.is_file() && verify(&file, target).is_ok() {
        return Ok(file);
    }
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let partial = folder.join(format!("{name}.partial"));
    if fs::metadata(&partial).is_ok_and(|m| m.len() > target.size) {
        fs::remove_file(&partial).map_err(|e| e.to_string())?;
    }
    let size = |p: &Path| fs::metadata(p).map_or(0, |m| m.len());
    if size(&partial) < target.size {
        // A day at most: a slow connection still finishes, and a stalled one is cut by
        // --speed-limit (under 1 KB/s for a minute).
        let mut child = https(user_agent, Duration::from_secs(24 * 60 * 60))
            .args(["--fail", "--continue-at", "-", "--speed-limit", "1024", "--speed-time", "60"])
            .arg("--max-filesize")
            .arg(target.size.to_string())
            .arg("--output")
            .arg(&partial)
            .arg(url)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("can't run curl: {e}"))?;
        let status = loop {
            let done = size(&partial);
            progress(done);
            // A response of no stated length gets past --max-filesize: stopped once it's longer.
            if done > target.size {
                let _ = child.kill();
                let _ = child.wait();
                let _ = fs::remove_file(&partial);
                return Err("the update download is larger than the manifest says".into());
            }
            if canceled.load(Ordering::Acquire) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("the download was stopped".into());
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => std::thread::sleep(TICK),
                Err(e) => return Err(e.to_string()),
            }
        };
        if !status.success() {
            let mut stderr = Vec::new();
            if let Some(mut e) = child.stderr.take() {
                let _ = e.read_to_end(&mut stderr);
            }
            return Err(format!("the update download failed: {}", failure(&stderr, status)));
        }
    }
    progress(size(&partial));
    if let Err(e) = verify(&partial, target) {
        // A mismatch at full size can never resume into the right bytes.
        let _ = fs::remove_file(&partial);
        return Err(e);
    }
    fs::OpenOptions::new().write(true).open(&partial).and_then(|f| f.sync_all()).and_then(|()| fs::rename(&partial, &file)).map_err(|e| e.to_string())?;
    Ok(file)
}

fn valid_file_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty() && bytes.len() <= 200 && bytes[0].is_ascii_alphanumeric() && bytes.iter().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(b))
}

pub fn sha256_hex(path: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0; 1 << 16];
    loop {
        match file.read(&mut buf).map_err(|e| e.to_string())? {
            0 => break,
            n => hasher.update(&buf[..n]),
        }
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn verify(path: &Path, target: &Target) -> Result<(), String> {
    let size = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size != target.size {
        return Err(format!("the update has {size} bytes, expected {}", target.size));
    }
    if sha256_hex(path)? != target.sha256 {
        return Err("the update's SHA-256 does not match the manifest".into());
    }
    Ok(())
}

/// Removes downloads other than `keep` (a target's SHA-256).
pub fn prune(directory: &Path, keep: Option<&str>) {
    let Ok(entries) = fs::read_dir(directory) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        if keep != name.to_str()
            && name.len() == 64
            && entry.path().is_dir()
            && let Err(e) = fs::remove_dir_all(entry.path())
        {
            tracing::warn!("can't remove an old update download {}: {e}", entry.path().display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A download is used only at the manifest's size and SHA-256 (a security check: the
    /// manifest isn't signed), and a finished one is used without the network.
    #[test]
    fn downloads_are_checked_against_size_and_sha256() {
        let dir = std::env::temp_dir().join(format!("reader-update-verify-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("file");
        fs::write(&path, b"new").unwrap();
        let sha256 = sha256_hex(&path).unwrap();
        let mut target = Target { url: "files/x/file".into(), size: 3, sha256: sha256.clone() };
        assert!(verify(&path, &target).is_ok());
        target.size = 4;
        assert!(verify(&path, &target).is_err());
        target.size = 3;
        target.sha256 = "a".repeat(64);
        assert!(verify(&path, &target).is_err());

        let target = Target { url: format!("files/{sha256}/app.zip"), size: 3, sha256: sha256.clone() };
        fs::create_dir_all(dir.join(&sha256)).unwrap();
        fs::copy(&path, dir.join(&sha256).join("app.zip.partial")).unwrap();
        let file = download("https://invalid.invalid/app.zip", "reader/dev/0", &target, &dir, &|_| {}, &AtomicBool::new(false)).unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert!(!valid_file_name("../x") && !valid_file_name(".hidden"));
        let _ = fs::remove_dir_all(dir);
    }
}
