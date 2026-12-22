//! Output: schema-tagged JSON, rounding for deterministic numbers, errors with stable codes,
//! exit statuses and hints, and per-thread capture so `batch` and `mcp` can run commands
//! in-process.

use reader_core::{Error, ErrorKind, Rect};
use serde::Serialize;
use std::cell::RefCell;
use std::io::Write;
use std::process::ExitCode;

/// The binary's name (set in Cargo.toml, the one place it is spelled; see AGENTS.md).
pub const BIN: &str = env!("CARGO_BIN_NAME");

/// Bumped when a schema changes incompatibly: scripts and agents parse this output, so a change
/// that would break them is a new version.
pub const SCHEMA_VERSION: u32 = 1;

pub fn schema(name: &str) -> String {
    format!("reader.{name}/{SCHEMA_VERSION}")
}

/// Round to 1/100 point so output doesn't churn on float noise.
pub fn r2(v: f32) -> f32 {
    // + 0.0 turns -0.0 into 0.0.
    (v * 100.0).round() / 100.0 + 0.0
}

pub fn rect(r: &Rect) -> [f32; 4] {
    [r2(r.x0), r2(r.y0), r2(r.x1), r2(r.y1)]
}

pub fn quad(q: &reader_core::Quad) -> [[f32; 2]; 4] {
    q.points.map(|p| [r2(p.x), r2(p.y)])
}

/// What a command printed, when it runs inside `batch` or `mcp`.
#[derive(Default)]
pub struct Captured {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// The command printed more than this thread's limit ([`set_capture_limit`]) and was stopped.
    pub over_limit: bool,
}

thread_local! {
    static CAPTURE: RefCell<Option<Captured>> = const { RefCell::new(None) };
    static QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static LIMIT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The most this thread's captured commands may print (0: no limit); beyond it, printing fails.
pub fn set_capture_limit(bytes: usize) {
    LIMIT.with(|l| l.set(bytes));
}

/// Run `f` with this thread's output captured.
pub fn capture<R>(f: impl FnOnce() -> R) -> (R, Captured) {
    CAPTURE.with(|c| *c.borrow_mut() = Some(Captured::default()));
    let r = f();
    let got = CAPTURE.with(|c| c.borrow_mut().take()).unwrap_or_default();
    (r, got)
}

pub fn set_quiet(q: bool) {
    QUIET.with(|c| c.set(q));
}

pub fn quiet() -> bool {
    QUIET.with(|c| c.get())
}

/// Write to stdout (or this thread's capture).
pub fn emit(bytes: &[u8]) -> Result<(), Fail> {
    let limit = LIMIT.with(|l| l.get());
    let captured = CAPTURE.with(|c| {
        let mut c = c.borrow_mut();
        let c = c.as_mut()?;
        if limit > 0 && c.stdout.len() + bytes.len() > limit {
            c.over_limit = true;
            return Some(false);
        }
        c.stdout.extend_from_slice(bytes);
        Some(true)
    });
    match captured {
        Some(true) => return Ok(()),
        Some(false) => return Err(Fail::new("output_too_large", 6, format!("the result is over {} MiB", limit >> 20)).hint("ask for fewer pages, or write it to a file with -o")),
        None => {}
    }
    let mut out = std::io::stdout().lock();
    out.write_all(bytes).and_then(|_| out.flush()).map_err(Fail::write)
}

/// A line of human output.
pub fn line(s: impl AsRef<str>) -> Result<(), Fail> {
    let s = s.as_ref();
    let mut b = Vec::with_capacity(s.len() + 1);
    b.extend_from_slice(s.as_bytes());
    b.push(b'\n');
    emit(&b)
}

/// A note for people on stderr (dropped with `--quiet`).
pub fn note(s: impl AsRef<str>) {
    if quiet() {
        return;
    }
    err_line(s.as_ref());
}

fn err_line(s: &str) {
    let captured = CAPTURE.with(|c| {
        if let Some(c) = c.borrow_mut().as_mut() {
            c.stderr.extend_from_slice(s.as_bytes());
            c.stderr.push(b'\n');
            true
        } else {
            false
        }
    });
    if !captured {
        eprintln!("{s}");
    }
}

pub fn print_json<T: Serialize>(v: &T) -> Result<(), Fail> {
    let mut b = serde_json::to_vec(v).map_err(|e| Fail::io(e.to_string()))?;
    b.push(b'\n');
    emit(&b)
}

#[derive(Serialize)]
struct ErrorDoc<'a> {
    schema: String,
    error: ErrorBody<'a>,
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    code: &'a str,
    message: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<&'a str>,
}

/// A failed command: a stable `code`, a message, an exit status and, where one helps, a hint
/// saying what to do instead.
#[derive(Debug, Clone)]
pub struct Fail {
    pub code: &'static str,
    pub message: String,
    pub exit: u8,
    pub hint: Option<String>,
    pub file: Option<String>,
    /// Already reported (per-file errors in a many-file run); only the exit status is left.
    pub reported: bool,
}

impl Fail {
    pub fn new(code: &'static str, exit: u8, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), exit, hint: None, file: None, reported: false }
    }
    pub fn io(message: impl Into<String>) -> Self {
        Self::new("io", 3, message)
    }
    /// A failed write to stdout. A reader that went away (`| head`) is not an error.
    pub fn write(e: std::io::Error) -> Self {
        if e.kind() == std::io::ErrorKind::BrokenPipe { Self::new("broken_pipe", 0, "") } else { Self::io(e.to_string()) }
    }
    pub fn usage(message: impl Into<String>) -> Self {
        Self::new("invalid_argument", 2, message)
    }
    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new("unsupported", 6, message)
    }
    pub fn hint(mut self, h: impl Into<String>) -> Self {
        self.hint = Some(h.into());
        self
    }
    pub fn file(mut self, f: &str) -> Self {
        if self.file.is_none() {
            self.file = Some(f.to_string());
        }
        self
    }

    pub fn json(&self) -> serde_json::Value {
        serde_json::to_value(ErrorDoc {
            schema: schema("error"),
            error: ErrorBody { code: self.code, message: &self.message, hint: self.hint.as_deref(), file: self.file.as_deref() },
        })
        .unwrap_or_default()
    }

    /// Print the error (JSON on stderr with `--json`) and give the exit status.
    pub fn report(self, json: bool) -> ExitCode {
        ExitCode::from(self.report_code(json))
    }

    pub fn report_code(&self, json: bool) -> u8 {
        if self.code == "broken_pipe" {
            return 0;
        }
        if !self.reported {
            if json {
                err_line(&self.json().to_string());
            } else {
                let file = self.file.as_deref().map(|f| format!("{f}: ")).unwrap_or_default();
                err_line(&format!("error[{}]: {file}{}", self.code, self.message));
                if let Some(h) = &self.hint {
                    err_line(&format!("  hint: {h}"));
                }
            }
        }
        self.exit
    }
}

impl From<Error> for Fail {
    fn from(e: Error) -> Self {
        let exit = match e.kind {
            ErrorKind::InvalidArgument | ErrorKind::PageOutOfRange => 2,
            ErrorKind::Io | ErrorKind::Changed => 3,
            ErrorKind::InvalidPdf | ErrorKind::Truncated => 4,
            ErrorKind::Encrypted => 5,
            ErrorKind::Render | ErrorKind::IncompleteRender | ErrorKind::Unsupported | ErrorKind::Cancelled | ErrorKind::Limit => 6,
        };
        let hint = match e.kind {
            ErrorKind::Encrypted => Some("give its password with --password-file PATH or --password-stdin".to_string()),
            ErrorKind::PageOutOfRange => Some(format!("page numbers are 1-based; `{BIN} info FILE --no-analysis --json` gives page_count")),
            ErrorKind::InvalidPdf => Some(format!("the file may be truncated or not a PDF; `{BIN} info` reports what can be read")),
            _ => None,
        };
        Fail { code: e.code(), message: e.message, exit, hint, file: None, reported: false }
    }
}

/// Collects per-file failures in a many-file run: each is reported as it happens, and the run
/// exits with the first one's status.
/// A failure in the log, with the command line that met it (passwords left out).
pub fn log_failure(f: &Fail) {
    if f.reported || f.code == "broken_pipe" {
        return;
    }
    let file = f.file.as_deref().map(|f| format!("{f}: ")).unwrap_or_default();
    tracing::warn!("{}: error[{}]: {file}{}", command_line(std::env::args_os().map(|a| a.to_string_lossy().into_owned())), f.code, f.message);
}

/// Timestamp services can carry credentials in the URL path or query.
fn command_line(args: impl Iterator<Item = String>) -> String {
    let mut out = Vec::new();
    let mut secret = false;
    for a in args {
        let flag = a.starts_with('-') && a.contains("password") || matches!(a.split('=').next(), Some("--timestamp" | "--tsa"));
        out.push(match a.split_once('=') {
            Some((k, _)) if flag => format!("{k}=…"),
            _ if secret => "…".to_string(),
            _ => a,
        });
        secret = flag && !out.last().is_some_and(|l| l.contains('='));
    }
    out.join(" ")
}

#[derive(Default)]
pub struct Failures {
    first: Option<u8>,
}

impl Failures {
    pub fn add(&mut self, f: Fail, json: bool) {
        log_failure(&f);
        let code = f.report_code(json);
        if code != 0 && self.first.is_none() {
            self.first = Some(code);
        }
    }
    pub fn finish(self) -> Result<(), Fail> {
        match self.first {
            None => Ok(()),
            Some(exit) => Err(Fail { reported: true, ..Fail::new("failed", exit, "") }),
        }
    }
}

pub use reader_ops::par_map;

/// Run `f` over `items` on `threads` workers and hand each result to `sink` in input order as
/// soon as it and everything before it are done (streaming output for long runs).
pub fn par_stream<T: Sync, R: Send>(items: &[T], threads: usize, f: impl Fn(&T) -> R + Sync, mut sink: impl FnMut(usize, R) -> bool) {
    let n = if threads == 0 { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4) } else { threads };
    let n = n.min(items.len()).max(1);
    if n == 1 {
        for (i, it) in items.iter().enumerate() {
            if !sink(i, f(it)) {
                return;
            }
        }
        return;
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let stop = std::sync::atomic::AtomicBool::new(false);
    let (tx, rx) = std::sync::mpsc::channel::<(usize, R)>();
    std::thread::scope(|s| {
        for _ in 0..n {
            let tx = tx.clone();
            let (next, stop, f) = (&next, &stop, &f);
            s.spawn(move || {
                loop {
                    if stop.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= items.len() {
                        break;
                    }
                    if tx.send((i, f(&items[i]))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        let mut pending = std::collections::BTreeMap::new();
        let mut want = 0;
        for (i, r) in rx {
            pending.insert(i, r);
            while let Some(r) = pending.remove(&want) {
                if !sink(want, r) {
                    stop.store(true, std::sync::atomic::Ordering::Relaxed);
                    return;
                }
                want += 1;
            }
        }
    });
}

/// Base64 (standard alphabet, padded), for binary output inside JSON.
pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn passwords_stay_out_of_the_log() {
        let args = ["cli", "decrypt", "x.pdf", "--password", "hunter2", "--owner-password=s3cret", "-o", "y.pdf"].map(String::from);
        assert_eq!(super::command_line(args.into_iter()), "cli decrypt x.pdf --password … --owner-password=… -o y.pdf");
        let args = ["cli", "sign", "--timestamp", "https://example.org/?token=secret", "--timestamp=https://user:secret@example.org"].map(String::from);
        assert_eq!(super::command_line(args.into_iter()), "cli sign --timestamp … --timestamp=…");
    }
}
