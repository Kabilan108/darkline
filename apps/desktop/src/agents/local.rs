//! The local MCP server for other agents (Claude Desktop, Cursor, Codex, or OpenCode set up by
//! hand): a private socket the app listens on while the person has it switched on, and the app's
//! own binary in MCP mode (`--mcp`), which a client starts as its stdio server and which relays to
//! that socket, opening the app when a call needs it.
//!
//! The socket is this user's only: on macOS and Linux a Unix socket in a 0700 folder of theirs,
//! each peer's user checked; on Windows a named pipe only this user can open, remote clients
//! refused, each client's user checked, and the bridge checking the pipe's server likewise (a
//! pipe name is global: another user could make it first). It exists only while switched on.

use super::live::{Live, tools};
use reader_mcp::stdio::Lines;
use reader_mcp::{Backend, Call, Info, Reply, Tool};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(unix)]
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use rune::time::Instant;
use std::time::Duration;

static ON: AtomicBool = AtomicBool::new(false);
static NEWS: AtomicBool = AtomicBool::new(false);
static CONNECTIONS: AtomicU64 = AtomicU64::new(0);
/// The open connections' ends, to close them when switched off.
static OPEN: Mutex<Vec<(u64, Close)>> = Mutex::new(Vec::new());

/// Ends a connection from elsewhere.
type Close = Box<dyn Fn() + Send>;

pub fn news() -> bool {
    NEWS.swap(false, Ordering::Relaxed)
}

/// Agents connected now.
pub fn connected() -> usize {
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).len()
}

pub fn enabled() -> bool {
    ON.load(Ordering::SeqCst)
}

fn changed() {
    NEWS.store(true, Ordering::Relaxed);
    crate::ocr::wake();
}

/// The folder the socket is in: this user's runtime folder on Linux, else the app's cache folder.
#[cfg(unix)]
pub fn socket_path() -> Option<PathBuf> {
    let id = crate::brand::BUNDLE_ID;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty() && cfg!(target_os = "linux")).map(|d| PathBuf::from(d).join(id));
    let dir = runtime.or_else(|| reader_scan::lock::state_dir(id)?.parent().map(|p| p.join("agents")))?;
    Some(dir.join("mcp.sock"))
}

#[cfg(windows)]
pub fn pipe_name() -> String {
    let user = std::env::var("USERNAME").unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>();
    format!(r"\\.\pipe\{}-mcp-{user}", crate::brand::BUNDLE_ID)
}

/// Listen, until [`stop`].
pub fn start() {
    if ON.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = std::thread::Builder::new().name("mcp-local".into()).spawn(|| {
        if let Err(e) = listen() {
            tracing::warn!("the local MCP server can't listen: {e}");
            ON.store(false, Ordering::SeqCst);
        }
        changed();
    });
    if spawned.is_err() {
        ON.store(false, Ordering::SeqCst);
    }
    changed();
}

/// Stop listening, remove the socket and close every connection.
pub fn stop() {
    if !ON.swap(false, Ordering::SeqCst) {
        return;
    }
    #[cfg(unix)]
    if let Some(p) = socket_path() {
        let _ = std::fs::remove_file(&p);
        // Wake the accept, which then sees it's off.
        let _ = std::os::unix::net::UnixStream::connect(&p);
    }
    #[cfg(windows)]
    {
        let _ = std::fs::OpenOptions::new().read(true).write(true).open(pipe_name());
    }
    for (_, close) in OPEN.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        close();
    }
    changed();
}

/// One connection: served as its own session, until it closes.
fn serve_one<R: std::io::Read, W: Write + Send>(reader: R, writer: W, close: Close) {
    let n = CONNECTIONS.fetch_add(1, Ordering::SeqCst) + 1;
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).push((n, close));
    changed();
    let live = Live::local(n);
    reader_mcp::serve(&live, Lines::new(reader, writer), &reader_mcp::Limits::default());
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).retain(|(k, _)| *k != n);
    changed();
}

#[cfg(unix)]
fn listen() -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;
    let path = socket_path().ok_or_else(|| std::io::Error::other("no folder for the socket"))?;
    let dir = path.parent().ok_or_else(|| std::io::Error::other("no folder for the socket"))?;
    reader_scan::lock::private_dir(dir)?;
    // A socket left by a crash; anything else there isn't ours to replace.
    if let Ok(m) = std::fs::symlink_metadata(&path) {
        use std::os::unix::fs::FileTypeExt;
        if !m.file_type().is_socket() {
            return Err(std::io::Error::other(format!("{} isn't a socket", path.display())));
        }
        std::fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    for stream in listener.incoming() {
        if !ON.load(Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else { continue };
        if !super::peer::peer_is_us(&stream) {
            tracing::warn!("refused a local MCP connection from another user");
            continue;
        }
        let Ok(reader) = stream.try_clone() else { continue };
        let Ok(closer) = stream.try_clone() else { continue };
        let _ = std::thread::Builder::new().name("mcp-local-conn".into()).spawn(move || {
            serve_one(reader, stream, Box::new(move || {
                let _ = closer.shutdown(std::net::Shutdown::Both);
            }))
        });
    }
    if socket_path().is_some_and(|p| p == path) {
        let _ = std::fs::remove_file(&path);
    }
    Ok(())
}

#[cfg(windows)]
fn listen() -> std::io::Result<()> {
    loop {
        let pipe = windows::Pipe::serve(&pipe_name())?;
        if !ON.load(Ordering::SeqCst) {
            break;
        }
        let Some(client) = pipe.client_pid() else { continue };
        if !super::peer::windows::same_user(client) {
            tracing::warn!("refused a local MCP connection from another user");
            continue;
        }
        let (reader, writer, closer) = pipe.into_ends();
        let _ = std::thread::Builder::new().name("mcp-local-conn".into()).spawn(move || serve_one(reader, writer, closer));
    }
    Ok(())
}

#[cfg(not(any(unix, windows)))]
fn listen() -> std::io::Result<()> {
    Err(std::io::Error::other("not on this system"))
}

// ---- The bridge (`--mcp`) ----

/// Waiting for the app to open and listen, before a call is answered with why not.
const LAUNCH_WAIT: Duration = Duration::from_secs(20);

/// The tools while the server is off: listed, so the client shows them, and each call says how
/// to switch it on.
struct Off;

impl Backend for Off {
    fn info(&self) -> Info {
        Live::local(0).info()
    }
    fn tools(&self) -> Vec<Tool> {
        tools()
    }
    fn call(&self, _call: &Call) -> Reply {
        Reply::text(reader_i18n::t::agents_local_off_error(crate::brand::NAME)).failed()
    }
}

/// `--mcp`: a stdio MCP server for an agent app, relaying to the running app. It answers
/// `initialize` and `tools/list` itself, so starting the agent app doesn't open this one; the
/// first call connects (opening the app if it isn't running) and from then on every message goes
/// through. Returns the process's exit code.
pub fn bridge() -> i32 {
    crate::i18n::init();
    if !super::pref(super::PREF_LOCAL) {
        reader_mcp::serve(&Off, reader_mcp::stdio::stdio(), &reader_mcp::Limits::default());
        return 0;
    }
    relay(std::io::stdin().lock(), std::sync::Arc::new(Mutex::new(std::io::stdout())))
}

/// The bridge between `input` and `out`. Until the app is reached every request is answered here
/// as [`reader_mcp::serve`] answers it once it is: a request left unanswered (a client's
/// `resources/list` on connecting) held that client until its own timeout, minutes later.
fn relay<W: Write + Send + 'static>(input: impl Read, out: std::sync::Arc<Mutex<W>>) -> i32 {
    let say = |out: &Mutex<W>, v: &Value| {
        let mut o = out.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(o, "{v}");
        let _ = o.flush();
    };
    let mut init: Option<Value> = None;
    let mut app: Option<Box<dyn Write + Send>> = None;
    let max = reader_mcp::Limits::default().max_message;
    let mut stdin = BufReader::new(input);
    loop {
        let mut line = String::new();
        match (&mut stdin).take(max as u64 + 1).read_line(&mut line) {
            Ok(0) | Err(_) => return 0,
            Ok(_) => {}
        }
        if line.len() > max {
            say(&out, &json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32600, "message": format!("a message over {max} bytes")}}));
            // The rest of the line.
            let _ = stdin.read_line(&mut String::new());
            continue;
        }
        if let Some(w) = &mut app {
            if w.write_all(line.as_bytes()).and_then(|()| w.flush()).is_err() {
                // The app went; its calls can't be answered: the client starts this again.
                return 0;
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        let msg = match serde_json::from_str::<Value>(&line) {
            Ok(v) => v,
            Err(e) => {
                say(&out, &json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("parse error: {e}")}}));
                continue;
            }
        };
        let method = msg["method"].as_str().unwrap_or("");
        // A notification, or a reply when nothing was asked: nothing to answer.
        let Some(id) = msg.get("id").cloned().filter(|_| !method.is_empty()) else { continue };
        let reply = |result: Value| json!({"jsonrpc": "2.0", "id": id, "result": result});
        match method {
            "initialize" => {
                let info = Live::local(0).info();
                let version = msg["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18").to_string();
                say(&out, &reply(json!({"protocolVersion": version, "capabilities": {"tools": {"listChanged": false}}, "serverInfo": {"name": info.name, "version": info.version}, "instructions": info.instructions})));
                init = Some(msg);
            }
            "ping" => say(&out, &reply(json!({}))),
            "tools/list" => {
                let tools: Vec<Value> = tools().into_iter().map(|t| json!({"name": t.name, "description": t.description, "inputSchema": t.input_schema, "annotations": t.annotations})).collect();
                say(&out, &reply(json!({"tools": tools})));
            }
            "tools/call" => match connect() {
                Ok((reader, mut writer)) => {
                    // The app hears the client's initialize first (its name, its roots), and its
                    // answer to that is ours already: dropped.
                    if let Some(mut i) = init.take() {
                        i["id"] = json!("bridge-initialize");
                        let _ = writeln!(writer, "{i}");
                        let _ = writeln!(writer, "{}", json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
                    }
                    let _ = writer.write_all(line.as_bytes());
                    let _ = writer.flush();
                    let out = out.clone();
                    std::thread::spawn(move || {
                        for l in BufReader::new(reader).lines() {
                            let Ok(l) = l else { break };
                            if l.contains("\"bridge-initialize\"") && serde_json::from_str::<Value>(&l).is_ok_and(|v| v["id"] == "bridge-initialize") {
                                continue;
                            }
                            let mut o = out.lock().unwrap_or_else(|e| e.into_inner());
                            let _ = writeln!(o, "{l}");
                            let _ = o.flush();
                        }
                        // The app closed the connection (switched off, quit).
                        std::process::exit(0);
                    });
                    app = Some(writer);
                }
                Err(why) => say(&out, &reply(Reply::text(why).failed().into_value())),
            },
            "resources/list" => say(&out, &reply(json!({"resources": []}))),
            "prompts/list" => say(&out, &reply(json!({"prompts": []}))),
            other => say(&out, &json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("method not found: {other}")}})),
        }
    }
}

type Ends = (Box<dyn std::io::Read + Send>, Box<dyn Write + Send>);

/// The app's socket, opening the app if it isn't running.
fn connect() -> Result<Ends, String> {
    if let Some(ends) = try_connect() {
        return Ok(ends);
    }
    if !super::pref(super::PREF_LOCAL) {
        return Err(reader_i18n::t::agents_local_off_error(crate::brand::NAME).to_string());
    }
    launch()?;
    let start = Instant::now();
    while start.elapsed() < LAUNCH_WAIT {
        std::thread::sleep(Duration::from_millis(150));
        if let Some(ends) = try_connect() {
            return Ok(ends);
        }
    }
    Err(reader_i18n::t::agents_local_not_listening(crate::brand::NAME).to_string())
}

#[cfg(unix)]
fn try_connect() -> Option<Ends> {
    let s = std::os::unix::net::UnixStream::connect(socket_path()?).ok()?;
    // The folder is this user's (0700), so only this user can have made the socket; checked anyway.
    if !super::peer::peer_is_us(&s) {
        return None;
    }
    Some((Box::new(s.try_clone().ok()?), Box::new(s)))
}

#[cfg(windows)]
fn try_connect() -> Option<Ends> {
    use std::os::windows::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new().read(true).write(true).custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OVERLAPPED).open(pipe_name()).ok()?;
    if !windows::server_is_us(&f) {
        return None;
    }
    let (reader, writer) = windows::ends(f);
    Some((Box::new(reader), Box::new(writer)))
}

#[cfg(not(any(unix, windows)))]
fn try_connect() -> Option<Ends> {
    None
}

/// Open the app, as if from the Dock or the start menu: its bundle on macOS, else this binary,
/// detached, so it outlives the agent app that started the bridge.
fn launch() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    {
        if let Some(bundle) = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")) {
            return std::process::Command::new("/usr/bin/open").arg("-g").arg(bundle).status().map_err(|e| e.to_string()).map(|_| ());
        }
    }
    let mut c = std::process::Command::new(exe);
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Its own session: the agent app ending the bridge doesn't end the app.
        // SAFETY: setsid is async-signal-safe.
        unsafe {
            c.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        c.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(windows)]
mod windows {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::sync::Arc;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_BROKEN_PIPE, ERROR_IO_PENDING, ERROR_OPERATION_ABORTED, ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree};
    use windows_sys::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
    use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile};
    use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
    use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT};
    use windows_sys::Win32::System::Threading::CreateEventW;

    pub struct Pipe(Arc<OwnedHandle>);

    /// Reads or writes on a pipe opened for overlapped I/O, each waiting for its own completion.
    /// Windows serializes synchronous I/O on a handle: a read blocked waiting for the client held
    /// up every reply the workers wrote, so no call was ever answered.
    pub struct Io(Arc<OwnedHandle>);

    impl Io {
        fn run(&self, start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> i32) -> std::io::Result<usize> {
            // SAFETY: a manual-reset event, closed below; the OVERLAPPED lives until the I/O is done
            // (GetOverlappedResult waits for it).
            unsafe {
                let event = CreateEventW(std::ptr::null(), 1, 0, std::ptr::null());
                if event.is_null() {
                    return Err(std::io::Error::last_os_error());
                }
                let mut ov: OVERLAPPED = std::mem::zeroed();
                ov.hEvent = event;
                let h = self.0.as_raw_handle() as HANDLE;
                let mut n = 0u32;
                let started = start(h, &mut ov) != 0 || GetLastError() == ERROR_IO_PENDING;
                let r = if started && GetOverlappedResult(h, &ov, &mut n, 1) != 0 { Ok(n as usize) } else { Err(std::io::Error::last_os_error()) };
                CloseHandle(event);
                r
            }
        }
    }

    impl std::io::Read for Io {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let len = buf.len().min(u32::MAX as usize) as u32;
            // SAFETY: buf outlives the read (run waits for it).
            match self.run(|h, ov| unsafe { ReadFile(h, buf.as_mut_ptr(), len, std::ptr::null_mut(), ov) }) {
                // The other end closed, or this one was switched off.
                Err(e) if [ERROR_BROKEN_PIPE, ERROR_PIPE_NOT_CONNECTED, ERROR_OPERATION_ABORTED].map(|c| c as i32).contains(&e.raw_os_error().unwrap_or(0)) => Ok(0),
                r => r,
            }
        }
    }

    impl std::io::Write for Io {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let len = buf.len().min(u32::MAX as usize) as u32;
            // SAFETY: buf outlives the write (run waits for it).
            self.run(|h, ov| unsafe { WriteFile(h, buf.as_ptr(), len, std::ptr::null_mut(), ov) })
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// The bridge's ends of a pipe it opened with FILE_FLAG_OVERLAPPED.
    pub fn ends(f: std::fs::File) -> (Io, Io) {
        let h = Arc::new(OwnedHandle::from(f));
        (Io(h.clone()), Io(h))
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    impl Pipe {
        /// One instance of the pipe, waiting for a client: only its owner (this user) may open it.
        pub fn serve(name: &str) -> std::io::Result<Pipe> {
            let mut sd = std::ptr::null_mut();
            // Protected, full access for the owner only.
            let sddl = wide("D:P(A;;GA;;;OW)");
            // SAFETY: sd receives a descriptor freed below.
            if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut sd, std::ptr::null_mut()) } == 0 {
                return Err(std::io::Error::last_os_error());
            }
            let sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
            let name = wide(name);
            // SAFETY: the name and attributes outlive the call.
            let h = unsafe { CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED, PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, PIPE_UNLIMITED_INSTANCES, 64 << 10, 64 << 10, 0, &sa) };
            unsafe { LocalFree(sd) };
            if h == INVALID_HANDLE_VALUE {
                return Err(std::io::Error::last_os_error());
            }
            // SAFETY: a pipe handle we own.
            let pipe = Pipe(Arc::new(unsafe { OwnedHandle::from_raw_handle(h) }));
            // SAFETY: the pipe's handle, alive while the wait lasts.
            match Io(pipe.0.clone()).run(|h, ov| unsafe { ConnectNamedPipe(h, ov) }) {
                // The client connected between the create and the connect.
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_CONNECTED as i32) => Ok(pipe),
                Err(e) => Err(e),
                Ok(_) => Ok(pipe),
            }
        }

        pub fn client_pid(&self) -> Option<u32> {
            let mut pid = 0u32;
            (unsafe { GetNamedPipeClientProcessId(self.0.as_raw_handle() as HANDLE, &mut pid) } != 0).then_some(pid)
        }

        /// Its reader, its writer, and what ends the connection when switched off: the read waiting
        /// is cancelled (the session ends) and the client disconnected.
        pub fn into_ends(self) -> (Io, Io, super::Close) {
            let closer = self.0.clone();
            let close: super::Close = Box::new(move || {
                let h = closer.as_raw_handle() as HANDLE;
                // SAFETY: the pipe's handle, kept alive by this closure.
                unsafe {
                    CancelIoEx(h, std::ptr::null());
                    DisconnectNamedPipe(h);
                }
            });
            (Io(self.0.clone()), Io(self.0), close)
        }
    }

    /// Whether the pipe's server (the app) runs as this user.
    pub fn server_is_us(f: &std::fs::File) -> bool {
        let mut pid = 0u32;
        (unsafe { GetNamedPipeServerProcessId(f.as_raw_handle() as HANDLE, &mut pid) } != 0) && crate::agents::peer::windows::same_user(pid)
    }
}

#[cfg(test)]
mod tests {
    // Security proofs: the socket is reached only through a folder of this user's own, and a
    // message too big to hold is refused without taking the server down.

    /// A folder another user could enter isn't used as it is: it's made this user's only first.
    #[cfg(unix)]
    #[test]
    fn socket_folder_is_this_users_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("reader-mcp-dir-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
        reader_scan::lock::private_dir(&dir).unwrap();
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        // A link planted where the folder goes is refused.
        let link = std::env::temp_dir().join(format!("reader-mcp-link-{}", std::process::id()));
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(reader_scan::lock::private_dir(&link).is_err());
        let _ = std::fs::remove_file(&link);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An oversized message is answered with an error, and the next one is served.
    #[test]
    fn oversized_input_is_bounded() {
        use reader_mcp::{Backend, Call, Info, Limits, Reply, Tool};
        struct Echo;
        impl Backend for Echo {
            fn info(&self) -> Info {
                Info { name: "t".into(), version: "1".into(), instructions: String::new() }
            }
            fn tools(&self) -> Vec<Tool> {
                Vec::new()
            }
            fn call(&self, _: &Call) -> Reply {
                Reply::text(String::new())
            }
        }
        let huge = format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"params\":{{\"x\":\"{}\"}}}}\n", "a".repeat(2 << 20));
        let input = format!("{huge}{}\n", serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "ping"}));
        let mut out = Vec::new();
        reader_mcp::serve(&Echo, reader_mcp::stdio::Lines::new(input.as_bytes(), &mut out), &Limits { max_message: 1 << 20, ..Limits::default() });
        let replies: Vec<serde_json::Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert_eq!(replies.len(), 2, "{replies:?}");
        assert_eq!(replies[0]["error"]["code"], -32600, "the oversized message: {}", replies[0]);
        assert_eq!(replies[1]["id"], 2, "the server went on");
    }

    /// Every request is answered and no notification is, both by the bridge before it reaches the
    /// app and by the app once it has: a client asking `resources/list` on connecting waited for
    /// its own timeout (#396).
    #[test]
    fn bridge_answers_every_request() {
        use super::Live;
        use reader_mcp::Backend;
        use serde_json::{Value, json};
        let input = [
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}}}),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "ping"}),
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}),
            json!({"jsonrpc": "2.0", "id": 4, "method": "resources/list"}),
            json!({"jsonrpc": "2.0", "id": "p", "method": "prompts/list"}),
            json!({"jsonrpc": "2.0", "id": 6, "method": "resources/templates/list"}),
            json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 2}}),
            json!({"jsonrpc": "2.0", "method": "no/such"}),
            json!({"jsonrpc": "2.0", "id": 7, "method": "no/such"}),
        ]
        .map(|m| format!("{m}\n"))
        .concat();
        let info = Live::local(0).info();
        let tools: Vec<Value> = super::tools().into_iter().map(|t| json!({"name": t.name, "description": t.description, "inputSchema": t.input_schema, "annotations": t.annotations})).collect();
        let want = [
            json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": "2025-06-18", "capabilities": {"tools": {"listChanged": false}}, "serverInfo": {"name": info.name, "version": info.version}, "instructions": info.instructions}}),
            json!({"jsonrpc": "2.0", "id": 2, "result": {}}),
            json!({"jsonrpc": "2.0", "id": 3, "result": {"tools": tools}}),
            json!({"jsonrpc": "2.0", "id": 4, "result": {"resources": []}}),
            json!({"jsonrpc": "2.0", "id": "p", "result": {"prompts": []}}),
            json!({"jsonrpc": "2.0", "id": 6, "error": {"code": -32601, "message": "method not found: resources/templates/list"}}),
            json!({"jsonrpc": "2.0", "id": 7, "error": {"code": -32601, "message": "method not found: no/such"}}),
        ];
        let replies = |out: &[u8]| -> Vec<Value> { std::str::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect() };

        // The bridge, before any call has made it reach the app.
        let out = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        assert_eq!(super::relay(input.as_bytes(), out.clone()), 0);
        assert_eq!(replies(&out.lock().unwrap()), want, "the bridge");

        // The app, which the bridge relays every message to once it has reached it.
        let mut out = Vec::new();
        reader_mcp::serve(&Live::local(1), reader_mcp::stdio::Lines::new(input.as_bytes(), &mut out), &reader_mcp::Limits::default());
        assert_eq!(replies(&out), want, "the app");
    }
}
