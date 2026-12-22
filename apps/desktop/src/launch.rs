//! Launch timing: every step from the process's start to the first page on screen, in µs.
//!
//! Rune records its own steps (`rune::marks`: the event loop, the window, the GPU, the first
//! frame); the app adds its own (`app.*`, `doc.*`, `page.first.*`). When the frame that first
//! shows page pixels is presented, and `READER_LAUNCH_TRACE` names a file, one JSON line with all
//! marks is appended to it; `READER_LAUNCH_EXIT=1` then exits (a timed launch is over).

use crate::brand;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

/// When `main` began, and how long the process had run by then.
static BOOT: OnceLock<(rune::time::Instant, Duration)> = OnceLock::new();
/// The sequence number of the first drawn frame after page pixels were committed.
static PAGE_FRAME: AtomicU64 = AtomicU64::new(u64::MAX);
static WAITING: AtomicBool = AtomicBool::new(false);
/// A frame has been drawn: what may wait for the window to be up (`first_frame`) can go.
static FRAME: AtomicBool = AtomicBool::new(false);
static DONE: AtomicBool = AtomicBool::new(false);
/// The first page is on screen (or there is none to wait for): deferred work may start.
static SHOWN: (std::sync::Mutex<bool>, std::sync::Condvar) = (std::sync::Mutex::new(false), std::sync::Condvar::new());

pub fn page_shown() -> bool {
    *SHOWN.0.lock().unwrap()
}

/// Let deferred work go: the first page is on screen, or the launch has nothing to show.
pub fn release() {
    let mut s = SHOWN.0.lock().unwrap();
    if !*s {
        *s = true;
        SHOWN.1.notify_all();
        drop(s);
        mark("app.deferred.released");
    }
}

/// Block a worker until the first page is on screen (at most two seconds).
pub fn wait_page_shown() {
    // Without threads the open runs between frames on the UI's own thread: nothing to wait for.
    if cfg!(not(feature = "threads")) {
        return;
    }
    let s = SHOWN.0.lock().unwrap();
    let _ = SHOWN.1.wait_timeout_while(s, Duration::from_secs(2), |shown| !*shown);
}

pub fn start() {
    let age = process_age();
    BOOT.get_or_init(|| (rune::time::now(), age));
    rune::marks::mark("main.entered");
}

/// How long the process had run when `main` began.
fn process_age() -> Duration {
    rune::process_age().unwrap_or_default()
}

/// Milliseconds since the process started, on the same clock as the marks.
pub fn age_ms() -> f64 {
    micros(rune::time::now()) as f64 / 1000.0
}

pub fn mark(name: &'static str) {
    rune::marks::mark(name);
}

fn micros(at: rune::time::Instant) -> u128 {
    let Some(&(main_at, age)) = BOOT.get() else { return 0 };
    (age + at.saturating_duration_since(main_at)).as_micros()
}

/// The first page's pixels are in the view: the next drawn frame shows them.
pub fn page_committed() {
    if !WAITING.swap(true, Ordering::AcqRel) {
        mark("page.first.committed");
    }
}

/// The window's first frame has been drawn (DESIGN.md: slow work starts after it).
pub fn first_frame() -> bool {
    FRAME.load(Ordering::Acquire)
}

pub fn on_encoded(f: &rune::FrameEncoded) {
    if f.outcome() == rune::FrameOutcome::Drawn {
        FRAME.store(true, Ordering::Release);
    }
    if WAITING.load(Ordering::Acquire) && f.outcome() == rune::FrameOutcome::Drawn && PAGE_FRAME.load(Ordering::Acquire) == u64::MAX {
        PAGE_FRAME.store(f.seq(), Ordering::Release);
        mark("page.first.encoded");
        // Rune reports presentation only on macOS (`App::on_frame_presented`); elsewhere the
        // encoded frame is the last step the app sees.
        #[cfg(not(target_os = "macos"))]
        finish(None);
    }
}

pub fn on_presented(p: &rune::FramePresented) {
    if p.seq() != PAGE_FRAME.load(Ordering::Acquire) {
        return;
    }
    mark("page.first.presented.callback");
    finish(p.presented_at().map(micros));
}

fn finish(shown: Option<u128>) {
    if DONE.swap(true, Ordering::AcqRel) {
        return;
    }
    release();
    report(shown);
}

#[cfg(target_os = "linux")]
fn loadavg() -> String {
    std::fs::read_to_string("/proc/loadavg").map(|s| s.split_whitespace().take(3).collect::<Vec<_>>().join(" ")).unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn loadavg() -> String {
    std::process::Command::new("sysctl").args(["-n", "vm.loadavg"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// Windows has no `sysctl`, and the field isn't worth a process spawn.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn loadavg() -> String {
    String::new()
}

fn report(shown: Option<u128>) {
    let Some(path) = std::env::var_os(brand::env_var("LAUNCH_TRACE")) else { return };
    let marks = rune::marks::marks();
    let mut parts: Vec<String> = marks.iter().map(|(n, at)| format!("\"{n}\":{}", micros(*at))).collect();
    if let Some(us) = shown {
        parts.push(format!("\"page.first.presented\":{us}"));
    }
    let load = loadavg();
    let label = std::env::var(brand::env_var("LAUNCH_LABEL")).unwrap_or_default();
    let line = format!("{{\"file\":\"{}\",\"label\":\"{label}\",\"loadavg\":\"{}\",\"marks\":{{{}}}}}\n", std::env::args_os().nth(1).map(|a| a.to_string_lossy().into_owned()).unwrap_or_default(), load, parts.join(","));
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
    if std::env::var_os(brand::env_var("LAUNCH_EXIT")).is_some() {
        // Rune's GPU warm-up drains first: exit handlers unloaded NVIDIA's Vulkan driver under
        // its thread on Linux (a crash in vkCreateDevice, 8 launches of 10).
        rune::shutdown_gpu();
        std::process::exit(0);
    }
}
