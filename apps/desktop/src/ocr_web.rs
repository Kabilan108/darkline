//! Text in scans on the browser build: the pages on screen are recognised first, then a batch,
//! and the words join the page's text like the desktop build's (`src/ocr.rs`). recognition runs in
//! `assets/web/ocr/ocr-bridge.js`, a module loaded only when a page turns out to be a scan, so a
//! text PDF never fetches it, starts a worker or downloads a model. This module is the scheduler
//! between the page's frames and that bridge: it renders a page in bands, hands the pixels over,
//! and applies what comes back.
//!
//! The bridge is JavaScript, so nothing here waits: each request completes on a later frame, and
//! [`finished`] drains what the bridge queued. A document's generation tells results from a closed
//! document (dropped) from results whose view moved on (kept: recognition already done is worth
//! keeping).

use crate::app::App;
use crate::ocr_types::{WebOcrErrorKind, WebOcrPrompt};
use reader_core::{CancelToken, Document, OcrLine, OcrPage, OcrRegion, OcrWord, PixelRect, Point, Quad, RenderRequest, Size};
use rune::time::Instant;
use serde_json::Value;
use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;

/// A page's state, as the viewer's pill reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Queued,
    Running,
    /// Recognised; how many words it added.
    Done(usize),
    /// Nothing to recognise (a text page).
    Nothing,
    /// No recogniser in this build (kept for the shared state's shape).
    Unavailable,
    Failed,
}

/// How high a page's bands are rendered at once: a whole 300 dpi page would hold the UI thread.
const BAND: u32 = 128;
/// How long one frame may spend rendering bands, in microseconds.
const FRAME_BUDGET_US: u128 = 8_000;
/// A scroll has settled when the view has stayed still this long.
const SETTLE: Duration = Duration::from_millis(80);
/// How long a page either side of the view waits before it is recognised (desktop only).
const NEIGHBOUR_DWELL: Duration = Duration::from_millis(500);

pub struct Ocr {
    state: HashMap<(u64, usize), State>,
    web: Web,
}

impl Default for Ocr {
    fn default() -> Self {
        install_js();
        Self { state: HashMap::new(), web: Web::default() }
    }
}

#[derive(Clone)]
pub struct Recognizer;

impl Recognizer {
    /// Exports (`reader-export`) use the app's recogniser; in the browser the pages a document
    /// shows have already been recognised by [`visible`] or a batch, and this build can't block
    /// the frame an export runs between to start a worker.
    pub fn recognize(&self, _doc: &Document, _page: usize, _cancel: &CancelToken) {}
}

impl Ocr {
    pub fn state(&self, doc: u64, page: usize) -> Option<State> {
        self.state.get(&(doc, page)).copied()
    }

    pub fn preparing(&self) -> bool {
        false
    }

    pub fn busy(&self) -> bool {
        if self.web.consent != Consent::Granted {
            return false;
        }
        !self.web.queue.is_empty() || !self.web.jobs.is_empty() || self.web.render.is_some() || self.web.saving
    }

    pub fn recognizer(&self) -> Recognizer {
        Recognizer
    }

    pub fn warm_up(&mut self, _headless: bool) {}

    /// Document `old` gave way to `new`: the pages that kept their recognition keep it here too.
    pub fn carry(&mut self, old: u64, new: u64, pages: &[(usize, usize)]) {
        self.web.forget(old);
        self.web.generation(new);
        let to: HashMap<usize, Vec<usize>> = pages.iter().fold(HashMap::new(), |mut map, &(a, b)| {
            map.entry(a).or_default().push(b);
            map
        });
        let moved: Vec<((u64, usize), State)> = self.state.extract_if(|key, _| key.0 == old).collect();
        for ((_, page), state) in moved {
            if matches!(state, State::Done(_) | State::Nothing) {
                for &next in to.get(&page).into_iter().flatten() {
                    self.state.insert((new, next), state);
                }
            }
        }
    }

    /// Its document closed: its queued pages go, its running ones stop, its pages are forgotten.
    pub fn forget(&mut self, doc: u64) {
        self.web.forget(doc);
        self.state.retain(|key, _| key.0 != doc);
    }

    /// Source paths still referenced by a pending or failed searchable-PDF export (`files/memory.rs`).
    pub fn referenced_paths(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        if let Some(save) = &self.web.pending_save {
            out.push(save.source.clone());
        }
        if let Some(save) = &self.web.failed_save {
            out.push(save.source.clone());
        }
        out
    }
}

/// Which platform's limits apply.
#[derive(Clone, Copy, Debug)]
struct Profile {
    mobile: bool,
    max_workers: usize,
    dpi: f32,
    max_pixels: f32,
    max_side: f32,
    det_max_side: u32,
}

impl Profile {
    fn desktop() -> Self {
        Self {
            mobile: false,
            max_workers: 2,
            dpi: 150.0,
            max_pixels: 12_000_000.0,
            max_side: 4000.0,
            det_max_side: 1280,
        }
    }

    fn from_json(source: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(source).ok()?;
        let number = |key: &str, fallback: f64| value[key].as_f64().unwrap_or(fallback);
        let flag = |key: &str| value[key].as_bool().unwrap_or(false);
        let desktop = Self::desktop();
        let mobile = flag("mobile");
        let default_workers = if mobile { 1.0 } else { desktop.max_workers as f64 };
        Some(Self {
            mobile,
            max_workers: (number("maxWorkers", default_workers).round() as usize).max(1),
            dpi: number("dpi", desktop.dpi as f64).max(36.0) as f32,
            max_pixels: number("maxPixels", desktop.max_pixels as f64) as f32,
            max_side: number("maxSide", desktop.max_side as f64) as f32,
            det_max_side: number("detMaxSide", desktop.det_max_side as f64) as u32,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bridge {
    Idle,
    Loading,
    Ready,
    Failed,
}

/// Whether the models may come: as on the desktop, once a scanned page is met, with nothing to
/// ask (the download's pill says how far it is, and its Cancel stops it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Consent {
    /// The bridge hasn't been asked yet: `checkCached` answers first.
    Unknown,
    Checking,
    Granted,
    /// The person cancelled the download: not again by itself this session; an explicit action
    /// (Recognise all pages, the find bar's Recognise text, Save searchable PDF, Try again) starts it.
    Dismissed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Prepare {
    Idle,
    Running,
    Ready,
    /// Download failed: terminal until explicit Retry or a new user action.
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Visible,
    Adjacent,
    Batch,
    Save,
}

#[derive(Clone)]
struct Job {
    id: u64,
    seq: u64,
    doc: Document,
    doc_id: u64,
    generation: u64,
    view: u64,
    page: usize,
    priority: u8,
    kind: Kind,
    started: Instant,
    rgba_bytes: usize,
}

struct Render {
    job: Job,
    width: u32,
    height: u32,
    next_y: u32,
    buf: Vec<u8>,
    transform: [f32; 6],
}

struct View {
    doc: Document,
    id: u64,
    doc_gen: u64,
    view_gen: u64,
    range: std::ops::Range<usize>,
}

struct Batch {
    doc: u64,
    pages: Vec<usize>,
    done: usize,
    total: usize,
    saving: bool,
}

struct PendingSave {
    doc: Document,
    snapshot: Option<reader_ops::edit::EditDoc>,
    source: PathBuf,
    target: crate::files::Target,
    pages: Vec<usize>,
}

struct Web {
    bridge: Bridge,
    profile: Profile,
    consent: Consent,
    download: Option<(u64, u64)>,
    prepare: Prepare,
    prepare_gen: u64,
    batch: Option<Batch>,
    error: Option<(WebOcrErrorKind, String, bool)>,
    saving: bool,
    jobs: HashMap<u64, Job>,
    next_job: u64,
    next_seq: u64,
    queue: Vec<Job>,
    render: Option<Render>,
    view: Option<View>,
    view_gen: u64,
    view_since: Instant,
    p0_gen: u64,
    p1_done: bool,
    docs: HashMap<u64, u64>,
    next_gen: u64,
    pending_save: Option<PendingSave>,
    /// Retained failed searchable-PDF export so Retry resumes/rewrites to the same target.
    failed_save: Option<PendingSave>,
    probe_budget: bool,
}

impl Default for Web {
    fn default() -> Self {
        Self {
            bridge: Bridge::Idle,
            profile: Profile::desktop(),
            consent: Consent::Unknown,
            download: None,
            prepare: Prepare::Idle,
            prepare_gen: 0,
            batch: None,
            error: None,
            saving: false,
            jobs: HashMap::new(),
            next_job: 1,
            next_seq: 1,
            queue: Vec::new(),
            render: None,
            view: None,
            view_gen: 0,
            view_since: Instant::now(),
            p0_gen: 0,
            p1_done: false,
            docs: HashMap::new(),
            next_gen: 1,
            pending_save: None,
            failed_save: None,
            probe_budget: true,
        }
    }
}

impl Web {
    fn generation(&mut self, doc: u64) -> u64 {
        if let Some(generation) = self.docs.get(&doc) {
            return *generation;
        }
        let generation = self.next_gen;
        self.next_gen += 1;
        self.docs.insert(doc, generation);
        generation
    }

    fn alive(&self, job: &Job) -> bool {
        self.docs.get(&job.doc_id).copied() == Some(job.generation)
    }

    fn forget(&mut self, doc: u64) {
        self.docs.remove(&doc);
        self.queue.retain(|job| job.doc_id != doc);
        for (_, job) in self.jobs.extract_if(|_, job| job.doc_id == doc) {
            reader_ocr_cancel(job.id as f64);
        }
        if self.render.as_ref().is_some_and(|render| render.job.doc_id == doc) {
            self.render = None;
        }
        if self.view.as_ref().is_some_and(|view| view.id == doc) {
            self.view = None;
        }
        if let Some(batch) = &mut self.batch
            && batch.doc == doc
        {
            self.batch = None;
        }
        if self.pending_save.as_ref().is_some_and(|save| save.doc.id() == doc) {
            self.pending_save = None;
        }
        if self.failed_save.as_ref().is_some_and(|save| save.doc.id() == doc) {
            self.failed_save = None;
        }
    }

    fn enqueue(&mut self, job: Job) {
        self.queue.push(job);
    }

    fn job_id(&mut self) -> u64 {
        let id = self.next_job;
        self.next_job += 1;
        id
    }

    fn seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        seq
    }

}


impl Ocr {
    /// The person asked for recognition: a download they cancelled may start again.
    fn asked(&mut self) {
        if self.web.consent == Consent::Dismissed {
            self.web.consent = Consent::Unknown;
        }
    }

    fn ensure_bridge(&mut self) {
        match self.web.bridge {
            Bridge::Idle => {
                self.web.bridge = Bridge::Loading;
                reader_ocr_load();
            }
            Bridge::Ready if self.web.consent == Consent::Unknown => self.ask_cached(),
            _ => {}
        }
    }

    fn ask_cached(&mut self) {
        self.web.consent = Consent::Checking;
        reader_ocr_check_cached("tiny");
    }

    fn start_prepare(&mut self) {
        if self.web.prepare != Prepare::Idle {
            return;
        }
        self.web.prepare_gen += 1;
        self.web.prepare = Prepare::Running;
        self.web.download = Some((0, 0));
        reader_ocr_prepare("tiny", self.web.prepare_gen as f64);
    }
    fn event(&mut self, event: &Value, changed: &mut Vec<(u64, usize)>) {
        let kind = event["type"].as_str().unwrap_or_default();
        match kind {
            "loaded" => {
                self.web.bridge = Bridge::Ready;
                if let Some(profile) = Profile::from_json(&reader_ocr_profile()) {
                    self.web.profile = profile;
                }
                if self.web.consent == Consent::Unknown {
                    self.ask_cached();
                }
            }
            "loadFailed" => {
                self.web.bridge = Bridge::Failed;
                let was_asked = self.web.consent == Consent::Granted || self.web.batch.is_some() || self.web.pending_save.is_some();
                self.web.consent = Consent::Unknown;
                if was_asked {
                    let detail = event["message"].as_str().unwrap_or_default().to_string();
                    self.web.error = Some((WebOcrErrorKind::DownloadOffline, detail, false));
                }
            }
            "cached" => {
                if self.web.consent != Consent::Checking {
                    return;
                }
                // Not kept yet: `drive` starts the download, its pill the only word of it.
                self.web.consent = Consent::Granted;
                if event["cached"].as_bool().unwrap_or(false) {
                    self.web.prepare = Prepare::Ready;
                }
            }
            "progress" => {
                if event["gen"].as_u64() != Some(self.web.prepare_gen) || self.web.prepare != Prepare::Running {
                    return;
                }
                let loaded = event["loaded"].as_u64().unwrap_or(0);
                let total = event["total"].as_u64().unwrap_or(0);
                self.web.download = Some((loaded, total));
            }
            "prepared" => {
                if event["gen"].as_u64() != Some(self.web.prepare_gen) || self.web.prepare != Prepare::Running {
                    return;
                }
                self.web.prepare = Prepare::Ready;
                self.web.download = None;
                self.web.consent = Consent::Granted;
            }
            "prepareFailed" => {
                if event["gen"].as_u64() != Some(self.web.prepare_gen) || self.web.prepare != Prepare::Running {
                    return;
                }
                self.web.download = None;
                let code = event["code"].as_str().unwrap_or("error");
                // A download the person stopped isn't a failure to report.
                if code == "cancelled" && self.web.consent == Consent::Dismissed {
                    self.web.prepare = Prepare::Idle;
                    return;
                }
                self.web.prepare = Prepare::Failed;
                let kind = match code {
                    "offline" => WebOcrErrorKind::DownloadOffline,
                    "corrupt" => WebOcrErrorKind::DownloadCorrupt,
                    _ => WebOcrErrorKind::DownloadFailed,
                };
                let detail = event["message"].as_str().unwrap_or_default().to_string();
                self.web.error = Some((kind, detail, false));
            }
            "result" => self.result(event, changed),
            "error" => self.failure(event, changed),
            "cancelled" => {
                let id = event["jobId"].as_u64().unwrap_or(0);
                if let Some(job) = self.web.jobs.remove(&id) {
                    self.drop_state(&job);
                }
            }
            _ => {}
        }
    }

    fn has_active_job(&self, doc: u64, page: usize) -> bool {
        self.web.render.as_ref().is_some_and(|r| r.job.doc_id == doc && r.job.page == page)
            || self.web.queue.iter().any(|j| j.doc_id == doc && j.page == page)
            || self.web.jobs.values().any(|j| j.doc_id == doc && j.page == page)
    }

    fn clear_pending(&mut self, doc: u64, page: usize) {
        if !self.has_active_job(doc, page) && matches!(self.state.get(&(doc, page)), Some(State::Queued | State::Running)) {
            self.state.remove(&(doc, page));
        }
    }

    fn drop_state(&mut self, job: &Job) {
        self.clear_pending(job.doc_id, job.page);
    }
    fn result(&mut self, event: &Value, changed: &mut Vec<(u64, usize)>) {
        let id = event["jobId"].as_u64().unwrap_or(0);
        let Some(job) = self.web.jobs.remove(&id) else { return };
        if !self.web.alive(&job) {
            return;
        }
        let json = event["json"].as_str().unwrap_or_default();
        let regions = job.doc.ocr_regions_known(job.page).unwrap_or_default();
        let ms = job.started.elapsed().as_secs_f32() * 1000.0;
        match layer(json, regions, ms) {
            Some(page) => {
                let words = page.word_count();
                if job.doc.set_ocr(job.page, page).is_ok() {
                    self.state.insert((job.doc_id, job.page), State::Done(words));
                    changed.push((job.doc_id, job.page));
                    let mut finished = false;
                    if let Some(batch) = &mut self.web.batch
                        && batch.doc == job.doc_id
                        && batch.pages.contains(&job.page)
                    {
                        batch.done = (batch.done + 1).min(batch.total);
                        finished = batch.done >= batch.total && !batch.saving;
                    }
                    if finished {
                        self.web.batch = None;
                    }
                } else {
                    self.page_failed(&job, String::new());
                }
            }
            None => self.page_failed(&job, String::new()),
        }
    }
    fn page_failed(&mut self, job: &Job, detail: String) {
        self.state.insert((job.doc_id, job.page), State::Failed);
        if self.web.batch.as_ref().is_some_and(|batch| batch.doc == job.doc_id) {
            self.web.batch = None;
        }
        if self.web.pending_save.as_ref().is_some_and(|save| save.doc.id() == job.doc_id) {
            self.web.failed_save = self.web.pending_save.take();
        }
        self.web.error = Some((WebOcrErrorKind::PageFailed, detail, false));
    }
    fn failure(&mut self, event: &Value, _changed: &mut Vec<(u64, usize)>) {
        let id = event["jobId"].as_u64().unwrap_or(0);
        let code = event["code"].as_str().unwrap_or("error");
        let message = event["message"].as_str().unwrap_or("the page could not be read").to_string();
        let Some(job) = self.web.jobs.remove(&id) else { return };
        if !self.web.alive(&job) {
            return;
        }
        match code {
            "cancelled" if job.priority > 0 => self.requeue(job),
            "preempted" | "retry" => self.requeue(job),
            "page_failed" => self.page_failed(&job, message),
            "cancelled" => self.clear_pending(job.doc_id, job.page),
            _ => self.page_failed(&job, message),
        }
    }
    fn requeue(&mut self, mut job: Job) {
        if job.doc.ocr_page(job.page).is_some() {
            return;
        }
        let wanted = match &self.web.view {
            Some(view) if job.priority == 0 => view.id == job.doc_id && view.view_gen == job.view && view.range.contains(&job.page),
            Some(view) if job.priority == 1 => view.id == job.doc_id && view.view_gen == job.view,
            _ => job.priority >= 2 && self.web.batch.as_ref().is_some_and(|batch| batch.doc == job.doc_id),
        };
        if !wanted {
            self.clear_pending(job.doc_id, job.page);
            return;
        }
        job.id = self.web.job_id();
        job.seq = self.web.seq();
        job.rgba_bytes = 0;
        self.state.insert((job.doc_id, job.page), State::Queued);
        self.web.enqueue(job);
    }
}
// -------------------------------------------------------------------------------------------------
// What to recognise: the pages in view, their neighbours, and a batch.

/// Ask for the pages on screen (the centre first), then, after a dwell, the ones either side.
pub fn visible(s: &mut App, doc: &Document, vis: std::ops::Range<usize>) {
    remember(s);
    s.ocr.view(doc, vis);
}

impl Ocr {
    /// [`visible`] for a host without tabs (the touch surface, `src/mobile_web.rs`). Only a page
    /// that turns out to be a scan loads the bridge: a text PDF fetches nothing.
    pub(crate) fn view(&mut self, doc: &Document, vis: std::ops::Range<usize>) {
        if vis.is_empty() {
            return;
        }
        let id = doc.id();
        let doc_gen = self.web.generation(id);
        let moved = self.web.view.as_ref().is_none_or(|view| view.id != id || view.doc_gen != doc_gen || view.range != vis);
        if moved {
            self.web.view_gen += 1;
            self.web.view_since = Instant::now();
            self.web.p0_gen = 0;
            self.web.p1_done = false;
            let view_gen = self.web.view_gen;
            self.web.view = Some(View { doc: doc.clone(), id, doc_gen, view_gen, range: vis.clone() });
            // Queued and running pages from the view that moved on go, now that the new view can say
            // which those are.
            self.prune();
            reader_ocr_later(SETTLE.as_millis() as u32);
            // The pages either side come due later, when this view has stayed put.
            reader_ocr_later(NEIGHBOUR_DWELL.as_millis() as u32);
        }
        let mut needs = false;
        let mut unknown = false;
        for page in vis {
            match doc.ocr_regions_known(page) {
                Some(regions) if regions.is_empty() => {
                    self.state.insert((id, page), State::Nothing);
                }
                Some(_) => needs = true,
                None => {
                    // One page a frame: reading a page's text is 0.2-2 ms, never a whole document.
                    if self.web.probe_budget {
                        self.web.probe_budget = false;
                        match doc.ocr_regions(page) {
                            Ok(regions) if regions.is_empty() => {
                                self.state.insert((id, page), State::Nothing);
                            }
                            Ok(_) => needs = true,
                            Err(_) => {
                                self.state.insert((id, page), State::Failed);
                            }
                        }
                    } else {
                        unknown = true;
                    }
                }
            }
        }
        if unknown {
            reader_ocr_later(16);
        }
        if needs {
            self.ensure_bridge();
        }
    }
}

/// Apply finished work. Returns the pages whose text changed, so the view redraws and a search
/// includes the new words.
pub fn finished(s: &mut App) -> Vec<(u64, usize)> {
    remember(s);
    s.ocr.advance()
}

impl Ocr {
    /// A host that has already obtained consent can run the same browser worker without tabs.
    pub(crate) fn recognize_document(&mut self, doc: Document) {
        let pages = (0..doc.page_count()).filter(|&p| doc.ocr_page(p).is_none() &&
            doc.ocr_regions(p).is_ok_and(|regions| !regions.is_empty())).collect();
        self.web.consent = Consent::Granted;
        self.web.error = None;
        if self.web.prepare == Prepare::Failed { self.web.prepare = Prepare::Idle; }
        self.start_batch(doc, pages, false);
        self.ensure_bridge();
    }

    pub(crate) fn advance(&mut self) -> Vec<(u64, usize)> {
        let mut changed = Vec::new();
        let events = reader_ocr_take_events();
        if let Ok(Value::Array(events)) = serde_json::from_str::<Value>(&events) {
            for event in events {
                self.event(&event, &mut changed);
            }
        }
        self.prune();
        self.maybe_write_save();
        self.drive();
        self.web.probe_budget = true;
        changed
    }
}

impl Ocr {
    /// Drops queued, rendering, and running jobs whose document closed or whose view moved on.
    fn prune(&mut self) {
        let view = self.web.view.as_ref().map(|view| (view.id, view.view_gen, view.range.clone()));
        let valid_job = |web: &Web, job: &Job| {
            web.alive(job)
                && (job.priority > 1
                    || view.as_ref().is_some_and(|(id, view_gen, range)| *id == job.doc_id && *view_gen == job.view && (job.priority > 0 || range.contains(&job.page))))
        };
        let mut stale: Vec<(u64, usize)> = Vec::new();
        if self.web.render.as_ref().is_some_and(|render| !valid_job(&self.web, &render.job))
            && let Some(render) = self.web.render.take()
        {
            stale.push((render.job.doc_id, render.job.page));
        }
        let mut kept = Vec::with_capacity(self.web.queue.len());
        let mut queue = std::mem::take(&mut self.web.queue);
        for job in queue.drain(..) {
            if valid_job(&self.web, &job) {
                kept.push(job);
            } else {
                stale.push((job.doc_id, job.page));
            }
        }
        self.web.queue = kept;
        let ids: Vec<u64> = self
            .web
            .jobs
            .iter()
            .filter(|(_, job)| !valid_job(&self.web, job))
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            if let Some(job) = self.web.jobs.remove(&id) {
                reader_ocr_cancel(job.id as f64);
                stale.push((job.doc_id, job.page));
            }
        }
        for (doc, page) in stale {
            self.clear_pending(doc, page);
        }
    }
    /// Backpressure: bound outstanding rendered pages sent to the JS worker pool by worker
    /// capacity and RGBA byte budget so a long batch never renders every page ahead into RAM.
    fn can_submit(&self, priority: u8) -> bool {
        let max_jobs = self.web.profile.max_workers + 1;
        if priority == 0 {
            let p0_in_flight = self.web.jobs.values().filter(|job| job.priority == 0).count();
            return p0_in_flight < max_jobs;
        }
        let max_bytes: usize = if self.web.profile.mobile { 32 * 1024 * 1024 } else { 96 * 1024 * 1024 };
        let in_flight_bytes: usize = self.web.jobs.values().map(|job| job.rgba_bytes).sum();
        self.web.jobs.is_empty() || (self.web.jobs.len() < max_jobs && in_flight_bytes < max_bytes)
    }
    fn peek_next_priority(&self) -> Option<u8> {
        self.web.queue.iter().filter(|job| self.web.alive(job)).map(|job| job.priority).min()
    }
    fn drive(&mut self) {
        if self.web.bridge != Bridge::Ready {
            return;
        }
        if self.web.consent == Consent::Granted && self.web.prepare == Prepare::Idle {
            self.start_prepare();
        }
        if self.web.consent != Consent::Granted || self.web.prepare != Prepare::Ready {
            self.web.render = None;
            return;
        }
        self.enqueue_visible();
        self.enqueue_neighbours();
        let start = Instant::now();
        'jobs: loop {
            // A page in view never waits behind a batch page already being rendered.
            if self.web.render.as_ref().is_some_and(|render| self.web.queue.iter().any(|job| job.priority < render.job.priority && self.web.alive(job)))
                && let Some(render) = self.web.render.take()
            {
                self.web.queue.push(render.job);
            }
            if self.web.render.is_none() {
                let Some(priority) = self.peek_next_priority() else { break };
                if !self.can_submit(priority) {
                    break;
                }
                match self.next_job() {
                    Some(job) => self.start_render(job),
                    None => break,
                }
            }
            let done = {
                let render = self.web.render.as_mut().expect("a render was just started");
                while render.next_y < render.height && start.elapsed().as_micros() < FRAME_BUDGET_US {
                    if let Err(error) = draw_band(render) {
                        let failed = self.web.render.take().expect("the band being drawn");
                        self.page_failed(&failed.job, error.message);
                        break 'jobs;
                    }
                }
                render.next_y >= render.height
            };
            if done {
                if let Some(render) = self.web.render.take() {
                    self.submit(render);
                }
            } else {
                break;
            }
            if start.elapsed().as_micros() >= FRAME_BUDGET_US {
                break;
            }
        }
        if self.web.render.is_some() || self.peek_next_priority().is_some_and(|p| self.can_submit(p)) {
            reader_ocr_later(16);
        }
    }
    fn next_job(&mut self) -> Option<Job> {
        // A page's priority and then its order, by one pass: a stable sort of the queue costs
        // far more code than the few jobs a reader ever has.
        let mut best: Option<usize> = None;
        for (index, job) in self.web.queue.iter().enumerate() {
            if !self.web.alive(job) {
                continue;
            }
            let better = best.is_none_or(|at| {
                let other = &self.web.queue[at];
                (job.priority, job.seq) < (other.priority, other.seq)
            });
            if better {
                best = Some(index);
            }
        }
        match best {
            Some(index) => Some(self.web.queue.remove(index)),
            None => {
                self.web.queue.clear();
                None
            }
        }
    }
    fn enqueue_visible(&mut self) {
        let Some(view) = self.web.view.as_ref() else { return };
        if self.web.view_since.elapsed() < SETTLE || self.web.p0_gen == view.view_gen {
            return;
        }
        let (id, doc_gen, view_gen, centre) = (view.id, view.doc_gen, view.view_gen, view.range.start + view.range.len() / 2);
        let (doc, range) = (view.doc.clone(), view.range.clone());
        let pages = centre_outward(range.clone(), centre);
        let mut unknown = false;
        for page in pages {
            let Some(regions) = doc.ocr_regions_known(page) else {
                unknown = true;
                continue;
            };
            if regions.is_empty() {
                self.state.insert((id, page), State::Nothing);
                continue;
            }
            // Its words came with it (the touch surface carries them over an edit, as
            // `edit::show` does with `carry`): nothing to recognise again.
            if let Some(ocr) = doc.ocr_page(page) {
                self.state.entry((id, page)).or_insert(State::Done(ocr.word_count()));
                continue;
            }
            // Already recognised, queued or running: nothing to add (a page done before a scroll
            // keeps its words).
            if self.state.get(&(id, page)).is_some_and(|state| matches!(state, State::Done(_) | State::Queued | State::Running)) {
                continue;
            }
            // A batch job for this page gives way to the page in view (its promise is cancelled;
            // the batch counts the recognition once).
            self.web.queue.retain(|job| !(job.doc_id == id && job.page == page && job.priority > 0));
            let ids: Vec<u64> = self.web.jobs.iter().filter(|(_, job)| job.doc_id == id && job.page == page && job.priority > 0 && job.kind != Kind::Save).map(|(id, _)| *id).collect();
            for job_id in ids {
                if let Some(job) = self.web.jobs.remove(&job_id) {
                    reader_ocr_cancel(job.id as f64);
                }
            }
            let job = Job {
                id: self.web.job_id(),
                seq: self.web.seq(),
                doc: doc.clone(),
                doc_id: id,
                generation: doc_gen,
                view: view_gen,
                page,
                priority: 0,
                kind: Kind::Visible,
                started: Instant::now(),
                rgba_bytes: 0,
            };
            self.state.insert((id, page), State::Queued);
            self.web.enqueue(job);
        }
        if !unknown {
            self.web.p0_gen = view_gen;
        }
    }
    fn enqueue_neighbours(&mut self) {
        let Some(view) = self.web.view.as_ref() else { return };
        if self.web.profile.mobile || self.web.p1_done || self.web.view_since.elapsed() < NEIGHBOUR_DWELL {
            return;
        }
        if self.web.queue.iter().any(|job| job.priority <= 1) || self.web.jobs.values().any(|job| job.priority <= 1) {
            return;
        }
        let (id, doc_gen, view_gen) = (view.id, view.doc_gen, view.view_gen);
        let (doc, range) = (view.doc.clone(), view.range.clone());
        let count = doc.page_count();
        let mut pages = Vec::new();
        if range.start > 0 {
            pages.push(range.start - 1);
        }
        if range.end < count {
            pages.push(range.end);
        }
        if pages.is_empty() {
            self.web.p1_done = true;
            return;
        }
        for page in pages {
            let regions = match doc.ocr_regions_known(page) {
                Some(regions) => regions,
                None => doc.ocr_regions(page).unwrap_or_default(),
            };
            if regions.is_empty() {
                self.state.insert((id, page), State::Nothing);
                continue;
            }
            if doc.ocr_page(page).is_some() || self.state.get(&(id, page)).is_some_and(|state| matches!(state, State::Done(_) | State::Queued | State::Running)) {
                continue;
            }
            let job = Job {
                id: self.web.job_id(),
                seq: self.web.seq(),
                doc: doc.clone(),
                doc_id: id,
                generation: doc_gen,
                view: view_gen,
                page,
                priority: 1,
                kind: Kind::Adjacent,
                started: Instant::now(),
                rgba_bytes: 0,
            };
            self.state.insert((id, page), State::Queued);
            self.web.enqueue(job);
        }
        self.web.p1_done = true;
    }
    fn start_render(&mut self, job: Job) {
        let size = job.doc.page_size(job.page).unwrap_or(Size::new(612.0, 792.0));
        let scale = plan_scale(size, &self.web.profile);
        let width = ((size.w * scale).ceil() as u32).max(1);
        let height = ((size.h * scale).ceil() as u32).max(1);
        let transform = [size.w / width as f32, 0.0, 0.0, size.h / height as f32, 0.0, 0.0];
        let len = width as usize * height as usize * 4;
        self.web.render = Some(Render { job, width, height, next_y: 0, buf: vec![0; len], transform });
    }
    fn submit(&mut self, render: Render) {
        let mut job = render.job;
        job.started = Instant::now();
        job.rgba_bytes = render.buf.len();
        let kind = match job.kind {
            Kind::Visible | Kind::Adjacent => "page",
            Kind::Batch => "batch",
            Kind::Save => "save",
        };
        let t = render.transform;
        let message = format!(
            "{{\"jobId\":{},\"priority\":{},\"width\":{},\"height\":{},\"kind\":\"{kind}\",\"options\":{{\"detect_max_side\":{}}},\"transform\":[{},{},{},{},{},{}]}}",
            job.id, job.priority, render.width, render.height, self.web.profile.det_max_side, t[0], t[1], t[2], t[3], t[4], t[5]
        );
        let bytes = js_sys::Uint8Array::from(render.buf.as_slice());
        reader_ocr_recognize(&message, bytes);
        self.state.insert((job.doc_id, job.page), State::Running);
        self.web.jobs.insert(job.id, job);
    }
    fn start_batch(&mut self, doc: Document, pages: Vec<usize>, saving: bool) {
        if pages.is_empty() {
            return;
        }
        let id = doc.id();
        let doc_gen = self.web.generation(id);
        let centre = self.web.view.as_ref().filter(|view| view.id == id).map_or(0, |view| view.range.start + view.range.len() / 2);
        let view_gen = self.web.view_gen;
        let ordered = order_by_distance(&pages, centre);
        let total = pages.len();
        self.web.batch = Some(Batch { doc: id, pages, done: 0, total, saving });
        for page in ordered {
            if doc.ocr_page(page).is_some() {
                if let Some(batch) = &mut self.web.batch {
                    batch.done = (batch.done + 1).min(batch.total);
                }
                continue;
            }
            self.web.queue.retain(|job| !(job.doc_id == id && job.page == page && job.priority >= 2));
            let job = Job {
                id: self.web.job_id(),
                seq: self.web.seq(),
                doc: doc.clone(),
                doc_id: id,
                generation: doc_gen,
                view: view_gen,
                page,
                priority: 2,
                kind: if saving { Kind::Save } else { Kind::Batch },
                started: Instant::now(),
                rgba_bytes: 0,
            };
            self.state.insert((id, page), State::Queued);
            self.web.enqueue(job);
        }
    }
    fn cancel_work(&mut self, save: bool) {
        reader_ocr_cancel_all();
        if let Some(render) = self.web.render.take() {
            self.drop_state(&render.job);
        }
        let jobs = std::mem::take(&mut self.web.jobs);
        for (_, job) in jobs {
            self.drop_state(&job);
        }
        let queue = std::mem::take(&mut self.web.queue);
        for job in queue {
            self.drop_state(&job);
        }
        self.web.batch = None;
        self.web.saving = false;
        if save {
            self.web.pending_save = None;
            self.web.failed_save = None;
        }
    }
    fn maybe_write_save(&mut self) {
        let Some(save) = &self.web.pending_save else { return };
        if save.pages.iter().any(|&page| save.doc.ocr_page(page).is_none()) {
            return;
        }
        let save = self.web.pending_save.take().expect("checked above");
        self.web.batch = None;
        self.write_save(save);
    }
    fn write_save(&mut self, save: PendingSave) {
        self.web.saving = true;
        match build_searchable(&save.doc, save.snapshot.as_ref(), &save.source) {
            Ok(out) => {
                let target = save.target.clone();
                crate::files::write_then(&target, &out, move |s, result| {
                    s.ocr.web.saving = false;
                    if let Err(message) = result {
                        s.ocr.web.failed_save = Some(save);
                        s.ocr.web.error = Some((WebOcrErrorKind::SaveFailed, message, false));
                    }
                    wake();
                });
            }
            Err(message) => {
                self.web.saving = false;
                self.web.failed_save = Some(save);
                self.web.error = Some((WebOcrErrorKind::SaveFailed, message, false));
            }
        }
    }
    fn begin_save(&mut self, doc: Document, snapshot: Option<reader_ops::edit::EditDoc>, source: PathBuf, target: crate::files::Target) {
        self.web.error = None;
        self.web.failed_save = None;
        if self.web.prepare == Prepare::Failed {
            self.web.prepare = Prepare::Idle;
        }
        let pages: Vec<usize> = (0..doc.page_count())
            .filter(|&page| doc.ocr_regions(page).is_ok_and(|regions| !regions.is_empty()) && doc.ocr_page(page).is_none())
            .collect();
        let save = PendingSave { doc: doc.clone(), snapshot, source, target, pages: pages.clone() };
        if pages.is_empty() {
            self.write_save(save);
            return;
        }
        self.asked();
        self.web.pending_save = Some(save);
        self.start_batch(doc, pages, true);
        self.ensure_bridge();
        self.drive();
        wake();
    }
    fn resume_save(&mut self, mut save: PendingSave) {
        save.pages.retain(|&page| save.doc.ocr_page(page).is_none());
        if save.pages.is_empty() {
            self.write_save(save);
            return;
        }
        let doc = save.doc.clone();
        let pages = save.pages.clone();
        self.web.pending_save = Some(save);
        self.start_batch(doc, pages, true);
    }
}

/// The pages of `range`, the one at `centre` first and then outwards: no sort, and the order a
/// reader sees them in as they scroll.
fn centre_outward(range: std::ops::Range<usize>, centre: usize) -> Vec<usize> {
    let mut out = Vec::with_capacity(range.len());
    if range.is_empty() {
        return out;
    }
    let centre = centre.clamp(range.start, range.end - 1);
    out.push(centre);
    let mut distance = 1;
    while out.len() < range.len() {
        if centre + distance < range.end {
            out.push(centre + distance);
        }
        if centre >= range.start + distance {
            out.push(centre - distance);
        }
        distance += 1;
    }
    out
}

/// `pages` nearest `centre` first (an insertion sort: pages are few, and the standard library's
/// sort costs more code than this whole module).
fn order_by_distance(pages: &[usize], centre: usize) -> Vec<usize> {
    let mut out = pages.to_vec();
    for index in 1..out.len() {
        let page = out[index];
        let mut slot = index;
        while slot > 0 && out[slot - 1].abs_diff(centre) > page.abs_diff(centre) {
            out[slot] = out[slot - 1];
            slot -= 1;
        }
        out[slot] = page;
    }
    out
}
fn plan_scale(size: Size, profile: &Profile) -> f32 {
    let mut scale = profile.dpi / 72.0;
    let side = size.w.max(size.h).max(1.0);
    if side * scale > profile.max_side {
        scale = profile.max_side / side;
    }
    let area = size.w.max(1.0) * size.h.max(1.0);
    if area * scale * scale > profile.max_pixels {
        scale = (profile.max_pixels / area).sqrt();
    }
    scale.max(0.01)
}

/// Draw one 128 px band into the page's buffer (over opaque white, so premultiplied is straight).
fn draw_band(render: &mut Render) -> reader_core::Result<()> {
    let height = (render.height - render.next_y).min(BAND);
    let request = RenderRequest {
        region: Some(PixelRect::new(0, render.next_y, render.width, height)),
        annotations: false,
        no_zoom: false,
        display_list: false,
        ..RenderRequest::page(render.job.page, size_scale(render))
    };
    let stride = render.width;
    let start = render.next_y as usize * stride as usize * 4;
    let end = start + height as usize * stride as usize * 4;
    render.job.doc.render_into(&request, &mut render.buf[start..end], stride, &CancelToken::new())?.require_complete(request.page)?;
    render.next_y += height;
    Ok(())
}

fn size_scale(render: &Render) -> f32 {
    // The transform's x scale is the page's width over the bitmap's; its reciprocal is the scale
    // the request was made at.
    render.transform[0].recip()
}
fn build_searchable(doc: &Document, snapshot: Option<&reader_ops::edit::EditDoc>, source: &Path) -> Result<Vec<u8>, String> {
    // Export from the tab's current editor snapshot when present so unsaved edits (annotations,
    // rotations, page edits, forms) are preserved alongside the recognised text layer.
    let mut edit = match snapshot {
        Some(ed) => ed.clone(),
        None => {
            let bytes = crate::files::bytes(source).map_err(|error| error.to_string())?;
            // The password the tab was opened with, so a protected scan is read (and its text layer
            // written) rather than failing as damaged.
            let password = crate::edit::document::password(source);
            reader_ops::edit::open(std::sync::Arc::new(bytes), password.as_deref(), Some(source)).map_err(|error| error.to_string())?
        }
    };
    for page in 0..doc.page_count() {
        let Some(ocr) = doc.ocr_page(page) else { continue };
        let words = reader_ops::edit::LayerWord::from_ocr(&ocr);
        edit.apply(reader_ops::edit::Op::AddTextLayer { page, words }).map_err(|error| error.to_string())?;
    }
    // A protected document's copy keeps its encryption and permissions (crypt::kept); saving
    // without it writes the document decrypted.
    let mut options = reader_ops::edit::SaveOptions { new_file: true, ..Default::default() };
    options.encrypt = reader_ops::pdf::crypt::kept(edit.source(0)).map_err(|error| error.to_string())?;
    let mut out = Vec::new();
    edit.save_to(&mut out, &options).map_err(|error| error.to_string())?;
    Ok(out)
}
// -------------------------------------------------------------------------------------------------
// The prompt's states and the actions behind it.
pub fn web_prompt(s: &App) -> Option<WebOcrPrompt> {
    remember(s);
    s.ocr.prompt()
}

/// The download's Cancel: it stops, and doesn't start again by itself this session.
pub fn cancel_download(s: &mut App) {
    s.ocr.stop_download();
}

pub fn cancel_batch(s: &mut App) {
    s.ocr.stop_batch();
}

pub fn retry_error(s: &mut App) {
    let doc = s.tab().and_then(|tab| tab.doc.clone());
    s.ocr.retry(doc);
}

pub fn dismiss_error(s: &mut App) {
    s.ocr.dismiss();
}

/// The prompt and its actions for either host: the desktop's (above) and the touch surface's
/// (`src/mobile_web.rs`), which has no tabs to read the document on screen from.
impl Ocr {
    pub(crate) fn prompt(&self) -> Option<WebOcrPrompt> {
        let web = &self.web;
        if let Some((kind, detail, details_open)) = &web.error {
            return Some(WebOcrPrompt::Error { kind: *kind, detail: detail.clone(), details_open: *details_open });
        }
        if let Some((loaded, total)) = web.download {
            return Some(WebOcrPrompt::Downloading { loaded, total });
        }
        if web.saving {
            return Some(WebOcrPrompt::Saving);
        }
        if let Some(batch) = &web.batch
            && web.consent == Consent::Granted
            && web.prepare == Prepare::Ready
        {
            return Some(WebOcrPrompt::Batch { done: batch.done, total: batch.total, saving: batch.saving });
        }
        None
    }

    /// The download's Cancel: it stops, and doesn't start again by itself this session.
    pub(crate) fn stop_download(&mut self) {
        self.web.prepare_gen += 1;
        reader_ocr_cancel_download();
        self.web.prepare = Prepare::Idle;
        self.web.download = None;
        self.web.consent = Consent::Dismissed;
        self.cancel_work(true);
        wake();
    }

    pub(crate) fn stop_batch(&mut self) {
        self.cancel_work(true);
        wake();
    }

    /// Try again. `doc`: the document on screen, whose batch starts over.
    pub(crate) fn retry(&mut self, doc: Option<Document>) {
        self.asked();
        self.web.error = None;
        if self.web.bridge == Bridge::Failed {
            self.web.bridge = Bridge::Idle;
        }
        if self.web.prepare == Prepare::Failed {
            self.web.prepare = Prepare::Idle;
        }
        if let Some(save) = self.web.failed_save.take() {
            self.resume_save(save);
        } else {
            let batch = self.web.batch.as_ref().map(|batch| (batch.doc, batch.pages.clone(), batch.saving));
            if let Some((id, pages, saving)) = batch
                && let Some(doc) = doc.filter(|doc| doc.id() == id)
            {
                self.start_batch(doc, pages, saving);
            }
        }
        self.web.p0_gen = 0;
        self.web.p1_done = false;
        self.ensure_bridge();
        self.drive();
        wake();
    }

    pub(crate) fn dismiss(&mut self) {
        self.web.error = None;
        self.web.failed_save = None;
        if self.web.prepare == Prepare::Failed {
            self.web.batch = None;
            self.web.pending_save = None;
        }
    }
}

pub fn toggle_error_details(s: &mut App) {
    if let Some((_, _, open)) = &mut s.ocr.web.error {
        *open = !*open;
    }
}
/// A desktop's File ▸ Recognise text on this page (src/ocr.rs): the browser's is Recognise all pages.
pub fn recognize_page(_s: &mut App) {}
pub fn models_changed(_s: &App) -> bool {
    false
}
pub fn can_recognize_page(_s: &App) -> bool {
    false
}
pub fn recognize_all(s: &mut App) {
    begin_recognize(s, false);
}
pub fn recognize_for_search(s: &mut App) {
    begin_recognize(s, false);
}
fn begin_recognize(s: &mut App, saving: bool) {
    let Some(doc) = s.tab().and_then(|tab| tab.doc.clone()) else { return };
    let pages: Vec<usize> = (0..doc.page_count())
        .filter(|&page| doc.ocr_page(page).is_none() && doc.ocr_regions(page).is_ok_and(|regions| !regions.is_empty()))
        .collect();
    if pages.is_empty() {
        return;
    }
    s.ocr.asked();
    if s.ocr.web.prepare == Prepare::Failed {
        s.ocr.web.prepare = Prepare::Idle;
    }
    s.ocr.web.error = None;
    s.ocr.start_batch(doc, pages, saving);
    s.ocr.ensure_bridge();
    s.ocr.drive();
    wake();
}
pub fn has_unread_scans(s: &App) -> bool {
    let Some(doc) = s.tab().and_then(|tab| tab.doc.as_ref()) else { return false };
    (0..doc.page_count()).any(|page| doc.ocr_page(page).is_none() && doc.ocr_regions_known(page).is_some_and(|regions| !regions.is_empty()))
}
pub fn save_searchable_pdf(s: &mut App, tx: &mut rune::Tx) {
    let Some(tab) = s.tab().filter(|tab| tab.doc.is_some()) else { return };
    let id = tab.id;
    let stem = tab.path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| tab.title.clone());
    let directory = tab.path.parent().map(Path::to_path_buf);
    let options = rune::FileDialogOptions {
        title: reader_i18n::t::save_as_title().into(),
        file_name: Some(format!("{stem}-searchable.pdf")),
        directory,
        ..Default::default()
    }
    .filter("PDF", &["pdf"]);
    crate::files::ask_save(tx, options, move |s: &mut App, target, _tx| {
        let Some(i) = s.tabs.iter().position(|tab| tab.id == id) else { return };
        if i == s.active {
            crate::edit::commit_typing(s);
        }
        let tab = &s.tabs[i];
        if let Some(doc) = tab.doc.clone() {
            let snapshot = tab.edit.editor.as_ref().map(|ed| ed.doc.clone());
            let source = tab.path.clone();
            s.ocr.begin_save(doc, snapshot, source, target);
            wake();
        }
    });
}

// -------------------------------------------------------------------------------------------------
// The page's test hook, and the bridge's window into this module.

thread_local! {
    /// The app being polled, for the headless test hook (a page runs one app at a time).
    static APP: Cell<*mut App> = const { Cell::new(std::ptr::null_mut()) };
}

fn remember(s: &App) {
    APP.set(s as *const App as *mut App);
}

static JS_INSTALLED: std::sync::Once = std::sync::Once::new();

/// The bridge's waker, and `__readerOcrApp` for headless verification (tear/web/ocr.system.ts).
fn install_js() {
    JS_INSTALLED.call_once(|| {
        let waker = Closure::<dyn Fn()>::new(wake);
        let _ = js_sys::Reflect::set(&js_sys::global(), &JsValue::from_str("__readerOcrWake"), waker.as_ref());
        waker.forget();
        let call = Closure::<dyn FnMut(String, u32) -> String>::new(app_call);
        let _ = js_sys::Reflect::set(&js_sys::global(), &JsValue::from_str("__readerOcrAppCall"), call.as_ref());
        call.forget();
        reader_ocr_install_hook();
    });
}
fn app_call(action: String, page: u32) -> String {
    let pointer = APP.with(std::cell::Cell::get);
    if pointer.is_null() {
        return "null".to_string();
    }
    // SAFETY: set from `finished`/`visible`/`web_prompt` on the same (only) thread, and the page
    // calls this between frames, never from inside one.
    let s: &mut App = unsafe { &mut *pointer };
    match action.as_str() {
        "state" => state_json(s),
        "recognizeAll" => {
            recognize_all(s);
            "true".to_string()
        }
        "text" => s.tab().and_then(|tab| tab.doc.as_ref()).and_then(|doc| doc.text_page(page as usize).ok()).map(|text| text.text()).unwrap_or_default(),
        _ => String::new(),
    }
}

/// The active document's page states as `0:done:5,1:queued`, for the headless test hook: a short
/// line that never needs escaping, so it costs the page almost nothing.
fn state_json(s: &App) -> String {
    let mut out = String::new();
    if let Some(doc) = s.tab().and_then(|tab| tab.doc.as_ref()) {
        let id = doc.id();
        for page in 0..doc.page_count() {
            if page > 0 {
                out.push(',');
            }
            out.push_str(&page.to_string());
            out.push(':');
            match s.ocr.state(id, page) {
                Some(State::Queued) => out.push_str("queued"),
                Some(State::Running) => out.push_str("running"),
                Some(State::Done(words)) => {
                    out.push_str("done:");
                    out.push_str(&words.to_string());
                }
                Some(State::Nothing) => out.push_str("nothing"),
                Some(State::Unavailable) => out.push_str("unavailable"),
                Some(State::Failed) => out.push_str("failed"),
                None if doc.ocr_page(page).is_some() => out.push_str("page"),
                None => out.push_str("unknown"),
            }
        }
    }
    out
}
// -------------------------------------------------------------------------------------------------
// The bridge, compiled in and imported only when a page needs it.

#[wasm_bindgen(inline_js = "
let queue = [];
let loading = null;
const push = (event) => {
  queue.push(event);
  try {
    globalThis.__readerOcrWake?.();
  } catch {}
};
const bridge = () => globalThis.__readerOcr;
const failure = (error) => ({ code: error?.code ?? 'error', message: String(error?.message ?? error) });

export function readerOcrLoad() {
  if (globalThis.__readerOcr) {
    push({ type: 'loaded' });
    return;
  }
  if (loading) return;
  loading = import(new URL('./ocr/ocr-bridge.js', document.baseURI).href)
    .then((module) => {
      globalThis.__readerOcr ??= module.createOcrBridge();
      push({ type: 'loaded' });
    })
    .catch((error) => {
      loading = null;
      push({ type: 'loadFailed', message: String(error?.message ?? error) });
    });
}

export function readerOcrProfile() {
  const b = bridge();
  return b ? JSON.stringify(b.profile) : '';
}

export function readerOcrCheckCached(pack) {
  const b = bridge();
  if (!b) return void push({ type: 'loadFailed', message: 'the module is not loaded' });
  b.checkCached(pack).then(
    (cached) => push({ type: 'cached', cached: Boolean(cached) }),
    (error) => push({ type: 'cached', cached: false, ...failure(error) }),
  );
}

export function readerOcrPrepare(pack, gen) {
  const b = bridge();
  if (!b) return void push({ type: 'prepareFailed', gen, code: 'error', message: 'the module is not loaded' });
  b.prepare({ pack, onProgress: ({ loaded, total }) => push({ type: 'progress', gen, loaded, total }) }).then(
    () => push({ type: 'prepared', gen }),
    (error) => push({ type: 'prepareFailed', gen, ...failure(error) }),
  );
}

export function readerOcrRecognize(message, rgba) {
  const b = bridge();
  const job = JSON.parse(message);
  if (!b) {
    push({ type: 'error', jobId: job.jobId, code: 'error', message: 'the module is not loaded' });
    return;
  }
  b.recognize({
    jobId: job.jobId,
    priority: job.priority,
    width: job.width,
    height: job.height,
    rgba,
    options: job.options,
    transform: job.transform,
    kind: job.kind,
  }).then(
    (result) => push({ type: 'result', jobId: job.jobId, json: result.json, memoryBytes: result.memoryBytes ?? 0 }),
    (error) => push({ type: 'error', jobId: job.jobId, ...failure(error) }),
  );
}

export function readerOcrCancel(jobId) {
  bridge()?.cancelJob(typeof jobId === 'bigint' ? Number(jobId) : jobId);
}

export function readerOcrCancelAll() {
  bridge()?.cancelAll();
}


export function readerOcrCancelDownload() {
  bridge()?.cancelDownload();
}

export function readerOcrTakeEvents() {
  return JSON.stringify(queue.splice(0));
}

export function readerOcrLater(ms) {
  setTimeout(() => {
    try {
      globalThis.__readerOcrWake?.();
    } catch {}
  }, ms);
}

export function readerOcrInstallHook() {
  globalThis.__readerOcrApp = {
    state: () => globalThis.__readerOcrAppCall('state', 0),
    recognizeAll: () => void globalThis.__readerOcrAppCall('recognizeAll', 0),
    getTextPage: (page) => globalThis.__readerOcrAppCall('text', page),
  };
}
")]
extern "C" {
    #[wasm_bindgen(js_name = readerOcrLoad)]
    fn reader_ocr_load();
    #[wasm_bindgen(js_name = readerOcrProfile)]
    fn reader_ocr_profile() -> String;
    #[wasm_bindgen(js_name = readerOcrCheckCached)]
    fn reader_ocr_check_cached(pack: &str);
    #[wasm_bindgen(js_name = readerOcrPrepare)]
    fn reader_ocr_prepare(pack: &str, attempt: f64);
    #[wasm_bindgen(js_name = readerOcrRecognize)]
    fn reader_ocr_recognize(message: &str, rgba: js_sys::Uint8Array);
    #[wasm_bindgen(js_name = readerOcrCancel)]
    fn reader_ocr_cancel(job: f64);
    #[wasm_bindgen(js_name = readerOcrCancelAll)]
    fn reader_ocr_cancel_all();

    #[wasm_bindgen(js_name = readerOcrCancelDownload)]
    fn reader_ocr_cancel_download();    #[wasm_bindgen(js_name = readerOcrTakeEvents)]
    fn reader_ocr_take_events() -> String;
    #[wasm_bindgen(js_name = readerOcrLater)]
    fn reader_ocr_later(ms: u32);
    #[wasm_bindgen(js_name = readerOcrInstallHook)]
    fn reader_ocr_install_hook();
}

static WAKER: Mutex<Option<rune::Waker>> = Mutex::new(None);

pub fn set_waker(w: rune::Waker) {
    *WAKER.lock().unwrap() = Some(w);
}

/// Ask for a frame (from the bridge: news to show).
pub fn wake() {
    if let Some(w) = WAKER.lock().unwrap().as_ref() {
        w();
    }
}

/// The recogniser's models changed: this build's are fetched by the bridge itself.
pub fn notify_models_changed() {
    wake();
}

pub(crate) fn trim_heap() {}

/// One `reader-ocr` `TextLayer`'s JSON as the core's page.
fn layer(json: &str, regions: Vec<OcrRegion>, ms: f32) -> Option<OcrPage> {
    let value: Value = serde_json::from_str(json).ok()?;
    let engine = value["engine"].as_str().unwrap_or("paddle").to_string();
    let blocks = value["blocks"].as_array()?;
    let mut lines = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        for line in block["lines"].as_array().into_iter().flatten() {
            let mut words = Vec::new();
            for word in line["words"].as_array().into_iter().flatten() {
                let (Some(text), Some(quad)) = (word["text"].as_str(), word_quad(&word["quad"])) else { continue };
                if text.is_empty() {
                    continue;
                }
                words.push(OcrWord { text: text.to_string(), quad, confidence: word["confidence"].as_f64().unwrap_or(1.0) as f32 });
            }
            if words.is_empty() {
                continue;
            }
            lines.push(OcrLine {
                words,
                rtl: line["direction"].as_str() == Some("rtl"),
                hyphenated: line["hyphenated"].as_bool().unwrap_or(false),
                block: index as u32,
            });
        }
    }
    Some(OcrPage { lines, engine, regions, ms })
}

fn word_quad(value: &Value) -> Option<Quad> {
    let points = value.as_array()?;
    if points.len() != 4 {
        return None;
    }
    let mut quad = [Point::new(0.0, 0.0); 4];
    for (slot, point) in quad.iter_mut().zip(points) {
        *slot = Point::new(point[0].as_f64()? as f32, point[1].as_f64()? as f32);
    }
    Some(Quad { points: quad })
}