//! Auto-save (Settings ▸ General): a document with unsaved changes and a file of its own to go
//! back to is saved there, as Save saves it, once its edits have rested for `REST`. Off unless
//! switched on: it writes the person's file without being asked each time (the save rule), so
//! only once they've asked for that. Never an untitled document (Save would ask where), a signed
//! one (saving could invalidate its signatures: Save asks first), one with redactions (saving them
//! ends their undo), a repaired one (saving writes it whole) or one that can't be written; and
//! not while a dialog, menu or Settings is up, nor while something is typed or dragged. Each
//! state of the edits is tried once: a save that failed, or met another app's change, waits for
//! the next edit rather than asking again on its own.

use crate::app::App;
use reader_ops::edit::Op;
use rune::Tx;
use std::collections::HashMap;
use std::time::Duration;

/// Its switch in the settings file (`config.rs`).
pub const SETTING: &str = "auto-save";
/// How long the edits rest before they're saved, in seconds of the frame clock: a pause in the
/// work, well past the gap between two strokes or two clicks.
pub const REST: f64 = 3.0;

pub fn enabled() -> bool {
    crate::config::switch(SETTING).unwrap_or(false)
}

/// The edits each tab is waiting to save.
#[derive(Default)]
pub struct AutoSave {
    waiting: HashMap<u64, Wait>,
}

struct Wait {
    /// The edits' state (`EditDoc::state_mark`): another edit, undo or redo starts the wait again.
    mark: u64,
    /// When that state was first seen.
    since: f64,
    tried: bool,
}

/// Why a tab's edits aren't saved now.
enum Ready {
    Yes,
    /// Not this state of the edits: it waits for the next.
    Never,
    /// Not while the person is busy here: the first frame after.
    Later,
}

/// From `app::poll`: the tabs whose edits have rested are saved. True when one was.
pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    if !enabled() {
        s.edit.autosave.waiting.clear();
        return false;
    }
    let dirty: Vec<(u64, u64)> = s.tabs.iter().filter(|t| t.edit.dirty()).filter_map(|t| Some((t.id, t.edit.editor.as_ref()?.doc.state_mark()))).collect();
    let waiting = &mut s.edit.autosave.waiting;
    // A clean tab keeps the state it tried: a browser's save that later fails (Drive offline, a
    // sign-in cancelled) makes the same state unsaved again (`edit::not_saved`), and that isn't a
    // new edit to try again by itself every few seconds. One not tried goes: a redo back to it
    // later is an edit, and rests from then.
    waiting.retain(|id, w| s.tabs.iter().any(|t| t.id == *id) && (w.tried || dirty.iter().any(|(t, _)| t == id)));
    let (mut due, mut wake) = (Vec::new(), None::<f64>);
    for (id, mark) in dirty {
        let w = waiting.entry(id).or_insert(Wait { mark, since: now, tried: false });
        if w.mark != mark {
            *w = Wait { mark, since: now, tried: false };
        }
        let left = w.since + REST - now;
        match () {
            _ if w.tried => {}
            _ if left > 0.0 => wake = Some(wake.map_or(left, |l| l.min(left))),
            _ => due.push(id),
        }
    }
    if let Some(left) = wake {
        tx.wake_after(Duration::from_secs_f64(left));
    }
    let mut saved = false;
    for id in due {
        let Some(i) = s.tabs.iter().position(|t| t.id == id) else { continue };
        let ready = ready(s, i, tx);
        if matches!(ready, Ready::Later) {
            continue;
        }
        if let Some(w) = s.edit.autosave.waiting.get_mut(&id) {
            w.tried = true;
        }
        if matches!(ready, Ready::Yes) {
            saved |= super::save(s, i, None);
        }
    }
    saved
}

fn ready(s: &App, i: usize, tx: &Tx) -> Ready {
    let tab = &s.tabs[i];
    let Some(ed) = tab.edit.editor.as_ref() else { return Ready::Never };
    let own_place = !tab.start && !tab.edit.untitled && crate::files::has_place(&tab.path) && writable(&tab.path);
    if !own_place || tab.edit.signed || tab.damaged.is_some() || ed.doc.history().iter().any(|o| matches!(o, Op::Redact { .. })) {
        return Ready::Never;
    }
    let e = &s.edit;
    let typing = super::forms::typing(s) || e.te.open.is_some() || super::text_box::typing(s) || e.mk.note_open;
    let dragging = super::markup::dragging(s) || super::sign::grabbing(s) || e.drag.is_some();
    if typing || dragging || e.closing.is_some() || crate::keymap::document_blocked(s, tx) || crate::scan::saving_waits(s, tab.id) {
        return Ready::Later;
    }
    #[cfg(target_arch = "wasm32")]
    if crate::drive::asking(s) {
        return Ready::Later;
    }
    Ready::Yes
}

/// The person can write the file: not one the system marks read-only, nor a Google Drive file
/// they can only view.
fn writable(path: &std::path::Path) -> bool {
    #[cfg(feature = "fs")]
    {
        std::fs::metadata(path).is_ok_and(|m| !m.permissions().readonly())
    }
    // In the browser: a Google Drive file the person may change, or a file the browser's save
    // picker gave; without that picker (Firefox, Safari) a save is a download, a new file each
    // time, never one written in place.
    #[cfg(target_arch = "wasm32")]
    {
        crate::drive::writable(path) || (!crate::drive::read_only(path) && js_sys::Reflect::has(&js_sys::global(), &"showSaveFilePicker".into()).unwrap_or(false))
    }
    #[cfg(not(any(feature = "fs", target_arch = "wasm32")))]
    {
        let _ = path;
        true
    }
}
