//! Shared same-user SyncTeX IPC address, peer-UID verification, and single-line JSON client.
//! Included by both `reader-desktop` and `reader-cli` (via `#[path]`, like `brand.rs`).

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

pub const MAX_LINE: u64 = 128 * 1024;

/// The socket's path, in a folder only this user can reach: the session's runtime folder on
/// Linux, the user's caches folder, or on macOS the user's own temporary folder (from the system,
/// not `TMPDIR`). Never a fixed name in the shared `/tmp`, where another user could take it first.
/// The first that fits a socket address (104 bytes on macOS, the NUL included) is used.
#[cfg(unix)]
pub fn socket_path(app_id: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute());
    let mut cands = Vec::new();
    if let Some(root) = var("RUNE_DIRS_ROOT") {
        cands.push(root.join("cache").join(app_id).join("synctex/synctex.sock"));
    } else {
        #[cfg(target_os = "linux")]
        cands.extend(var("XDG_RUNTIME_DIR").map(|rt| rt.join(app_id).join("synctex.sock")));
        #[cfg(target_vendor = "apple")]
        {
            cands.extend(var("HOME").map(|h| h.join("Library/Caches").join(app_id).join("synctex/synctex.sock")));
            cands.extend(darwin_user_temp_dir().map(|t| t.join(app_id).join("synctex.sock")));
        }
        #[cfg(not(target_vendor = "apple"))]
        cands.extend(var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|h| h.join(".cache"))).map(|c| c.join(app_id).join("synctex/synctex.sock")));
    }
    cands.into_iter().find(|p| p.as_os_str().as_bytes().len() < 104)
}

/// The per-user temporary folder macOS keeps under `/var/folders`, 0700 and this user's own.
#[cfg(target_vendor = "apple")]
fn darwin_user_temp_dir() -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let mut buf = vec![0u8; 1024];
    // SAFETY: `buf` is writable for its length; confstr writes at most that many bytes, the NUL included.
    let n = unsafe { libc::confstr(libc::_CS_DARWIN_USER_TEMP_DIR, buf.as_mut_ptr().cast(), buf.len()) };
    if n == 0 || n > buf.len() {
        return None;
    }
    buf.truncate(n - 1);
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(&buf))).filter(|p| p.is_absolute())
}

/// The pipe's name, unguessable so another user can't make it first: its random part is kept in
/// this user's own local app data, written by the server when it starts (`create`) and read by
/// clients. `None`: no server has started.
#[cfg(windows)]
pub fn pipe_name(app_id: &str, create: bool) -> Option<String> {
    let dir = match std::env::var_os("RUNE_DIRS_ROOT").filter(|v| !v.is_empty()) {
        Some(root) => PathBuf::from(root).join("cache").join(app_id),
        None => PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty())?).join(app_id),
    };
    let file = dir.join("synctex-pipe");
    let token = match std::fs::read_to_string(&file) {
        Ok(t) if t.len() == 16 && t.bytes().all(|b| b.is_ascii_hexdigit()) => t,
        _ if create => {
            reader_core::private::dir(&dir).ok()?;
            let t = reader_core::private::token().ok()?;
            std::fs::write(&file, &t).ok()?;
            t
        }
        _ => return None,
    };
    Some(format!(r"\\.\pipe\{app_id}-synctex-{token}"))
}

/// Opening the pipe lets its server identify this process, never act as it.
#[cfg(windows)]
pub fn open_pipe(name: &str) -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    // SECURITY_IDENTIFICATION (SECURITY_SQOS_PRESENT is set with it).
    std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(0x0001_0000).open(name)
}

#[cfg(unix)]
pub fn peer_is_us(stream: &std::os::unix::net::UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let me = unsafe { libc::geteuid() };
    #[cfg(target_os = "linux")]
    {
        let (mut cred, mut len) = (libc::ucred { pid: 0, uid: u32::MAX, gid: 0 }, std::mem::size_of::<libc::ucred>() as libc::socklen_t);
        unsafe { libc::getsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&mut cred as *mut libc::ucred).cast(), &mut len) == 0 && cred.uid == me }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let (mut uid, mut gid) = (u32::MAX, u32::MAX);
        unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) == 0 && uid == me }
    }
}

#[cfg(windows)]
pub fn same_user_pid(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{EqualSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    // A TOKEN_USER read into 8-byte words, so it's aligned as the struct is.
    let user_of = |p: HANDLE| -> Option<Vec<u64>> {
        let (mut tok, mut sz): (HANDLE, u32) = (std::ptr::null_mut(), 0);
        if unsafe { OpenProcessToken(p, TOKEN_QUERY, &mut tok) } == 0 { return None; }
        unsafe { GetTokenInformation(tok, TokenUser, std::ptr::null_mut(), 0, &mut sz) };
        let mut buf = vec![0u64; (sz as usize).div_ceil(8)];
        let ok = unsafe { GetTokenInformation(tok, TokenUser, buf.as_mut_ptr().cast(), sz, &mut sz) } != 0;
        unsafe { CloseHandle(tok) };
        ok.then_some(buf)
    };
    let other = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if other.is_null() { return false; }
    let theirs = user_of(other);
    unsafe { CloseHandle(other) };
    match (theirs, user_of(unsafe { GetCurrentProcess() })) {
        (Some(a), Some(b)) => unsafe { EqualSid((*(a.as_ptr() as *const TOKEN_USER)).User.Sid, (*(b.as_ptr() as *const TOKEN_USER)).User.Sid) != 0 },
        _ => false,
    }
}

#[cfg(windows)]
fn server_is_us(f: &std::fs::File) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::Pipes::GetNamedPipeServerProcessId;
    let mut pid = 0u32;
    // SAFETY: `f` is an open pipe handle and `pid` is writable.
    let known = unsafe { GetNamedPipeServerProcessId(f.as_raw_handle() as HANDLE, &mut pid) } != 0;
    known && same_user_pid(pid)
}

fn exchange<S: Read + Write>(mut stream: S, req: &Value) -> std::io::Result<String> {
    let mut payload = serde_json::to_vec(req).map_err(std::io::Error::other)?;
    payload.push(b'\n');
    stream.write_all(&payload)?;
    stream.flush()?;
    let mut reply = String::new();
    if BufReader::new(stream).take(MAX_LINE).read_line(&mut reply)? == 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "SyncTeX IPC closed without reply"));
    }
    Ok(reply)
}

#[cfg(unix)]
pub fn send_json(app_id: &str, req: &Value, timeout: Duration) -> std::io::Result<String> {
    let stream = std::os::unix::net::UnixStream::connect(socket_path(app_id).ok_or_else(|| std::io::Error::other("no SyncTeX socket path"))?)?;
    if !peer_is_us(&stream) { return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "SyncTeX socket belongs to another user")); }
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    exchange(stream, req)
}

#[cfg(windows)]
pub fn send_json(app_id: &str, req: &Value, _timeout: Duration) -> std::io::Result<String> {
    let pipe = open_pipe(&pipe_name(app_id, false).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no SyncTeX pipe"))?)?;
    if !server_is_us(&pipe) { return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "SyncTeX pipe belongs to another user")); }
    exchange(pipe, req)
}

#[cfg(not(any(unix, windows)))]
pub fn send_json(_app_id: &str, _req: &Value, _timeout: Duration) -> std::io::Result<String> {
    Err(std::io::Error::other("SyncTeX IPC is unsupported on this platform"))
}
