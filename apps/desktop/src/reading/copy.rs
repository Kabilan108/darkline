//! Copying reading mode's selection (the column's `selection_copy` and `selection_copy_html`), by
//! the core's rules (`reader_export::Copy`, the same on iOS and Android: paragraphs a blank line
//! apart, list markers, footnote marks, tables as tab-separated rows; the HTML's headings, lists and
//! tables). Each selectable text is one of its
//! block's pieces (`reader_export::pieces`), keyed `{row key}|{piece}` (view.rs), so a selection's
//! ends are places in the flow; the rows between are copied whole.
//!
//! Cmd+A selects the loaded windows only; its copy is the whole document's
//! (`reader_export::copy_pages`, on a worker).
//!
//! The selection's menu (a right-click on the column, the menu key, Shift+F10): Copy, Copy as
//! Markdown (`reader_export::Copy::markdown`), Select all. The pages' markup tools don't apply.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};

use reader_core::CancelToken;
use reader_export::{Block, Pass};
use reader_i18n::t;
use rune::{TextSelection, Tx};
use rune_theme_opencode::icons as ic;

use super::Reading;
use crate::app::App;
use crate::own_menu::{At, Item};

/// The key of piece `piece` of the block in row `row`.
pub fn piece_key(row: &str, piece: usize) -> String {
    format!("{row}|{piece}")
}

/// The loaded rows' keys and blocks.
pub type Blocks = Arc<Vec<(String, Block)>>;

/// What the rows were taken at: their count, first and last keys.
type Mark = (usize, String, String);

/// The rows for the copy handler, kept while they're the same.
#[derive(Default)]
pub struct Rows(RefCell<Option<(Mark, Blocks)>>);

/// A copy's text and the same as HTML.
pub type Copied = (String, String);

/// A place: a row, its piece, a byte offset in the piece's text.
type Place = (usize, usize, usize);

pub fn rows(r: &Reading) -> Blocks {
    let mark = (r.rows.len(), r.rows.first().map_or(String::new(), |x| x.key.clone()), r.rows.last().map_or(String::new(), |x| x.key.clone()));
    let mut cell = r.copy_rows.0.borrow_mut();
    if let Some((m, rows)) = cell.as_ref()
        && *m == mark
    {
        return rows.clone();
    }
    let rows: Blocks = Arc::new(r.rows.iter().map(|x| (x.key.clone(), x.block.block.clone())).collect());
    *cell = Some((mark, rows.clone()));
    rows
}

/// The selection's text and HTML: from its first place to its last, the rows between whole.
pub fn join(sel: &TextSelection, rows: &[(String, Block)]) -> Option<Copied> {
    let mut c = reader_export::Copy::default();
    fill(sel, rows, &mut c)?;
    Some(c.finish_with_html()).filter(|(t, _)| !t.is_empty())
}

/// The selection's rows into `c`: from its first place to its last, the rows between whole.
fn fill(sel: &TextSelection, rows: &[(String, Block)], c: &mut reader_export::Copy) -> Option<()> {
    let at: HashMap<&str, usize> = rows.iter().enumerate().map(|(i, (k, _))| (k.as_str(), i)).collect();
    let mut ends: Option<(Place, Place)> = None;
    for t in sel.texts().iter().filter(|t| t.is_selected()) {
        let Some((row, piece)) = t.key().and_then(|k| k.rsplit_once('|')) else { continue };
        let (Some(&i), Ok(p)) = (at.get(row), piece.parse::<usize>()) else { continue };
        let (a, b) = ((i, p, t.range().start), (i, p, t.range().end));
        ends = Some(match ends {
            Some((x, y)) => (x.min(a), y.max(b)),
            None => (a, b),
        });
    }
    let ((r0, p0, o0), (r1, p1, o1)) = ends?;
    for (i, (_, b)) in rows.iter().enumerate().take(r1 + 1).skip(r0) {
        c.block(b, (i == r0).then_some((p0, o0)), (i == r1).then_some((p1, o1)));
    }
    Some(())
}

/// The column's selection, while reading.
pub fn selected(s: &App) -> Option<Rc<TextSelection>> {
    s.tab().filter(|t| t.reading.shows()).and_then(|t| t.reading.selection.clone())
}

/// The selection's menu at `at`: Copy and Copy as Markdown with text selected, then Select all.
pub fn menu(s: &mut App, at: At) {
    let sel = selected(s);
    let copy = |id: &str, label: String, icon| Item::new(id, label).icon(icon).shortcut_of(id);
    let rows = crate::own_menu::Rows::new()
        .item_if(sel.is_some(), copy("copy", t::copy().to_string(), &ic::OUTLINE_COPY))
        .item_if(sel.is_some(), copy("copy-as-markdown", t::copy_as_markdown().to_string(), &ic::CODE))
        .group()
        .item(Item::new("select-all", t::select_all()).shortcut_of("select-all"))
        .done();
    // The selection as the menu opened on it.
    crate::own_menu::open(s, t::copy(), rows, at, move |s, picked, tx| match (picked, &sel) {
        ("copy", Some(sel)) => copy_text(s, sel, tx),
        ("copy-as-markdown", Some(sel)) => copy_markdown(s, sel, tx),
        ("select-all", _) => {
            if let Some(c) = crate::commands::by_id("select-all") {
                c.run(s, tx);
            }
        }
        _ => {}
    });
}

/// The selection's menu from the keyboard, under its last line.
pub fn menu_under_selection(s: &mut App) {
    let Some(sel) = selected(s) else { return };
    let last = sel.texts().iter().rfind(|t| t.is_selected()).and_then(|t| t.key()).unwrap_or_default().to_string();
    menu(s, At::Selection(last));
}

/// `sel`'s text and HTML on the clipboard, as Cmd+C copies it (Cmd+A's: the whole document's).
fn copy_text(s: &mut App, sel: &TextSelection, tx: &mut Tx) {
    // The text is what's copied now: a paste no longer falls back to an image copied before.
    s.edit.pi.clip = None;
    let Some(tab) = s.tab_mut() else { return };
    let r = &mut tab.reading;
    if r.all.on && is_all(sel) {
        match &r.all.text {
            Some(t) => tx.copy_rich(rune::ClipboardContent::new(t.0.clone()).with_html(t.1.clone())),
            // `poll` copies it once built.
            None => {
                r.all.wanted.store(true, Ordering::Relaxed);
                crate::ocr::wake();
            }
        }
        return;
    }
    if let Some((text, html)) = join(sel, &rows(r)) {
        tx.copy_rich(rune::ClipboardContent::new(text).with_html(html));
    }
}

/// `sel` as Markdown on the clipboard (Cmd+A's: the whole document's, built on a worker).
pub fn copy_markdown(s: &mut App, sel: &TextSelection, tx: &mut Tx) {
    s.edit.pi.clip = None;
    let Some(tab) = s.tab_mut() else { return };
    let (doc, r) = (tab.doc.clone(), &mut tab.reading);
    if r.all.on && is_all(sel) {
        let (Some(doc), pass) = (doc, r.pass.clone()) else { return };
        let (send, rx) = channel();
        s.copy_rx = Some(rx);
        let _ = crate::background::spawn("reading-copy-markdown", move || {
            let cancel = CancelToken::new();
            let mut c = reader_export::Copy::markdown();
            let built = pass.map_or_else(|| Pass::sample(&doc, &cancel).map(Arc::new), Ok).and_then(|p| reader_export::copy_pages(&doc, 0..doc.page_count(), &p, &cancel, &mut c));
            if built.is_ok() {
                let _ = send.send(c.finish_markdown());
                crate::ocr::wake();
            }
        });
        return;
    }
    let mut c = reader_export::Copy::markdown();
    if fill(sel, &rows(r), &mut c).is_some() {
        let md = c.finish_markdown();
        if !md.is_empty() {
            tx.copy(md);
        }
    }
}

/// All of a selection's texts whole: Cmd+A's (a drag or Shift-click since takes less).
pub fn is_all(sel: &TextSelection) -> bool {
    sel.texts().iter().any(|t| t.is_selected()) && sel.texts().iter().all(|t| t.is_empty() || t.is_whole())
}

/// Cmd+A over the column, and the whole document's text for its copy.
#[derive(Default)]
pub struct All {
    /// Cmd+A selected all of the column, and nothing has cleared it since.
    pub on: bool,
    /// A copy of it asked for the whole document's text (the column's copy handler sets it).
    pub wanted: Arc<AtomicBool>,
    /// That text and its HTML, once built: kept until the document changes.
    pub text: Option<Arc<Copied>>,
    building: Option<(Receiver<Option<Copied>>, CancelToken)>,
}

impl All {
    pub fn cancel(&self) {
        if let Some((_, c)) = &self.building {
            c.cancel();
        }
    }
}

/// Every frame: a copy of all asked for, its text built on a worker, then put on the clipboard.
pub(super) fn poll(s: &mut App, tx: &mut Tx) {
    let Some(tab) = s.tab_mut() else { return };
    let doc = tab.doc.clone();
    let r = &mut tab.reading;
    if let Some((rx, _)) = &r.all.building
        && let Ok(text) = rx.try_recv()
    {
        r.all.building = None;
        if let Some(text) = text {
            let text = Arc::new(text);
            if r.all.on {
                tx.copy_rich(rune::ClipboardContent::new(text.0.clone()).with_html(text.1.clone()));
            }
            r.all.text = Some(text);
        }
    }
    if !r.all.wanted.swap(false, Ordering::Relaxed) || r.all.text.is_some() || r.all.building.is_some() {
        return;
    }
    let Some(doc) = doc else { return };
    let (pass, cancel, (send, rx)) = (r.pass.clone(), CancelToken::new(), channel());
    r.all.building = Some((rx, cancel.clone()));
    let _ = crate::background::spawn("reading-copy", move || {
        let text = pass.map_or_else(|| Pass::sample(&doc, &cancel).map(Arc::new), Ok).and_then(|p| {
            let mut c = reader_export::Copy::default();
            reader_export::copy_pages(&doc, 0..doc.page_count(), &p, &cancel, &mut c).map(|()| c.finish_with_html())
        });
        if !cancel.is_cancelled() {
            let _ = send.send(text.ok());
            crate::ocr::wake();
        }
    });
}
