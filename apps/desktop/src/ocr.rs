//! Text in scans and images, recognised in the background so it can be selected, copied and
//! searched like the PDF's own text. Visible pages go first, then their neighbours; a page
//! that scrolls away is cancelled. What to recognise and how the words join the page's text is
//! decided in reader-core (`Document::ocr_regions`, `Document::recognize`).
//!
//! Two workers recognise at once (Vision runs two pages in about the time of one; more don't
//! help). Every page asked for ends in exactly one of: recognised (from the recogniser or the
//! on-disk cache), nothing to recognise, or failed after one retry (logged, and shown); a page
//! cancelled because it scrolled away is asked for again when it comes back.

use crate::app::App;
use reader_core::{CancelToken, Document, OcrCache, OcrEngine, OcrParams};
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};

type Key = (u64, usize);

/// "No recogniser" has been logged this launch.
static UNAVAILABLE_LOGGED: AtomicBool = AtomicBool::new(false);

/// Bumped when the recogniser's models change, so pages that found none try again.
static ENGINE_GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Queued,
    Running,
    /// Recognised; how many words it added.
    Done(usize),
    /// Nothing to recognise (a text page).
    Nothing,
    /// No recogniser on this machine (no models): nothing is said, as for a text page. The person
    /// didn't ask, and Settings' Text recognition says how to get one.
    Unavailable,
    Failed,
}

enum Event {
    Started(Key),
    Finished(Key, usize, f32),
    Nothing(Key),
    /// With the models' generation (`ENGINE_GEN`) the recogniser was looked for in.
    Unavailable(Key, String, u64),
    Failed(Key, String),
    Cancelled(Key),
}

#[derive(Default)]
struct Shared {
    queue: VecDeque<(Document, usize)>,
    wanted: HashSet<Key>,
    /// Each with its job's number: a page can be read by two workers at once (asked for while
    /// automatic recognition reads it).
    running: Vec<(Key, u64, CancelToken)>,
    jobs: u64,
    /// Pages the person asked to recognise whole (`recognize_page`), whatever text they have,
    /// until they're done.
    forced: HashSet<Key>,
}

/// Pages recognised at once. Two, though they cost memory: with Vision a second worker reads
/// Codex Gigas's first three pages ~0.3 s sooner and leaves ~100 MB more behind for good (M4:
/// 834-870 against 744 MB on CPU tiles; ending idle workers or trimming the heap didn't return
/// it). Speed wins (the owner, 2026-11-28).
const WORKERS: usize = 2;

pub struct Ocr {
    state: HashMap<Key, State>,
    shared: Arc<(Mutex<Shared>, Condvar)>,
    events: Receiver<Event>,
    /// Pages started while Vision prepares its models (this binary's first run, `vision_marker`)
    /// and not finished yet. Vision prepares in stages, so the pill says "Preparing" until the
    /// last of them is done, not just the first.
    preparing: Arc<AtomicUsize>,
    engine: Arc<Mutex<Option<Result<OcrEngine, String>>>>,
    dir: Option<PathBuf>,
    /// A page has been sent to the recogniser this launch (the warm-up then has nothing to do).
    job_started: Arc<AtomicBool>,
    warm_up_asked: bool,
    /// The `ENGINE_GEN` the state was last reconciled with.
    seen_engine_gen: u64,
}

impl Default for Ocr {
    fn default() -> Self {
        let shared: Arc<(Mutex<Shared>, Condvar)> = Arc::default();
        let (tx, events) = channel();
        // One engine for both workers (built on first use), and the cache in the app's cache folder.
        let engine: Arc<Mutex<Option<Result<OcrEngine, String>>>> = Arc::default();
        #[cfg(any(windows, target_os = "linux"))]
        crate::ocr_models::set_engine(engine.clone());
        let dir = crate::app::app_dirs().map(|d| d.cache().join("ocr"));
        let cache = dir.clone().map(|d| OcrCache::new(d, OcrCache::DEFAULT_MAX_BYTES));
        let preparing = Arc::new(AtomicUsize::new(0));
        let job_started = Arc::new(AtomicBool::new(false));
        for i in 0..WORKERS {
            let (s, tx, engine, cache, dir, preparing, started) = (shared.clone(), tx.clone(), engine.clone(), cache.clone(), dir.clone(), preparing.clone(), job_started.clone());
            std::thread::Builder::new().name(format!("ocr-{i}")).spawn(move || {
                reader_core::memtag::set(reader_core::memtag::Tag::Ocr);
                worker(s, tx, engine, cache, dir, preparing, started)
            }).expect("spawn OCR worker");
        }
        Self { state: HashMap::new(), shared, events, preparing, engine, dir, job_started, warm_up_asked: false, seen_engine_gen: ENGINE_GEN.load(Ordering::Acquire) }
    }
}

impl Ocr {
    pub fn state(&self, doc: u64, page: usize) -> Option<State> {
        self.state.get(&(doc, page)).copied()
    }

    /// Recognition waits on Vision preparing its models (this binary's first run), not a hang.
    pub fn preparing(&self) -> bool {
        self.preparing.load(Ordering::Relaxed) > 0
    }

    /// Document `old` gave way to `new` (an edit's preview): pages `(old, new)` keep what was
    /// recognised on them (`Document::set_ocr` moved the words); the rest are recognised again.
    pub fn carry(&mut self, old: u64, new: u64, pages: &[(usize, usize)]) {
        let to: HashMap<usize, Vec<usize>> = pages.iter().fold(HashMap::new(), |mut m, &(a, b)| {
            m.entry(a).or_default().push(b);
            m
        });
        let moved: Vec<(Key, State)> = self.state.extract_if(|k, _| k.0 == old).collect();
        for ((_, p), st) in moved {
            if matches!(st, State::Done(_) | State::Nothing) {
                for &q in to.get(&p).into_iter().flatten() {
                    self.state.insert((new, q), st);
                }
            }
        }
    }

    /// Work queued or running (headless snapshots wait for it).
    /// Its document closed: its queued pages go, its running ones stop, and its pages are
    /// forgotten. (Only the view on screen cancelled work, so a closed tab's recognition kept
    /// running and starting pages: PP-OCR, 1.8 GB, on the Codex Gigas after its tab closed.)
    pub fn forget(&mut self, doc: u64) {
        let mut sh = self.shared.0.lock().unwrap();
        sh.queue.retain(|(d, _)| d.id() != doc);
        sh.wanted.retain(|k| k.0 != doc);
        sh.forced.retain(|k| k.0 != doc);
        for (k, _, c) in &sh.running {
            if k.0 == doc {
                c.cancel();
            }
        }
        drop(sh);
        self.state.retain(|k, _| k.0 != doc);
    }

    pub fn busy(&self) -> bool {
        let s = self.shared.0.lock().unwrap();
        !s.queue.is_empty() || !s.running.is_empty()
    }
}

/// What an export uses to recognise its scanned pages: the workers' engine and cache.
#[derive(Clone)]
pub struct Recognizer {
    engine: Arc<Mutex<Option<Result<OcrEngine, String>>>>,
    cache: Option<OcrCache>,
}

impl Recognizer {
    /// Recognise `page` (from the cache when it has it); the words join the page's text.
    pub fn recognize(&self, doc: &Document, page: usize, cancel: &CancelToken) {
        if let Ok(engine) = shared_engine(&self.engine) {
            let _ = doc.recognize_cached(page, &engine, OcrParams::default(), self.cache.as_ref(), cancel);
        }
    }
}

impl Ocr {
    pub fn recognizer(&self) -> Recognizer {
        Recognizer { engine: self.engine.clone(), cache: self.dir.clone().map(|d| OcrCache::new(d, OcrCache::DEFAULT_MAX_BYTES)) }
    }
}

/// The recogniser both workers and the warm-up use, built on first use. A failure isn't kept:
/// the models may arrive later, and the next call then succeeds.
fn shared_engine(engine: &Mutex<Option<Result<OcrEngine, String>>>) -> Result<OcrEngine, String> {
    let mut slot = engine.lock().unwrap();
    if let Some(Ok(e)) = slot.as_ref() {
        return Ok(e.clone());
    }
    match OcrEngine::platform_default(models_dir().as_deref(), Vec::new(), false).map_err(|e| e.to_string()) {
        Ok(e) => {
            *slot = Some(Ok(e.clone()));
            Ok(e)
        }
        Err(err) => {
            *slot = None;
            Err(err)
        }
    }
}

impl Ocr {
    /// Prepare Vision in the background so the first scan doesn't wait for it (macOS only).
    /// Called on every update once the first frame is up; acts once per launch. About 30 s
    /// later, on a utility-QoS thread, it
    /// recognises a tiny built-in page, but only when this binary and OS haven't prepared
    /// Vision yet (`vision_marker`), no page has been sent to the recogniser this launch (that
    /// prepares it anyway), and Low Power Mode is off. Not in headless or scripted runs. The marker is written after a recognition that read the page: quitting halfway
    /// leaves none, and the next launch tries again. It doesn't touch the pill: a scan opened
    /// meanwhile shows "Preparing…" from its own job.
    pub fn warm_up(&mut self, headless: bool) {
        if std::mem::replace(&mut self.warm_up_asked, true) {
            return;
        }
        let scripted = std::env::args_os().any(|a| matches!(a.to_str(), Some("--script" | "--window-script" | "--snap")));
        if !cfg!(target_os = "macos") || headless || scripted {
            return;
        }
        let Some(dir) = self.dir.clone() else { return };
        let (engine, started) = (self.engine.clone(), self.job_started.clone());
        let delay = 30.0f32;
        let _ = std::thread::Builder::new().name("ocr-warmup".into()).spawn(move || {
            reader_core::memtag::set(reader_core::memtag::Tag::Ocr);
            warm_up(&dir, &engine, &started, delay)
        });
    }
}

/// The page the warm-up recognises: two lines of Helvetica, 3 x 0.7 inch.
#[cfg(target_os = "macos")]
static WARM_UP_PAGE: &[u8] = include_bytes!("../assets/ocr-warmup.pdf");

#[cfg(not(target_os = "macos"))]
fn warm_up(_: &Path, _: &Mutex<Option<Result<OcrEngine, String>>>, _: &AtomicBool, _: f32) {}

#[cfg(target_os = "macos")]
fn warm_up(dir: &Path, engine: &Mutex<Option<Result<OcrEngine, String>>>, started: &AtomicBool, delay: f32) {
    let trace = std::env::var_os(crate::brand::env_var("TRACE")).is_some();
    let skip = |why: &str| {
        if trace {
            eprintln!("trace: {:>7.1} ms OCR warm-up skipped: {why}", crate::app::process_ms());
        }
    };
    // SAFETY: sets this thread's own QoS class; no pointers.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_UTILITY, 0);
    }
    std::thread::sleep(std::time::Duration::from_secs_f32(delay.max(0.0)));
    if started.load(Ordering::Relaxed) {
        return skip("a page was recognised already");
    }
    if objc2_foundation::NSProcessInfo::processInfo().isLowPowerModeEnabled() {
        return skip("Low Power Mode");
    }
    let Ok(engine) = shared_engine(engine) else { return skip("no engine") };
    let Some(marker) = vision_marker(dir, &engine) else { return skip("not Vision") };
    if marker.exists() {
        return skip("Vision is prepared for this binary and OS");
    }
    let t0 = rune::time::now();
    if trace {
        eprintln!("trace: {:>7.1} ms OCR warm-up: preparing Vision", crate::app::process_ms());
    }
    let read = Document::from_bytes(WARM_UP_PAGE.to_vec(), None)
        .and_then(|doc| doc.recognize(0, &engine, OcrParams { force: true, dpi: 144.0 }, &CancelToken::new()))
        .map(|o| o.word_count());
    match read {
        Ok(words) if words > 0 => {
            // In the OCR cache's folder: this user's only (reader_core::private).
            let _ = reader_core::private::dir(dir).and_then(|_| reader_core::private::write(&marker, b""));
            if trace {
                eprintln!("trace: {:>7.1} ms OCR warm-up done in {:.0} ms ({words} words)", crate::app::process_ms(), t0.elapsed().as_secs_f32() * 1e3);
            }
        }
        // Vision on macOS 27 can return nothing from the first request: no marker, next launch retries.
        Ok(_) => skip("Vision read nothing; tries again next launch"),
        Err(e) => skip(&format!("{e}")),
    }
}

/// Vision prepares its models on an app binary's first recognition: 25-54 s, again for the same
/// bytes at another path, and after an OS update. This marker says it's done for this
/// executable (path, size, modification time) and engine (its fingerprint, the OCR cache key's,
/// which carries the OS version). `None` off Vision, where there's nothing to prepare.
fn vision_marker(dir: &Path, engine: &OcrEngine) -> Option<PathBuf> {
    use reader_core::ocr::Recognizer;
    use std::hash::{Hash, Hasher};
    let id = engine.cache_id().filter(|id| id.contains("vision:"))?;
    let exe = std::env::current_exe().ok()?;
    let meta = std::fs::metadata(&exe).ok()?;
    let mtime = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (exe, meta.len(), mtime, id).hash(&mut h);
    Some(dir.join(format!("vision-ready-{:016x}", h.finish())))
}

#[allow(clippy::too_many_arguments)]
fn worker(
    shared: Arc<(Mutex<Shared>, Condvar)>,
    tx: Sender<Event>,
    engine: Arc<Mutex<Option<Result<OcrEngine, String>>>>,
    cache: Option<OcrCache>,
    dir: Option<PathBuf>,
    preparing: Arc<AtomicUsize>,
    job_started: Arc<AtomicBool>,
) {
    let mut recognised = false;
    let trace = std::env::var_os(crate::brand::env_var("TRACE")).is_some();
    loop {
        let (doc, page, force, job, cancel) = {
            let (lock, cv) = &*shared;
            let mut s = lock.lock().unwrap();
            loop {
                if let Some((doc, page)) = s.queue.pop_front() {
                    if s.wanted.contains(&(doc.id(), page)) {
                        let cancel = CancelToken::new();
                        s.jobs += 1;
                        let job = s.jobs;
                        s.running.push(((doc.id(), page), job, cancel.clone()));
                        let force = s.forced.contains(&(doc.id(), page));
                        break (doc, page, force, job, cancel);
                    }
                    let _ = tx.send(Event::Cancelled((doc.id(), page)));
                    continue;
                }
                if std::mem::take(&mut recognised) && s.running.is_empty() {
                    drop(s);
                    trim_heap();
                    s = lock.lock().unwrap();
                    continue;
                }
                // Idle: let go of closed documents' render caches, now and every second. Each
                // worker has its own (thread-local, each holding the parsed documents).
                drop(s);
                reader_core::trim_thread_caches();
                s = lock.lock().unwrap();
                if !s.queue.is_empty() {
                    continue;
                }
                s = cv.wait_timeout(s, std::time::Duration::from_secs(1)).unwrap().0;
            }
        };
        let key = (doc.id(), page);
        // Asked for, the whole page is recognised whatever text it has (`OcrParams::force`).
        let params = OcrParams { force, ..OcrParams::default() };
        let event = match if force { Ok(true) } else { doc.ocr_regions(page).map(|r| !r.is_empty()) } {
            Ok(false) => Event::Nothing(key),
            Ok(true) => {
                // Windows and Linux: PP-OCR's models come with the first scan that needs them.
                #[cfg(any(windows, target_os = "linux"))]
                crate::ocr_models::needed();
                // Without a recogniser the page isn't started (no "Recognising…" pill).
                let generation = ENGINE_GEN.load(Ordering::Acquire);
                match shared_engine(&engine) {
                    Err(e) => Event::Unavailable(key, e, generation),
                    Ok(engine) => {
                        recognised = true;
                        job_started.store(true, Ordering::Relaxed);
                        let _ = tx.send(Event::Started(key));
                        let marker = dir.as_deref().and_then(|d| vision_marker(d, &engine)).filter(|m| !m.exists());
                        // Started during preparation: Vision isn't prepared yet, or another page
                        // that started before it was is still waiting.
                        let in_preparation = marker.is_some() || preparing.load(Ordering::Relaxed) > 0;
                        if in_preparation && preparing.fetch_add(1, Ordering::Relaxed) == 0 && trace {
                            eprintln!("trace: {:>7.1} ms OCR: Vision prepares its models (this binary's first run)", crate::app::process_ms());
                        }
                        // One retry: a recogniser can fail once (the Neural Engine busy, memory
                        // pressure) and work the next time.
                        let mut result = doc.recognize_cached(page, &engine, params, cache.as_ref(), &cancel);
                        if matches!(&result, Err(e) if e.kind != reader_core::ErrorKind::Cancelled) && !cancel.is_cancelled() {
                            result = doc.recognize_cached(page, &engine, params, cache.as_ref(), &cancel);
                        }
                        if let (Some(m), Ok(_)) = (&marker, &result) {
                            let _ = reader_core::private::dir(m.parent().unwrap_or(Path::new("."))).and_then(|_| reader_core::private::write(m, b""));
                        }
                        if in_preparation && preparing.fetch_sub(1, Ordering::Relaxed) == 1 && trace {
                            eprintln!("trace: {:>7.1} ms OCR: Vision ready", crate::app::process_ms());
                        }
                        match result {
                            Ok(o) => Event::Finished(key, o.word_count(), o.ms),
                            Err(e) if e.kind == reader_core::ErrorKind::Cancelled => Event::Cancelled(key),
                            Err(e) if e.kind == reader_core::ErrorKind::Unsupported => Event::Unavailable(key, e.to_string(), generation),
                            Err(e) => Event::Failed(key, e.to_string()),
                        }
                    }
                }
            }
            Err(e) => Event::Failed(key, e.to_string()),
        };
        {
            let mut s = shared.0.lock().unwrap();
            s.running.retain(|(_, j, _)| *j != job);
            // Asked for once: read, it isn't forced again. Cancelled (scrolled away) or without a
            // recogniser, it is when it comes back or the models do.
            if force && !matches!(event, Event::Cancelled(_) | Event::Unavailable(..)) {
                s.forced.remove(&key);
            }
        }
        match &event {
            // Cold path, always logged: the page shows as not recognised.
            Event::Failed(_, msg) => tracing::error!("OCR: page {} not recognised: {msg}", page + 1),
            // Once a launch: every scanned page would say the same.
            Event::Unavailable(_, msg, _) if !UNAVAILABLE_LOGGED.swap(true, Ordering::Relaxed) => tracing::info!("OCR: no recogniser here, scans keep no text: {msg}"),
            Event::Cancelled(_) if trace => eprintln!("trace: {:>7.1} ms OCR page {} cancelled", crate::app::process_ms(), page + 1),
            _ => {}
        }
        let _ = tx.send(event);
        if let Some(w) = WAKER.lock().unwrap().as_ref() {
            w();
        }
    }
}

/// Give memory the allocator has freed back to the system. Recognising a page frees hundreds of
/// MB of buffers on the recogniser's threads, which glibc keeps in per-thread arenas (Linux, at
/// rest: the arXiv paper 542 -> 447 MB, a scan 455 -> 354 MB); macOS's malloc keeps freed regions
/// too (closing ten heavy tabs left 305 MB of them), and Windows' process heap, which Rust's
/// allocator uses, keeps its free blocks committed.
pub(crate) fn trim_heap() {
    #[cfg(windows)]
    // SAFETY: HeapCompact only coalesces and decommits the heap's free blocks.
    #[allow(unsafe_code)]
    unsafe {
        use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};
        HeapCompact(GetProcessHeap(), 0);
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: malloc_trim only returns free memory to the system and takes no pointers.
    unsafe {
        libc::malloc_trim(0);
    }
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut libc::c_void, goal: usize) -> usize;
        }
        // SAFETY: a null zone means every zone; goal 0 releases all it can. Only free pages go.
        unsafe {
            malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
        }
    }
}

/// Where PP-OCR models shipped with the app would be: beside it (where the app fetches them on
/// Windows, `ocr_models`), inside the macOS bundle (`Contents/Resources/ocr-models`) or a Linux
/// package (`<prefix>/share/<BUNDLE_ID>/ocr-models`, next to `<prefix>/bin`).
pub(crate) fn bundled_dirs() -> Vec<PathBuf> {
    let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) else { return Vec::new() };
    let mut out = vec![dir.join("ocr-models")];
    if let Some(root) = dir.parent() {
        out.extend([root.join("Resources/ocr-models"), root.join("share").join(crate::brand::BUNDLE_ID).join("ocr-models")]);
    }
    out
}

/// The models the recogniser loads. On Windows and Linux the first folder that holds all of them
/// (`ocr_models::found`: bundled, else reader-ocr's own, where Linux fetches them), so a bundle
/// folder left empty or half-filled never hides a download; elsewhere a bundle's folder.
/// `None`: reader-ocr looks in `$READER_OCR_MODELS` or `~/.cache/reader-ocr/models`. On macOS
/// Apple Vision needs no models.
fn models_dir() -> Option<PathBuf> {
    #[cfg(any(windows, target_os = "linux"))]
    return crate::ocr_models::found();
    #[cfg(not(any(windows, target_os = "linux")))]
    bundled_dirs().into_iter().find(|d| d.is_dir())
}

static WAKER: Mutex<Option<rune::Waker>> = Mutex::new(None);

pub fn set_waker(w: rune::Waker) {
    *WAKER.lock().unwrap() = Some(w);
}

/// Ask for a frame (from a worker: news to show).
pub fn wake() {
    if let Some(w) = WAKER.lock().unwrap().as_ref() {
        w();
    }
}

/// The models changed since the pages in view were last asked for (`visible` catches up).
pub fn models_changed(s: &App) -> bool {
    s.ocr.seen_engine_gen != ENGINE_GEN.load(Ordering::Acquire)
}

/// The recogniser's models arrived or changed: pages that found none try again.
pub fn notify_models_changed() {
    ENGINE_GEN.fetch_add(1, Ordering::Release);
    wake();
}

/// Ask for the pages on screen (first) and a couple either side; cancel what scrolled away.
pub fn visible(s: &mut App, doc: &Document, vis: std::ops::Range<usize>) {
    if vis.is_empty() {
        return;
    }
    // The models arrived: pages that found no recogniser are asked for again.
    let generation = ENGINE_GEN.load(Ordering::Acquire);
    if s.ocr.seen_engine_gen != generation {
        s.ocr.seen_engine_gen = generation;
        s.ocr.state.retain(|_, st| !matches!(st, State::Unavailable | State::Failed));
    }
    let id = doc.id();
    let n = doc.page_count();
    let near: Vec<usize> = (vis.start.saturating_sub(2)..(vis.end + 2).min(n)).filter(|p| !vis.contains(p)).collect();
    let (lock, cv) = &*s.ocr.shared;
    let mut sh = lock.lock().unwrap();
    sh.wanted = vis.clone().chain(near.iter().copied()).map(|p| (id, p)).collect();
    for (k, _, c) in &sh.running {
        if !sh.wanted.contains(k) {
            c.cancel();
        }
    }
    let mut added = false;
    // A page already analysed and known to need no OCR (it has a text layer) isn't queued, unless
    // the person asked for it.
    let forced = sh.forced.clone();
    let needs = |p: usize| forced.contains(&(id, p)) || doc.ocr_regions_known(p).is_none_or(|r| !r.is_empty());
    for p in vis.clone().rev() {
        if let Entry::Vacant(e) = s.ocr.state.entry((id, p)) {
            if !needs(p) {
                e.insert(State::Nothing);
                continue;
            }
            sh.queue.push_front((doc.clone(), p));
            e.insert(State::Queued);
            added = true;
        }
    }
    for p in near {
        if let Entry::Vacant(e) = s.ocr.state.entry((id, p)) {
            if !needs(p) {
                e.insert(State::Nothing);
                continue;
            }
            sh.queue.push_back((doc.clone(), p));
            e.insert(State::Queued);
            added = true;
        }
    }
    if added {
        // The OCR cache's key needs the file's hash: worked out beside the first pages, not
        // before them.
        doc.hash_file_in_background();
        cv.notify_all();
    }
}

/// Apply finished work. Returns the documents whose text changed, so the view redraws and a
/// running search can include the new words.
pub fn finished(s: &mut App) -> Vec<(u64, usize)> {
    let mut changed = Vec::new();
    while let Ok(e) = s.ocr.events.try_recv() {
        match e {
            Event::Started(k) => {
                s.ocr.state.insert(k, State::Running);
                changed.push(k);
            }
            Event::Finished(k, words, ms) => {
                if s.trace {
                    eprintln!("trace: {:>7.1} ms OCR page {} done: {words} words in {ms:.0} ms", crate::app::process_ms(), k.1 + 1);
                }
                s.ocr.state.insert(k, State::Done(words));
                changed.push(k);
            }
            Event::Nothing(k) => {
                s.ocr.state.insert(k, State::Nothing);
            }
            // Looked for before the models arrived: asked for again, as `visible` does.
            Event::Unavailable(k, _, generation) if generation != ENGINE_GEN.load(Ordering::Acquire) => {
                s.ocr.state.remove(&k);
                changed.push(k);
            }
            Event::Unavailable(k, _, _) => {
                s.ocr.state.insert(k, State::Unavailable);
                changed.push(k);
            }
            Event::Failed(k, msg) => {
                tracing::warn!("OCR failed on page {} of document {}: {msg}", k.1 + 1, k.0);
                s.ocr.state.insert(k, State::Failed);
                changed.push(k);
            }
            Event::Cancelled(k) => {
                // Asked for again when it comes back on screen.
                s.ocr.state.remove(&k);
                changed.push(k);
            }
        }
    }
    changed
}

/// File ▸ Recognise text on this page: the page in view recognised whole, whatever text it has,
/// which automatic recognition leaves alone (a screenshot on a text page, a text layer that reads
/// as nonsense). Its words join the page's text as a scan's do.
pub fn recognize_page(s: &mut App) {
    let Some((doc, page)) = s.tab().and_then(|t| Some((t.doc.clone()?, t.view.vis.current))) else { return };
    let key = (doc.id(), page);
    // Being recognised already: automatic recognition reads whole pages too.
    if s.ocr.state.get(&key) == Some(&State::Running) {
        return;
    }
    {
        let (lock, cv) = &*s.ocr.shared;
        let mut sh = lock.lock().unwrap();
        sh.forced.insert(key);
        sh.wanted.insert(key);
        sh.queue.retain(|(d, p)| (d.id(), *p) != key);
        sh.queue.push_front((doc.clone(), page));
        cv.notify_all();
    }
    s.ocr.state.insert(key, State::Queued);
    #[cfg(any(windows, target_os = "linux"))]
    crate::ocr_models::needed();
    doc.hash_file_in_background();
    wake();
}

/// The page in view draws an image (a scan, a screenshot): the only pages `recognize_page` is
/// offered on, so text documents keep their menu as it was. Never reads a page itself.
pub fn can_recognize_page(s: &App) -> bool {
    s.tab().and_then(|t| t.doc.as_ref()?.cached_analysis(t.view.vis.current)).is_some_and(|a| a.images > 0)
}

// -------------------------------------------------------------------------------------------------
// The browser build's prompt (src/ocr_web.rs). On a desktop, recognition is automatic and there is
// nothing to ask: these keep the shared view and commands free of cfg branches.

pub use crate::ocr_types::{WebOcrErrorKind, WebOcrPrompt};

pub fn web_prompt(_s: &App) -> Option<WebOcrPrompt> {
    None
}

pub fn cancel_download(_s: &mut App) {}
pub fn cancel_batch(_s: &mut App) {}
pub fn retry_error(_s: &mut App) {}
pub fn dismiss_error(_s: &mut App) {}
pub fn toggle_error_details(_s: &mut App) {}
pub fn recognize_all(_s: &mut App) {}
pub fn recognize_for_search(_s: &mut App) {}
pub fn save_searchable_pdf(_s: &mut App, _tx: &mut rune::Tx) {}

pub fn has_unread_scans(_s: &App) -> bool {
    false
}
