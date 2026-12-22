//! Follow the path because typesetters can truncate a file in place or rename over it.
//! One worker samples just the open files. It never scans their folders (which can be huge on
//! a network volume) or wakes the window while they are unchanged.

use crate::app::App;
use crate::edit::{self, reload::{ReadError, Reload}};
use crate::tab::Tab;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    inode: u64,
    #[cfg(not(unix))]
    created: Option<SystemTime>,
}

impl Stamp {
    pub fn read(path: &Path) -> Option<Self> {
        let m = std::fs::symlink_metadata(path).ok()?;
        if !m.is_file() {
            return None;
        }
        Some(Self {
            len: m.len(),
            modified: m.modified().ok()?,
            #[cfg(unix)]
            inode: std::os::unix::fs::MetadataExt::ino(&m),
            #[cfg(not(unix))]
            created: m.created().ok(),
        })
    }
}

/// A tab owns the only lasting reference. Closing it, saving (also Save As) or opening another
/// document drops the slot, so an earlier read finishing late can never replace a newer save.
#[derive(Default)]
pub(crate) struct Inbox {
    ready: AtomicBool,
    latest: Mutex<Option<(Reload, Stamp)>>,
    applied: Mutex<Option<Stamp>>,
}

struct File {
    path: PathBuf,
    seen: Option<Stamp>,
    pending: Option<Stamp>,
    failed: Option<Instant>,
    inbox: Weak<Inbox>,
}

#[derive(Default)]
pub(crate) struct Watcher(Option<Sender<File>>);

impl Watcher {
    pub fn follow(&mut self, tab: &mut Tab, stamp: Option<Stamp>) {
        tab.inbox = None;
        if tab.edit.untitled {
            return;
        }
        let tx = match &self.0 {
            Some(tx) => tx,
            None => {
                let (tx, rx) = mpsc::channel();
                if let Err(e) = std::thread::Builder::new().name("watch-pdfs".into()).spawn(move || run(rx)) {
                    tracing::warn!("cannot watch open PDFs: {e}");
                    return;
                }
                self.0.insert(tx)
            }
        };
        let inbox = Arc::new(Inbox { ready: AtomicBool::new(false), latest: Mutex::new(None), applied: Mutex::new(stamp) });
        let file = File { path: tab.path.clone(), seen: stamp, pending: stamp, failed: None, inbox: Arc::downgrade(&inbox) };
        if tx.send(file).is_ok() {
            tab.inbox = Some(inbox);
        } else {
            tracing::warn!("PDF watcher stopped");
            self.0 = None;
        }
    }
}

fn run(rx: Receiver<File>) {
    let mut files = Vec::new();
    loop {
        if files.is_empty() {
            let Ok(file) = rx.recv() else { break };
            files.push(file);
        }
        match rx.recv_timeout(Duration::from_millis(300)) {
            Ok(file) => files.push(file),
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => files.retain_mut(File::check),
        }
    }
}

impl File {
    fn check(&mut self) -> bool {
        let Some(inbox) = self.inbox.upgrade() else { return false };
        let stamp = Stamp::read(&self.path);
        // Wait for two equal samples. A failed read (including a missing trailer) leaves the
        // old document in place. Check again when the writer finishes.
        if stamp != self.pending {
            self.pending = stamp;
            self.failed = None;
            if inbox.latest.lock().unwrap().take().is_some() {
                // A dialog held up the previous delivery. If the very same file comes back
                // after a rename, the tab still needs it.
                self.seen = None;
                inbox.ready.store(false, Ordering::Release);
            }
        } else if let Some(stamp) = stamp
            && Some(stamp) != self.seen
            && self.failed.is_none_or(|at| at.elapsed() >= Duration::from_secs(5))
        {
            match Reload::read(&self.path) {
                Ok(reload) if Stamp::read(&self.path) == Some(stamp) => {
                    self.seen = Some(stamp);
                    *inbox.latest.lock().unwrap() = Some((reload, stamp));
                    inbox.ready.store(true, Ordering::Release);
                    crate::boot::wake();
                }
                Err(ReadError::Invalid) if Stamp::read(&self.path) == Some(stamp) => {
                    // The stable file on disk is not a complete readable PDF; stay idle until
                    // the next write changes its stamp instead of re-reading every 5 seconds.
                    self.seen = Some(stamp);
                    self.failed = None;
                }
                _ => {
                    // Back off for a locked file or mid-write change. A new stamp retries at once.
                    self.failed = Some(Instant::now());
                }
            }
        }
        true
    }
}

fn globally_blocked(s: &App, tx: &rune::Tx) -> bool {
    crate::keymap::document_blocked(s, tx)
        || crate::scan::scanning(s)
        || s.edit.ol.renaming.is_some()
        || s.edit.nt.editing.is_some()
        || s.edit.drag.is_some()
}

fn tab_blocked(s: &App, i: usize) -> bool {
    let tab = &s.tabs[i];
    let active_drag = i == s.active
        && (edit::markup::dragging(s)
            || edit::sign::grabbing(s)
            || edit::stamping::turning(s)
            || edit::picture::grabbing(s));
    tab.edit.untitled
        || s.edit.rd.marked(tab.id)
        || (i == s.active && s.edit.cr.on)
        || active_drag
        || edit::sign::cert_busy(s, tab.id)
        || tab.edit.has_signing_retry()
}

/// Apply an already-prepared external `Reload` to tab `i` through the same dirty, uncommitted-edit,
/// active-drag, and signing guards used by the background watcher. Returns `true` iff the tab was
/// reloaded; a matching stamp is a no-op so post-save requests never wipe undo/form/signed state.
pub(crate) fn apply_external(s: &mut App, tx: &rune::Tx, i: usize, reload: Reload, stamp: Stamp) -> bool {
    let Some(tab) = s.tabs.get(i) else { return false };
    if tab.doc.is_none() || tab.inbox.as_ref().is_some_and(|ib| *ib.applied.lock().unwrap() == Some(stamp)) {
        return false;
    }
    // Read before the file changed again (the app's own save, a newer build): not what's there.
    if Stamp::read(&tab.path) != Some(stamp) {
        return false;
    }
    if globally_blocked(s, tx) || tab_blocked(s, i) {
        return false;
    }
    let dirty = tab.edit.dirty() || edit::has_uncommitted_in(s, tab.id);
    if dirty {
        if i == s.active {
            crate::recovery::file_changed(s, i);
        }
        return false;
    }
    let tab = &mut s.tabs[i];
    s.watcher.follow(tab, Some(stamp));
    reload.apply(s, i);
    true
}

/// If the background watcher already prepared a fresh build for tab `i`, apply it now (subject to
/// the same guards as `poll`). Used by SyncTeX forward jumps so they land on the new build.
pub(crate) fn drain_ready(s: &mut App, tx: &rune::Tx, i: usize) -> bool {
    let Some(inbox) = s.tabs.get(i).and_then(|t| t.inbox.as_ref()).cloned() else { return false };
    if !inbox.ready.load(Ordering::Acquire) || globally_blocked(s, tx) || tab_blocked(s, i) {
        return false;
    }
    let tab = &s.tabs[i];
    let dirty = tab.edit.dirty() || edit::has_uncommitted_in(s, tab.id);
    if dirty && i != s.active {
        return false;
    }
    inbox.ready.store(false, Ordering::Release);
    let Some((reload, stamp)) = inbox.latest.lock().unwrap().take() else { return false };
    if dirty {
        crate::recovery::file_changed(s, i);
        false
    } else {
        *inbox.applied.lock().unwrap() = Some(stamp);
        reload.apply(s, i);
        true
    }
}

pub(super) fn poll(s: &mut App, tx: &rune::Tx) -> bool {
    let mut changed = false;
    for i in 0..s.tabs.len() {
        let Some(inbox) = s.tabs[i].inbox.as_ref().cloned() else { continue };
        if !inbox.ready.load(Ordering::Acquire) {
            continue;
        }
        // Don't interrupt an operation, a choice, or typing into a sidebar row. A dirty tab
        // in the background gets its question when it becomes active, without stealing focus.
        if globally_blocked(s, tx) {
            break;
        }
        if tab_blocked(s, i) {
            continue;
        }
        let dirty = s.tabs[i].edit.dirty() || edit::has_uncommitted_in(s, s.tabs[i].id);
        if dirty && i != s.active {
            continue;
        }
        inbox.ready.store(false, Ordering::Release);
        let Some((reload, stamp)) = inbox.latest.lock().unwrap().take() else { continue };
        if dirty {
            crate::recovery::file_changed(s, i);
        } else {
            *inbox.applied.lock().unwrap() = Some(stamp);
            reload.apply(s, i);
        }
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn one_page_form_pdf() -> Vec<u8> {
        b"%PDF-1.4
1 0 obj << /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Annots [4 0 R] >> endobj
4 0 obj << /FT /Tx /T (name) /V () /Type /Annot /Subtype /Widget /Rect [20 10 120 30] /P 3 0 R >> endobj
trailer << /Root 1 0 R >>
%%EOF
".to_vec()
    }

    fn two_page_pdf() -> Vec<u8> {
        b"%PDF-1.4
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >> endobj
4 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >> endobj
trailer << /Root 1 0 R >>
%%EOF
".to_vec()
    }

    fn deliver(tab: &Tab, path: &Path) {
        let reload = Reload::read(path).expect("reload should parse");
        let stamp = Stamp::read(path).expect("file stamp");
        let inbox = tab.inbox.as_ref().expect("tab watched");
        *inbox.latest.lock().unwrap() = Some((reload, stamp));
        inbox.ready.store(true, Ordering::Release);
    }

    #[test]
    fn clean_reloads_dirty_prompts_and_uncommitted_is_tab_scoped() {
        crate::init_headless_process();
        let dir = std::env::temp_dir().join(format!("reader-watch-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a: PathBuf = dir.join("a.pdf");
        let b: PathBuf = dir.join("b.pdf");
        std::fs::write(&a, one_page_form_pdf()).unwrap();
        std::fs::write(&b, one_page_form_pdf()).unwrap();

        let mut rt = crate::build_headless_app((1180.0, 860.0)).headless_runtime((1180.0, 860.0), rune::Env::new(true, 1.0));
        rt.update(|s, _| {
            s.tabs.clear();
            s.open_path(a.clone());
            s.open_path(b.clone());
        });
        assert_eq!(rt.state.tabs.len(), 2);
        let id_a = rt.state.tabs[0].id;
        let id_b = rt.state.tabs[1].id;

        // 1. Rewrite b.pdf while clean and active -> auto-reloads with no conflict dialog.
        std::fs::write(&b, two_page_pdf()).unwrap();
        rt.update(|s, tx| {
            deliver(&s.tabs[1], &b);
            assert!(poll(s, tx));
        });
        assert_eq!(rt.state.tabs[1].doc.as_ref().unwrap().page_count(), 2);
        assert_eq!(rt.state.recovery.changed, None);

        // 2. Put uncommitted form typing in Tab 0 (a.pdf) while Tab 1 (b.pdf) is active and clean:
        //    a rewrite of b.pdf must auto-reload Tab 1, NOT trigger a conflict dialog from Tab 0.
        std::fs::write(&b, one_page_form_pdf()).unwrap();
        rt.update(|s, tx| {
            s.edit.fm.focus = Some((id_a, 0, 0));
            s.edit.fm.text = rune::TextEdit::new("Alice");
            deliver(&s.tabs[1], &b);
            assert!(poll(s, tx));
        });
        assert_eq!(rt.state.tabs[1].doc.as_ref().unwrap().page_count(), 1);
        assert_eq!(rt.state.recovery.changed, None);

        // 3. Switch to Tab 0 (still holding uncommitted form typing): rewriting a.pdf MUST NOT
        //    silently overwrite Tab 0; it must inform the user via recovery.changed.
        std::fs::write(&a, two_page_pdf()).unwrap();
        rt.update(|s, tx| {
            s.activate(0);
            deliver(&s.tabs[0], &a);
            assert!(poll(s, tx));
        });
        assert_eq!(rt.state.recovery.changed, Some(id_a));
        assert_eq!(rt.state.tabs[0].doc.as_ref().unwrap().page_count(), 1, "uncommitted tab must not silently reload");

        // 4. Clean out uncommitted state, make Tab 1 dirty (committed op), switch to Tab 1:
        //    rewriting b.pdf must prompt recovery.changed instead of reloading.
        std::fs::write(&b, two_page_pdf()).unwrap();
        rt.update(|s, tx| {
            s.recovery.changed = None;
            s.edit.fm.focus = None;
            s.activate(1);
            crate::edit::insert_blank(s);
            assert!(s.tabs[1].edit.dirty());
            deliver(&s.tabs[1], &b);
            assert!(poll(s, tx));
        });
        assert_eq!(rt.state.recovery.changed, Some(id_b));

        // 5. External reload helper (`apply_external`, used by SyncTeX IPC):
        //    - same-stamp reload after a clean open/reload is a no-op (never wipes editor state);
        //    - dirty tab prompts recovery.changed instead of silently replacing edits;
        //    - clean tab with a fresh stamp reloads and updates watcher stamp.
        rt.update(|s, tx| {
            s.recovery.changed = None;
            let reload = Reload::read(&b).unwrap();
            let stamp = Stamp::read(&b).unwrap();
            assert!(!apply_external(s, tx, 1, reload, stamp), "dirty tab must not reload via apply_external");
            assert_eq!(s.recovery.changed, Some(id_b));

            // Clean Tab 0 after clearing its uncommitted edit: same stamp is a no-op, new write reloads.
            s.recovery.changed = None;
            s.activate(0);
            let same_stamp = Stamp::read(&a).unwrap();
            *s.tabs[0].inbox.as_ref().unwrap().applied.lock().unwrap() = Some(same_stamp);
            assert!(!apply_external(s, tx, 0, Reload::read(&a).unwrap(), same_stamp), "same-stamp apply_external must be a no-op");
        });
        std::fs::write(&a, one_page_form_pdf()).unwrap();
        rt.update(|s, tx| {
            let reload = Reload::read(&a).unwrap();
            let stamp = Stamp::read(&a).unwrap();
            assert!(apply_external(s, tx, 0, reload, stamp), "clean tab with new stamp must reload via apply_external");
        });
        assert_eq!(rt.state.tabs[0].doc.as_ref().unwrap().page_count(), 1);
        assert_eq!(rt.state.recovery.changed, None);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
