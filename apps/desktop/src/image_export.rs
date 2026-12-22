//! File ▸ Export ▸ Images… and Embedded images…: save pages as PNG, JPEG or WebP, or save
//! the images embedded in them; one image saves to a file, many to a folder (desktop) or as
//! one ZIP (the browser). Work runs in the background with live progress and a CancelToken.

use crate::app::App;
use crate::chrome::Countdown;
use reader_core::{CancelToken, Document, RenderRequest};
use reader_export::images::{PageImageFormat, bundle_zip, count_embedded_images, extract_embedded_images, render_page_image};
use reader_i18n::t;
use reader_ops::inspect::Inspector;
use rune::time::Instant;
use rune::{El, FileDialogOptions, TextEdit, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, Dialog, Field, IconButton, IconButtonVariant, Kit, SegmentedControl, Slider, TextInput};
use rune_theme_opencode::icons as ic;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Pages,
    Embedded,
}

/// How long the success pill stays before its countdown drains it.
const DONE_LIFE: Duration = Duration::from_secs(4);

/// Format and resolution labels are technical names, kept outside the Rune calls so no English
/// text is ever written straight into a view sink.
const FORMAT_LABELS: [&str; 3] = ["PNG", "JPEG", "WebP"];
const DPI_LABELS: [&str; 4] = ["72 dpi", "150 dpi", "300 dpi", "600 dpi"];
const DPI_VALUES: [f32; 4] = [72.0, 150.0, 300.0, 600.0];

/// A page count larger than this (100 MP) warns before rendering.
const LARGE_PIXELS: u64 = 100_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScopeKind {
    Selected,
    All,
    Current,
    Range,
}

pub struct State {
    pub open: Option<Mode>,
    /// Which page-scope choice is picked: Selected (when available), All, Current or Range.
    pub pages: usize,
    pub range: TextEdit,
    /// 0 PNG, 1 JPEG, 2 WebP.
    pub format: usize,
    /// 0 72 dpi, 1 150 dpi, 2 300 dpi, 3 600 dpi.
    pub dpi_idx: usize,
    pub quality: u8,
    /// 0 Original, 1 PNG.
    pub embed_format: usize,
    pub skip_small: bool,
    /// Embedded images on the current scope: (images, pages with images).
    pub count: Option<(usize, usize)>,
    pub counting: bool,
    pub running: Option<Running>,
    /// Live progress while a job runs: (current, total).
    pub progress: (usize, usize),
    /// A folder export found existing files: (folder, how many).
    pub confirm_replace: Option<(PathBuf, usize)>,
    pub error: Option<String>,
    /// Export was pressed with an unusable range or empty scope.
    pub pressed: bool,
    /// The last export that finished: (words, folder to reveal, when).
    pub done: Option<(String, Option<PathBuf>, Instant)>,
    pub failed_pill: Option<String>,
    done_timer: Option<Countdown>,
    failed_detail: Option<String>,
    retry: Option<Retry>,
    pending_confirm: Option<PendingConfirm>,
    count_rx: Option<Receiver<Result<(usize, usize), String>>>,
    next_job: u64,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: None,
            pages: 0,
            range: TextEdit::new(""),
            format: 0,
            dpi_idx: 1,
            quality: 85,
            embed_format: 0,
            skip_small: true,
            count: None,
            counting: false,
            running: None,
            progress: (0, 0),
            confirm_replace: None,
            error: None,
            pressed: false,
            done: None,
            failed_pill: None,
            done_timer: None,
            failed_detail: None,
            retry: None,
            pending_confirm: None,
            count_rx: None,
            next_job: 0,
        }
    }
}

/// A job in flight: its worker channel, cancellation and what it will produce.
pub struct Running {
    rx: Receiver<Event>,
    cancel: CancelToken,
    mode: Mode,
    count: usize,
    input: JobInput,
    sink: SinkSpec,
    writing: bool,
    id: u64,
}

#[derive(Clone)]
struct JobInput {
    mode: Mode,
    doc: Document,
    source: PathBuf,
    pages: Vec<usize>,
    stem: String,
    digits: usize,
    format: usize,
    dpi: f32,
    quality: u8,
    embed_format: usize,
    skip_small: bool,
}

impl JobInput {
    fn page_format(&self) -> PageImageFormat {
        match self.format {
            0 => PageImageFormat::Png,
            1 => PageImageFormat::Jpeg,
            _ => PageImageFormat::Webp,
        }
    }
}

struct Retry {
    mode: Mode,
    input: JobInput,
    sink: SinkSpec,
    count: usize,
}

struct PendingConfirm {
    input: JobInput,
    sink: SinkSpec,
    count: usize,
    entries: Option<Vec<(String, Vec<u8>)>>,
}

enum SinkSpec {
    File { target: crate::files::Target, folder: Option<PathBuf> },
    Folder { dir: PathBuf },
}

impl SinkSpec {
    fn folder(&self) -> Option<PathBuf> {
        match self {
            SinkSpec::File { folder, .. } => folder.clone(),
            SinkSpec::Folder { dir } => Some(dir.clone()),
        }
    }
}

enum SinkKind {
    File,
    Folder(PathBuf),
}

enum Event {
    Progress(usize, usize),
    Done(Result<Outcome, String>),
}

enum Outcome {
    /// Rendered bytes for a single-file save or ZIP.
    File { bytes: Vec<u8>, count: usize },
    /// Pages streamed durably into a folder.
    WrittenFolder { folder: PathBuf, count: usize },
    /// Extracted embedded images awaiting the folder overwrite check and writes.
    Entries { entries: Vec<(String, Vec<u8>)>, folder: PathBuf },
}

fn make_file_sink(target: crate::files::Target) -> SinkSpec {
    let folder = file_target_folder(&target);
    SinkSpec::File { target, folder }
}

#[cfg(feature = "fs")]
fn file_target_folder(target: &crate::files::Target) -> Option<PathBuf> {
    let p = target.parent()?;
    (!p.as_os_str().is_empty()).then(|| p.to_path_buf())
}

#[cfg(not(feature = "fs"))]
fn file_target_folder(_target: &crate::files::Target) -> Option<PathBuf> {
    None
}

/// File ▸ Export ▸ Images…: the pages dialog.
pub fn open_pages(s: &mut App) {
    if s.tab().is_none_or(|t| t.doc.is_none()) || s.image_export.running.is_some() {
        return;
    }
    s.popup = None;
    let st = &mut s.image_export;
    st.open = Some(Mode::Pages);
    st.pages = 0;
    st.error = None;
    st.pressed = false;
    st.confirm_replace = None;
    st.pending_confirm = None;
    st.progress = (0, 0);
    s.mark_dirty();
}

/// File ▸ Export ▸ Embedded images…: the embedded-images dialog and its fast count.
pub fn open_embedded(s: &mut App) {
    if s.tab().is_none_or(|t| t.doc.is_none()) || s.image_export.running.is_some() {
        return;
    }
    s.popup = None;
    {
        let st = &mut s.image_export;
        st.open = Some(Mode::Embedded);
        st.pages = 0;
        st.error = None;
        st.pressed = false;
        st.confirm_replace = None;
        st.pending_confirm = None;
        st.progress = (0, 0);
        st.count = None;
        st.counting = true;
        st.count_rx = None;
    }
    recount(s);
    s.mark_dirty();
}

/// Close the open dialog and cancel any job it was running.
pub fn close(s: &mut App) {
    let st = &mut s.image_export;
    if let Some(run) = st.running.take() {
        run.cancel.cancel();
    }
    st.open = None;
    st.error = None;
    st.pressed = false;
    st.confirm_replace = None;
    st.pending_confirm = None;
    st.progress = (0, 0);
    st.count_rx = None;
    st.counting = false;
    s.mark_dirty();
}

fn scope_kinds(s: &App) -> Vec<ScopeKind> {
    let mut out = Vec::new();
    if crate::edit::page_commands::for_dialog(s).is_some() {
        out.push(ScopeKind::Selected);
    }
    out.push(ScopeKind::All);
    out.push(ScopeKind::Current);
    out.push(ScopeKind::Range);
    out
}

fn scope_labels(s: &App) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(sel) = crate::edit::page_commands::for_dialog(s) {
        out.push(t::stamp_selected_pages(sel.len() as u64));
    }
    out.push(t::export_pages_all().to_string());
    out.push(t::export_pages_current().to_string());
    out.push(t::export_pages_range().to_string());
    out
}

fn current_scope(s: &App) -> ScopeKind {
    scope_kinds(s).get(s.image_export.pages).copied().unwrap_or(ScopeKind::All)
}

fn set_all_scope(s: &mut App) {
    let idx = scope_kinds(s).iter().position(|k| *k == ScopeKind::All).unwrap_or(0);
    s.image_export.pages = idx;
}

/// The target pages (0-based) in the active scope, or why the range cannot be read.
fn targets(s: &App) -> Result<Vec<usize>, String> {
    let Some(tab) = s.tab() else { return Err(String::new()) };
    let n = tab.doc.as_ref().map_or(0, |d| d.page_count());
    match current_scope(s) {
        ScopeKind::Selected => Ok(crate::edit::page_commands::for_dialog(s).unwrap_or_default()),
        ScopeKind::All => Ok((0..n).collect()),
        ScopeKind::Current => Ok(vec![tab.view.current_page(s.viewport).min(n.saturating_sub(1))]),
        ScopeKind::Range => reader_core::parse_page_range(&s.image_export.range.text.replace(' ', ""), n).map_err(|_| t::export_range_invalid(n as u64)),
    }
}

fn page_name(stem: &str, page: usize, digits: usize, ext: &str) -> String {
    format!("{stem} – page {:0width$}.{ext}", page + 1, width = digits)
}

fn open_inspector(doc: &Document, source: &Path) -> Result<Inspector, String> {
    if let Some(pdf) = doc.engine_pdf() {
        return Ok(Inspector::from_engine(pdf));
    }
    let bytes = crate::files::bytes(source).map_err(|e| e.to_string())?;
    let pw = crate::edit::document::password(source);
    Inspector::open(Arc::new(bytes), pw.as_deref()).map_err(|e| e.to_string())
}

/// Fast background count of the active scope's embedded images.
fn recount(s: &mut App) {
    if s.tab().is_none_or(|t| t.doc.is_none()) {
        return;
    }
    let pages = match targets(s) {
        Ok(p) if !p.is_empty() => p,
        Ok(_) => {
            let st = &mut s.image_export;
            st.count = Some((0, 0));
            st.counting = false;
            st.count_rx = None;
            return;
        }
        Err(_) => {
            let st = &mut s.image_export;
            st.count = None;
            st.counting = false;
            st.count_rx = None;
            return;
        }
    };
    let Some(tab) = s.tab() else { return };
    let Some(doc) = tab.doc.clone() else { return };
    let source = tab.path.clone();
    let skip_small = s.image_export.skip_small;
    let (tx, rx) = channel();
    {
        let st = &mut s.image_export;
        st.count = None;
        st.counting = true;
        st.count_rx = Some(rx);
    }
    crate::background::spawn("count-images", move || {
        let result = open_inspector(&doc, &source).map(|insp| count_embedded_images(&insp, &pages, skip_small));
        let _ = tx.send(result);
        crate::boot::wake();
    })
    .expect("spawn image count");
}

fn pages_summary(s: &App, st: &State) -> (Option<String>, Option<String>) {
    let Ok(pages) = targets(s) else { return (None, None) };
    if pages.is_empty() {
        return (None, None);
    }
    let dpi = DPI_VALUES[st.dpi_idx.min(3)];
    let scale = (dpi / 72.0).max(0.1);
    let Some(tab) = s.tab() else { return (None, None) };
    let mut info = Vec::with_capacity(pages.len());
    for &p in &pages {
        if let Some(&sz) = tab.view.layout.sizes.get(p) {
            let (w, h) = RenderRequest::full_pixels(sz, scale);
            info.push((p, w, h));
        }
    }
    let Some(&(first_page, fw, fh)) = info.first() else { return (None, None) };
    let warning = info
        .iter()
        .find(|&&(_, w, h)| u64::from(w) * u64::from(h) > LARGE_PIXELS)
        .map(|&(p, w, h)| t::img_export_size_warn((p + 1) as u64, w as u64, h as u64));
    let same = info.iter().all(|&(_, w, h)| w == fw && h == fh);
    let count = info.len() as u64;
    let summary = if same {
        t::img_export_summary_each(count, fw as u64, fh as u64)
    } else {
        t::img_export_summary_first(count, fw as u64, fh as u64, (first_page + 1) as u64)
    };
    (Some(summary), warning)
}

/// Ask where, then start the export.
fn choose(s: &mut App, tx: &mut Tx) {
    let Some(mode) = s.image_export.open else { return };
    if s.image_export.running.is_some() {
        return;
    }
    if !targets(s).is_ok_and(|p| !p.is_empty()) {
        s.image_export.pressed = true;
        return;
    }
    if mode == Mode::Embedded && (s.image_export.counting || s.image_export.count.is_none()) {
        return;
    }
    let pages = targets(s).unwrap_or_default();
    let count = match mode {
        Mode::Pages => pages.len(),
        Mode::Embedded => s.image_export.count.map_or(0, |(n, _)| n),
    };
    if count == 0 {
        s.image_export.pressed = true;
        return;
    }
    let Some(tab) = s.tab() else { return };
    let n = tab.doc.as_ref().map_or(0, |d| d.page_count());
    let Some(doc) = tab.doc.clone() else { return };
    let stem = tab.path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| tab.title.clone());
    let directory = if tab.edit.untitled { None } else { tab.path.parent().map(Path::to_path_buf) };
    let source = tab.path.clone();
    let digits = n.max(1).to_string().len();
    let st = &s.image_export;
    let input = JobInput {
        mode,
        doc,
        source,
        pages: pages.clone(),
        stem: stem.clone(),
        digits,
        format: st.format.min(2),
        dpi: DPI_VALUES[st.dpi_idx.min(3)],
        quality: st.quality,
        embed_format: st.embed_format.min(1),
        skip_small: st.skip_small,
    };
    let title = match mode {
        Mode::Pages => t::export_as_images(),
        Mode::Embedded => t::export_as_embedded_images(),
    };
    if count == 1 {
        let (file_name, filter) = match mode {
            Mode::Pages => {
                let fmt = input.page_format();
                (page_name(&stem, pages[0], digits, fmt.extension()), Some((fmt.filter_name(), fmt.extension())))
            }
            Mode::Embedded => {
                let base = t::image_file_name(&stem, 1);
                let name = if input.embed_format == 1 { format!("{base}.png") } else { base };
                (name, None)
            }
        };
        let mut options = FileDialogOptions { title: title.into(), file_name: Some(file_name), directory: directory.clone(), ..Default::default() };
        if let Some((name, ext)) = filter {
            options = options.filter(name, &[ext]);
        }
        crate::files::ask_save(tx, options, move |s: &mut App, target, _tx: &mut Tx| {
            start_job(s, input.clone(), make_file_sink(target), 1);
        });
        return;
    }
    if crate::files::SUPPORTS_FOLDERS {
        let options = FileDialogOptions { title: t::img_export_folder_title().into(), directory: directory.clone(), ..Default::default() };
        let names_pages = pages.clone();
        let fmt = input.page_format();
        let digits_for_names = digits;
        let stem_for_names = stem.clone();
        crate::files::ask_folder(tx, options, move |s: &mut App, folder, _tx: &mut Tx| {
            if mode == Mode::Pages {
                let names: Vec<String> = names_pages.iter().map(|&p| page_name(&stem_for_names, p, digits_for_names, fmt.extension())).collect();
                let existing = crate::files::existing_in_folder(&folder, &names);
                if existing > 0 {
                    let st = &mut s.image_export;
                    st.confirm_replace = Some((folder.clone(), existing));
                    st.pending_confirm = Some(PendingConfirm { input: input.clone(), sink: SinkSpec::Folder { dir: folder }, count, entries: None });
                    s.mark_dirty();
                    return;
                }
            }
            start_job(s, input.clone(), SinkSpec::Folder { dir: folder }, count);
        });
    } else {
        let file_name = match mode {
            Mode::Pages => format!("{stem} (images).zip"),
            Mode::Embedded => format!("{stem} (embedded images).zip"),
        };
        let options = FileDialogOptions { title: title.into(), file_name: Some(file_name), directory, ..Default::default() }.filter("ZIP", &["zip"]);
        crate::files::ask_save(tx, options, move |s: &mut App, target, _tx: &mut Tx| {
            start_job(s, input.clone(), make_file_sink(target), count);
        });
    }
}

fn next_job(s: &mut App) -> u64 {
    let st = &mut s.image_export;
    st.next_job += 1;
    st.next_job
}

fn start_job(s: &mut App, input: JobInput, sink: SinkSpec, count: usize) {
    let id = next_job(s);
    let cancel = CancelToken::new();
    let (tx, rx) = channel();
    let stop = cancel.clone();
    let worker = input.clone();
    let sink_kind = match &sink {
        SinkSpec::File { .. } => SinkKind::File,
        SinkSpec::Folder { dir } => SinkKind::Folder(dir.clone()),
    };
    crate::background::spawn("img-export", move || {
        let result = match worker.mode {
            Mode::Pages => match sink_kind {
                SinkKind::Folder(dir) => run_pages_folder(&worker, &dir, &stop, &tx),
                SinkKind::File => run_pages_file(&worker, &stop, &tx),
            },
            Mode::Embedded => match sink_kind {
                SinkKind::Folder(dir) => run_embedded_extract(&worker, count, &stop, &tx).map(|entries| Outcome::Entries { entries, folder: dir }),
                SinkKind::File => run_embedded_file(&worker, count, &stop, &tx),
            },
        };
        let _ = tx.send(Event::Done(result));
        crate::boot::wake();
    })
    .expect("spawn image export");
    let mode = input.mode;
    let st = &mut s.image_export;
    st.open = Some(mode);
    st.error = None;
    st.pressed = false;
    st.failed_pill = None;
    st.failed_detail = None;
    st.retry = None;
    st.confirm_replace = None;
    st.pending_confirm = None;
    st.done = None;
    st.done_timer = None;
    st.progress = (0, count.max(1));
    st.running = Some(Running { rx, cancel, mode, count, input, sink, writing: false, id });
    s.mark_dirty();
}

fn start_write_entries(s: &mut App, entries: Vec<(String, Vec<u8>)>, folder: PathBuf, input: JobInput, sink: SinkSpec, count: usize) {
    let id = next_job(s);
    let cancel = CancelToken::new();
    let (tx, rx) = channel();
    let stop = cancel.clone();
    let dir = folder.clone();
    let n = entries.len().max(1);
    crate::background::spawn("img-export-write", move || {
        let mut result: Result<Outcome, String> = Ok(Outcome::WrittenFolder { folder: dir.clone(), count });
        for (i, (name, bytes)) in entries.iter().enumerate() {
            if stop.is_cancelled() {
                result = Err(t::cancel().into());
                break;
            }
            let _ = tx.send(Event::Progress((i + 1).min(n), n));
            if let Err(e) = crate::files::write_in_folder(&dir, name, bytes) {
                result = Err(e);
                break;
            }
        }
        let _ = tx.send(Event::Done(result));
        crate::boot::wake();
    })
    .expect("spawn image export");
    let mode = input.mode;
    let st = &mut s.image_export;
    st.open = Some(mode);
    st.error = None;
    st.pressed = false;
    st.failed_pill = None;
    st.failed_detail = None;
    st.done = None;
    st.done_timer = None;
    st.progress = (0, n);
    st.running = Some(Running { rx, cancel, mode, count, input, sink, writing: false, id });
    s.mark_dirty();
}

fn render_error(e: reader_core::Error) -> String {
    if e.kind == reader_core::ErrorKind::IncompleteRender {
        return t::page_incomplete().into();
    }
    e.message
}

fn run_pages_folder(input: &JobInput, dir: &Path, cancel: &CancelToken, tx: &Sender<Event>) -> Result<Outcome, String> {
    let total = input.pages.len().max(1);
    let fmt = input.page_format();
    for (i, &p) in input.pages.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(t::cancel().into());
        }
        let _ = tx.send(Event::Progress((i + 1).min(total), total));
        let (bytes, _, _) = render_page_image(&input.doc, p, input.dpi, None, fmt, input.quality, cancel).map_err(render_error)?;
        let name = page_name(&input.stem, p, input.digits, fmt.extension());
        crate::files::write_in_folder(dir, &name, &bytes)?;
    }
    Ok(Outcome::WrittenFolder { folder: dir.to_path_buf(), count: input.pages.len() })
}

fn run_pages_file(input: &JobInput, cancel: &CancelToken, tx: &Sender<Event>) -> Result<Outcome, String> {
    let total = input.pages.len().max(1);
    let fmt = input.page_format();
    if input.pages.len() == 1 {
        let _ = tx.send(Event::Progress(1, 1));
        let (bytes, _, _) = render_page_image(&input.doc, input.pages[0], input.dpi, None, fmt, input.quality, cancel).map_err(render_error)?;
        return Ok(Outcome::File { bytes, count: 1 });
    }
    let mut entries = Vec::with_capacity(total);
    for (i, &p) in input.pages.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(t::cancel().into());
        }
        let _ = tx.send(Event::Progress((i + 1).min(total), total));
        let (bytes, _, _) = render_page_image(&input.doc, p, input.dpi, None, fmt, input.quality, cancel).map_err(render_error)?;
        entries.push((page_name(&input.stem, p, input.digits, fmt.extension()), bytes));
    }
    let bytes = bundle_zip(&entries).map_err(render_error)?;
    Ok(Outcome::File { bytes, count: entries.len() })
}

fn extract_for(input: &JobInput, count: usize, cancel: &CancelToken, tx: &Sender<Event>) -> Result<Vec<(String, Vec<u8>)>, String> {
    let insp = open_inspector(&input.doc, &input.source)?;
    if cancel.is_cancelled() {
        return Err(t::cancel().into());
    }
    let total = count.max(1);
    let _ = tx.send(Event::Progress(1, total));
    let entries = extract_embedded_images(&insp, &input.pages, input.embed_format == 1, input.skip_small, cancel).map_err(render_error)?;
    let _ = tx.send(Event::Progress(entries.len().max(total).max(1), entries.len().max(total).max(1)));
    Ok(entries)
}

fn run_embedded_extract(input: &JobInput, count: usize, cancel: &CancelToken, tx: &Sender<Event>) -> Result<Vec<(String, Vec<u8>)>, String> {
    extract_for(input, count, cancel, tx)
}

fn run_embedded_file(input: &JobInput, count: usize, cancel: &CancelToken, tx: &Sender<Event>) -> Result<Outcome, String> {
    let entries = extract_for(input, count, cancel, tx)?;
    if entries.is_empty() {
        return Err(t::embed_export_failed().to_string());
    }
    if entries.len() == 1 {
        let bytes = entries.into_iter().next().map(|(_, b)| b).unwrap_or_default();
        return Ok(Outcome::File { bytes, count: 1 });
    }
    let bytes = bundle_zip(&entries).map_err(render_error)?;
    Ok(Outcome::File { bytes, count: entries.len() })
}

fn finish_done(s: &mut App, count: usize, folder: Option<PathBuf>) {
    let now = Instant::now();
    let words = t::img_export_done(count as u64);
    let st = &mut s.image_export;
    st.running = None;
    st.progress = (0, 0);
    st.open = None;
    st.confirm_replace = None;
    st.pending_confirm = None;
    st.pressed = false;
    st.error = None;
    st.failed_pill = None;
    st.failed_detail = None;
    st.retry = None;
    st.done = Some((words, folder, now));
    st.done_timer = Some(Countdown::new(DONE_LIFE, now));
    s.mark_dirty();
}

fn fail_job(s: &mut App, run: Running, detail: String) {
    let mode = run.mode;
    let title = match mode {
        Mode::Pages => t::img_export_failed().to_string(),
        Mode::Embedded => t::embed_export_failed().to_string(),
    };
    let retry = Retry { mode, input: run.input, sink: run.sink, count: run.count };
    let st = &mut s.image_export;
    st.running = None;
    st.progress = (0, 0);
    st.open = None;
    st.confirm_replace = None;
    st.pending_confirm = None;
    st.pressed = false;
    st.error = Some(detail.clone());
    st.failed_detail = Some(detail);
    st.failed_pill = Some(title);
    st.retry = Some(retry);
    st.done = None;
    st.done_timer = None;
    s.mark_dirty();
}

fn handle_outcome(s: &mut App, run: Running, outcome: Outcome) {
    match outcome {
        Outcome::File { bytes, count } => {
            let target = match &run.sink {
                SinkSpec::File { target, .. } => Some(target.clone()),
                SinkSpec::Folder { .. } => None,
            };
            if let Some(target) = target {
                let id = run.id;
                let mut run = run;
                run.writing = true;
                run.count = count;
                s.image_export.running = Some(run);
                crate::files::write_target(&target, bytes, move |s, result| write_finished(s, id, result));
            } else {
                fail_job(s, run, t::img_export_failed().to_string());
            }
        }
        Outcome::WrittenFolder { folder, count } => finish_done(s, count, Some(folder)),
        Outcome::Entries { entries, folder } => {
            let names: Vec<String> = entries.iter().map(|(n, _)| n.clone()).collect();
            let existing = crate::files::existing_in_folder(&folder, &names);
            if existing > 0 {
                let st = &mut s.image_export;
                st.progress = (0, 0);
                st.confirm_replace = Some((folder.clone(), existing));
                st.pending_confirm = Some(PendingConfirm { input: run.input, sink: run.sink, count: run.count, entries: Some(entries) });
                s.mark_dirty();
            } else {
                start_write_entries(s, entries, folder, run.input, run.sink, run.count);
            }
        }
    }
}

fn write_finished(s: &mut App, id: u64, result: Result<(), String>) {
    let Some(run) = s.image_export.running.take() else { return };
    if run.id != id {
        s.image_export.running = Some(run);
        return;
    }
    s.image_export.progress = (0, 0);
    match result {
        Ok(()) => {
            let folder = run.sink.folder();
            finish_done(s, run.count, folder);
        }
        Err(e) => fail_job(s, run, e),
    }
}

/// Poll count and export workers, dispatching file writes on the UI thread. True when changed.
pub fn poll(s: &mut App) -> bool {
    let mut changed = false;
    let counted = s.image_export.count_rx.as_ref().and_then(|rx| rx.try_recv().ok());
    if let Some(result) = counted {
        let st = &mut s.image_export;
        st.count_rx = None;
        st.counting = false;
        match result {
            Ok(pair) => {
                st.count = Some(pair);
                st.error = None;
            }
            Err(e) => {
                st.count = Some((0, 0));
                st.error = Some(e);
            }
        }
        changed = true;
    }
    if let Some(timer) = &s.image_export.done_timer
        && timer.until.is_some_and(|until| Instant::now() >= until)
    {
        s.image_export.done = None;
        s.image_export.done_timer = None;
        changed = true;
    }
    let mut events = Vec::new();
    if let Some(run) = &s.image_export.running
        && !run.writing
    {
        while let Ok(ev) = run.rx.try_recv() {
            events.push(ev);
        }
    }
    for ev in events {
        match ev {
            Event::Progress(current, total) => {
                if s.image_export.running.as_ref().is_some_and(|r| !r.writing) {
                    s.image_export.progress = (current, total);
                    changed = true;
                }
            }
            Event::Done(result) => {
                let Some(run) = s.image_export.running.take() else { break };
                changed = true;
                match result {
                    Ok(outcome) => handle_outcome(s, run, outcome),
                    Err(e) => fail_job(s, run, e),
                }
                break;
            }
        }
    }
    changed
}

fn replace_cancel(s: &mut App) {
    let st = &mut s.image_export;
    st.confirm_replace = None;
    st.pending_confirm = None;
    s.mark_dirty();
}

fn replace_confirm(s: &mut App) {
    let Some((folder, _)) = s.image_export.confirm_replace.take() else { return };
    let Some(pending) = s.image_export.pending_confirm.take() else { return };
    if let Some(entries) = pending.entries {
        start_write_entries(s, entries, folder, pending.input, pending.sink, pending.count);
    } else {
        start_job(s, pending.input, pending.sink, pending.count);
    }
}

fn dismiss_error(s: &mut App) {
    let st = &mut s.image_export;
    st.failed_pill = None;
    st.failed_detail = None;
    st.retry = None;
    s.mark_dirty();
}

fn retry_export(s: &mut App, _tx: &mut Tx) {
    let Some(retry) = s.image_export.retry.take() else { return };
    s.image_export.failed_pill = None;
    s.image_export.failed_detail = None;
    s.image_export.open = Some(retry.mode);
    start_job(s, retry.input, retry.sink, retry.count);
}

fn dismiss_done(s: &mut App) {
    s.image_export.done = None;
    s.image_export.done_timer = None;
    s.mark_dirty();
}

fn range_bad(s: &App, st: &State) -> Option<String> {
    if !matches!(current_scope(s), ScopeKind::Range) {
        return None;
    }
    match targets(s) {
        Err(e) if st.pressed || !st.range.text.trim().is_empty() => Some(e),
        _ => None,
    }
}

fn quality_control(st: &State, k: &Kit) -> El {
    let q = st.quality;
    let head = row()
        .w_full()
        .justify_between()
        .child(text(t::img_export_quality()).font(k.ty.ui_medium).color(k.c.text_base))
        .child(text(q.to_string()).font(k.ty.ui.features(crate::chrome::TNUM)).color(k.c.text_muted));
    let slider = Slider::new("img-export-quality", f32::from(q))
        .range(1.0..=100.0)
        .step(1.0)
        .label(t::img_export_quality())
        .hide_label()
        .value_text(q.to_string())
        .width(448.0)
        .on_change(|s: &mut App, v, _done| {
            s.image_export.quality = v.round().clamp(1.0, 100.0) as u8;
            s.image_export.error = None;
        })
        .build(crate::chrome::switch_kit(k.dark));
    col().w_full().gap(4.0).child(head).child(slider)
}

fn embed_summary_text(st: &State) -> Option<String> {
    let (images, pages) = st.count?;
    if images == 0 {
        return None;
    }
    Some(if pages <= 1 {
        t::embed_summary_one_page(images as u64)
    } else {
        t::embed_summary(images as u64, pages as u64)
    })
}

pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(mode) = s.image_export.open else { return };
    if let Some((folder, count)) = &s.image_export.confirm_replace {
        let title = t::img_export_replace_title(*count as u64, folder.display());
        let body = col()
            .w_full()
            .px(16.0)
            .gap(12.0)
            .child(text(t::img_export_replace_about()).font(k.ty.ui).color(k.c.text_muted).wrap().w_full());
        let actions = row()
            .w_full()
            .padding(16.0)
            .gap(8.0)
            .justify_end()
            .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(replace_cancel).build(k).key("img-export-replace-cancel"))
            .child(Button::new(t::img_export_replace_btn()).variant(ButtonVariant::Submit).shortcut("↩").on_press(replace_confirm).build(k).key("img-export-replace-ok"));
        Dialog::new("img-export-replace", title)
            .close_button(false)
            .width(480.0)
            .fit()
            .open(true)
            .on_close(replace_cancel)
            .child(body)
            .child(actions)
            .build(k, layer);
        return;
    }
    let st = &s.image_export;
    let name = s.tab().map(|t| t.title.clone()).unwrap_or_default();
    let title = match mode {
        Mode::Pages => t::export_as_images(),
        Mode::Embedded => t::export_as_embedded_images(),
    };
    let busy = st.running.is_some();
    let scope_labels = scope_labels(s);
    let picked = st.pages.min(scope_labels.len().saturating_sub(1));
    let scope = SegmentedControl::new(&scope_labels, Some(picked))
        .width(None)
        .label(t::export_pages())
        .on_pick(|s: &mut App, i, tx: &mut Tx| {
            s.image_export.pages = i;
            s.image_export.error = None;
            s.image_export.pressed = false;
            if current_scope(s) == ScopeKind::Range {
                tx.focus_when_shown("img-export-range", false);
            }
            if s.image_export.open == Some(Mode::Embedded) {
                recount(s);
            }
        });
    let hide_pages = mode == Mode::Embedded
        && current_scope(s) == ScopeKind::All
        && st.count.is_some_and(|(n, _)| n == 0);
    let mut body = col().w_full().px(16.0).gap(12.0);
    if !hide_pages {
        body = body.child(Field::new().label(t::export_pages()).control(scope.build(k).key("img-export-pages")).build(k));
    }
    if current_scope(s) == ScopeKind::Range {
        let input = TextInput::new(&st.range)
            .label(t::export_range())
            .placeholder(t::export_range_example())
            .width(None)
            .on_edit(|s: &mut App| &mut s.image_export.range)
            .on_change(|s: &mut App, _tx: &mut Tx| {
                s.image_export.error = None;
                s.image_export.pressed = false;
                if s.image_export.open == Some(Mode::Embedded) {
                    recount(s);
                }
            })
            .on_submit(choose)
            .build(k)
            .key("img-export-range");
        body = body.child(input);
        if let Some(e) = range_bad(s, st) {
            body = body.child(text(e).font(k.ty.small).color(k.c.text_muted).wrap().w_full());
        }
    }
    match mode {
        Mode::Pages => {
            let format_pick = SegmentedControl::new(&FORMAT_LABELS, Some(st.format.min(2)))
                .width(None)
                .label(t::img_export_format())
                .on_pick(|s: &mut App, i, _tx: &mut Tx| {
                    s.image_export.format = i;
                    s.image_export.error = None;
                });
            body = body.child(Field::new().label(t::img_export_format()).control(format_pick.build(k).key("img-export-format")).build(k));
            let dpi_pick = SegmentedControl::new(&DPI_LABELS, Some(st.dpi_idx.min(3)))
                .width(None)
                .label(t::img_export_resolution())
                .on_pick(|s: &mut App, i, _tx: &mut Tx| {
                    s.image_export.dpi_idx = i;
                    s.image_export.error = None;
                });
            body = body.child(Field::new().label(t::img_export_resolution()).control(dpi_pick.build(k).key("img-export-dpi")).build(k));
            let quality_slot = match st.format {
                1 => quality_control(st, k),
                2 => text(t::img_export_webp_note()).font(k.ty.small).color(k.c.text_muted).wrap().w_full(),
                _ => col().w_full(),
            };
            body = body.child(col().w_full().h(46.0).justify_center().child(quality_slot));
            if let (Some(summary), warning) = pages_summary(s, st) {
                body = body.child(
                    text(summary)
                        .font(k.ty.ui_medium.features(crate::chrome::TNUM))
                        .color(k.c.text_base)
                        .wrap()
                        .w_full(),
                );
                if let Some(warning) = warning {
                    body = body.child(text(warning).font(k.ty.small).color(k.c.warning.fg).wrap().w_full());
                }
            }
        }
        Mode::Embedded => {
            let scope_all = current_scope(s) == ScopeKind::All;
            if !(scope_all && st.count.is_some_and(|(n, _)| n == 0)) {
                let formats = [t::embed_format_original().to_string(), FORMAT_LABELS[0].to_string()];
                let format_pick = SegmentedControl::new(&formats, Some(st.embed_format.min(1)))
                    .width(None)
                    .label(t::img_export_format())
                    .on_pick(|s: &mut App, i, _tx: &mut Tx| {
                        s.image_export.embed_format = i;
                        s.image_export.error = None;
                    });
                body = body.child(Field::new().label(t::img_export_format()).control(format_pick.build(k).key("embed-format")).build(k));
                body = body.child(
                    Checkbox::new(st.skip_small)
                        .label(t::embed_skip_small())
                        .on_toggle(|s: &mut App| {
                            s.image_export.skip_small = !s.image_export.skip_small;
                            s.image_export.error = None;
                            recount(s);
                        })
                        .build(k)
                        .key("embed-skip-small"),
                );
            }
            if st.counting {
                body = body.child(
                    text(t::embed_counting())
                        .font(k.ty.ui_medium.features(crate::chrome::TNUM))
                        .color(k.c.text_muted)
                        .w_full(),
                );
            } else if let Some((images, _)) = st.count {
                if images == 0 {
                    if scope_all {
                        body = body.child(
                            text(t::embed_empty_all())
                                .font(k.ty.ui_medium.features(crate::chrome::TNUM))
                                .color(k.c.text_muted)
                                .w_full(),
                        );
                    } else {
                        body = body.child(
                            text(t::embed_empty())
                                .font(k.ty.ui_medium.features(crate::chrome::TNUM))
                                .color(k.c.text_muted)
                                .w_full(),
                        );
                        body = body.child(
                            Button::new(t::embed_all_pages_btn())
                                .variant(ButtonVariant::Outline)
                                .on_press(|s: &mut App| {
                                    set_all_scope(s);
                                    s.image_export.error = None;
                                    recount(s);
                                })
                                .build(k)
                                .key("embed-all-pages"),
                        );
                    }
                } else if let Some(summary) = embed_summary_text(st) {
                    body = body.child(
                        text(summary)
                            .font(k.ty.ui_medium.features(crate::chrome::TNUM))
                            .color(k.c.text_base)
                            .wrap()
                            .w_full(),
                    );
                }
            }
        }
    }
    if let Some(e) = &st.error {
        body = body.child(crate::chrome::inline_error("img-export-error", e.clone(), k).w_full());
    }
    let total = match mode {
        Mode::Pages => targets(s).map_or(0, |p| p.len()),
        Mode::Embedded => st.count.map_or(0, |(n, _)| n),
    };
    let empty_embed = mode == Mode::Embedded && st.count.is_some_and(|(n, _)| n == 0);
    let empty_embed_all = empty_embed && current_scope(s) == ScopeKind::All;
    let label = if busy {
        let (cur, tot) = st.progress;
        t::img_export_progress(cur.max(1) as u64, tot.max(1) as u64)
    } else if total <= 1 {
        t::img_export_btn_one().to_string()
    } else {
        t::img_export_btn_many(total as u64)
    };
    let primary = crate::chrome::busy_button(&label, busy, ButtonVariant::Submit, k)
        .shortcut("↩")
        .on_press(choose)
        .build(k)
        .key("img-export-ok");
    let show_primary = match mode {
        Mode::Pages => true,
        Mode::Embedded => !empty_embed && !st.counting && st.count.is_some(),
    };
    let actions = if empty_embed_all {
        row()
            .w_full()
            .padding(16.0)
            .gap(8.0)
            .justify_end()
            .child(Button::new(t::close()).variant(ButtonVariant::Submit).shortcut("↩").on_press(close).build(k).key("img-export-close"))
    } else {
        row()
            .w_full()
            .padding(16.0)
            .gap(8.0)
            .justify_end()
            .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(close).build(k).key("img-export-cancel"))
            .children(show_primary.then_some(primary))
    };
    Dialog::new("img-export", title)
        .close_button(false)
        .description(name)
        .width(480.0)
        .fit()
        .open(true)
        .on_close(close)
        .child(body)
        .child(actions)
        .build(k, layer);
}

/// The last export succeeded: a neutral Countdown pill, with Show in folder on desktop.
pub fn pill(s: &App, k: &Kit) -> Option<El> {
    let (words, folder, _) = s.image_export.done.as_ref()?;
    let timer = s.image_export.done_timer.as_ref()?;
    let c = &k.c;
    let mut p = row()
        .key("img-export-done")
        .role("status")
        .min_h(28.0)
        .min_w(320.0)
        .pl(12.0)
        .pr(4.0)
        .gap(6.0)
        .radius(14.0)
        .clip_rounded(14.0)
        .center_y()
        .shrink()
        .fill(c.bg_base)
        .child(
            text(words.clone())
                .font(k.ty.small_medium.features(crate::chrome::TNUM))
                .color(c.text_muted)
                .wrap()
                .shrink()
                .min_w(0.0)
                .py(5.0),
        );
    if crate::files::SUPPORTS_FOLDERS && folder.is_some() {
        p = p.child(
            Button::new(t::img_export_show_folder())
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut App| {
                    if let Some((_, Some(dir), _)) = &s.image_export.done {
                        crate::files::open_folder_in_shell(dir);
                    }
                })
                .build(k)
                .key("img-export-show-folder"),
        );
    }
    p = p
        .child(
            IconButton::new(&ic::XMARK_SMALL)
                .variant(IconButtonVariant::GhostMuted)
                .help(t::close())
                .on_press(dismiss_done)
                .build(k)
                .key("img-export-done-close"),
        )
        .child(timer.line("img-export-done-time", 320.0, 14.0, k))
        .on_hover_change(|s: &mut App, over: bool, tx: &mut Tx| {
            if let Some(timer) = s.image_export.done_timer.as_mut() {
                timer.hover(over, tx);
            }
        });
    Some(row().w_full().px(16.0).justify_center().child(k.elevate(p, &k.elevation.floating)))
}

/// An export that failed: an error pill with Try again and Close.
pub fn error_pill(s: &App, k: &Kit) -> Option<El> {
    let title = s.image_export.failed_pill.clone()?;
    let about = s.image_export.failed_detail.clone().filter(|d| !d.is_empty());
    let fix = crate::chrome::fix("img-export-retry", t::img_export_try_again(), retry_export, k);
    Some(crate::chrome::error_pill(
        crate::chrome::Failed {
            key: "img-export-error",
            title,
            about,
            fix: Some(fix),
            details: None,
            close: dismiss_error,
        },
        k,
    ))
}
