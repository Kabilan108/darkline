//! Never losing work. Each edited tab's unsaved
//! operations go to a journal in the app's data folder (`reader_ops::edit::journal`) a second
//! after the last edit, written on a thread of its own; saving the document or discarding its
//! changes deletes it. After a crash or a kill, the next launch looks for journals once the first
//! page is up and offers each document's changes back: restoring opens the file as it is now and
//! replays them into the tab's history, unsaved, to review, undo or save. A file that changed on
//! disk since is said so, and restoring it is a choice, never automatic.

use reader_i18n::t;
use crate::app::App;
use reader_ops::edit::{EditDoc, Op};
use reader_ops::edit::journal::{self, Fit, Journal};
use rune::{El, Tx, Waker, col, row, text};
use rune_kit::{Button, ButtonVariant, Dialog, Kit};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use rune::time::Instant;
use std::time::Duration;

/// A journal is written this long after the last edit, and a stream of edits waits no longer
/// than `MOST`.
const QUIET: Duration = Duration::from_secs(1);
const MOST: Duration = Duration::from_secs(5);

/// A journal found at launch, offered back.
pub struct Found {
    pub file: PathBuf,
    pub journal: Journal,
    pub fit: Fit,
    /// The document's name as the dialog and its tab show it.
    pub name: String,
}

#[cfg(feature = "scanner")]
pub type WriteAck = Receiver<Result<(), String>>;

#[cfg(feature = "scanner")]
type AckSender = (Sender<Result<(), String>>, Option<Waker>);

enum Job {
    /// The tab's edits, as the file at `path` now stands (`appended`: it begins with the
    /// document as opened). Uses an incremental `journal::Log` when possible; deletes `replace`
    /// and acks `ack` only if writing succeeds.
    Write {
        dir: PathBuf,
        doc: Box<EditDoc>,
        path: PathBuf,
        appended: bool,
        replace: Option<PathBuf>,
        watch: Option<(u64, u64)>,
        #[cfg(feature = "scanner")]
        ack: Option<AckSender>,
    },
    Remove { dir: PathBuf, path: PathBuf },
    /// A journal found at launch that's done with, and the document's bytes as opened kept
    /// beside it, when nothing else still uses them (`Journal::of_saved`).
    Delete { file: PathBuf, base: Option<PathBuf> },
    Scan { dir: PathBuf, waker: Option<Waker>, back: Sender<Vec<Found>> },
    Flush(SyncSender<()>),
}

/// What's watched of one tab's editor.
struct Watch {
    /// The revision last confirmed written to disk (or found clean), and any revision in flight.
    written: u64,
    in_flight: Option<u64>,
    seen: u64,
    /// When the revision last changed, and when it first did since the last write.
    since: Option<Instant>,
    first: Option<Instant>,
}

#[derive(Default)]
pub struct Recovery {
    jobs: Option<Sender<Job>>,
    write_rx: Option<Receiver<(u64, u64, bool)>>,
    tabs: HashMap<u64, Watch>,
    scanned: bool,
    found_rx: Option<Receiver<Vec<Found>>>,
    /// Journals from a session that didn't end, and whether the question about them is open.
    pub found: Vec<Found>,
    pub offer: bool,
    /// Restores waiting for their tab's document to open.
    pending: Vec<(u64, Found)>,
    /// When each tab was last saved, as the toolbar says it.
    /// When each tab was saved last, in seconds since 1970 (shown in the current language).
    saved: HashMap<u64, u64>,
    /// A save that failed, and why: asked about in a dialog, never only logged.
    pub failed: Option<(u64, String)>,
    /// The tab whose save met a file another app changed since: asked about (changed_dialog).
    pub changed: Option<u64>,
    /// What a restore couldn't do (a title and why), asked about in a dialog: the sidebar,
    /// where edit errors go, may be closed.
    pub result: Option<(String, String)>,
}

fn dir(s: &App) -> Option<PathBuf> {
    // Tooling runs (snapshots, scripts) keep no journals, as they keep no session.
    s.use_session().then(|| s.dirs.as_ref().map(|d| d.data().join("recovery"))).flatten()
}

fn send(s: &mut App, job: Job) {
    if s.recovery.jobs.is_none() {
        let (tx, rx) = channel();
        let (res_tx, res_rx) = channel();
        if let Err(e) = std::thread::Builder::new().name("recovery".into()).spawn(move || worker(rx, res_tx)) {
            tracing::warn!("can't start keeping unsaved changes: {e}");
        }
        s.recovery.jobs = Some(tx);
        s.recovery.write_rx = Some(res_rx);
    }
    if let Some(tx) = &s.recovery.jobs {
        let _ = tx.send(job);
    }
}

struct OpenLog {
    log: journal::Log,
    tab: Option<u64>,
    base_hash: String,
    base_len: usize,
    appended: bool,
    file: PathBuf,
}

fn worker(rx: Receiver<Job>, results: Sender<(u64, u64, bool)>) {
    let mut logs: HashMap<PathBuf, OpenLog> = HashMap::new();
    while let Ok(job) = rx.recv() {
        match job {
            Job::Write {
                dir,
                doc,
                path,
                appended,
                replace,
                watch,
                #[cfg(feature = "scanner")]
                ack,
            } => {
                let base_data = doc.source(0).data();
                let base_len = base_data.len();
                let base_hash = journal::Identity::from_bytes(&path, base_data, 0).hash;
                let tab = watch.map(|(id, _)| id);
                let mut synced = false;
                if replace.is_none()
                    && tab.is_some()
                    && let Some(open) = logs.get_mut(&path)
                    && open.tab == tab
                    && open.appended == appended
                    && open.base_len == base_len
                    && open.base_hash == base_hash
                    && !open.log.worth_rewriting()
                    && open.file.exists()
                {
                    if open.log.sync(&doc).is_ok() {
                        synced = true;
                    } else {
                        logs.remove(&path);
                    }
                }
                let r: Result<PathBuf, String> = if synced {
                    Ok(logs[&path].file.clone())
                } else {
                    // Drop any open handle before creating/replacing the journal file (Windows).
                    logs.remove(&path);
                    Journal::of_saved(&doc, &path, appended, &dir).map_err(|e| e.to_string()).and_then(|j| {
                        let file = dir.join(journal::file_name(j.document_path()));
                        let log = journal::Log::create(&file, &j, doc.marks(), None).map_err(|e| reader_log::chain(&e))?;
                        logs.insert(path.clone(), OpenLog { log, tab, base_hash, base_len, appended, file: file.clone() });
                        Ok(file)
                    })
                };
                match &r {
                    Ok(written_file) => {
                        if let Some(old_file) = replace
                            && old_file != *written_file
                            && let Err(e) = std::fs::remove_file(&old_file)
                            && e.kind() != std::io::ErrorKind::NotFound
                        {
                            tracing::warn!("can't delete {}: {e}", old_file.display());
                        }
                    }
                    Err(e) => {
                        tracing::warn!("can't keep the unsaved changes of {}: {e}", path.display());
                    }
                }
                if let Some((tab_id, rev)) = watch {
                    let _ = results.send((tab_id, rev, r.is_ok()));
                }
                #[cfg(feature = "scanner")]
                if let Some((done, waker)) = ack {
                    let _ = done.send(r.map(|_| ()));
                    if let Some(w) = waker {
                        w();
                    }
                }
            }
            Job::Remove { dir, path } => {
                logs.remove(&path);
                if let Err(e) = journal::remove(&dir, &path) {
                    tracing::warn!("can't delete the recovery journal of {}: {e}", path.display());
                }
            }
            Job::Delete { file, base } => {
                logs.retain(|_, open| open.file != file);
                for f in std::iter::once(file).chain(base) {
                    if let Err(e) = std::fs::remove_file(&f)
                        && e.kind() != std::io::ErrorKind::NotFound
                    {
                        tracing::warn!("can't delete {}: {e}", f.display());
                    }
                }
            }
            Job::Scan { dir, waker, back } => {
                let _ = back.send(scan(&dir));
                if let Some(w) = waker {
                    w();
                }
            }
            Job::Flush(done) => {
                let _ = done.send(());
            }
        }
    }
}

/// The journals a session that didn't end left behind (one whose process still runs is another
/// window's). Each is moved under a name of its own, so a journal this session writes for the
/// same file can't replace it before it's answered.
fn scan(dir: &Path) -> Vec<Found> {
    let mut out = Vec::new();
    for file in journal::list(dir) {
        let j = match Journal::read(&file) {
            Ok(j) => j,
            Err(e) => {
                tracing::warn!("{}: {e}", file.display());
                continue;
            }
        };
        if j.pid != std::process::id() && alive(j.pid) {
            continue;
        }
        let file = if file.file_name().is_some_and(|n| n.to_string_lossy() == journal::file_name(j.document_path())) {
            let aside = file.with_extension(format!("{}.{}", j.written, journal::EXT));
            std::fs::rename(&file, &aside).map(|_| aside).unwrap_or(file)
        } else {
            file
        };
        let fit = j.fit();
        tracing::info!("unsaved changes found for {}: {} edit(s), {fit:?}", j.document_path().display(), j.ops.len());
        let name = shown_name(j.document_path());
        out.push(Found { file, journal: j, fit, name });
    }
    out.sort_by_key(|f| std::cmp::Reverse(f.journal.written));
    out
}

/// The bytes of a journal's document as opened, kept beside the journal (a save wrote over it).
fn base_beside(file: &Path, journal: &Journal) -> PathBuf {
    journal::base_file(file.parent().unwrap_or(Path::new(".")), journal.document_path())
}

/// A file's name; a document never saved (in the cache's untitled folder) by the name its tab had.
fn shown_name(path: &Path) -> String {
    if path.parent().and_then(Path::file_name).is_some_and(|d| d == "untitled") {
        return crate::scan::untitled_name(path).unwrap_or_else(|| t::untitled().into());
    }
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}

/// Whether process `pid` is running. One we may not ask about (another user's) counts as
/// running, so its files stay.
#[cfg(unix)]
pub(crate) fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 only asks whether the process exists.
    #[allow(unsafe_code)]
    let r = unsafe { libc::kill(pid as libc::pid_t, 0) };
    r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(windows)]
#[allow(unsafe_code)]
pub(crate) fn alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, GetLastError, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    // SAFETY: a handle opened only to read the exit code, and closed before returning.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return GetLastError() == ERROR_ACCESS_DENIED;
        }
        let mut code = 0;
        let running = GetExitCodeProcess(process, &mut code) != 0 && code == STILL_ACTIVE as u32;
        CloseHandle(process);
        running
    }
}

/// No processes to ask about (the browser): counts as running, so its files stay.
#[cfg(not(any(unix, windows)))]
pub(crate) fn alive(_pid: u32) -> bool {
    true
}

/// Journals edits that have settled, looks for old journals once the first page is up, and
/// finishes restores whose documents have opened. True when the view changed.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    // Nothing to do while reading (this runs every frame of a scroll).
    let r = &s.recovery;
    if r.scanned && r.found_rx.is_none() && r.pending.is_empty() && r.tabs.is_empty() && s.tabs.iter().all(|t| t.edit.editor.as_ref().is_none_or(|e| !journal::allowed(&e.doc))) {
        return false;
    }
    let Some(dir) = dir(s) else { return false };
    let mut changed = false;
    if !s.recovery.scanned && s.released {
        s.recovery.scanned = true;
        let (back, rx) = channel();
        s.recovery.found_rx = Some(rx);
        let waker = s.waker.clone();
        send(s, Job::Scan { dir: dir.clone(), waker, back });
    }
    if let Some(rx) = &s.recovery.found_rx
        && let Ok(found) = rx.try_recv()
    {
        s.recovery.found_rx = None;
        if !found.is_empty() {
            s.recovery.found = found;
            s.recovery.offer = true;
            changed = true;
        }
    }
    let now = Instant::now();
    let mut jobs = Vec::new();
    let mut requeue = Vec::new();
    let r = &mut s.recovery;
    if let Some(rx) = &r.write_rx {
        while let Ok((id, rev, ok)) = rx.try_recv() {
            if let Some(w) = r.tabs.get_mut(&id) {
                if w.in_flight == Some(rev) {
                    w.in_flight = None;
                }
                if ok {
                    w.written = rev;
                } else {
                    // Write failed: keep `written` unadvanced and retry after MOST.
                    w.since = Some(now);
                    w.first.get_or_insert(now);
                }
            }
        }
    }
    r.tabs.retain(|id, _| s.tabs.iter().any(|t| t.id == *id && t.edit.editor.is_some()));
    for tab in &s.tabs {
        let Some(ed) = &tab.edit.editor else { continue };
        // Never in clear: an encrypted document's edits aren't journaled (journal::allowed).
        if !journal::allowed(&ed.doc) {
            continue;
        }
        let w = r.tabs.entry(tab.id).or_insert_with(|| Watch { written: 0, in_flight: None, seen: 0, since: None, first: None });
        let rev = ed.doc.revision();
        if rev == w.written || w.in_flight == Some(rev) {
            (w.since, w.first) = (None, None);
            continue;
        }
        if rev != w.seen || w.since.is_none() {
            w.seen = rev;
            w.since = Some(now);
            w.first.get_or_insert(now);
        }
        let at = (w.since.unwrap_or(now) + QUIET).min(w.first.unwrap_or(now) + MOST);
        if now >= at {
            if tab.edit.dirty() {
                jobs.push(Job::Write {
                    dir: dir.clone(),
                    doc: Box::new(ed.doc.clone()),
                    path: tab.path.clone(),
                    appended: !ed.rebased,
                    replace: None,
                    watch: Some((tab.id, rev)),
                    #[cfg(feature = "scanner")]
                    ack: None,
                });
                (w.in_flight, w.since, w.first) = (Some(rev), None, None);
            } else {
                if let Some(other_id) = s.tabs.iter().find(|t| t.id != tab.id && t.path == tab.path && t.edit.dirty() && t.edit.editor.as_ref().is_some_and(|e| journal::allowed(&e.doc))).map(|t| t.id) {
                    requeue.push(other_id);
                } else {
                    jobs.push(Job::Remove { dir: dir.clone(), path: tab.path.clone() });
                }
                (w.written, w.in_flight, w.since, w.first) = (rev, None, None, None);
            }
        } else {
            tx.wake_after(at - now);
        }
    }
    for other_id in requeue {
        s.recovery.tabs.remove(&other_id);
    }
    for j in jobs {
        send(s, j);
    }
    changed | finish_restores(s, &dir)
}

/// Restores whose tab has its document now.
fn finish_restores(s: &mut App, dir: &Path) -> bool {
    let mut changed = false;
    let mut i = 0;
    while i < s.recovery.pending.len() {
        let id = s.recovery.pending[i].0;
        match s.tabs.iter().position(|t| t.id == id) {
            Some(t) if s.tabs[t].doc.is_none() && s.tabs[t].error.is_none() => i += 1,
            Some(t) if s.tabs[t].doc.is_some() => {
                let (_, found) = s.recovery.pending.remove(i);
                restore_now(s, t, found, dir);
                changed = true;
            }
            // The document didn't open, or its tab was closed: the journal stays for next time.
            _ => {
                s.recovery.pending.remove(i);
            }
        }
    }
    changed
}

fn restore_now(s: &mut App, i: usize, found: Found, dir: &Path) {
    let path = s.tabs[i].path.clone();
    let name = s.tabs[i].title.clone();
    let failed = |s: &mut App, words: String| s.recovery.result = Some((t::recovery_failed_title().into(), words));
    // Edits of its own (an untitled document is unsaved by being untitled, not by edits).
    if s.tabs[i].edit.editor.as_ref().is_some_and(|e| !e.doc.history().is_empty()) {
        failed(s, t::recovery_own_changes(&name));
        return;
    }
    let j = &found.journal;
    let mut doc = match j.open(crate::edit::document::password(&path).as_deref()) {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!("can't open {} to restore its changes: {e}", path.display());
            failed(s, t::recovery_cant(&name, reason(&e, None, 0)));
            return;
        }
    };
    let (keys, ckeys) = (doc.page_keys(), doc.content_keys());
    let (n, err) = j.replay(&mut doc);
    tracing::info!("restored {n} of {} unsaved change(s) to {}", j.ops.len(), path.display());
    // The engine's words for the log; the person's for the dialog.
    let why = err.map(|e| {
        tracing::warn!("restoring {}: change {} of {} doesn't apply: {e}", path.display(), n + 1, j.ops.len());
        reason(&e, j.ops.get(n), doc.page_count())
    });
    // A zero-op journal is valid (undo-to-original after a save, or a 1-page untitled scan):
    // only fail when there were operations to replay and none applied.
    if n == 0 && !j.ops.is_empty() {
        failed(s, match why {
            Some(w) => t::recovery_none_apply_because(&name, w),
            None => t::recovery_none_apply(&name),
        });
        return;
    }
    let rev = doc.revision();
    // The file may no longer begin with the bytes the edits replay on (a save wrote it whole
    // since): then it's written whole from them, and the journal keeps them as they were.
    let rebased = found.journal.path.is_some();
    let saved_file = found.journal.disk.as_ref().map(|d| (d.size, d.mtime));
    // If disk holds a later saved state (rewrite/Save As, or an incremental save appended past
    // the base), state 0 does not match disk — keep the restored tab dirty (e.g. undo-to-original).
    let disk_differs = j.path.is_some() || j.disk.as_ref().is_some_and(|d| !d.same(&j.file));
    let saved = if disk_differs { u64::MAX } else { 0 };
    if !crate::edit::restore_with_saved(s, i, doc, saved, rebased, saved_file, keys, ckeys) {
        return;
    }
    if let Some(w) = why {
        s.recovery.result = Some((t::recovery_partial_title().into(), t::recovery_some_apply(j.ops.len() as u64, n, w)));
    }
    // Journaled again under the file's own name; delete `found.file` only if the new write
    // succeeds (keeping any .base beside it until saved or discarded).
    if let Some(ed) = &s.tabs[i].edit.editor {
        let tab_id = s.tabs[i].id;
        let job = Job::Write {
            dir: dir.to_path_buf(),
            doc: Box::new(ed.doc.clone()),
            path: path.clone(),
            appended: !ed.rebased,
            replace: Some(found.file),
            watch: Some((tab_id, rev)),
            #[cfg(feature = "scanner")]
            ack: None,
        };
        s.recovery.tabs.insert(tab_id, Watch { written: u64::MAX, in_flight: Some(rev), seen: rev, since: None, first: None });
        send(s, job);
    }
}

/// Why a change didn't apply, in the person's words: a page it touches that's past the document's
/// end now (`pages`), something it edits that's gone, or the file having changed. The engine's
/// error (English, technical) goes only to the log.
fn reason(e: &reader_core::Error, op: Option<&Op>, pages: usize) -> String {
    use reader_core::ErrorKind as K;
    let touched: Vec<usize> = match op {
        Some(Op::Rotate { pages, .. } | Op::Uncrop { pages } | Op::Resize { pages, .. } | Op::StampImage { pages, .. }) => pages.clone(),
        Some(Op::Crop { boxes }) => boxes.iter().map(|b| b.0).collect(),
        Some(Op::Stamp { items, .. }) => items.iter().map(|i| i.0).collect(),
        Some(Op::RepeatStamp { page, pages: p, .. }) => std::iter::once(*page).chain(p.iter().copied()).collect(),
        Some(Op::Redact { areas, .. }) => areas.iter().map(|a| a.0).collect(),
        Some(Op::DeleteAnnots { items }) => items.iter().map(|i| i.0).collect(),
        Some(
            Op::AddMarkup { page, .. }
            | Op::EditMarkup { page, .. }
            | Op::AddSignature { page, .. }
            | Op::SetAnnotRect { page, .. }
            | Op::AddImage { page, .. }
            | Op::MoveImage { page, .. }
            | Op::RemoveImage { page, .. }
            | Op::MovePageImage { page, .. }
            | Op::RemovePageImage { page, .. }
            | Op::EditText { page, .. }
            | Op::EditBlock { page, .. }
            | Op::CloseUp { page, .. }
            | Op::Draw { page, .. }
            | Op::AddText { page, .. },
        ) => vec![*page],
        _ => Vec::new(),
    };
    if let Some(p) = touched.into_iter().find(|&p| p >= pages).filter(|_| op.is_some()) {
        return t::recovery_reason_page(p + 1);
    }
    match (e.kind, op) {
        (K::Io | K::InvalidPdf | K::Encrypted, None) => t::recovery_reason_unreadable().into(),
        (
            _,
            Some(
                Op::EditMarkup { .. }
                | Op::DeleteAnnots { .. }
                | Op::SetAnnotRect { .. }
                | Op::MoveImage { .. }
                | Op::RemoveImage { .. }
                | Op::MovePageImage { .. }
                | Op::RemovePageImage { .. }
                | Op::EditText { .. }
                | Op::EditBlock { .. }
                | Op::CloseUp { .. }
                | Op::SetFields { .. },
            ),
        ) => t::recovery_reason_gone().into(),
        _ => t::recovery_reason_changed().into(),
    }
}

/// "Some changes couldn't be restored": what was and wasn't, and why.
pub fn result_dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some((title, words)) = &s.recovery.result else { return };
    let close = |s: &mut App| s.recovery.result = None;
    let actions = row().w_full().padding(16.0).gap(8.0).child(rune::el().grow(1.0)).child(Button::new(t::ok()).variant(ButtonVariant::Submit).shortcut("↩").on_press(close).build(k).key("result-ok").default_button());
    Dialog::new("recovery-result", title.clone())
        .close_label(t::close())
        .description(words.clone())
        .width(460.0)
        .fit()
        .open(true)
        .on_close(close)
        .child(actions)
        .build(k, layer);
}

/// Tab `i` was saved to its file: its journal goes and the toolbar says when.
/// Remove the journal for `path` unless another open tab for the same file still has dirty
/// journaled edits, in which case clear its watch entry so it re-writes the journal cleanly.
fn remove_or_requeue(s: &mut App, id: u64, path: PathBuf) {
    if let Some(other_id) = s.tabs.iter().find(|t| t.id != id && t.path == path && t.edit.dirty() && t.edit.editor.as_ref().is_some_and(|e| journal::allowed(&e.doc))).map(|t| t.id) {
        s.recovery.tabs.remove(&other_id);
    } else if let Some(dir) = dir(s) {
        send(s, Job::Remove { dir, path });
    }
}

pub fn saved(s: &mut App, i: usize) {
    let Some(tab) = s.tabs.get(i) else { return };
    let (id, path) = (tab.id, tab.path.clone());
    s.recovery.saved.insert(id, now());
    s.recovery.failed = None;
    s.recovery.tabs.remove(&id);
    remove_or_requeue(s, id, path);
}

/// Saving tab `i` failed: the file is as it was and the edits stay (journaled); the dialog says
/// so, unless the unsaved-changes question, which shows the error itself, is open.
pub fn save_failed(s: &mut App, i: usize, why: &str) {
    if let Some(tab) = s.tabs.get(i) {
        s.recovery.failed = Some((tab.id, why.to_string()));
    }
}

/// Saving tab `i` met its file changed by another app since the edits were made on it: nothing
/// was written, the edits stay (journaled), and the person chooses (changed_dialog).
pub fn file_changed(s: &mut App, i: usize) {
    if let Some(tab) = s.tabs.get(i) {
        s.recovery.changed = Some(tab.id);
        s.recovery.failed = None;
        s.edit.error = None;
    }
}

/// "Another app changed “…”": saving would replace what that app wrote, so the person chooses:
/// a copy (both versions kept), their version over it, or the file as it is now (their changes
/// discarded). A close or quit waiting on the save goes on after any of those, and stops at
/// Cancel.
pub fn changed_dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(id) = s.recovery.changed else { return };
    let Some(tab) = s.tabs.iter().find(|t| t.id == id) else { return };
    // Two rows, so four buttons fit in the longest languages: letting the edits go or not
    // deciding yet, then the ways to keep them, the default last (bottom right, where the
    // close prompt has its own; its key tip shows below the dialog, over none of its buttons).
    let other = row()
        .w_full()
        .px(16.0)
        .pt(16.0)
        .gap(8.0)
        .child(
            Button::new(t::discard_changes())
                .variant(ButtonVariant::Danger)
                .on_press(|s: &mut App, tx: &mut Tx| changed_answer(s, tx, Answer::Discard))
                .build(k)
                .key("changed-discard"),
        )
        .child(rune::el().grow(1.0))
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(|s: &mut App, _: &mut Tx| changed_cancel(s)).build(k).key("changed-cancel"));
    let keep = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .child(rune::el().grow(1.0))
        .child(Button::new(t::save_anyway()).variant(ButtonVariant::Ghost).on_press(|s: &mut App, tx: &mut Tx| changed_answer(s, tx, Answer::Over)).build(k).key("changed-save-anyway"))
        .child(Button::new(t::save_copy()).variant(ButtonVariant::Submit).shortcut("↩").on_press(|s: &mut App, tx: &mut Tx| changed_answer(s, tx, Answer::Copy)).build(k).key("changed-save-copy").default_button().autofocus());
    let mut d = Dialog::new("file-changed", t::file_changed(&tab.title))
        .close_button(false)
        .description(t::file_changed_about())
        .width(500.0)
        .fit()
        .open(true)
        // Esc or a click outside cancels as Cancel does.
        .on_close(changed_cancel);
    if let Some(e) = &s.edit.error {
        d = d.child(row().w_full().px(16.0).child(crate::chrome::inline_error("changed-error", e.clone(), k).grow(1.0)));
    }
    d.child(other).child(keep).build(k, layer);
}

#[derive(Clone, Copy)]
enum Answer {
    Copy,
    Over,
    Discard,
}

fn changed_answer(s: &mut App, tx: &mut Tx, answer: Answer) {
    let Some(id) = s.recovery.changed else { return };
    let Some(i) = s.tabs.iter().position(|t| t.id == id) else {
        s.recovery.changed = None;
        return;
    };
    match answer {
        // The question stays until the copy is written (a picker cancelled leaves it).
        Answer::Copy => {
            if i != s.active {
                s.activate(i);
            }
            crate::edit::save_as_then(s, tx, changed_settled);
            return;
        }
        Answer::Over => {
            if !crate::edit::save_over(s, i) {
                // Why, under the question (edit.error), which stays; if save_over instead opened
                // the signed-copy prompt or an inline commit error (no edit.error), dismiss this
                // modal so that prompt is visible.
                s.recovery.failed = None;
                if s.edit.error.is_none() {
                    changed_cancel(s);
                }
                return;
            }
        }
        Answer::Discard => {
            let path = s.tabs[i].path.clone();
            if !crate::edit::reload::from_disk(s, i, path) {
                s.edit.error = Some(t::open_unreadable().into());
                return;
            }
            s.edit.error = None;
        }
    }
    changed_settled(s, tx);
}

/// The changed file's question is answered: a close or quit waiting on the save goes on.
fn changed_settled(s: &mut App, tx: &mut Tx) {
    s.recovery.changed = None;
    if let Some(closing) = s.edit.closing.take() {
        crate::edit::go_on(s, closing, tx);
    }
}

fn changed_cancel(s: &mut App) {
    s.recovery.changed = None;
    s.edit.error = None;
    crate::edit::cancel_closing(s);
}

/// "Couldn't save": why, that nothing was lost, and Save As… to put it somewhere else.
pub fn failed_dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some((id, why)) = &s.recovery.failed else { return };
    if s.edit.closing.is_some() {
        return;
    }
    let Some(tab) = s.tabs.iter().find(|t| t.id == *id) else { return };
    let close = |s: &mut App| s.recovery.failed = None;
    let actions = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .child(rune::el().grow(1.0))
        .child(
            Button::new(t::save_as())
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App, tx: &mut Tx| {
                    s.recovery.failed = None;
                    crate::edit::save_as_dialog(s, tx);
                })
                .build(k)
                .key("failed-save-as"),
        )
        .child(Button::new(t::ok()).variant(ButtonVariant::Submit).shortcut("↩").on_press(close).build(k).key("failed-ok").default_button());
    Dialog::new("save-failed", t::save_failed(&tab.title)).close_label(t::close())
        .description(t::save_failed_about())
        .width(460.0)
        .fit()
        .open(true)
        .on_close(close)
        .child(text(why.clone()).font(k.ty.small).color(k.c.text_muted).wrap_anywhere().w_full().px(16.0).key("failed-why"))
        .child(actions)
        .build(k, layer);
}

/// Tab `i`'s changes were discarded (Don't Save): its journal goes.
pub fn discard(s: &mut App, i: usize) {
    let Some(tab) = s.tabs.get(i) else { return };
    let (id, path) = (tab.id, tab.path.clone());
    s.recovery.tabs.remove(&id);
    remove_or_requeue(s, id, path);
}

/// Journal tab `i`'s edits now rather than after a quiet second, and say when it's on disk: a
/// scanned page shows only once it's there (scan.rs). `None` when there is no journal to wait
/// for (tooling runs keep none; an encrypted document's edits aren't journaled).
#[cfg(feature = "scanner")]
pub fn write_now(s: &mut App, i: usize) -> Option<WriteAck> {
    let dir = dir(s)?;
    let tab = s.tabs.get(i)?;
    let ed = tab.edit.editor.as_ref()?;
    if !journal::allowed(&ed.doc) {
        return None;
    }
    let (id, rev, path, appended) = (tab.id, ed.doc.revision(), tab.path.clone(), !ed.rebased);
    let (done, rx) = channel();
    let waker = s.waker.clone();
    let job = Job::Write {
        dir,
        doc: Box::new(ed.doc.clone()),
        path,
        appended,
        replace: None,
        watch: Some((id, rev)),
        ack: Some((done, waker)),
    };
    let w = s.recovery.tabs.entry(id).or_insert_with(|| Watch { written: u64::MAX, in_flight: None, seen: 0, since: None, first: None });
    (w.in_flight, w.seen, w.since, w.first) = (Some(rev), rev, None, None);
    send(s, job);
    Some(rx)
}

/// Waits (up to two seconds) for the journals queued so far: before the app quits.
pub fn flush(s: &App) {
    if let Some(tx) = &s.recovery.jobs {
        let (done, wait) = sync_channel(1);
        if tx.send(Job::Flush(done)).is_ok() {
            let _ = wait.recv_timeout(Duration::from_secs(2));
        }
    }
}

/// "Saved 14:32" in the toolbar, while the tab has nothing unsaved since.
pub fn receipt(s: &App, k: &Kit) -> Option<El> {
    let tab = s.tab()?;
    let at = s.recovery.saved.get(&tab.id).filter(|_| !tab.edit.dirty())?;
    Some(text(t::saved_at(local_hhmm_of(*at))).font(k.ty.small).color(k.c.text_faint).ml(6.0).key("saved-receipt"))
}

fn restore(s: &mut App, idx: usize) {
    if idx >= s.recovery.found.len() {
        return;
    }
    let found = s.recovery.found.remove(idx);
    let path = found.journal.document_path().to_path_buf();
    s.open_path(path.clone());
    // A document that was never saved (a scan, dropped images) lives in the cache's untitled
    // folder: it comes back untitled, so Save asks where.
    let untitled = s.dirs.as_ref().map(|d| d.cache().join("untitled")).is_some_and(|u| path.starts_with(&u));
    if let Some(t) = s.tabs.iter_mut().find(|t| t.path == path || std::fs::canonicalize(&path).is_ok_and(|p| p == t.path)) {
        if untitled {
            t.edit.untitled = true;
            t.title = found.name.clone();
        }
        s.recovery.pending.push((t.id, found));
    }
    s.recovery.offer = !s.recovery.found.is_empty();
}

fn discard_found(s: &mut App, idx: usize) {
    if idx >= s.recovery.found.len() {
        return;
    }
    let found = s.recovery.found.remove(idx);
    tracing::info!("unsaved changes to {} discarded", found.journal.document_path().display());
    let doc_path = found.journal.document_path().to_path_buf();
    let keep_base = s.recovery.found.iter().any(|other| other.journal.document_path() == doc_path);
    let base = (!keep_base).then(|| base_beside(&found.file, &found.journal));
    send(s, Job::Delete { base, file: found.file });
    s.recovery.offer = !s.recovery.found.is_empty();
}

/// "Restore unsaved changes?": one row per document, with what changed since.
pub fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    if !s.recovery.offer || s.recovery.found.is_empty() || s.recovery.result.is_some() {
        return;
    }
    let mut rows = col().key("recovery-rows").w_full().px(16.0).pb(16.0).gap(4.0);
    for (i, f) in s.recovery.found.iter().enumerate() {
        let j = &f.journal;
        let name = f.name.clone();
        let n = j.ops.len();
        let what = t::recovery_changes_from(n as u64, local_hhmm_of(j.written));
        let mut words = col().gap(2.0).grow(1.0).shrink().min_w(0.0).child(text(name).font(k.ty.ui_medium).color(k.c.text_strong).truncate_middle()).child(text(what).font(k.ty.small).color(k.c.text_faint));
        let restore_label = match &f.fit {
            Fit::Same => Some(t::recovery_restore()),
            Fit::Changed(_) => Some(t::recovery_restore_anyway()),
            Fit::Missing => None,
        };
        let warning = match &f.fit {
            Fit::Same => None,
            Fit::Changed(_) => Some(t::recovery_file_changed()),
            Fit::Missing => Some(t::recovery_file_missing()),
        };
        if let Some(w) = warning {
            words = words.child(text(w).font(k.ty.small).color(k.c.danger.fg).wrap().w_full());
        }
        let mut line = row().key(format!("found-{i}")).w_full().min_h(52.0).py(6.0).gap(8.0).center_y().child(words);
        line = line.child(Button::new(t::recovery_discard()).variant(ButtonVariant::Ghost).on_press(move |s: &mut App| discard_found(s, i)).build(k).key(format!("discard-{i}")));
        if let Some(label) = restore_label {
            line = line.child(Button::new(label).variant(if matches!(f.fit, Fit::Same) { ButtonVariant::Neutral } else { ButtonVariant::Outline }).on_press(move |s: &mut App| restore(s, i)).build(k).key(format!("restore-{i}")));
        }
        rows = rows.child(line);
    }
    Dialog::new("recovery", t::recovery_title()).close_label(t::close())
        .description(t::recovery_about(crate::brand::NAME))
        .width(500.0)
        .fit()
        .open(true)
        .on_close(|s: &mut App| s.recovery.offer = false)
        .child(rows)
        .build(k, layer);
}

fn now() -> u64 {
    rune::time::system_now().duration_since(rune::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(not(unix))]
fn utc_datetime(secs: u64) -> (i32, u32, u32, u32, u32) {
    let (days, rem) = ((secs / 86400) as i64, secs % 86400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as i32;
    (y, m, d, (rem / 3600) as u32, (rem / 60 % 60) as u32)
}

/// Local calendar date and time `(year, month, day, hour, minute)` from Unix seconds.
pub(crate) fn local_datetime(secs: u64) -> (i32, u32, u32, u32, u32) {
    #[cfg(unix)]
    {
        let t = secs as libc::time_t;
        // SAFETY: localtime_r writes only into `tm`.
        #[allow(unsafe_code)]
        let tm = unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&t, &mut tm);
            tm
        };
        (tm.tm_year + 1900, tm.tm_mon as u32 + 1, tm.tm_mday as u32, tm.tm_hour as u32, tm.tm_min as u32)
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
        use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
        let ft = (secs + 11_644_473_600) * 10_000_000;
        let ft = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
        // SAFETY: the structures are plain data the calls fill in.
        #[allow(unsafe_code)]
        unsafe {
            let (mut utc, mut local): (SYSTEMTIME, SYSTEMTIME) = (std::mem::zeroed(), std::mem::zeroed());
            if FileTimeToSystemTime(&ft, &mut utc) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) != 0 {
                return (local.wYear.into(), local.wMonth.into(), local.wDay.into(), local.wHour.into(), local.wMinute.into());
            }
        }
        utc_datetime(secs)
    }
    // The browser's own time zone (the system's), as its `Date` keeps it: the page has no other.
    // UTC as worked out here for a time `Date` can't hold.
    #[cfg(target_arch = "wasm32")]
    {
        let d = js_sys::Date::new(&(secs as f64 * 1000.0).into());
        if d.get_time().is_nan() {
            return utc_datetime(secs);
        }
        (d.get_full_year() as i32, d.get_month() + 1, d.get_date(), d.get_hours(), d.get_minutes())
    }
    #[cfg(not(any(unix, windows, target_arch = "wasm32")))]
    {
        utc_datetime(secs)
    }
}

/// `14:32`, local time, from seconds since 1970.
/// The local time of day at `secs`, as the current language's clock shows it.
fn local_hhmm_of(secs: u64) -> String {
    let (_, _, _, h, mi) = local_datetime(secs);
    reader_i18n::time(h, mi)
}

#[cfg(test)]
mod tests {
    use super::*;
    use reader_ops::Bytes;
    use reader_ops::edit::{self, SaveMode, SaveOptions};
    use std::sync::Arc;

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("reader-recovery-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// D-06: a valid zero-op journal (undo-to-original after a save) must restore cleanly and stay
    /// dirty because disk holds the saved state, not state 0.
    #[test]
    fn zero_op_journal_restores_and_stays_dirty_when_disk_differs() {
        let dir = temp_dir("zero-op");
        let pdf_path = dir.join("doc.pdf");
        std::fs::write(&pdf_path, edit::blank_pdf(200.0, 300.0)).unwrap();
        let pdf_path = std::fs::canonicalize(&pdf_path).unwrap();

        let mut doc = edit::open(Arc::new(Bytes::open(&pdf_path).unwrap()), None, Some(&pdf_path)).unwrap();
        doc.apply(Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
        doc.save(&pdf_path, true, &SaveOptions { mode: SaveMode::Rewrite, ..Default::default() }).unwrap();
        doc.undo().unwrap();
        assert!(doc.history().is_empty());

        let j = Journal::of_saved(&doc, &pdf_path, false, &dir).unwrap();
        let file = j.write(&dir).unwrap();
        let found = Found { file, fit: j.fit(), name: "doc.pdf".into(), journal: j };

        let mut s = crate::app::init_headless();
        s.tabs.clear();
        s.open_path(pdf_path.clone());
        let i = s.tabs.iter().position(|t| t.path == pdf_path).unwrap();
        restore_now(&mut s, i, found, &dir);
        flush(&s);

        assert!(s.recovery.result.is_none(), "zero-op journal must not be rejected: {:?}", s.recovery.result);
        assert!(s.tabs[i].edit.editor.is_some());
        assert!(s.tabs[i].edit.dirty(), "restored undo-to-original state must remain dirty");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// D-07: if writing a replacement journal fails, the worker must keep the prior journal file
    /// intact and send Err on the scan ack channel rather than falsely reporting success.
    #[test]
    fn failed_journal_write_keeps_prior_journal_and_nacks() {
        let dir = temp_dir("write-fail");
        let pdf_path = dir.join("doc.pdf");
        std::fs::write(&pdf_path, edit::blank_pdf(200.0, 300.0)).unwrap();
        let prior = dir.join("prior.journal");
        std::fs::write(&prior, b"previous-valid-journal").unwrap();
        // A regular file where a directory is expected makes creating the new journal fail cleanly.
        let bad_dir = dir.join("not-a-dir");
        std::fs::write(&bad_dir, b"file").unwrap();

        let mut doc = edit::open(Arc::new(Bytes::open(&pdf_path).unwrap()), None, Some(&pdf_path)).unwrap();
        doc.apply(Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();

        let mut s = crate::app::init_headless();
        #[cfg(feature = "scanner")]
        let (ack_tx, ack_rx) = channel();
        send(
            &mut s,
            Job::Write {
                dir: bad_dir,
                doc: Box::new(doc),
                path: pdf_path,
                appended: true,
                replace: Some(prior.clone()),
                watch: Some((1, 1)),
                #[cfg(feature = "scanner")]
                ack: Some((ack_tx, None)),
            },
        );
        flush(&s);

        assert!(prior.exists(), "prior valid journal must not be deleted when replacement write fails");
        assert_eq!(s.recovery.write_rx.as_ref().unwrap().try_recv().unwrap(), (1, 1, false));
        #[cfg(feature = "scanner")]
        assert!(ack_rx.try_recv().unwrap().is_err(), "failed journal write must not ack Ok");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #529: a launch that reopens no tabs (and keeps no recent files) still offers back the
    /// unsaved changes a crash left: their journals are found on their own, not through the session.
    #[test]
    fn crash_journals_are_offered_without_reopening_tabs() {
        let dir = temp_dir("no-reopen");
        let pdf_path = dir.join("doc.pdf");
        std::fs::write(&pdf_path, edit::blank_pdf(200.0, 300.0)).unwrap();
        let mut doc = edit::open(Arc::new(Bytes::open(&pdf_path).unwrap()), None, Some(&pdf_path)).unwrap();
        doc.apply(Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
        Journal::of(&doc, 0).unwrap().write(&dir).unwrap();
        crate::config::with_test("version = 1\nreopen-documents = false\nrecent-files = false\n", || {
            let saved = crate::session::Session { tabs: vec![crate::session::SavedTab { path: pdf_path.clone(), ..Default::default() }], ..Default::default() };
            assert!(crate::session::for_launch(saved).tabs.is_empty());
            let found = scan(&dir);
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].journal.document_path(), pdf_path.as_path());
            assert_eq!(found[0].journal.edits(), 1);
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// D-12: sequential edits to the same document append incrementally through journal::Log and
    /// decode back with every operation intact.
    #[test]
    fn incremental_journal_syncs_multiple_edits() {
        let dir = temp_dir("inc-log");
        let pdf_path = dir.join("doc.pdf");
        std::fs::write(&pdf_path, edit::blank_pdf(200.0, 300.0)).unwrap();

        let mut doc = edit::open(Arc::new(Bytes::open(&pdf_path).unwrap()), None, Some(&pdf_path)).unwrap();
        let mut s = crate::app::init_headless();
        for step in 1..=3u64 {
            doc.apply(Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
            send(
                &mut s,
                Job::Write {
                    dir: dir.clone(),
                    doc: Box::new(doc.clone()),
                    path: pdf_path.clone(),
                    appended: true,
                    replace: None,
                    watch: Some((1, step)),
                    #[cfg(feature = "scanner")]
                    ack: None,
                },
            );
        }
        flush(&s);

        let file = dir.join(journal::file_name(&pdf_path));
        let decoded = Journal::read(&file).unwrap();
        assert_eq!(decoded.ops.len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
