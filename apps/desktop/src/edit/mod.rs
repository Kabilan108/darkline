//! Editing: pages (reorder, rotate, delete, duplicate, insert from other files, extract), undo
//! and redo, and saving. The edits are reader-ops' (`EditDoc`, values applied to the file);
//! the tab shows them through a preview, the original document with the edits' objects in place
//! (`Document::with_overlay`), so nothing is written until the user saves.

pub mod accessibility;
pub mod autosave;
pub mod bookmarks;
pub mod crop;
pub mod document;
pub mod flatten;
pub mod forms;
pub mod greyscale;
pub mod image_pages;
pub mod impose;
pub mod interleave;
pub mod markup;
pub mod notes;
pub mod page_commands;
pub mod pages;
pub mod pdfa;
pub mod picture;
pub mod redact;
pub(crate) mod reload;
pub mod replace;
pub mod sign;
pub mod split_merge;
pub mod stamping;
pub mod stamps;
pub mod text_box;
pub mod text_edit;
#[cfg(target_arch = "wasm32")]
pub mod text_fonts;
pub mod watermarks;

use reader_i18n::t;
use crate::app::App;
use crate::tiles::Shown;
use reader_core::{Document, TileKey};
use reader_ops::Bytes;
use reader_ops::edit::{self, EditDoc, Op, Pick, SaveOptions, redact as engine};
use rune::{El, FileDialogOptions, Tx, col, row};
use rune_kit::{Kit, SegmentedControl};
use rune_theme_opencode::icons as ic;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A tab's edits: the operations so far and the original document previews are made over.
pub struct Editor {
    pub doc: EditDoc,
    pub base: Document,
    /// The state (`EditDoc::state_mark`) the file on disk holds: the clean point. Undo back to
    /// it makes the tab clean again; a new edit from before it gets a mark of its own, so it can
    /// never pass for the saved state.
    saved: u64,
    /// The file on disk no longer begins with the document as opened (a save wrote it whole, or
    /// to another file): saves write it whole too, and the recovery journal keeps the document's
    /// bytes as opened beside it (`recovery`).
    pub(crate) rebased: bool,
    /// The file as the last save left it (its length and modified time): an update may be
    /// appended over that save's own update, never over another program's write.
    saved_file: Option<(u64, i128)>,
    /// The exact revision for certificate operations at the clean point. Keep the preview and
    /// undo history on their original object numbers: a rewrite can renumber even form widgets.
    #[cfg(feature = "fs")]
    saved_pdf: Option<reader_core::Result<Document>>,
    /// `EditDoc::page_keys` of what the tab shows: pages whose key an edit keeps keep their
    /// rendered pixels.
    keys: Vec<u64>,
    /// `EditDoc::content_keys`: pages whose key an edit keeps keep their recognised text.
    ckeys: Vec<u64>,
    /// Operations undone and redone together, as history ranges: a scan run's pages, one step.
    groups: Vec<std::ops::Range<usize>>,
}

/// A tab's editing state.
#[derive(Default)]
pub struct TabEdit {
    pub editor: Option<Editor>,
    /// A failed signing dialog waiting for its tab to return to the foreground.
    #[cfg(feature = "fs")]
    signing_retry: Option<Box<sign::certificate::State>>,
    /// Signature presence, not validation. Set by the form worker or the first edit.
    pub(crate) signed: bool,
    signed_dismissed: bool,
    /// Pages selected in the sidebar (indices into the shown document).
    pub selected: BTreeSet<usize>,
    pub anchor: Option<usize>,
    /// The document's form fields (none without a form), read again after each edit.
    pub fields: Vec<reader_ops::edit::forms::FormField>,
    /// Made from dropped images and not saved yet: its file is under the app's cache, saving asks
    /// where, and closing asks to save.
    pub untitled: bool,
    /// An untitled document its owner chose not to save (closing goes on without asking again).
    pub discarded: bool,
    /// Revisions of editors before this one (a save starts the history again), so the document's
    /// rev never comes round to one an agent read before.
    revs: u64,
}

impl TabEdit {
    /// Whether a failed certificate-signing dialog is waiting for this tab to return.
    #[cfg(feature = "fs")]
    pub(crate) fn has_signing_retry(&self) -> bool {
        self.signing_retry.is_some()
    }

    /// The document's revision, as agents read it: every change, undo and save moves it on.
    pub fn rev(&self) -> u64 {
        self.revs + self.editor.as_ref().map_or(0, |e| e.doc.revision())
    }

    pub fn dirty(&self) -> bool {
        (self.untitled && !self.discarded) || self.editor.as_ref().is_some_and(|e| e.doc.state_mark() != e.saved)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    Pages,
    Outline,
    /// A comparison's changes (compare.rs).
    Changes,
    /// The document's layers (layers.rs), listed only when it has some.
    Layers,
    /// A plugin's panel (plugins), listed only when an enabled plugin contributes one.
    Plugins,
}

impl Panel {
    /// Serialised preference for `session.json` (`""` for the default `Pages`).
    pub fn as_pref_str(self) -> &'static str {
        match self {
            Panel::Outline => "outline",
            Panel::Layers => "layers",
            Panel::Pages | Panel::Changes | Panel::Plugins => "",
        }
    }

    pub fn parse_pref(s: &str) -> Panel {
        match s {
            "outline" => Panel::Outline,
            "layers" => Panel::Layers,
            _ => Panel::Pages,
        }
    }
}

/// What to do once unsaved changes are settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closing {
    Tab(u64),
    Window,
    /// The app is quitting (⌘Q, the Dock, logout).
    Quit,
}

/// The app's editing state.
#[derive(Default)]
pub struct Edit {
    /// Edits waiting to be saved by themselves (Settings ▸ General's Auto-save).
    pub(crate) autosave: autosave::AutoSave,
    pub panel: Panel,
    /// The reader's preferred sidebar panel (`Pages`, `Outline` or `Layers`), kept across tabs
    /// and restarts. When a document lacks this panel, `panel` falls back to `Pages` without
    /// overwriting `preferred_panel`.
    pub preferred_panel: Panel,
    /// Tab where the reader (or a transient command) explicitly chose a panel for that tab alone
    /// (for example opening `Outline` on a document with no outline to add or generate bookmarks),
    /// cleared as soon as another tab becomes active.
    pub(crate) panel_override_tab: Option<u64>,
    /// The thumbnails' right-click menu or the strip's ⋯, while one is open (`pages::layers`).
    pub page_menu: Option<pages::PageMenu>,
    /// The gap between two thumbnails under the pointer (an insertion index), and the row whose
    /// edge said so: its line and + show.
    pub gap: Option<(usize, usize)>,
    /// A gap's menu, while it's open (`pages::layers`).
    pub gap_menu: Option<pages::GapMenu>,
    /// Where Insert from file… puts its pages while its dialog is open: the gap's line stays.
    pub inserting: Option<usize>,
    /// Thumbnails shown in the sidebar.
    pub thumbs: HashMap<TileKey, Shown>,
    /// The sidebar's visible rows.
    pub rows: std::ops::Range<usize>,
    /// The modifier keys held when a thumbnail was pressed.
    pub press: rune::Mods,
    /// Pages being dragged in the sidebar: where they would go (an insertion index).
    pub drag: Option<usize>,
    /// Files dragged over the sidebar: where their pages would go, and the row (or `usize::MAX`
    /// for below the last page) that said so.
    pub drop_at: Option<usize>,
    pub drop_row: Option<usize>,
    /// The unsaved-changes question is open.
    pub closing: Option<Closing>,
    /// Saving this tab would invalidate signatures on the original.
    signed_save: Option<u64>,
    /// The deferred close and any remaining tabs in the group being closed.
    after_signing: Option<(Closing, Vec<u64>)>,
    /// Tabs the user chose "Don't Save" on during the current multi-tab window close or quit;
    /// cleared if a later tab cancels the close so those tabs stay dirty with their journals intact.
    pub(crate) discarding: Vec<u64>,
    /// The last edit or save that failed, shown in the sidebar until the next one.
    pub error: Option<String>,
    /// Marking up: the tool armed, the colours, the picked annotation.
    pub mk: markup::State,
    /// The notes sidebar, its search, a note pointed at.
    pub nt: notes::State,
    /// Areas marked for redaction.
    pub rd: redact::State,
    /// The form field being filled.
    pub fm: forms::State,
    /// Compress, passwords, properties.
    pub dc: document::State,
    /// Stamps and page numbers.
    pub st: stamps::State,
    /// Signatures: saved, being made, being placed.
    pub sg: sign::State,
    /// Stamps (the Stamp tool): the library, one being made, placed or turned.
    pub sp: stamping::State,
    /// A line of text being edited.
    pub te: text_edit::State,
    /// A text box being typed in.
    pub tb: text_box::State,
    /// Added images: the picked one, and files dragged over a page.
    pub pi: picture::State,
    /// The outline being edited: the picked row, a rename, a drag, a generated outline.
    pub ol: bookmarks::State,
    /// Crop mode and the Page Size dialog.
    pub cr: crop::State,
    /// The find bar's replace field, and what the last replace did.
    pub rp: replace::State,
    /// Flatten forms and markup.
    pub fl: flatten::State,
    /// Split PDF, merge PDFs and related page operations.
    pub sm: split_merge::State,
    /// Watermarks.
    pub wm: watermarks::State,
    /// PDF/A conversion.
    pub pa: pdfa::State,
    /// The keyboard is on the page sidebar's thumbnails (Select All selects pages there).
    pub pages_focused: bool,
    /// Accessibility checks and their results.
    pub a11y: accessibility::State,
}

/// Work finished off the main thread (a compressed copy, a stamp's preview, the fonts a text edit
/// can use). True when the view changed.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let signing = sign::poll(s);
    let sign_changed = signing != sign::Poll::Idle;
    if sign_changed && !sign::saving(s) && let Some((closing, queue)) = s.edit.after_signing.take() {
        // Keep the document and the error on screen after a failed save.
        if signing == sign::Poll::SaveFailed {
            s.edit.discarding.clear();
            if closing == Closing::Quit {
                crate::updater::view::quit_cancelled(s);
                tx.cancel_quit();
            }
        } else {
            if matches!(closing, Closing::Tab(_)) {
                s.rail.closing = queue;
            }
            go_on(s, closing, tx);
        }
    }
    sign_changed
        | document::poll(s)
        | stamps::poll(s)
        | bookmarks::poll(s)
        | text_edit::poll(s)
        | replace::poll(s)
        | crop::poll(s)
        | flatten::poll(s)
        | split_merge::poll(s)
        | impose::poll(s)
        | watermarks::poll(s)
        | pdfa::poll(s)
        | greyscale::poll(s)
        | accessibility::poll(s)
}

/// A document dialog owns the keyboard.
pub fn dialog_open(s: &App) -> bool {
    if crate::signatures::active(s) {
        return true;
    }
    let e = &s.edit;
    e.signed_save.is_some() || e.st.open.is_some() || e.dc.open.is_some() || e.rd.confirm || sign::dialog_open(s) || stamping::dialog_open(s) || e.cr.size_open || e.fl.open || e.sm.split.open || e.sm.merge.open || impose::is_open() || e.wm.open || e.pa.open || greyscale::is_open() || e.a11y.open
}

pub fn dialogs(s: &App, k: &Kit, layer: &mut Vec<El>) {
    stamps::layers(s, k, layer);
    crop::layers(s, k, layer);
    document::layers(s, k, layer);
    flatten::layers(s, k, layer);
    split_merge::layers(s, k, layer);
    impose::layers(s, k, layer);
    watermarks::layers(s, k, layer);
    pdfa::layers(s, k, layer);
    greyscale::layers(s, k, layer);
    accessibility::layers(s, k, layer);
}

// ---- The sidebar ----

/// Whether the sidebar shows the outline (picked; empty, it offers to add or generate one).
pub fn shows_outline(s: &App) -> bool {
    s.edit.panel == Panel::Outline && s.tab().is_some_and(|t| t.doc.is_some())
}

pub fn toggle_sidebar(s: &mut App) {
    s.sidebar = !s.sidebar;
    // A narrow window has room for one sidebar.
    if s.sidebar && notes::cramped(s) {
        s.edit.nt.open = false;
    }
    s.mark_dirty();
    crate::tiles::sync(s);
}

/// Restore the preferred sidebar panel from a saved session.
pub fn restore_panel(s: &mut App, saved: &str) {
    let pref = Panel::parse_pref(saved);
    s.edit.preferred_panel = pref;
    s.edit.panel = pref;
    s.edit.panel_override_tab = None;
}

/// Show `panel` in the sidebar and remember it as the reader's preferred panel (except transient
/// `Changes`).
pub fn show_panel(s: &mut App, panel: Panel) {
    if panel != Panel::Changes {
        s.edit.preferred_panel = panel;
    }
    s.edit.panel_override_tab = if panel == Panel::Outline { s.tab().map(|t| t.id) } else { None };
    show_panel_only(s, panel);
}

/// Show `panel` in the sidebar without changing the reader's saved preference (used for
/// document-dictated modes such as `/NonFullScreenPageMode` or `Select Odd/Even Pages`).
pub fn show_panel_transient(s: &mut App, panel: Panel) {
    s.edit.panel_override_tab = s.tab().map(|t| t.id);
    show_panel_only(s, panel);
}

fn show_panel_only(s: &mut App, panel: Panel) {
    s.edit.panel = panel;
    if !s.sidebar && notes::cramped(s) {
        s.edit.nt.open = false;
    }
    s.sidebar = true;
    s.mark_dirty();
    crate::tiles::sync(s);
}

/// Resolve the active sidebar panel for the active tab from `preferred_panel`, temporarily
/// falling back to `Pages` when the preferred panel is unavailable for this document without
/// overwriting `preferred_panel`.
pub fn sync_panel(s: &mut App) -> bool {
    let Some(tab) = s.tab() else { return false };
    let id = tab.id;
    if s.edit.panel_override_tab.is_some_and(|t| t != id) {
        s.edit.panel_override_tab = None;
    }
    let Some(tab) = s.tab() else { return false };
    let Some(layered) = tab.doc.as_ref().map(|d| d.has_layers()) else { return false };
    // While `outline_loaded` is still false on an async open, keep Outline until
    // `Opened::Outline` arrives so an outlined document never flashes to Pages.
    let outlined = !tab.outline.is_empty() || !tab.outline_loaded;
    // Comparing, or a comparison waiting for its documents (compare::begin, Swap Sides).
    if s.edit.panel == Panel::Changes && (crate::compare::active(s) || s.split.as_ref().is_some_and(|sp| sp.compare)) {
        return false;
    }
    // Layers is never available on a document without layers, even if overridden.
    if s.edit.panel == Panel::Layers && !layered {
        s.edit.panel = Panel::Pages;
        if s.edit.panel_override_tab == Some(id) {
            s.edit.panel_override_tab = None;
        }
        return true;
    }
    // Respect an explicit override on this tab (such as opening Outline on an outline-less PDF
    // to add or generate bookmarks, or a transient presentation exit) until switching away.
    if s.edit.panel_override_tab == Some(id) {
        return false;
    }
    if s.edit.panel == Panel::Outline && (bookmarks::preview(s).is_some() || bookmarks::generating(s) || crate::outline::filtering(s)) {
        return false;
    }
    let desired = match s.edit.preferred_panel {
        Panel::Layers if layered => Panel::Layers,
        Panel::Plugins if crate::plugins::has_panels(s) => Panel::Plugins,
        Panel::Outline if outlined => Panel::Outline,
        _ => Panel::Pages,
    };
    if s.edit.panel != desired {
        s.edit.panel = desired;
        true
    } else {
        false
    }
}

/// The sidebar's column: the switch between its panels (in a row level with the frame's
/// toolbar) over the pages, or over `outline` (the outline, the layers or the changes).
pub fn sidebar(s: &App, k: &Kit, dark: bool, outline: Option<El>) -> El {
    // F6's region for the pages and the outline.
    let mut side = col().key("sidebar").role("navigation").label(t::sidebar()).w(crate::chrome::SIDEBAR_W).h_full().min_h(0.0);
    {
        // Pages and Outline; Layers for a document that has some; comparing, the changes;
        // Plugins while one is enabled with a panel. Each with its icon for where the words
        // don't fit, and its command's shortcut.
        let comparing = crate::compare::active(s);
        let layered = crate::layers::available(s);
        let plugin_panels = crate::plugins::has_panels(s);
        let mut panels: Vec<(Panel, &str, &'static rune::Icon, &str)> = vec![(Panel::Pages, t::pages(), &ic::FILE_DOCUMENT, "pages"), (Panel::Outline, t::outline(), &ic::BULLET_LIST, "outline")];
        if layered {
            panels.push((Panel::Layers, t::layers(), &crate::layers::ICON, "layers"));
        }
        if comparing {
            panels.push((Panel::Changes, t::changes(), &ic::REVIEW, ""));
        }
        if plugin_panels {
            panels.push((Panel::Plugins, t::plugins_title(), &ic::EXTENSIONS, ""));
        }
        let shown = match s.edit.panel {
            _ if outline.is_none() => Panel::Pages,
            Panel::Changes if comparing => Panel::Changes,
            Panel::Layers if layered => Panel::Layers,
            Panel::Plugins if plugin_panels => Panel::Plugins,
            _ => Panel::Outline,
        };
        let picked = panels.iter().position(|p| p.0 == shown).unwrap_or(0);
        let labels: Vec<&str> = panels.iter().map(|p| p.1).collect();
        let tabs = |labels: &[&str]| {
            let mut pick = SegmentedControl::new(labels, Some(picked)).width(Some(crate::chrome::SIDEBAR_W - 16.0)).label(t::sidebar());
            for (i, p) in panels.iter().enumerate().filter(|(_, p)| !p.3.is_empty()) {
                pick = pick.shortcut(i, crate::keymap::label(p.3));
            }
            let order: Vec<Panel> = panels.iter().map(|p| p.0).collect();
            pick.on_pick(move |s: &mut App, i, tx: &mut Tx| {
                let Some(&panel) = order.get(i.min(order.len().saturating_sub(1))) else { return };
                if panel == Panel::Plugins {
                    crate::plugins::open_panel(s, tx);
                } else {
                    show_panel(s, panel);
                }
            })
        };
        // Words, each tab as wide as its own needs, where they all read whole; where they
        // wouldn't (three tabs in German), icons for all, each named in its tooltip and to
        // assistive technology.
        let mut pick = tabs(&labels);
        if !pick.labels_fit(k) {
            let blank = vec![""; labels.len()];
            pick = tabs(&blank);
            for (i, p) in panels.iter().enumerate() {
                pick = pick.icon(i, p.2).help(i, p.1);
            }
        }
        side = side.child(row().key("sidebar-switch").w_full().h(40.0).px(8.0).center_y().child(pick.build(k)));
    }
    match outline {
        Some(o) => side.child(o),
        None => side.child(pages::panel(s, k, dark)),
    }
}

/// Insert a blank page after the selection or the page in view (`page_commands::insert_gap`).
pub fn insert_blank(s: &mut App) {
    insert_blank_at(s, page_commands::insert_gap(s));
}

/// Insert a blank page before page `at`, the size of the one before it (the first page's at the
/// start).
pub fn insert_blank_at(s: &mut App, at: usize) {
    let Some(tab) = s.tab() else { return };
    let sz = tab.view.layout.sizes.get(at.saturating_sub(1)).copied().unwrap_or(reader_core::Size::new(612.0, 792.0));
    let Some(ed) = editor(s) else { return };
    let index = ed.doc.source_count();
    let src = match edit::source(Arc::new(Bytes::Owned(edit::blank_pdf(sz.w as f64, sz.h as f64))), None, None, index as u16) {
        Ok(src) => src,
        Err(e) => {
            s.edit.error = Some(e.to_string());
            return;
        }
    };
    let k = ed.doc.add_source(Arc::new(src));
    let mut all = ed.doc.picks();
    let at = at.min(all.len());
    all.insert(at, Pick { source: k, page: 0, rotate: 0 });
    set_pages(s, all, [at].into());
}

fn open_bytes(path: &Path) -> reader_core::Result<Arc<Bytes>> {
    crate::files::bytes(path).map(Arc::new)
}

/// Keep the fields, including signature targets, on the same snapshot as the
/// editor and the displayed pages even if another app replaces the file.
fn open_edit(doc: &Document, path: &Path) -> reader_core::Result<EditDoc> {
    let password = document::password(path);
    match doc.engine_file() {
        Some(pdf) => edit::open_engine(pdf, password.as_deref(), Some(path)),
        None => open_bytes(path).and_then(|b| edit::open(b, password.as_deref(), Some(path))),
    }
}

/// The active tab's editor, opened on its first edit.
pub(crate) fn editor(s: &mut App) -> Option<&mut Editor> {
    editor_at(s, s.active)
}

/// Tab `i`'s editor, opened on its first edit.
pub(crate) fn editor_at(s: &mut App, i: usize) -> Option<&mut Editor> {
    let tab = s.tabs.get_mut(i)?;
    if tab.edit.editor.is_none() {
        let base = tab.doc.clone()?;
        let t0 = rune::time::now();
        let doc = match open_edit(&base, &tab.path) {
            Ok(d) => d,
            Err(e) => {
                s.edit.error = Some(t::cant_edit(&tab.title, e));
                return None;
            }
        };
        let (keys, ckeys) = (doc.page_keys(), doc.content_keys());
        // The first press on a page opens it (to pick annotations), so it's timed.
        if s.trace {
            eprintln!("trace: editor opened for {} in {:.1} ms", tab.title, t0.elapsed().as_secs_f32() * 1000.0);
        }
        tab.edit.signed = doc.is_signed();
        tab.edit.editor = Some(Editor::new(doc, base, keys, ckeys));
    }
    tab.edit.editor.as_mut()
}

/// Give tab `i` an editor holding `doc`'s edits (restored from a recovery journal), unsaved,
/// and show them. `keys` and `ckeys` are the unedited document's (`EditDoc::page_keys`);
/// `rebased` says the tab's file no longer begins with the bytes the edits replay on.
pub fn restore(s: &mut App, i: usize, doc: EditDoc, rebased: bool, saved_file: Option<(u64, i128)>, keys: Vec<u64>, ckeys: Vec<u64>) -> bool {
    restore_with_saved(s, i, doc, 0, rebased, saved_file, keys, ckeys)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn restore_with_saved(s: &mut App, i: usize, doc: EditDoc, saved: u64, rebased: bool, saved_file: Option<(u64, i128)>, keys: Vec<u64>, ckeys: Vec<u64>) -> bool {
    // The journal's own base, not the tab's file: a save may have written that whole since the
    // edits were made, renumbering its objects.
    let Ok(base) = doc.engine_document(0) else { return false };
    let Some(tab) = s.tabs.get_mut(i) else { return false };
    tab.edit.signed = doc.is_signed();
    tab.edit.editor = Some(Editor { saved, rebased, saved_file, ..Editor::new(doc, base, keys, ckeys) });
    show(s, i);
    true
}

impl Editor {
    fn new(doc: EditDoc, base: Document, keys: Vec<u64>, ckeys: Vec<u64>) -> Self {
        Self {
            doc, base, keys, ckeys, saved: 0, rebased: false, saved_file: None, groups: Vec::new(),
            #[cfg(feature = "fs")]
            saved_pdf: None,
        }
    }

    #[cfg(feature = "fs")]
    pub(crate) fn saved_pdf(&self) -> Option<&reader_core::Result<Document>> {
        self.saved_pdf.as_ref().filter(|_| self.doc.state_mark() == self.saved)
    }

    #[cfg(feature = "fs")]
    pub(crate) fn signature_edit(&self, path: &Path) -> reader_core::Result<(EditDoc, Document)> {
        match self.saved_pdf() {
            Some(Ok(doc)) => Ok((open_edit(doc, path)?, doc.clone())),
            Some(Err(e)) => Err(e.clone()),
            None => Ok((self.doc.clone(), self.base.clone())),
        }
    }

    /// The file now holds this state (a save wrote it, `rewritten` when it wrote every object
    /// rather than appending; `file` is the file as it was left, for a later append): it's the
    /// clean point from here, and undo back to it makes the tab clean again.
    fn mark_saved(&mut self, rewritten: bool, file: Option<(u64, i128)>) {
        self.saved = self.doc.state_mark();
        self.rebased = rewritten;
        self.saved_file = file;
    }

    /// Operations from history index `from` to now are one step for undo and redo (a scan run's
    /// pages as they came; a replace's edits); called again as the run grows.
    pub fn join(&mut self, from: usize) {
        let end = self.doc.history().len();
        self.groups.retain(|g| g.end <= from);
        if end > from + 1 {
            self.groups.push(from..end);
        }
    }

    /// How many operations the next undo takes back, or redo puts back.
    fn step(&self, undo: bool) -> usize {
        let at = self.doc.history().len();
        let g = self.groups.iter().find(|g| if undo { g.end == at } else { g.start == at });
        g.map_or(1, |g| g.len())
    }
}

/// Apply an operation to tab `i`'s editor without showing it yet (a scanned page waits for its
/// journal, `scan`). The tab's editor must be open.
#[cfg(any(feature = "scanner", feature = "agents"))]
pub(crate) fn apply_to(s: &mut App, i: usize, op: Op) -> Result<reader_ops::edit::OpResult, String> {
    let Some(ed) = s.tabs.get_mut(i).and_then(|t| t.edit.editor.as_mut()) else { return Err("no editor".into()) };
    let before = ed.doc.history().len();
    let r = ed.doc.apply(op).map_err(|e| e.to_string())?;
    // A new operation ends what could be redone, and the groups among it.
    ed.groups.retain(|g| g.end <= before);
    Ok(r)
}

/// Tab `i`'s edits replaced by `doc`: a copy of them with operations applied since (off the UI
/// thread), left as applying those operations here (`apply_to`) would. The history's length
/// before them.
pub(crate) fn take_applied(s: &mut App, i: usize, doc: EditDoc) -> Option<usize> {
    let ed = s.tabs.get_mut(i)?.edit.editor.as_mut()?;
    let before = ed.doc.history().len();
    ed.groups.retain(|g| g.end <= before);
    ed.doc = doc;
    Some(before)
}

/// A document tool's work (an agent's, or the find bar's replace) as one undo step: `after`, the
/// copy of the document's edits it ran on (its operations, and the files it added as sources,
/// applied off the UI thread), takes the document's place if the document is as it was read (its
/// rev, and the files its pages come from). Replaying the operations here instead set each changed paragraph or run again on the UI
/// thread: an agent's replace of 87 matches in attention.pdf (60 operations) held the window
/// 840–880 ms; the swap takes under 0.1 ms. The step's start and end in the history.
pub(crate) fn apply_ops(s: &mut App, i: usize, rev: u64, first_source: usize, after: EditDoc) -> Result<(usize, usize), String> {
    let now = s.tabs[i].edit.rev();
    let changed = || format!("the document changed since you read it (its rev is now {now}); look again");
    if now != rev {
        return Err(changed());
    }
    let Some(ed) = editor_at(s, i) else { return Err(s.edit.error.clone().unwrap_or_else(|| "it can't be edited".into())) };
    if ed.doc.source_count() != first_source {
        return Err(changed());
    }
    let before = take_applied(s, i, after).ok_or("no editor")?;
    let ed = s.tabs[i].edit.editor.as_mut().ok_or("no editor")?;
    ed.join(before);
    let end = ed.doc.history().len();
    show(s, i);
    Ok((before, end))
}

/// Apply an operation to the active tab and show the result.
pub fn apply(s: &mut App, op: Op) -> Option<reader_ops::edit::OpResult> {
    // A new edit ends the generated outline's Undo note (`bookmarks::accept` sets it after).
    s.edit.ol.applied = None;
    let ed = editor(s)?;
    let before = ed.doc.history().len();
    match ed.doc.apply(op) {
        Ok(r) => {
            ed.groups.retain(|g| g.end <= before);
            s.edit.error = None;
            show(s, s.active);
            Some(r)
        }
        Err(e) => {
            s.edit.error = Some(e.to_string());
            None
        }
    }
}

/// Apply an operation to tab `i` (a document script's form change, which may come from a tab in
/// the background) as one undo step, and show it. False when it failed (said as `apply` says it).
pub(crate) fn apply_at(s: &mut App, i: usize, op: Op) -> bool {
    s.edit.ol.applied = None;
    let Some(ed) = editor_at(s, i) else { return false };
    let before = ed.doc.history().len();
    match ed.doc.apply(op) {
        Ok(_) => {
            ed.groups.retain(|g| g.end <= before);
            s.edit.error = None;
            show(s, i);
            true
        }
        Err(e) => {
            s.edit.error = Some(e.to_string());
            false
        }
    }
}

/// Apply an operation to tab `i` without recording an undo step or clearing redo (a document
/// script timer tick updating a live field), and show it.
pub(crate) fn apply_unrecorded_at(s: &mut App, i: usize, op: Op) -> bool {
    let Some(ed) = editor_at(s, i) else { return false };
    match ed.doc.apply_unrecorded(op) {
        Ok(_) => {
            s.edit.error = None;
            show(s, i);
            true
        }
        Err(e) => {
            s.edit.error = Some(e.to_string());
            false
        }
    }
}

/// Tab `i`'s document as it is now is its clean point: what its open scripts drew into its form
/// as it opened isn't a change to save (closing doesn't ask about it).
pub(crate) fn settle_clean(s: &mut App, i: usize) {
    if let Some(ed) = s.tabs.get_mut(i).and_then(|t| t.edit.editor.as_mut()) {
        ed.saved = ed.doc.state_mark();
    }
}

/// Whether the document in view has a step to undo or redo.
pub fn can_undo(s: &App) -> bool {
    s.tab().and_then(|t| t.edit.editor.as_ref()).is_some_and(|ed| ed.doc.can_undo())
}

pub fn can_redo(s: &App) -> bool {
    s.tab().and_then(|t| t.edit.editor.as_ref()).is_some_and(|ed| ed.doc.can_redo())
}

pub fn undo(s: &mut App) {
    // Toolbar presses keep focus. Finish typing first so Undo takes back those words and
    // Redo can restore them; keep an open editor showing an inline error or overflow decision.
    markup::close_note(s);
    if !forms::leave_focused(s) || !text_edit::commit(s) || !text_box::commit(s) {
        return;
    }
    s.edit.ol.renaming = None;
    s.edit.ol.applied = None;
    let Some(ed) = s.tab_mut().and_then(|t| t.edit.editor.as_mut()) else { return };
    if !ed.doc.can_undo() {
        return;
    }
    let n = ed.step(true);
    if let Err(e) = if n > 1 { ed.doc.undo_many(n) } else { ed.doc.undo() } {
        s.edit.error = Some(e.to_string());
    }
    clamp_selection(s);
    show(s, s.active);
    // Undo never runs a document's scripts again: the step holds what they made.
    crate::js::undone(s);
}

pub fn redo(s: &mut App) {
    // What's being typed is kept, never dropped: changed, it's a new edit, which leaves nothing
    // to redo; untouched, it closes and the redo goes ahead.
    markup::close_note(s);
    if !forms::leave_focused(s) || !text_edit::commit(s) || !text_box::commit(s) || !can_redo(s) {
        return;
    }
    s.edit.ol.renaming = None;
    s.edit.ol.applied = None;
    let Some(ed) = s.tab_mut().and_then(|t| t.edit.editor.as_mut()) else {
        return;
    };
    for _ in 0..ed.step(false) {
        if let Err(e) = ed.doc.redo() {
            s.edit.error = Some(e.to_string());
            break;
        }
    }
    clamp_selection(s);
    show(s, s.active);
    crate::js::undone(s);
}

fn clamp_selection(s: &mut App) {
    let Some(tab) = s.tab_mut() else { return };
    let n = tab.edit.editor.as_ref().map_or(0, |e| e.doc.page_count());
    tab.edit.selected.retain(|p| *p < n);
}

/// Show tab `i`'s edits: a new preview replaces the shown document, keeping what was rendered
/// (and recognised) for pages the edit didn't change, and the page in view.
pub(crate) fn show(s: &mut App, i: usize) {
    let (viewport, scale) = (s.viewport, s.scale);
    let Some(tab) = s.tabs.get_mut(i) else { return };
    let Some(ed) = tab.edit.editor.as_mut() else { return };
    let t0 = rune::time::now();
    let doc = if !ed.doc.has_overlay() {
        Ok(ed.base.clone())
    } else {
        ed.doc.overlay().and_then(|o| ed.base.with_overlay(o))
    };
    let doc = match doc {
        Ok(d) => d,
        Err(e) => {
            s.edit.error = Some(t::cant_show_edit(e));
            return;
        }
    };
    let keys = ed.doc.page_keys();
    let mut first: HashMap<u64, usize> = HashMap::new();
    for (p, k) in ed.keys.iter().enumerate() {
        first.entry(*k).or_insert(p);
    }
    let pairs: Vec<(usize, usize)> = keys.iter().enumerate().filter_map(|(j, k)| first.get(k).map(|&p| (p, j))).collect();
    let ckeys = ed.doc.content_keys();
    let mut cfirst: HashMap<u64, usize> = HashMap::new();
    for (p, k) in ed.ckeys.iter().enumerate() {
        cfirst.entry(*k).or_insert(p);
    }
    let ocr_pairs: Vec<(usize, usize)> = ckeys.iter().enumerate().filter_map(|(j, k)| cfirst.get(k).map(|&p| (p, j))).collect();
    ed.ckeys = ckeys;
    ed.keys = keys;
    tab.edit.fields = forms::fields(&ed.doc);
    #[cfg(feature = "fs")]
    forms::refresh_targets(ed, &tab.path, &mut tab.edit.fields);
    let old = tab.doc.replace(doc.clone());
    // Another document: its annotations may have moved, so the 3D viewport and the page's model
    // cache are for a file that is no longer on screen.
    tab.scene3d.on_doc_change();
    let old_sizes = tab.view.layout.sizes.clone();
    let sizes = Arc::new(doc.page_sizes());
    // Pages the edit changed in place (an annotation added): their old pixels stay up, marked
    // provisional, until the new ones land, so the page doesn't flash white.
    let kept: std::collections::HashSet<usize> = pairs.iter().map(|&(_, j)| j).collect();
    let rotated = i == s.active && old_sizes.len() == sizes.len() && old_sizes.iter().zip(sizes.iter()).enumerate().any(|(p, (old, new))| {
        !kept.contains(&p) && old != new && old.w == new.h && old.h == new.w
    });
    let redrawn: std::collections::HashSet<usize> = (0..sizes.len()).filter(|j| !kept.contains(j) && old_sizes.get(*j) == sizes.get(*j)).collect();
    relay(&mut tab.view, sizes.clone(), &pairs, viewport, scale);
    // A document split against itself: its other view too, in its own pane.
    if let Some(v) = &mut tab.second {
        let vp = if v.viewport[0] > 0.0 { v.viewport } else { viewport };
        relay(v, sizes, &pairs, vp, scale);
    }
    tab.search.retain_pages(doc.page_count());
    let query = tab.search.query.clone();
    // The outline follows page edits and its own (`Op::SetOutline`), and their undoing.
    let rows = crate::app::outline_rows(&doc.outline());
    // A page edit leaves the entries as they were, and the reader's folding with them.
    let keep = crate::outline::same(&tab.outline, &rows);
    tab.outline = rows;
    tab.outline_loaded = true;
    tab.ov.rebuild(&tab.outline, keep);
    let rows = tab.outline.len();
    // Picks and a Shift run's anchor name the rows of the tab they're on: a page edit keeps the
    // entries (and the picks still on them); a change to the entries, or its undoing, leaves rows
    // that are others.
    if s.edit.ol.pick_tab == Some(tab.id) {
        if keep {
            s.edit.ol.picks.retain(|i| *i < rows);
        } else {
            s.edit.ol.picks.clear();
            s.edit.ol.anchor = None;
        }
    }
    // The pick and the rename are the tab in view's; an edit to a tab behind leaves them.
    if i == s.active {
        let keep_selected = s.edit.ol.selected.filter(|i| *i < rows);
        bookmarks::select(s, keep_selected);
        s.edit.ol.renaming = s.edit.ol.renaming.filter(|i| *i < rows);
    }
    // The edit shows a new document: the old one's clips stop (their keys name it).
    crate::media::replaced(&mut s.media, old.as_ref(), &doc);
    if let Some(old) = old {
        let (o, n) = (old.id(), doc.id());
        s.staged.retain(|k, _| k.doc != o);
        s.renderer.replace_doc(o, n, &pairs);
        if let Some(g) = &s.gpu {
            g.replace_doc(o, n, &pairs, &redrawn);
        }
        let to: HashMap<usize, Vec<usize>> = pairs.iter().fold(HashMap::new(), |mut m, &(a, b)| {
            m.entry(a).or_default().push(b);
            m
        });
        for map in [&mut s.tiles, &mut s.edit.thumbs] {
            let moved: Vec<(TileKey, Shown)> = map.extract_if(|k, _| k.doc == o).collect();
            for (k, sh) in moved {
                // Pixels are shared handles: a duplicated page shows the same ones twice.
                for &p in to.get(&(k.page as usize)).into_iter().flatten() {
                    map.insert(TileKey { doc: n, page: p as u32, ..k }, Shown { px: sh.px.clone(), lent: sh.lent.clone(), ..sh });
                }
                // Not lent: a lent tile isn't rendered again (`tiles::sync`), and these are the
                // page as it was, to be replaced (the edit never showed until the page was let go).
                if redrawn.contains(&(k.page as usize)) && !map.contains_key(&TileKey { doc: n, ..k }) {
                    map.insert(TileKey { doc: n, ..k }, Shown { provisional: true, lent: None, ..sh });
                }
            }
        }
        for &(p, j) in &ocr_pairs {
            if let Some(ocr) = old.ocr_page(p) {
                let _ = doc.set_ocr(j, (*ocr).clone());
            }
        }
        s.ocr.carry(o, n, &ocr_pairs);
        s.prefetch.forget(o);
        s.prefetched.retain(|(d, _)| *d != o);
    }
    if s.trace {
        eprintln!("trace: {:>7.1} ms edit shown: {} pages in {:.1} ms, {} kept", crate::app::process_ms(), doc.page_count(), t0.elapsed().as_secs_f32() * 1000.0, pairs.len());
    }
    if !query.trim().is_empty() {
        s.start_search_in(i, query);
    }
    if rotated {
        crate::tiles::handoff(s);
    } else {
        crate::tiles::sync(s);
    }
}

// ---- Page operations on the active tab's selection ----

/// The selected pages, or the page in view when none is selected.
/// A view of an edited document laid out for its new pages, the page in view kept in view
/// (where it went, if it moved).
fn relay(v: &mut crate::tab::View, sizes: Arc<Vec<reader_core::Size>>, pairs: &[(usize, usize)], viewport: [f32; 2], scale: f32) {
    let last = sizes.len().saturating_sub(1);
    v.selection = None;
    v.relay(sizes, |p| pairs.iter().find(|(o, _)| *o == p).map_or(p.min(last), |(_, j)| *j), viewport, scale);
}

/// What a selection command acts on: the pages selected where they show, else the page in view.
pub(crate) fn targets(s: &App) -> Vec<usize> {
    let Some(tab) = s.tab() else { return vec![] };
    match page_commands::selected(s) {
        Some(sel) => sel.iter().copied().collect(),
        None => vec![tab.view.vis.current.min(tab.view.layout.len().saturating_sub(1))],
    }
}

fn picks(s: &mut App) -> Option<Vec<Pick>> {
    editor(s).map(|e| e.doc.picks())
}

pub(crate) fn set_pages(s: &mut App, picks: Vec<Pick>, select: BTreeSet<usize>) {
    if apply(s, Op::SetPages { picks, options: Default::default() }).is_some()
        && let Some(tab) = s.tab_mut()
    {
        tab.edit.anchor = select.first().copied();
        tab.edit.selected = select;
    }
}

pub fn rotate(s: &mut App, degrees: i32) {
    let pages = targets(s);
    if !pages.is_empty() {
        apply(s, Op::Rotate { pages, degrees, absolute: false });
    }
}

pub fn delete(s: &mut App) {
    let pages = targets(s);
    let Some(all) = picks(s) else { return };
    if pages.len() >= all.len() {
        s.edit.error = Some(t::needs_a_page().into());
        return;
    }
    let first = pages[0];
    let selected: std::collections::HashSet<usize> = pages.iter().copied().collect();
    let kept: Vec<Pick> = all.into_iter().enumerate().filter(|(i, _)| !selected.contains(i)).map(|(_, p)| p).collect();
    let at = first.min(kept.len() - 1);
    set_pages(s, kept, [at].into());
}

pub fn duplicate(s: &mut App) {
    let pages = targets(s);
    let Some(all) = picks(s) else { return };
    let selected: std::collections::HashSet<usize> = pages.iter().copied().collect();
    let mut out = Vec::with_capacity(all.len() + pages.len());
    let mut copies = BTreeSet::new();
    for (i, p) in all.into_iter().enumerate() {
        out.push(p);
        if selected.contains(&i) {
            copies.insert(out.len());
            out.push(p);
        }
    }
    set_pages(s, out, copies);
}

/// Move the selected pages to before page `to` (`to` = the page count: to the end).
pub fn move_to(s: &mut App, to: usize) {
    let pages = targets(s);
    let Some(all) = picks(s) else { return };
    let to = to.min(all.len());
    let selected: std::collections::HashSet<usize> = pages.iter().copied().collect();
    let moving: Vec<Pick> = pages.iter().map(|&i| all[i]).collect();
    let at = to - pages.iter().filter(|&&i| i < to).count();
    let mut rest: Vec<Pick> = all.iter().enumerate().filter(|(i, _)| !selected.contains(i)).map(|(_, p)| *p).collect();
    let n = moving.len();
    rest.splice(at..at, moving);
    if rest == all {
        return;
    }
    set_pages(s, rest, (at..at + n).collect());
}

/// Insert every page of `files` before page `at`.
pub fn insert_files(s: &mut App, files: &[PathBuf], at: usize) {
    let Some(mut all) = picks(s) else { return };
    let at = at.min(all.len());
    let mut new = Vec::new();
    for f in files {
        let Some(ed) = s.tab_mut().and_then(|t| t.edit.editor.as_mut()) else { return };
        let index = ed.doc.source_count();
        match open_bytes(f).and_then(|b| edit::source(b, None, Some(f), index as u16)) {
            Ok(src) => {
                let n = src.page_refs().len();
                let k = ed.doc.add_source(Arc::new(src));
                new.extend((0..n).map(|page| Pick { source: k, page, rotate: 0 }));
            }
            Err(e) => {
                s.edit.error = Some(t::cant_insert(f.display(), e));
                return;
            }
        }
    }
    let n = new.len();
    all.splice(at..at, new);
    set_pages(s, all, (at..at + n).collect());
}

/// Insert from file… after the selection or the page in view (`page_commands::insert_gap`).
pub fn insert_dialog(s: &mut App, tx: &mut Tx) {
    insert_dialog_at(s, page_commands::insert_gap(s), tx);
}

/// Insert from file… before page `at`; the gap's line shows while the dialog is open.
pub fn insert_dialog_at(s: &mut App, at: usize, tx: &mut Tx) {
    s.edit.inserting = Some(at);
    let options = FileDialogOptions { title: t::insert_dialog_title().into(), ..Default::default() }.filter("PDF", &["pdf"]);
    crate::files::ask_open(tx, options, move |s: &mut App, paths, _tx| {
        s.edit.inserting = None;
        if !paths.is_empty() {
            insert_files(s, &paths, at);
        }
        paths.iter().for_each(|p| crate::files::release(p));
    });
}

/// The file at `path` as a save left it: its length and modified time, or none where it can't
/// be read (the browser holds files in memory).
fn file_stamp(path: &Path) -> Option<(u64, i128)> {
    let m = std::fs::metadata(path).ok()?;
    let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as i128);
    Some((m.len(), at))
}

/// Write the selected pages (as edited) to a new file.
pub fn extract_dialog(s: &mut App, tx: &mut Tx) {
    let Some(tab) = s.tab() else { return };
    let stem = tab.path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let options = FileDialogOptions { title: t::extract_dialog_title().into(), file_name: Some(t::extract_file_name(stem)), ..Default::default() }.filter("PDF", &["pdf"]);
    let pages = targets(s);
    crate::files::ask_save(tx, options, move |s: &mut App, target, _tx| extract(s, &pages, &crate::files::path_of(&target)));
}

pub fn extract(s: &mut App, pages: &[usize], path: &Path) {
    let Some(ed) = editor(s) else { return };
    let mut doc = ed.doc.clone();
    let all = doc.picks();
    let picks: Vec<Pick> = pages.iter().filter_map(|&i| all.get(i).copied()).collect();
    let res = doc.apply(Op::SetPages { picks, options: Default::default() }).map_err(|e| e.to_string()).and_then(|_| {
        // A new file: no other app's version to meet.
        write(&doc, path, false, false, None).map_err(|e| match e {
            Unsaved::Failed(why) => why,
            Unsaved::Changed => t::cant_save(path.display(), "changed"),
        })
    });
    s.edit.error = res.err();
}

/// Download…: a copy of the active tab's document through the browser's save picker (a
/// download where it has none), written as Save As writes, while the tab stays on its own file
/// (a Google Drive file's tab, src/drive).
#[cfg(target_arch = "wasm32")]
pub fn download_copy(s: &mut App, tx: &mut Tx) {
    let Some(tab) = s.tab().filter(|t| t.doc.is_some()) else { return };
    let (id, name) = (tab.id, tab.path.file_name().map(|n| crate::files::pdf_file_name(&n.to_string_lossy())));
    let options = FileDialogOptions { title: t::save_as_title().into(), file_name: name, ..Default::default() }.filter("PDF", &["pdf"]);
    crate::files::ask_save(tx, options, move |s: &mut App, target, _tx| {
        let Some(i) = s.tabs.iter().position(|t| t.id == id) else { return };
        if i == s.active {
            commit_typing(s);
        }
        let active = s.active;
        s.active = i;
        let ok = editor(s).is_some();
        s.active = active;
        let Some(ed) = s.tabs[i].edit.editor.as_ref().filter(|_| ok) else { return };
        let path = crate::files::path_of(&target);
        // A new file: no other app's version to meet.
        let res = write(&ed.doc, &path, false, true, None).map(|_| ()).map_err(|e| match e {
            Unsaved::Failed(why) => why,
            Unsaved::Changed => t::cant_save(path.display(), "changed"),
        });
        s.edit.error = res.err();
    });
}

// ---- Saving ----

pub fn signed_notice(s: &App, k: &Kit) -> Option<El> {
    use rune_kit::{IconButton, IconButtonVariant};
    s.tab().filter(|t| t.edit.signed && !t.edit.signed_dismissed)?;
    let words = t::signed_notice();
    let pill = row().key("signed-notice").min_h(28.0).py(2.0).pl(12.0).pr(4.0).gap(6.0)
        .radius(14.0).center().shrink().min_w(0.0).fill(k.c.bg_base)
        .child(rune::text(words).font(k.ty.small_medium).color(k.c.text_muted).wrap().shrink().min_w(0.0))
        .child(IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).help(t::close())
            .on_press(|s: &mut App| {
                if let Some(tab) = s.tab_mut() {
                    tab.edit.signed_dismissed = true;
                }
            }).build(k).key("signed-close"));
    Some(crate::chrome::top_notice(s, pill, k))
}


/// Areas the document's redactions removed, where they still are: those not followed by an edit
/// that moves pages or changes their geometry (those were checked when applied).
fn redactions(doc: &EditDoc) -> Vec<(usize, Vec<[f64; 4]>)> {
    let h = doc.history();
    let mut out = Vec::new();
    for (i, op) in h.iter().enumerate() {
        if let Op::Redact { areas, .. } = op
            && !h[i + 1..].iter().any(|o| matches!(o, Op::SetPages { .. } | Op::Rotate { .. } | Op::Crop { .. } | Op::Uncrop { .. } | Op::Resize { .. }))
        {
            out.extend(areas.iter().cloned());
        }
    }
    out
}

/// Save with redactions: always a full rewrite, to a file beside the target, whose text is
/// extracted again (nothing may be left under a redaction) before it replaces the target.
fn write_redacted(doc: &EditDoc, path: &Path, in_place: bool, areas: &[(usize, Vec<[f64; 4]>)]) -> Result<reader_ops::edit::SaveReport, String> {
    // A random name beside the target (the save renames over it): nothing can be planted there ahead.
    let tmp = crate::files::temp_beside(path, "redacted");
    let mut o = SaveOptions { mode: reader_ops::edit::SaveMode::Rewrite, new_file: !in_place, ..Default::default() };
    document::keep_encrypted(doc, doc.source(0).path.as_deref().unwrap_or(path), &mut o).map_err(|e| t::cant_save(path.display(), e))?;
    let res = (|| {
        let report = crate::files::save_doc(doc, &tmp, false, &o).map_err(|e| t::cant_save(path.display(), e))?;
        if report.mode != "rewrite" {
            return Err(t::not_saved_appended(path.display()));
        }
        let check = crate::files::open_document(&tmp, o.encrypt.as_ref().map(|e| e.user_password.as_str())).map_err(t::not_saved_doesnt_open)?;
        if check.page_count() != doc.page_count() {
            return Err(t::not_saved_page_count(check.page_count() as u64, doc.page_count()));
        }
        match engine::leftover(&check, areas) {
            Ok((0, _)) => {}
            Ok((n, sample)) => return Err(t::not_saved_redactions(n as u64, sample)),
            Err(e) => return Err(t::not_saved_unchecked(e)),
        }
        drop(check);
        crate::files::replace(&tmp, path).map_err(|e| t::cant_save(path.display(), e))?;
        Ok(report)
    })();
    if res.is_err() {
        crate::files::remove(&tmp);
    }
    res
}

/// Save atomically, checked before it replaces the file. `whole` writes every object instead of
/// appending: a file read repaired needs it (an update would carry the damage forward, and the
/// read-back that checks the save would trip on the original's own cross-reference data), and so
/// does a file that no longer begins with the document as opened (a save wrote it whole, or to
/// another file): an update appended to the document's own bytes would drop what that file holds.
fn write(doc: &EditDoc, path: &Path, in_place: bool, whole: bool, saved_file: Option<(u64, i128)>) -> Result<reader_ops::edit::SaveReport, Unsaved> {
    if doc.history().iter().any(|o| matches!(o, Op::Redact { .. })) {
        // Written beside it and renamed over it, past `EditDoc::save`'s own question.
        if in_place && !doc.file_fits(path, saved_file) {
            return Err(Unsaved::Changed);
        }
        return write_redacted(doc, path, in_place, &redactions(doc)).map_err(Unsaved::Failed);
    }
    let mode = if whole { reader_ops::edit::SaveMode::Rewrite } else { Default::default() };
    let mut o = SaveOptions { new_file: !in_place, mode, saved_file, ..Default::default() };
    document::keep_encrypted(doc, doc.source(0).path.as_deref().unwrap_or(path), &mut o).map_err(|e| Unsaved::Failed(t::cant_save(path.display(), e)))?;
    // `EditDoc::save` reads the new file back (it parses, with every page) before it replaces
    // the old one, so a bad write never reaches the file; nor over one another app changed.
    crate::files::save_doc(doc, path, in_place, &o).map_err(|e| match e.kind {
        reader_core::ErrorKind::Changed => Unsaved::Changed,
        _ => Unsaved::Failed(t::cant_save(path.display(), e)),
    })
}

/// Why a save didn't write the file.
enum Unsaved {
    /// Another app changed the file since: the person chooses what to do (recovery::changed_dialog).
    Changed,
    Failed(String),
}

/// Whether an inline edit or a signature in progress must hold off an automatic restart.
#[cfg(any(test, feature = "updates"))]
pub(crate) fn has_uncommitted(s: &App) -> bool {
    sign::dialog_open(s) || forms::has_uncommitted(s) || text_edit::has_uncommitted(s) || text_box::has_uncommitted(s) || markup::has_uncommitted(s)
}

/// Whether tab `tab_id` holds uncommitted inline typing (form field, text edit, text box, or note).
#[cfg(any(test, feature = "fs"))]
pub(crate) fn has_uncommitted_in(s: &App, tab_id: u64) -> bool {
    forms::has_uncommitted_in(s, tab_id)
        || text_edit::has_uncommitted_in(s, tab_id)
        || text_box::has_uncommitted_in(s, tab_id)
        || markup::has_uncommitted_in(s, tab_id)
}

/// What's being typed into a form field, a text edit, a text box or a note, taken into the
/// document before a save or close. Returns false if any active editor refused to commit (e.g. an
/// overflowing paragraph, a form script refusal, or unrepresentable text-box characters).
pub(crate) fn commit_typing(s: &mut App) -> bool {
    let ok = forms::commit(s) & text_edit::commit(s) & text_box::commit(s);
    markup::close_note(s);
    ok
}

/// Save tab `i` to its file (an incremental update where the save policy allows, else a
/// rewrite), or to `to` (Save As: a compact rewrite). The tab keeps its editor: the edits, the
/// undo and redo of them, and the pages already rendered stay, and the saved state becomes the
/// clean point (undoing back to it makes the tab clean, a new edit from before it doesn't). A
/// save that wrote redactions starts the history again: what they removed is gone once saved.
pub fn save(s: &mut App, i: usize, to: Option<PathBuf>) -> bool {
    save_to(s, i, to, false)
}

/// Save tab `i` over its file that another app changed since: the person's version replaces
/// that app's (Save anyway), written whole.
pub fn save_over(s: &mut App, i: usize) -> bool {
    save_to(s, i, None, true)
}

fn save_to(s: &mut App, i: usize, to: Option<PathBuf>, over: bool) -> bool {
    if i == s.active && !commit_typing(s) {
        return false;
    }
    // The document's Will Save scripts: what they change is saved with it.
    crate::js::will_save(s, i);
    // A scan still coming in, or its text still being read: saved once they're done.
    if crate::scan::wait_to_save(s, i, &to) {
        return false;
    }
    // One file, one tab: Save As over a file another tab shows closes that tab once it's written
    // (its document is the file replaced); one with unsaved changes isn't saved over, which would
    // leave its changes on a file that's gone (the tablet tabs' rename keeps the same rule).
    let others: Vec<(u64, bool)> = to
        .as_ref()
        .map(|p| {
            let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
            s.tabs.iter().enumerate().filter(|&(j, t)| j != i && t.path == p).map(|(_, t)| (t.id, t.edit.dirty())).collect()
        })
        .unwrap_or_default();
    if others.iter().any(|&(_, dirty)| dirty) {
        let why = t::cant_save(to.as_deref().unwrap_or(Path::new("")).display(), t::save_as_open_elsewhere());
        crate::recovery::save_failed(s, i, &why);
        s.edit.error = Some(why);
        return false;
    }
    let Some(tab) = s.tabs.get_mut(i) else { return false };
    let path = to.clone().unwrap_or_else(|| tab.path.clone());
    let in_place = to.as_ref().is_none_or(|p| *p == tab.path);
    // Google Drive's New: an untitled document whose first save makes the file, edited or not.
    let new_place = tab.edit.untitled && crate::files::new_place(&tab.path);
    if (tab.edit.editor.is_none() || !tab.edit.dirty()) && in_place && !new_place {
        return true;
    }
    if tab.edit.editor.is_none() {
        let active = s.active;
        s.active = i;
        let ok = editor(s).is_some();
        s.active = active;
        if !ok {
            return false;
        }
    }
    let tab = &mut s.tabs[i];
    if tab.edit.untitled && in_place && !new_place {
        // It has no place of its own yet: Save asks (save_command).
        return false;
    }
    // Scanned pages' recognised text, laid over them in the file.
    crate::scan::text_layers(s, i);
    let tab = &mut s.tabs[i];
    let ed = tab.edit.editor.as_ref().expect("editor");
    let id = tab.id;
    // Save As can point back at the signed file, including through a symlink or "..".
    // Check after committing typing, scripts and OCR, before even the redaction writer.
    if tab.edit.signed && (over || ed.rebased || tab.damaged.is_some() || ed.doc.requires_signed_copy())
        && (in_place || std::fs::canonicalize(&path).is_ok_and(|p| p == tab.path))
    {
        s.edit.signed_save = Some(id);
        return false;
    }
    let redacted = ed.doc.history().iter().any(|o| matches!(o, Op::Redact { .. }));
    let whole = ed.rebased || tab.damaged.is_some();
    let saved_file = ed.saved_file;
    let t0 = rune::time::now();
    let mode = match write(&ed.doc, &path, in_place && !over, whole || over, saved_file) {
        Ok(r) => {
            if s.trace {
                eprintln!("trace: {:>7.1} ms saved {} ({}: {}) in {:.1} ms", crate::app::process_ms(), path.display(), r.mode, r.reason, t0.elapsed().as_secs_f32() * 1000.0);
            }
            r.mode
        }
        Err(Unsaved::Changed) => {
            // Nothing written, the edits stay (journaled): the person chooses.
            crate::recovery::file_changed(s, i);
            return false;
        }
        Err(Unsaved::Failed(e)) => {
            // The file is as it was and the edits stay, journaled (recovery.rs).
            reader_log::error!("can't save {}: {e}", path.display());
            crate::recovery::save_failed(s, i, &e);
            s.edit.error = Some(e);
            return false;
        }
    };
    s.edit.error = None;
    for (other, _) in others {
        s.close_tab_id(other);
    }
    let Some(i) = s.tabs.iter().position(|t| t.id == id) else { return true };
    s.edit.signed_save = None;
    text_edit::saved(s, id);
    crate::recovery::saved(s, i);
    if std::mem::take(&mut s.tabs[i].edit.untitled) {
        image_pages::forget(&s.tabs[i].path);
    }
    if s.tabs[i].edit.signed && mode == "rewrite" {
        // The copy has empty signature fields. Reload its widgets and appearances too.
        reload::from_disk(s, i, path);
        return true;
    }
    if redacted {
        // What redactions removed is gone once saved, as their confirmation says: the history
        // starts again, so undo can't bring the content back. (A compressed, encrypted or
        // repaired copy starts it again too, `reopen`.)
        reopen(s, i, path);
        return true;
    }
    // The file holds the document's state now: its history stays, so undo goes back before the
    // save; the clean point is that state's mark. A rewrite (Save As, a repaired file) leaves the
    // file no longer beginning with the document as opened: the next save writes it whole too.
    let tab = &mut s.tabs[i];
    tab.damaged = None;
    if let Some(ed) = tab.edit.editor.as_mut() {
        // The file as this save left it, appended or whole: the next save over it knows it as
        // its own (`EditDoc::file_fits`), not another app's.
        ed.mark_saved(mode == "rewrite", file_stamp(&path));
        #[cfg(feature = "fs")]
        {
            // Capture it as an owned snapshot now, never by mapping or re-reading a potentially replaced path.
            ed.saved_pdf = Some(crate::files::open_tab(&path, document::password(&path).as_deref()));
            forms::refresh_targets(ed, &path, &mut tab.edit.fields);
        }
    }
    if tab.path != path {
        tab.title = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
        tab.path = path;
    }
    #[cfg(feature = "fs")]
    s.watcher.follow(tab, crate::files::watch::Stamp::read(&tab.path));
    // After the clean point: what the Did Save scripts change is an edit after the save.
    crate::js::did_save(s, i);
    s.mark_dirty();
    true
}

/// ⌘S: save the active tab where it is, or ask where for an untitled one.
pub fn save_command(s: &mut App, tx: &mut Tx) {
    // In the browser a file opened has nowhere to be written back: Save asks where (files.rs).
    // A Google Drive file the person can only view is saved as a new file of theirs in Drive.
    #[cfg(target_arch = "wasm32")]
    if s.tab().is_some_and(|t| crate::drive::read_only(&t.path)) {
        crate::drive::save_as(s);
        return;
    }
    if s.tab().is_some_and(|t| (t.edit.untitled && !crate::files::new_place(&t.path)) || !crate::files::has_place(&t.path)) {
        save_as_dialog(s, tx);
    } else {
        let i = s.active;
        save(s, i, None);
    }
}

/// A save that never reached its place (the browser's upload to Google Drive failed, or its
/// sign-in was cancelled, src/drive): the tab's changes count as unsaved again, so closing asks
/// and Save sends them once more.
#[cfg(target_arch = "wasm32")]
pub(crate) fn not_saved(s: &mut App, path: &Path) {
    for tab in s.tabs.iter_mut().filter(|t| t.path == path) {
        if let Some(ed) = tab.edit.editor.as_mut() {
            // No state's mark: the document is at none the file holds.
            ed.saved = u64::MAX;
        }
    }
    s.mark_dirty();
}

/// Show a file an operation wrote whole (a compressed, encrypted or repaired copy, which the
/// edits' history no longer describes): same pages, so everything rendered stays; the history
/// starts again. A save keeps the editor instead (`save`).
pub(crate) fn reopen(s: &mut App, i: usize, path: PathBuf) {
    #[cfg(feature = "fs")]
    let stamp = crate::files::watch::Stamp::read(&path);
    let Ok(doc) = crate::files::open_tab(&path, document::password(&path).as_deref()) else { return };
    s.edit.mk.picked = None;
    let tab = &mut s.tabs[i];
    tab.edit.revs = tab.edit.rev() + 1;
    tab.edit.editor = None;
    // Agents' steps were ranges of the history that's gone.
    s.agents.steps.remove(&tab.id);
    if tab.path != path {
        tab.title = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
        tab.path = path;
    }
    #[cfg(feature = "fs")]
    s.watcher.follow(tab, stamp);
    let n = doc.page_count();
    tab.edit.signed = EditDoc::has_doc_mdp(&doc) || (doc.info().has_form && forms::load(&doc, &tab.path).2);
    tab.edit.signed_dismissed = false;
    // The file written reads without repairs (or, saved over a damaged one, is checked again).
    tab.damaged = None;
    let old = tab.doc.replace(doc.clone());
    tab.scene3d.on_doc_change();
    crate::repair::check(tab);
    crate::media::replaced(&mut s.media, old.as_ref(), &doc);
    if let Some(old) = old {
        let pairs: Vec<(usize, usize)> = (0..n).map(|p| (p, p)).collect();
        let (o, nid) = (old.id(), doc.id());
        s.staged.retain(|k, _| k.doc != o);
        s.renderer.replace_doc(o, nid, &pairs);
        if let Some(g) = &s.gpu {
            g.replace_doc(o, nid, &pairs, &Default::default());
        }
        for map in [&mut s.tiles, &mut s.edit.thumbs] {
            let moved: Vec<(TileKey, Shown)> = map.extract_if(|k, _| k.doc == o).collect();
            map.extend(moved.into_iter().map(|(k, sh)| (TileKey { doc: nid, ..k }, sh)));
        }
        for p in 0..n {
            if let Some(ocr) = old.ocr_page(p) {
                let _ = doc.set_ocr(p, (*ocr).clone());
            }
        }
        s.ocr.carry(o, nid, &pairs);
        s.prefetch.forget(o);
        s.prefetched.retain(|(d, _)| *d != o);
    }
    s.mark_dirty();
    crate::tiles::sync(s);
}

pub fn save_as_dialog(s: &mut App, tx: &mut Tx) {
    if s.tab().is_some_and(|t| t.edit.signed) && !commit_typing(s) {
        return;
    }
    if let Some(tab) = s.tab()
        && tab.edit.signed
        && tab.edit.editor.as_ref().is_some_and(|e| e.rebased || e.doc.requires_signed_copy())
    {
        s.edit.signed_save = Some(tab.id);
        return;
    }
    save_as_then(s, tx, |_, _| {});
}

/// Save As, then `then` once the file is written (a picker cancelled, or a save that failed,
/// doesn't go on).
pub fn save_as_then(s: &mut App, tx: &mut Tx, then: fn(&mut App, &mut Tx)) {
    let Some(tab) = s.tab() else { return };
    if tab.doc.is_none() {
        return;
    }
    let (id, name) = (tab.id, tab.path.file_name().map(|n| crate::files::pdf_file_name(&n.to_string_lossy())));
    // An untitled document's file is under the cache: the dialog starts where it likes.
    let (name, directory) = if tab.edit.untitled { (Some(crate::files::pdf_file_name(&tab.title)), None) } else { (name, tab.path.parent().map(Path::to_path_buf)) };
    let name = if tab.edit.signed {
        Some(t::signed_copy_name(tab.path.file_stem().unwrap_or_default().to_string_lossy()))
    } else {
        name
    };
    let options = FileDialogOptions { title: t::save_as_title().into(), file_name: name, directory, ..Default::default() }.filter("PDF", &["pdf"]);
    crate::files::ask_save(tx, options, move |s: &mut App, target, tx| {
        if let Some(i) = s.tabs.iter().position(|t| t.id == id)
            && save(s, i, Some(crate::files::path_of(&target)))
        {
            then(s, tx);
        }
    });
}

// ---- Unsaved changes ----

/// "Save changes to …?" while closing a tab or the window with unsaved edits.
pub fn closing_dialog(s: &App, k: &rune_kit::Kit, layer: &mut Vec<rune::El>) {
    use rune_kit::{Button, ButtonVariant, Dialog};
    if let Some(id) = s.edit.signed_save
        && let Some(tab) = s.tabs.iter().find(|t| t.id == id)
    {
        let cancel = |s: &mut App| {
            s.edit.signed_save = None;
            cancel_closing(s);
        };
        let actions = row().w_full().padding(16.0).gap(8.0).child(rune::el().grow(1.0))
            .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(cancel).build(k).key("signed-cancel"))
            .child(Button::new(t::save_copy()).variant(ButtonVariant::Submit).shortcut("↩")
                .on_press(move |s: &mut App, tx: &mut Tx| {
                    let Some(i) = s.tabs.iter().position(|t| t.id == id) else { return };
                    s.activate(i);
                    save_as_then(s, tx, |s, tx| {
                        if let Some(closing) = s.edit.closing.take() {
                            go_on(s, closing, tx);
                        }
                    });
                }).build(k).key("signed-save-copy").default_button());
        let mut dialog = Dialog::new("signed-save", t::save_changes(&tab.title)).close_button(false)
            .description(t::signed_save_about()).width(440.0).fit().open(true).on_close(cancel);
        if let Some(e) = &s.edit.error {
            dialog = dialog.child(row().w_full().px(16.0).child(crate::chrome::inline_error("signed-error", e.clone(), k).grow(1.0)));
        }
        dialog.child(actions).build(k, layer);
        return;
    }
    let Some(closing) = s.edit.closing else { return };
    // Its Save met a file another app changed: that question first (recovery::changed_dialog).
    if s.recovery.changed.is_some() {
        return;
    }
    let Some(tab) = asked(s, closing).and_then(|i| s.tabs.get(i)) else { return };
    let title = t::save_changes(&tab.title);
    let actions = rune::row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .child(Button::new(t::dont_save()).variant(ButtonVariant::Ghost).on_press(|s: &mut App, tx: &mut Tx| settle(s, Some(false), tx)).build(k).key("dont-save"))
        .child(rune::el().grow(1.0))
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(|s: &mut App, tx: &mut Tx| settle(s, None, tx)).build(k).key("cancel"))
        .child(Button::new(t::save()).variant(ButtonVariant::Submit).shortcut("↩").on_press(|s: &mut App, tx: &mut Tx| settle(s, Some(true), tx)).build(k).key("save").default_button());
    let mut d = Dialog::new("closing", title).close_button(false).description(t::save_changes_about()).width(420.0).fit().open(true).on_close(|s: &mut App| {
        // Esc or a click outside cancels as Cancel does (`settle`).
        cancel_closing(s);
    }).child(actions);
    if let Some(e) = &s.edit.error {
        d = d.child(rune::row().w_full().px(16.0).child(crate::chrome::inline_error("closing-error", e.clone(), k).grow(1.0)));
    }
    d.build(k, layer);
}

/// Cancel an in-progress close or quit sequence, preserving any tabs that were temporarily skipped
/// via "Don't Save" so they remain dirty with their recovery journals intact.
pub(crate) fn cancel_closing(s: &mut App) {
    s.rail.closing.clear();
    s.edit.discarding.clear();
    if matches!(s.edit.closing.take(), Some(Closing::Quit)) {
        crate::updater::view::quit_cancelled(s);
    }
}

/// Next dirty tab not yet marked "Don't Save" in the current window-close / quit pass.
fn next_unsaved(s: &App) -> Option<usize> {
    s.tabs.iter().position(|t| t.edit.dirty() && !s.edit.discarding.contains(&t.id))
}

/// Finalise deferred "Don't Save" marks and delete their recovery journals right before closing
/// the window or quitting.
fn finish_discards(s: &mut App) {
    for id in std::mem::take(&mut s.edit.discarding) {
        if let Some(i) = s.tabs.iter().position(|t| t.id == id) {
            s.tabs[i].edit.discarded = true;
            if let Some(ed) = s.tabs[i].edit.editor.as_mut() {
                ed.saved = ed.doc.state_mark();
            }
            crate::recovery::discard(s, i);
        }
    }
}

/// Repeated requests while waiting for a provider need only one continuation. A
/// window close includes its tabs, and a quit includes the window.
fn defer_for_signing(s: &mut App, request: Closing) -> bool {
    if !sign::saving(s) {
        return false;
    }
    let closing = match (s.edit.after_signing.take().map(|(action, _)| action), request) {
        (Some(Closing::Quit), _) | (_, Closing::Quit) => Closing::Quit,
        (Some(Closing::Window), _) | (_, Closing::Window) => Closing::Window,
        (_, tab) => tab,
    };
    // A group close clears its queue when a tab stays open without a save prompt.
    // Keep it with the signing job so only a successful save resumes the group.
    s.edit.after_signing = Some((closing, std::mem::take(&mut s.rail.closing)));
    true
}

/// Closing tab `i` with unsaved changes asks first. True if blocked or deferred.
pub fn ask_before_closing(s: &mut App, i: usize) -> bool {
    if i == s.active && !commit_typing(s) {
        return true;
    }
    let Some(tab) = s.tabs.get(i) else { return false };
    let closing = Closing::Tab(tab.id);
    let dirty = tab.edit.dirty();
    if defer_for_signing(s, closing) {
        return true;
    }
    if dirty {
        s.edit.closing = Some(closing);
        if i != s.active {
            s.activate(i);
        }
    }
    dirty
}

/// The window's close button: commit active typing, then ask when any tab has unsaved changes.
pub fn on_close_request(s: &mut App, _tx: &mut Tx) -> rune::CloseResponse {
    if s.edit.closing.is_none() {
        s.edit.discarding.clear();
    }
    if !commit_typing(s) || defer_for_signing(s, Closing::Window) {
        return rune::CloseResponse::Defer;
    }
    match next_unsaved(s) {
        Some(i) => {
            s.edit.closing = Some(Closing::Window);
            s.activate(i);
            rune::CloseResponse::Defer
        }
        None => {
            finish_discards(s);
            rune::CloseResponse::Close
        }
    }
}

/// Quitting (⌘Q, the Dock's Quit, logout; macOS) commits active typing, then asks about each
/// edited tab first, as closing the window does.
pub fn on_quit_request(s: &mut App, _tx: &mut Tx) -> rune::QuitResponse {
    if s.edit.closing.is_none() {
        s.edit.discarding.clear();
    }
    if !commit_typing(s) {
        crate::updater::view::quit_cancelled(s);
        return rune::QuitResponse::Defer;
    }
    if defer_for_signing(s, Closing::Quit) {
        return rune::QuitResponse::Defer;
    }
    match next_unsaved(s) {
        Some(i) => {
            s.edit.closing = Some(Closing::Quit);
            s.activate(i);
            rune::QuitResponse::Defer
        }
        None => {
            finish_discards(s);
            rune::QuitResponse::Quit
        }
    }
}

/// The answer to the unsaved-changes question: save (`Some(true)`), discard (`Some(false)`) or
/// cancel (`None`).
pub fn settle(s: &mut App, save_first: Option<bool>, tx: &mut Tx) {
    let Some(closing) = s.edit.closing.take() else { return };
    let Some(keep) = save_first else {
        s.rail.closing.clear();
        s.edit.discarding.clear();
        if matches!(closing, Closing::Quit) {
            crate::updater::view::quit_cancelled(s);
        }
        return;
    };
    let Some(i) = asked(s, closing) else { return };
    if keep && (s.tabs[i].edit.untitled || !crate::files::has_place(&s.tabs[i].path)) {
        // Where to, first; the closing goes on once it's saved (cancelling keeps the tab). A
        // cancelled picker never calls back, so the rest of a closing group waits with the
        // callback rather than in `rail.closing`, where a later close would pick it up.
        let id = s.tabs[i].id;
        let queue = std::mem::take(&mut s.rail.closing);
        let options = FileDialogOptions { title: t::save_as_title().into(), file_name: Some(crate::files::pdf_file_name(&s.tabs[i].title)), ..Default::default() }.filter("PDF", &["pdf"]);
        crate::files::ask_save(tx, options, move |s: &mut App, target, tx| {
            if let Some(i) = s.tabs.iter().position(|t| t.id == id) {
                s.rail.closing = queue;
                if save(s, i, Some(crate::files::path_of(&target))) {
                    go_on(s, closing, tx);
                } else if !crate::scan::defer_closing(s, id, closing) {
                    s.edit.closing = Some(closing);
                }
            }
        });
        return;
    }
    if keep {
        let id = s.tabs[i].id;
        if !save(s, i, None) {
            // A scan still running / recognising text defers both the save and the close
            // continuation; otherwise keep the question up with the failure or file-changed dialog.
            if !crate::scan::defer_closing(s, id, closing) {
                s.edit.closing = Some(closing);
                s.recovery.failed = None;
            }
            return;
        }
    } else if matches!(closing, Closing::Tab(_)) {
        s.tabs[i].edit.discarded = true;
        if let Some(ed) = s.tabs[i].edit.editor.as_mut() {
            ed.saved = ed.doc.state_mark();
        }
        crate::recovery::discard(s, i);
    } else {
        // Multi-tab window close or quit: hold off mutating dirty state or deleting the journal
        // until every remaining dirty tab is answered, so Cancel on a later tab leaves this one
        // dirty and protected.
        let id = s.tabs[i].id;
        if !s.edit.discarding.contains(&id) {
            s.edit.discarding.push(id);
        }
    }
    go_on(s, closing, tx);
}

/// Closing or quitting goes on after the tab it asked about is saved or let go: the next edited
/// tab is asked about, or the tab, the window or the app closes.
pub fn go_on(s: &mut App, closing: Closing, tx: &mut Tx) {
    if defer_for_signing(s, closing) {
        return;
    }
    match closing {
        Closing::Tab(id) => {
            s.close_tab_id(id);
            if !s.tabs.iter().any(|t| t.id == id) {
                crate::groups::continue_close(s);
            }
        }
        // The window asks about each edited tab in turn.
        Closing::Window => match next_unsaved(s) {
            Some(next) => {
                s.activate(next);
                s.edit.closing = Some(Closing::Window);
            }
            None => {
                finish_discards(s);
                tx.close_window();
            }
        },
        Closing::Quit => match next_unsaved(s) {
            Some(next) => {
                s.activate(next);
                s.edit.closing = Some(Closing::Quit);
            }
            // In the browser, Update now's reload is the quit (updater/web.rs).
            #[cfg(target_arch = "wasm32")]
            None if s.updates.restarting => {
                finish_discards(s);
                crate::updater::view::reload(s);
            }
            // Quitting now doesn't ask again.
            None => {
                finish_discards(s);
                tx.quit();
            }
        },
    }
}

/// The tab the question is about.
fn asked(s: &App, closing: Closing) -> Option<usize> {
    match closing {
        Closing::Tab(id) => s.tabs.iter().position(|t| t.id == id),
        Closing::Window | Closing::Quit => next_unsaved(s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor() -> TabEdit {
        let doc = edit::open(Arc::new(Bytes::Owned(edit::blank_pdf(200.0, 300.0))), None, None).unwrap();
        let base = doc.engine_document(0).unwrap();
        let (keys, ckeys) = (doc.page_keys(), doc.content_keys());
        TabEdit { editor: Some(Editor::new(doc, base, keys, ckeys)), ..Default::default() }
    }

    /// Save As over a file another tab shows: that tab closes when it's clean (one file, one tab;
    /// two tabs were left on one file), and the save is refused while it has unsaved changes.
    #[test]
    fn save_as_over_a_file_another_tab_shows() {
        let dir = std::env::temp_dir().join(format!("reader-save-as-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (p, b) = (dir.join("p.pdf"), dir.join("b.pdf"));
        std::fs::write(&p, edit::blank_pdf(200.0, 300.0)).unwrap();
        std::fs::write(&b, edit::blank_pdf(300.0, 200.0)).unwrap();
        let p = std::fs::canonicalize(&p).unwrap();
        let mut s = crate::app::init_headless();
        s.tabs.clear();
        s.open_path(p.clone());
        s.open_path(b.clone());
        let at = |s: &App, path: &Path| s.tabs.iter().position(|t| t.path == path);
        let bi = at(&s, &std::fs::canonicalize(&b).unwrap()).unwrap();
        assert!(save(&mut s, bi, Some(p.clone())));
        assert_eq!(s.tabs.len(), 1, "the tab that showed the file replaced closed");
        assert_eq!(s.tabs[0].path, p);

        // An edited tab on the file: not saved over.
        s.open_path(b.clone());
        s.activate(at(&s, &p).unwrap());
        super::editor(&mut s).unwrap().doc.apply(Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
        let before = std::fs::read(&p).unwrap();
        let bi = at(&s, &std::fs::canonicalize(&b).unwrap()).unwrap();
        assert!(!save(&mut s, bi, Some(p.clone())));
        assert_eq!(std::fs::read(&p).unwrap(), before, "the edited tab's file stays as it was");
        assert_eq!(s.tabs.len(), 2);
        assert!(s.tabs[at(&s, &p).unwrap()].edit.dirty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn turn(te: &mut TabEdit) {
        te.editor.as_mut().unwrap().doc.apply(Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
    }

    fn undo(te: &mut TabEdit) {
        te.editor.as_mut().unwrap().doc.undo().unwrap();
    }

    fn redo(te: &mut TabEdit) {
        te.editor.as_mut().unwrap().doc.redo().unwrap();
    }

    fn saved(te: &mut TabEdit) {
        te.editor.as_mut().unwrap().mark_saved(false, None);
    }

    /// A save is a point in the history, not a new stack: undo goes back before it and the tab
    /// is dirty; redo comes back to exactly it and the tab is clean; and an edit made from
    /// before it is another state the save's mark never names again.
    #[test]
    fn a_save_is_a_clean_point_in_the_same_history() {
        let mut te = editor();
        assert!(!te.dirty());
        turn(&mut te);
        assert!(te.dirty());
        saved(&mut te);
        assert!(!te.dirty());
        undo(&mut te);
        assert!(te.dirty(), "undoing the saved edit is a change");
        redo(&mut te);
        assert!(!te.dirty(), "redoing it is the saved state again");
        undo(&mut te);
        turn(&mut te);
        assert!(te.dirty());
        assert!(!te.editor.as_ref().unwrap().doc.can_redo(), "a new edit ends what could be redone");
        undo(&mut te);
        assert!(te.dirty(), "the state before the save is not the save, however the history grew");
        saved(&mut te);
        assert!(!te.dirty());
    }

    /// Undo after a save reaches back before it: an edit made after the save is undone, and the
    /// next press takes back the one saved.
    #[test]
    fn undo_after_a_save_reaches_back_before_it() {
        let mut te = editor();
        turn(&mut te);
        saved(&mut te);
        turn(&mut te);
        assert!(te.dirty());
        undo(&mut te);
        assert!(!te.dirty(), "the edit after the save is gone: clean again");
        undo(&mut te);
        assert!(te.dirty(), "the edit the save wrote is taken back too");
        assert!(!te.editor.as_ref().unwrap().doc.can_undo());
    }

    #[cfg(feature = "fs")]
    fn test_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("reader-edit-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[cfg(feature = "fs")]
    fn two_page_pdf() -> Vec<u8> {
        let mut doc = edit::open(Arc::new(Bytes::Owned(edit::blank_pdf(200.0, 300.0))), None, None).unwrap();
        let src = edit::source(Arc::new(Bytes::Owned(edit::blank_pdf(300.0, 400.0))), None, None, 1).unwrap();
        let k = doc.add_source(Arc::new(src));
        let mut picks = doc.picks();
        picks.push(Pick { source: k, page: 0, rotate: 0 });
        doc.apply(Op::SetPages { picks, options: Default::default() }).unwrap();
        doc.to_bytes(&SaveOptions::default()).unwrap()
    }

    #[cfg(feature = "fs")]
    fn form_pdf() -> Vec<u8> {
        form_with_field(b"<< /FT /Tx /T (name) /V () /Type /Annot /Subtype /Widget /Rect [20 10 120 30] /P 3 0 R >>")
    }

    #[cfg(feature = "fs")]
    #[test]
    fn signed_text_edits_leave_the_original_and_save_a_copy() {
        let dir = test_dir("signed");
        let original = dir.join("original.pdf");
        let copy = dir.join("copy.pdf");
        let bytes = form_with_field(b"<< /FT /Sig /T (Signature) /V << /Type /Sig /SubFilter /ETSI.CAdES.detached /ByteRange [0 10 20 10] /Contents <0102> >> /Type /Annot /Subtype /Widget /Rect [20 10 120 30] /P 3 0 R >>");
        std::fs::write(&original, &bytes).unwrap();
        let mut s = crate::app::init_headless();
        s.tabs.clear();
        s.open_path(original.clone());
        assert!(s.tabs[0].edit.signed);
        let doc = &mut super::editor(&mut s).unwrap().doc;
        doc.apply(Op::EditText { page: 0, index: 0, text: "New line".into(), font: None }).unwrap();
        assert!(!save(&mut s, 0, None));
        assert_eq!(s.edit.signed_save, Some(s.tabs[0].id));
        assert!(s.tabs[0].edit.dirty());
        assert!(!save(&mut s, 0, Some(original.clone())));
        std::fs::copy(&original, &copy).unwrap();
        assert!(save(&mut s, 0, Some(copy.clone())));
        assert!(s.edit.signed_save.is_none());
        assert!(!s.tabs[0].edit.dirty());
        assert_eq!(s.tabs[0].path, copy);
        assert!(!s.tabs[0].edit.signed);
        super::editor(&mut s).unwrap().doc.apply(Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
        assert!(save(&mut s, 0, None), "the rewritten copy can be saved again");
        assert_eq!(std::fs::read(original).unwrap(), bytes);
        let edited = edit::open(Arc::new(Bytes::Owned(std::fs::read(copy).unwrap())), None, None).unwrap();
        assert_eq!(edited.signatures(), 0);
        assert_eq!(edit::text::runs(&edited, 0).unwrap()[0].text, "New line");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An image copied in one document pastes into another: ⌘C on the image picked in the first,
    /// then ⌘V in the second, here with nothing on the system's clipboard (as headless), from the
    /// copy kept. It lands as one edit, undone and redone, its pixels as copied; the signed second
    /// document keeps its original and saves a copy; copying text drops the image kept.
    #[cfg(feature = "fs")]
    #[test]
    fn an_image_copied_in_one_document_pastes_into_another() {
        use super::picture::{self, Pick};
        let dir = test_dir("paste-image");
        let (a, b) = (dir.join("a.pdf"), dir.join("b.pdf"));
        let pixels: Vec<u8> = (0..6u8).flat_map(|i| [40 * i, 255 - 40 * i, 7 * i]).collect();
        let mut png = Vec::new();
        {
            let mut e = ::png::Encoder::new(&mut png, 3, 2);
            e.set_color(::png::ColorType::Rgb);
            e.write_header().unwrap().write_image_data(&pixels).unwrap();
        }
        let input = edit::ImageInput { name: "p.png".into(), bytes: png };
        let doc = edit::images_to_pdf(&[input], edit::PageSize::Fixed { w: 300.0, h: 300.0, margin: 0.0 }).unwrap();
        std::fs::write(&a, doc.to_bytes(&SaveOptions::default()).unwrap()).unwrap();
        let signed = form_with_field(b"<< /FT /Sig /T (Signature) /V << /Type /Sig /SubFilter /ETSI.CAdES.detached /ByteRange [0 10 20 10] /Contents <0102> >> /Type /Annot /Subtype /Widget /Rect [20 10 120 30] /P 3 0 R >>");
        std::fs::write(&b, &signed).unwrap();
        let mut s = crate::app::init_headless();
        s.tabs.clear();
        s.open_path(a);
        s.open_path(b.clone());
        let mut tx = rune::Tx::default();
        // Picked in the first (the Edit text tool's pick of an image the page draws), copied.
        s.activate(0);
        super::editor(&mut s).unwrap();
        picture::pick(&mut s, 0, Pick::Drawn(0));
        assert!(crate::commands::by_id("copy-picked-image").unwrap().is_enabled(&s));
        picture::copy(&mut s, &mut tx);
        assert_eq!(crate::reading::images::pill(&s).as_deref(), Some(t::image_copied()));
        let (kept, _) = s.edit.pi.clip.clone().expect("the image copied is kept");
        let mut r = ::png::Decoder::new(std::io::Cursor::new(kept.as_slice())).read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (3, 2));
        // Pasted in the second, as ⌘V does with no field focused. The pick was the first's.
        s.activate(1);
        assert!(picture::current(&s).is_none());
        assert!(s.tabs[1].edit.signed);
        picture::on_paste(&mut s, &rune::ClipboardContent::default(), &mut tx);
        let added = |s: &App| edit::picture::placed(&s.tabs[1].edit.editor.as_ref().unwrap().doc, 0).unwrap();
        let placed = added(&s);
        assert_eq!(placed.len(), 1, "the image is on the page");
        assert_eq!(s.edit.pi.picked, Some((0, Pick::Added(placed[0].id.clone()))), "picked, to be moved");
        // At its size on the first page (300 × 200), at most half the 200 × 120 page.
        let r = placed[0].rect;
        assert!(((r[2] - r[0]) - 90.0).abs() < 0.01 && ((r[3] - r[1]) - 60.0).abs() < 0.01, "{r:?}");
        // The page draws the pixels copied.
        let shown = s.tabs[1].doc.clone().unwrap();
        let insp = reader_ops::inspect::Inspector::from_document(&shown).unwrap();
        let hit = insp.page_image_hits(0).unwrap().pop().expect("the page draws it");
        match insp.extract_image(0, &hit.info.id, reader_ops::inspect::ExtractMode::Decoded, None).unwrap().unwrap().1 {
            reader_ops::inspect::PixelData::Raw { width, height, channels, data } => {
                assert_eq!((width, height, channels), (3, 2, 3));
                assert_eq!(data, pixels);
            }
            _ => panic!("decoded pixels"),
        }
        super::undo(&mut s);
        assert!(added(&s).is_empty(), "undo takes it off");
        super::redo(&mut s);
        assert_eq!(added(&s).len(), 1, "redo puts it back");
        // Signed: the original stays, the save asks for a copy.
        assert!(!save(&mut s, 1, None));
        assert_eq!(s.edit.signed_save, Some(s.tabs[1].id));
        assert_eq!(std::fs::read(&b).unwrap(), signed);
        // Text selected: ⌘C copies the text, and a paste no longer brings the image back.
        s.edit.signed_save = None;
        s.select_all();
        assert!(!crate::commands::by_id("copy-picked-image").unwrap().is_enabled(&s));
        s.copy();
        assert!(s.edit.pi.clip.is_none());
        picture::on_paste(&mut s, &rune::ClipboardContent::default(), &mut tx);
        assert_eq!(added(&s).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(feature = "fs")]
    fn form_with_field(field: &[u8]) -> Vec<u8> {
        let content = b"BT /F1 12 Tf 20 95 Td (First line of paragraph) Tj ET\nBT /F1 12 Tf 20 81 Td (Second line of paragraph) Tj ET\n";
        let content_obj = format!("<< /Length {} >>\nstream\n{}\nendstream", content.len(), String::from_utf8_lossy(content));
        let objs: &[&[u8]] = &[
            b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 10 Tf 0 g) >> >>",
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 120] >>",
            b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Font << /F1 6 0 R >> >> /Annots [5 0 R] >>",
            content_obj.as_bytes(),
            field,
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        ];
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (i, body) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
        out
    }

    /// D-01 & D-02: Saving untitled doc A during multi-tab quit advances to dirty doc B without
    /// discarding B; choosing Don't Save on A then Cancel on B keeps A dirty so it can still save.
    #[cfg(feature = "fs")]
    #[test]
    fn multi_tab_quit_preserves_dirty_tabs_on_save_and_cancel() {
        let dir = test_dir("multi-quit");
        let a_tmp = dir.join("untitled.pdf");
        let a_saved = dir.join("a-saved.pdf");
        let b_path = dir.join("b.pdf");
        std::fs::write(&a_tmp, edit::blank_pdf(200.0, 300.0)).unwrap();
        std::fs::write(&b_path, edit::blank_pdf(200.0, 300.0)).unwrap();

        let mut s = crate::app::init_headless();
        s.tabs.clear();
        s.open_path(a_tmp.clone());
        s.open_path(b_path.clone());
        s.tabs[0].edit.untitled = true;
        s.activate(1);
        super::apply(&mut s, Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
        s.activate(0);
        assert!(s.tabs[0].edit.dirty() && s.tabs[1].edit.dirty());

        let mut tx = rune::Tx::default();
        assert_eq!(on_quit_request(&mut s, &mut tx), rune::QuitResponse::Defer);
        assert_eq!(s.edit.closing, Some(Closing::Quit));
        assert!(save(&mut s, 0, Some(a_saved.clone())));
        go_on(&mut s, Closing::Quit, &mut tx);
        assert_eq!(s.active, 1, "quit must advance to dirty tab B");
        assert!(s.tabs[1].edit.dirty(), "dirty tab B must not be silently discarded");
        assert_eq!(s.edit.closing, Some(Closing::Quit));

        // D-02: mark tab A dirty again, choose Don't Save on A then Cancel on B -> A stays dirty.
        s.activate(0);
        super::apply(&mut s, Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
        assert!(s.tabs[0].edit.dirty());
        s.edit.closing = None;
        assert_eq!(on_quit_request(&mut s, &mut tx), rune::QuitResponse::Defer);
        assert_eq!(s.active, 0);
        settle(&mut s, Some(false), &mut tx);
        assert_eq!(s.active, 1);
        assert!(s.tabs[0].edit.dirty(), "tab A stays dirty until quit actually finishes");
        settle(&mut s, None, &mut tx);
        assert!(s.edit.closing.is_none());
        assert!(s.edit.discarding.is_empty());
        assert!(s.tabs[0].edit.dirty(), "cancelling quit on tab B keeps tab A dirty");
        assert!(save(&mut s, 0, None), "tab A can still be saved after cancelling quit");
        assert!(!s.tabs[0].edit.dirty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// D-03 & D-04: Window close / quit commits focused form typing so it prompts to save, and a
    /// failed inline commit (e.g. unrepresentable text-box character) blocks save and close.
    #[cfg(feature = "fs")]
    #[test]
    fn close_commits_form_typing_and_blocks_on_failed_commit() {
        let dir = test_dir("commit-typing");
        let path = dir.join("form.pdf");
        std::fs::write(&path, form_pdf()).unwrap();

        let mut s = crate::app::init_headless();
        s.tabs.clear();
        s.open_path(path.clone());

        let id = s.tabs[0].id;
        assert!(!s.tabs[0].edit.dirty());

        s.edit.fm.focus = Some((id, 0, 0));
        s.edit.fm.text = rune::TextEdit::new("Alice");
        assert!(has_uncommitted(&s), "focused form typing counts as uncommitted");

        let mut tx = rune::Tx::default();
        assert_eq!(on_close_request(&mut s, &mut tx), rune::CloseResponse::Defer);
        assert!(s.tabs[0].edit.dirty(), "form typing was committed before close check");
        assert_eq!(s.edit.closing, Some(Closing::Window));

        // D-04: an overflowing paragraph edit whose commit returns false must block save and close.
        s.edit.closing = None;
        s.edit.fm.focus = None;
        assert!(save(&mut s, 0, None));
        assert!(!s.tabs[0].edit.dirty());
        assert!(text_edit::open_first_para_for_test(&mut s, 0), "paragraph should open for editing");
        s.edit.te.text = rune::TextEdit::new("Overflowing line of text ".repeat(30));
        assert!(!save(&mut s, 0, None), "failed overflowing text_edit commit must block save");
        assert!(ask_before_closing(&mut s, 0), "failed text_edit commit must block tab close");
        assert_eq!(on_close_request(&mut s, &mut tx), rune::CloseResponse::Defer);
        assert_eq!(on_quit_request(&mut s, &mut tx), rune::QuitResponse::Defer);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// D-05: Reloading an externally modified file discards stale tiles, thumbnails, prefetched
    /// text and rebuilds layout from the new document on disk.
    #[cfg(feature = "fs")]
    #[test]
    fn reload_discards_derived_state_and_rebuilds_layout() {
        let dir = test_dir("reload");
        let path = dir.join("doc.pdf");
        std::fs::write(&path, edit::blank_pdf(200.0, 300.0)).unwrap();

        let mut s = crate::app::init_headless();
        s.tabs.clear();
        s.open_path(path.clone());
        let old_id = s.tabs[0].doc.as_ref().unwrap().id();
        assert_eq!(s.tabs[0].view.layout.len(), 1);
        let stale_key = TileKey::preview(old_id, 0, 1.0);
        s.tiles.insert(stale_key, Shown { px: None, solid: rune::Color::WHITE, provisional: false, x: 0, y: 0, w: 1, h: 1, lent: None });
        s.edit.thumbs.insert(stale_key, Shown { px: None, solid: rune::Color::WHITE, provisional: false, x: 0, y: 0, w: 1, h: 1, lent: None });
        s.prefetched.insert((old_id, 0));
        super::apply(&mut s, Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
        let edited_id = s.tabs[0].doc.as_ref().unwrap().id();
        let edited_key = TileKey::preview(edited_id, 0, 1.0);
        s.tiles.insert(edited_key, Shown { px: None, solid: rune::Color::WHITE, provisional: false, x: 0, y: 0, w: 1, h: 1, lent: None });

        // Another app overwrites the file with a 2-page PDF.
        std::fs::write(&path, two_page_pdf()).unwrap();
        assert!(reload::from_disk(&mut s, 0, path.clone()));

        assert_eq!(s.tabs[0].doc.as_ref().unwrap().page_count(), 2);
        assert_eq!(s.tabs[0].view.layout.len(), 2, "layout must reflect reloaded page count");
        assert!(!s.tabs[0].edit.dirty());
        assert!(s.tiles.keys().all(|k| k.doc != edited_id && k.doc != old_id), "stale tiles must not carry over");
        assert!(s.edit.thumbs.keys().all(|k| k.doc != edited_id && k.doc != old_id), "stale thumbs must not carry over");
        assert!(s.prefetched.iter().all(|(d, _)| *d != edited_id && *d != old_id));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// D-11: Deleting the last page prunes stale search hits on that page and next_hit never panics.
    #[cfg(feature = "fs")]
    #[test]
    fn deleting_last_page_prunes_stale_search_hits() {
        let dir = test_dir("delete-search");
        let path = dir.join("two.pdf");
        std::fs::write(&path, two_page_pdf()).unwrap();

        let mut s = crate::app::init_headless();
        s.tabs.clear();
        s.open_path(path.clone());
        assert_eq!(s.tabs[0].view.layout.len(), 2);
        s.tabs[0].search.query = "needle".into();
        s.tabs[0].search.pages.insert(1, 1);
        s.tabs[0].search.current = Some((1, 0));
        s.tabs[0].search.resolved.insert(
            1,
            vec![reader_core::SearchHit { page: 1, start: 0, end: 6, rects: vec![reader_core::Rect::new(0.0, 0.0, 10.0, 10.0)] }],
        );
        s.tabs[0].edit.selected = [1].into();
        delete(&mut s);

        assert_eq!(s.tabs[0].view.layout.len(), 1);
        assert!(!s.tabs[0].search.pages.contains_key(&1), "deleted page hits must be pruned");
        assert!(!s.tabs[0].search.resolved.contains_key(&1));
        assert!(s.tabs[0].search.current.is_none());
        // Even if a stale resolved hit somehow remained, next_hit must not panic on OOB page index.
        s.tabs[0].search.pages.insert(1, 1);
        s.tabs[0].search.resolved.insert(
            1,
            vec![reader_core::SearchHit { page: 1, start: 0, end: 6, rects: vec![reader_core::Rect::new(0.0, 0.0, 10.0, 10.0)] }],
        );
        s.next_hit(true);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Pressing Return while editing text inserts a new line instead of closing; Mod+Return commits
    /// both lines into the document.
    #[cfg(feature = "fs")]
    #[test]
    fn edit_text_return_inserts_newline_and_mod_return_commits() {
        crate::init_headless_process();
        let dir = test_dir("edit-text-return");
        let path = dir.join("line.pdf");
        let stream = "BT /F1 11 Tf 1 0 0 1 64 680 Tm (Search finds any word in the document.) Tj ET";
        let pdf = format!(
            "%PDF-1.7\n             1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n             4 0 obj\n<< /Length {} >>\nstream\n{stream}\nendstream\nendobj\n             5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>\nendobj\n             trailer\n<< /Root 1 0 R >>\n%%EOF\n",
            stream.len()
        );
        std::fs::write(&path, pdf.as_bytes()).unwrap();

        let mut rt = crate::build_headless_app((1180.0, 860.0)).headless_runtime((1180.0, 860.0), rune::Env::new(true, 1.0));
        rt.update(|s, _| {
            s.tabs.clear();
            s.open_path(path.clone());
            markup::set_tool(s, markup::Tool::Text);
            let run = reader_ops::edit::text::runs(&s.tabs[0].edit.editor.as_ref().unwrap().doc, 0).unwrap().remove(0);
            let pt = [(run.rect[0] + run.rect[2]) / 2.0, (run.rect[1] + run.rect[3]) / 2.0];
            text_edit::press(s, 0, pt, false);
            let split = "Search finds ".len();
            s.edit.te.text.set_selection(split, split);
        });
        rt.frame(1.0 / 60.0);
        rt.update(|_, tx| tx.focus("text-edit", false));
        rt.frame(1.0 / 60.0);

        // Plain Enter must insert a newline and keep editing open.
        rt.key(rune::KeyEvent { key: rune::Key::Enter, mods: rune::Mods::default() });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.edit.te.open.is_some(), "pressing Enter must not close Edit text");
        assert_eq!(rt.state.edit.te.text.text, "Search finds \nany word in the document.");

        // Mod+Enter commits both lines and closes Edit text.
        let mods = if cfg!(target_os = "macos") { rune::Mods { cmd: true, ..rune::Mods::default() } } else { rune::Mods { ctrl: true, ..rune::Mods::default() } };
        rt.key(rune::KeyEvent { key: rune::Key::Enter, mods });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.edit.te.open.is_none(), "Mod+Enter must finish Edit text");
        let runs = reader_ops::edit::text::runs(&rt.state.tabs[0].edit.editor.as_ref().unwrap().doc, 0).unwrap();
        assert_eq!(runs.len(), 2, "committed Enter edit must create 2 lines: {runs:?}");
        assert_eq!(runs[0].text.trim(), "Search finds");
        assert_eq!(runs[1].text.trim(), "any word in the document.");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
