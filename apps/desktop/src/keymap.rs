//! The keyboard. Every key press comes here first (`dispatch`, Rune's `App::on_key_capture`,
//! before anything that has focus) and becomes one command of the registry (`commands.rs`),
//! looked up in the scope stack: what's open now, top first (`stack`), each layer with the
//! commands whose keys work while it's open. Esc isn't a binding but the top layer's own
//! (`Layer::escape`): it always closes or leaves what's on top. A key nothing takes goes on to
//! Rune: typing, Tab and F6, a focused control's arrows, Space and Return.
//!
//! The page's keys without ⌘, Ctrl or Alt (arrows, Space, Page Up and Down, Home, End, Return in
//! the grid) are the one exception: the focused control gets them first, and the page those it
//! leaves (`after`, Rune's `on_key` once the control passed), as AppKit's responder chain
//! hands a key to the focused view before the window. A focused button keeps Space, a toolbar
//! its arrows, a field its typing; with the keyboard on a button the arrows still scroll the page.
//!
//! The stack isn't pushed or popped: it's worked out on each press from the state that draws the
//! window, so it can't drift from what's on screen. Two rules keep keys where people expect them:
//!
//! - A layer that belongs to a part of the window (the thumbnails, the outline, the palette, a
//!   field's bar, the form field being filled) hears keys only while focus is in it, or nowhere.
//!   While a text field has focus, only the layer that owns it hears keys without ⌘, Ctrl or Alt
//!   (the palette's ↑ and ↓, Return in Find).
//! - While a text field has focus, the chords it edits with (⌘A, C, V, X, Z, arrows, Home, End
//!   and ⌫ with modifiers) are its own.
//!
//! A command's chords are the person's (the settings file's `[shortcuts]`, `config.rs`) over its
//! platform's default, in Rune's `Keybind` syntax: "mod" is ⌘ on macOS and Ctrl elsewhere, and
//! "a, b" gives alternatives, the first the one menus show. Menus, the ≡ menu, the palette,
//! tooltips and Settings all ask here (`label`), so they always agree.
//!
//! Off macOS the defaults avoid Ctrl+Alt chords (AltGr on Windows, which types characters on most
//! non-US layouts; Ubuntu's terminal is Ctrl+Alt+T), Ctrl+R and Ctrl+L (Reload; full screen in
//! other PDF readers, Go to Page in Evince) and `[ ] \ /` (AltGr on many layouts). On macOS a chord on a
//! character a layout can't type matches the key in its place, as AppKit remaps menu equivalents
//! (⌘[ is ⌘Ü on German): `Chord::matches_tx`.

use crate::app::App;
use crate::commands::{self, Command};
use reader_i18n::{Msg, msg, t};
use rune::{Chord, ChordKey, ChordMod, Key, KeyEvent, KeyPlatform, Keybind, Shortcut, Tx};
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

// ---- Defaults ----

/// A command's default chords on macOS, Windows and Linux, in Rune's `Keybind` syntax ("mod" is
/// ⌘ on macOS, Ctrl elsewhere; "a, b" alternatives, the first shown); "" for none there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keys {
    pub mac: &'static str,
    pub win: &'static str,
    pub linux: &'static str,
}

impl Keys {
    pub const NONE: Keys = Keys { mac: "", win: "", linux: "" };
    pub fn on(&self, p: KeyPlatform) -> &'static str {
        match p {
            KeyPlatform::Mac => self.mac,
            KeyPlatform::Windows => self.win,
            KeyPlatform::Linux => self.linux,
        }
    }
}

/// The same chords on every platform.
pub const fn same(k: &'static str) -> Keys {
    Keys { mac: k, win: k, linux: k }
}

/// Chords per platform.
pub const fn per(mac: &'static str, win: &'static str, linux: &'static str) -> Keys {
    Keys { mac, win, linux }
}

// ---- Scopes and layers ----

/// Where a command's keys work, as Settings groups them. Precedence is the stack's order
/// (`ORDER`), which goes from fields and menus down to the document and everywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Field,
    Menu,
    Modal,
    ImageViewer,
    Scene3D,
    Selection,
    Tool,
    Reading,
    /// Presenting the document (src/present.rs): its pages' keys, and Esc to leave.
    Presentation,
    /// A video or sound playing.
    Media,
    Document,
    Global,
}

impl Scope {
    pub const ALL: [Scope; 12] = [Scope::Global, Scope::Document, Scope::Media, Scope::Presentation, Scope::Selection, Scope::Tool, Scope::Reading, Scope::ImageViewer, Scope::Scene3D, Scope::Field, Scope::Menu, Scope::Modal];

    pub fn name(self) -> &'static str {
        match self {
            Scope::Field => t::scope_field(),
            Scope::Menu => t::scope_menu(),
            Scope::Modal => t::scope_modal(),
            Scope::ImageViewer => t::scope_image_viewer(),
            Scope::Scene3D => t::scope_scene3d(),
            Scope::Selection => t::scope_selection(),
            Scope::Tool => t::scope_tool(),
            Scope::Reading => t::reading_mode(),
            Scope::Media => t::scope_media(),
            Scope::Presentation => t::scope_presentation(),
            Scope::Document => t::scope_document(),
            Scope::Global => t::scope_global(),
        }
    }
}

/// One thing that can be open, with the commands whose keys work while it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Settings ▸ Keyboard shortcuts takes the next chord as it is.
    Recording,
    /// A menu or popover: Rune's pop-up menu, the app's own menus, the toolbar's, the popovers.
    Popup,
    Palette,
    /// Reading mode's image viewer (a modal over everything).
    ImageViewer,
    /// A dialog.
    Dialog,
    /// Settings ▸ Keyboard shortcuts' list, its search field included.
    ShortcutList,
    Settings,
    Customize,
    /// A page's 3D model, open in its place or filling the window: its keys with focus in it.
    Scene3D,
    Find,
    GoTo,
    OutlineFilter,
    TextEdit,
    FormField,
    OutlinePreview,
    /// An annotation or image picked on the page.
    Picked,
    Thumbnails,
    Outline,
    PagesSelected,
    TextSelection,
    Snapshot,
    Crop,
    Sign,
    Markup,
    SplitChooser,
    Scan,
    ReadingNote,
    Reading,
    /// Presenting the document (src/present.rs): its pages' keys, and Esc to leave.
    Presentation,
    /// A video or sound playing: its keys while focus is on it (one Tab stop) or nowhere, and
    /// Esc wherever focus is while it has a window of its own.
    Media,
    /// The page grid's arrows and Return, over the document's.
    Grid,
    Document,
    Global,
}

/// The stack's order, top first. Pages selected and a text selection sit under the tools, so ⌫
/// with a redaction tool takes back its mark rather than deleting the pages selected in the
/// sidebar (the thumbnails with the keyboard on them come first).
const ORDER: [Layer; 33] = {
    use Layer::*;
    [
        Recording, Popup, Palette, ImageViewer, Dialog, ShortcutList, Settings, Customize, Scene3D, Find, GoTo, OutlineFilter, TextEdit, FormField, OutlinePreview, Picked, Thumbnails, Outline, Snapshot, Crop, Sign, Markup, SplitChooser, Scan,
        PagesSelected, TextSelection, ReadingNote, Reading, Presentation, Media, Grid, Document, Global,
    ]
};

/// What Esc did in a layer.
enum Esc {
    Done,
    /// A Rune dialog, popover or menu: its own Esc (a submenu first, then it) closes it through
    /// the `on_close` it was built with.
    Component,
    /// Nothing here: the next layer down.
    Next,
}

impl Layer {
    pub fn scope(self) -> Scope {
        use Layer::*;
        match self {
            Find | GoTo | OutlineFilter | TextEdit | FormField => Scope::Field,
            Recording | Popup | Palette => Scope::Menu,
            Dialog | ShortcutList | Settings | Customize => Scope::Modal,
            ImageViewer => Scope::ImageViewer,
            Scene3D => Scope::Scene3D,
            OutlinePreview | Picked | Thumbnails | Outline | PagesSelected | TextSelection => Scope::Selection,
            Snapshot | Crop | Sign | Markup | SplitChooser | Scan => Scope::Tool,
            ReadingNote | Reading => Scope::Reading,
            Media => Scope::Media,
            Presentation => Scope::Presentation,
            Grid | Document => Scope::Document,
            Global => Scope::Global,
        }
    }

    /// Where focus must be for a key without ⌘, Ctrl or Alt to work here (or nowhere); none: the
    /// page view, but for a form's (`focus_in`).
    fn regions(self) -> &'static [&'static str] {
        use Layer::*;
        match self {
            Palette => &["palette"],
            ImageViewer => &[rune_kit::image_zoom::KEY],
            Scene3D => &[crate::scene3d::view::VIEW],
            ShortcutList => &["set-shortcuts"],
            Settings => &["settings-nav"],
            Customize => &["tools-buttons"],
            Find => &["find-bar"],
            GoTo => &["goto"],
            OutlineFilter => &["outline-filter"],
            TextEdit => &["text-edit", "text-box-edit"],
            Thumbnails => &["thumbs"],
            Outline => &["outline"],
            PagesSelected => &["thumbs", "document"],
            // Text selected on the pages: its menu keys only with the pages focused, or nothing
            // (a focused control keeps the menu key for its own menu).
            TextSelection => &["document"],
            Reading | ReadingNote => &["reading"],
            Media => &crate::media::REGIONS,
            _ => &[],
        }
    }

    /// It owns a text field: its keys without modifiers work while the field has focus.
    fn owns_field(self) -> bool {
        matches!(self, Layer::Palette | Layer::ShortcutList | Layer::Find | Layer::GoTo | Layer::OutlineFilter | Layer::TextEdit | Layer::FormField)
    }

    /// While it's open, the layers below hear nothing but the commands that work everywhere
    /// (`Command::always`: Settings, All commands, Quit).
    fn blocks(self) -> bool {
        matches!(self, Layer::Recording | Layer::Popup | Layer::Palette | Layer::ImageViewer | Layer::Dialog | Layer::Settings)
    }

    fn open(self, s: &App, tx: &Tx) -> bool {
        use Layer::*;
        let tab = s.tab();
        match self {
            Recording => s.settings.recording(),
            Popup => {
                s.popup.is_some()
                    || s.own_menu.is_some()
                    || s.custom.menu.is_some()
                    || s.edit.page_menu.is_some()
                    || s.layout_open
                    || s.aa_open
                    || crate::edit::markup::popover_open(s)
                    || crate::edit::sign::menu_open(s)
                    || crate::edit::stamping::menu_open(s)
                    || crate::edit::stamps::format_open(s)
                    || crate::scan::popover_open(s)
                    || crate::scene3d::popover_open(s)
            }
            Palette => s.palette.open,
            ImageViewer => s.viewer.open.is_some(),
            Dialog => {
                s.edit.closing.is_some()
                    || s.recovery.offer
                    || s.recovery.changed.is_some()
                    || s.recovery.failed.is_some()
                    || s.recovery.result.is_some()
                    || s.about.open
                    || s.whats_new.open
                    || s.export.open.is_some()
                    || s.image_export.open.is_some()
                    || crate::media::asking(s)
                    || crate::edit::dialog_open(s)
                    || crate::groups::dialog_open(s)
                    || crate::print::dialog_open(s)
                    || crate::js::dialog_open(s)
                    || s.pending_gotor.is_some()
                    || crate::synctex::dialog_open(s)
            }
            ShortcutList => crate::settings::on_shortcuts(s),
            Settings => s.settings.open,
            Customize => s.custom.open,
            Scene3D => crate::scene3d::active(s),
            Find => s.search_open,
            GoTo => s.goto_open,
            OutlineFilter => crate::outline::filtering(s),
            TextEdit => s.edit.te.open.is_some() || crate::edit::text_box::typing(s),
            FormField => s.edit.fm.focus.is_some(),
            OutlinePreview => crate::edit::bookmarks::preview(s).is_some(),
            Picked => crate::edit::markup::picked(s),
            Thumbnails => tx.focus_within("thumbs"),
            Outline => tx.focus_within("outline"),
            PagesSelected => tab.is_some_and(|t| !t.edit.selected.is_empty()) && (crate::edit::pages::open(s) || crate::arrange::grid(s)),
            TextSelection => tab.is_some_and(|t| t.view.selection.is_some()),
            Snapshot => s.snapshot.on,
            Crop => s.edit.cr.on,
            Sign => crate::edit::sign::placing(s) || crate::edit::stamping::placing(s),
            Markup => crate::edit::markup::armed(s),
            SplitChooser => crate::split::choosing(s),
            Scan => crate::scan::shown(s),
            ReadingNote => crate::reading::active(s) && tab.is_some_and(|t| t.reading.note.is_some()),
            Reading => crate::reading::active(s),
            Media => crate::media::keys_open(s, tx),
            Presentation => crate::present::is_active(s),
            Grid => crate::arrange::grid(s),
            Document => tab.is_some_and(|t| t.doc.is_some()),
            Global => true,
        }
    }

    fn escape(self, s: &mut App, tx: &mut Tx) -> Esc {
        use Layer::*;
        match self {
            // The palette is a Rune modal too: its Esc closes it and puts focus back where it was.
            // The image viewer's (Rune Kit's Preview) fits a zoomed picture first, then closes.
            Popup | Dialog | Palette | ImageViewer => return Esc::Component,
            // A conflict's notice: Esc is its Cancel.
            ShortcutList if crate::settings::notice_open(s) => crate::settings::cancel_notice(s),
            Settings => crate::settings::leave(s, tx),
            Customize => crate::tools::close(s),
            // Out of the window first, then back to reading; with focus elsewhere (the find
            // bar), what's there closes instead.
            Scene3D if !crate::scene3d::escape(s, tx) => return Esc::Next,
            Scene3D => {}
            Find => commands::close_search(s),
            GoTo => s.goto_open = false,
            OutlineFilter => crate::outline::filter_close(s, tx),
            // A text box keeps what was typed (and stays picked: Esc again lets go of it), or closes
            // as it was when what was typed can't be kept; a line of the page's goes back to what
            // it was.
            TextEdit if crate::edit::text_box::typing(s) => {
                if !crate::edit::text_box::commit(s) {
                    crate::edit::text_box::close(s);
                }
                tx.blur();
            }
            TextEdit => {
                crate::edit::text_edit::cancel(s);
                tx.blur();
            }
            FormField => crate::edit::forms::cancel(s),
            OutlinePreview => crate::edit::bookmarks::dismiss(s),
            Picked => crate::edit::markup::let_go(s),
            Thumbnails if s.tab().is_some_and(|t| !t.edit.selected.is_empty()) => {
                if let Some(t) = s.tab_mut() {
                    t.edit.selected.clear();
                }
            }
            PagesSelected | TextSelection => {
                if let Some(t) = s.tab_mut() {
                    t.view.selection = None;
                    t.edit.selected.clear();
                }
            }
            Snapshot => crate::snapshot::close(s),
            Crop => crate::edit::crop::close(s),
            Sign => {
                crate::edit::sign::reset(s);
                crate::edit::stamping::reset(s);
            }
            Markup => crate::edit::markup::set_tool(s, crate::edit::markup::Tool::Select),
            SplitChooser => crate::split::separate(s),
            Scan => crate::scan::escape(s),
            ReadingNote => {
                if let Some(t) = s.tab_mut() {
                    t.reading.note = None;
                }
            }
            Reading => crate::nav::jump(s, crate::reading::to_page),
            // Esc leaves presentation, full screen and all.
            Presentation => crate::present::exit(s, tx),
            // Full screen goes back, then the panel goes back on the page, then the clip stops
            // and its poster and focus come back; nothing of the media's open, Esc goes on.
            Media if crate::media::escape(s, tx) => {}
            // With nothing else to close, Esc stops the agent at work (as ⌘. does).
            Global if crate::agents::working(s) => crate::agents::stop(s),
            // Several outline rows picked: back to the one highlighted, as file managers do.
            Outline if crate::outline::unpick(s) => {}
            Recording | ShortcutList | Thumbnails | Outline | Media | Grid | Document | Global => return Esc::Next,
        }
        Esc::Done
    }

    /// It belongs to a part of the window rather than the page. A form's part is the field being
    /// filled, though it sits on the page: as the page's, its Tab would wait for the field to pass
    /// it on (`after`), and Rune's Tab, which the field doesn't, would take focus to the window's
    /// controls first.
    fn has_part(self) -> bool {
        self == Layer::FormField || !self.regions().is_empty()
    }

    /// Whether focus is in this layer's part of the window. A form's is the field being filled,
    /// keyed by field and widget (`forms::keyboard_on`), so it isn't one of `regions`.
    fn focus_in(self, s: &App, tx: &Tx) -> bool {
        match self {
            Layer::FormField => crate::edit::forms::keyboard_on(s, tx),
            _ => self.regions().iter().any(|r| tx.focus_within(r)),
        }
    }

    /// Whether a key reaches this part of the window's layer, by where focus is: in it, or
    /// nowhere; while a text field has focus, only the layer that owns the field.
    fn reaches(self, s: &App, tx: &Tx) -> bool {
        if tx.text_focused() && !self.owns_field() {
            return false;
        }
        tx.focused().is_none() || self.focus_in(s, tx)
    }
}

/// What's open now, top first.
pub fn stack(s: &App, tx: &Tx) -> Vec<Layer> {
    ORDER.into_iter().filter(|l| l.open(s, tx)).collect()
}

/// A dialog, menu, the palette or Settings is up: the document's own work waits for it.
pub(crate) fn document_blocked(s: &App, tx: &Tx) -> bool {
    ORDER.into_iter().any(|layer| layer.blocks() && layer.open(s, tx))
}

// ---- Dispatch ----

/// No ⌘, Ctrl, Alt or logo key held.
fn plain(ev: &KeyEvent) -> bool {
    let m = ev.mods;
    !(m.cmd || m.ctrl || m.alt || m.logo)
}

/// A chord a focused text field edits with: select all, copy, paste, cut, undo and redo, the
/// macOS Control bindings, and moving or deleting by word or line.
fn edits_text(ev: &KeyEvent) -> bool {
    let moves = matches!(ev.key, Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End | Key::Backspace | Key::Delete);
    matches!(ev.edit_command(), Some('a' | 'c' | 'v' | 'x' | 'z' | 'y')) || ev.control_binding().is_some() || (moves && !plain(ev))
}

/// When a command hears its key: before what has focus, or after it passed the key on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    First,
    After,
}

/// Every key going down (`App::on_key_capture`): the top layer's Esc, or the first command of
/// the stack, top down, whose chord this is, but the page's keys without modifiers (`after`).
/// True when one took it.
pub fn dispatch(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    run(s, ev, tx, Phase::First)
}

/// A key the focused control passed on (Rune's `on_key`): the page's keys without modifiers.
pub fn after(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    run(s, ev, tx, Phase::After)
}

fn run(s: &mut App, ev: &KeyEvent, tx: &mut Tx, phase: Phase) -> bool {
    // A key while Alt is down: Alt was a modifier, not a tap.
    s.alt_tap = false;
    // Another key: a key held for its release (Space) whose release went elsewhere is let go.
    if s.held.as_ref().is_some_and(|(_, k)| *k != ev.key) {
        s.held = None;
        s.space = None;
    }
    let stack = stack(s, tx);
    if phase == Phase::First && stack.first() == Some(&Layer::Recording) {
        return crate::settings::record(s, ev, tx);
    }
    if phase == Phase::First && ev.key == Key::Escape && plain(ev) && !ev.mods.shift {
        // Esc closes one thing a press; held, it doesn't go on closing what's under it.
        if tx.key_repeat() {
            return true;
        }
        for layer in &stack {
            match layer.escape(s, tx) {
                Esc::Done => {
                    s.keyed = true;
                    return true;
                }
                Esc::Component => return false,
                Esc::Next => {}
            }
        }
        return false;
    }
    if tx.text_focused() && edits_text(ev) {
        return false;
    }
    let bare = plain(ev) && !matches!(ev.key, Key::Function(_));
    // Under a layer that blocks, only what works everywhere.
    let reach = stack.iter().position(|l| l.blocks()).map_or(stack.len(), |i| i + 1);
    let found = stack.iter().enumerate().find_map(|(i, &layer)| {
        let page = !layer.has_part();
        let hears = match phase {
            // A part of the window's: with focus in it. The page's: what has modifiers.
            Phase::First => if page { !bare } else { layer.reaches(s, tx) },
            // The control passed it on: the page's keys without modifiers.
            Phase::After => page && bare,
        };
        if !hears {
            return None;
        }
        pick(commands::all().iter().filter(|c| c.layer() == layer && (i < reach || c.always())), |c| hit(&chords(c.id()), ev, |ch| ch.matches_tx(ev, tx)).filter(|_| c.is_enabled(s)))
    });
    let Some(c) = found else { return false };
    s.keyed = true;
    if c.on_release() {
        // Run when it's let go, unless it was used meanwhile (Space held to pan: `s.space`).
        s.held = Some((c, ev.key.clone()));
        s.space.get_or_insert(false);
    } else {
        c.run(s, tx);
    }
    true
}

/// Whether `ev` is one of `chords` (`is`): `Some(true)` by one that holds Shift as `ev` does,
/// `Some(false)` only by one Rune matches past the Shift that types its character ("mod+equal"
/// hears German Ctrl+Shift+0, which types "=").
fn hit(chords: &[Chord], ev: &KeyEvent, is: impl Fn(&Chord) -> bool) -> Option<bool> {
    let mut found = None;
    for ch in chords.iter().filter(|ch| is(ch)) {
        if ch.has(ChordMod::Shift) == ev.mods.shift {
            return Some(true);
        }
        found = Some(false);
    }
    found
}

/// The first of `cmds` a key is (`hit`), one whose chord holds Shift as the key does before
/// one that only matches past it: German Ctrl+Shift+0 is Linux's Automatic layout
/// ("ctrl+shift+0"), not Zoom In ("mod+equal").
fn pick<'a>(cmds: impl Iterator<Item = &'a Command>, hit: impl Fn(&'a Command) -> Option<bool>) -> Option<&'a Command> {
    let mut loose = None;
    for c in cmds {
        match hit(c) {
            Some(true) => return Some(c),
            Some(false) => {
                loose.get_or_insert(c);
            }
            None => {}
        }
    }
    loose
}

/// A key let go: the command held for its release, unless the key was used meanwhile.
pub fn key_up(s: &mut App, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.held.as_ref().is_none_or(|(_, k)| *k != ev.key) {
        return false;
    }
    let Some((c, _)) = s.held.take() else { return false };
    if !s.space.take().unwrap_or(false) {
        c.run(s, tx);
    }
    true
}

// ---- Chords ----

/// Chords from `Keybind` text: "" and "none" are none; `None` when it doesn't read.
pub fn parse(spec: &str) -> Option<Vec<Chord>> {
    match spec.trim() {
        "" | "none" => Some(Vec::new()),
        spec => spec.parse::<Keybind>().ok().map(|k| k.chords().to_vec()),
    }
}

/// Command `c`'s default chords on `p`.
pub fn defaults(c: &Command, p: KeyPlatform) -> Vec<Chord> {
    parse(c.default_keys().on(p)).unwrap_or_default()
}

/// The person's changes here: a command's id, and its chords as written. The settings file's
/// `[shortcuts]` (every platform) under `[shortcuts.<platform>]` (this one), read the first time
/// a chord is asked for.
struct State {
    overrides: HashMap<String, String>,
    /// Each command's chords now, by id: the overrides over the defaults.
    current: HashMap<&'static str, Vec<Chord>>,
}

const PLATFORMS: [&str; 3] = ["macos", "windows", "linux"];

/// This platform's table in the settings file.
fn table() -> String {
    format!("shortcuts.{}", match KeyPlatform::current() {
        KeyPlatform::Mac => "macos",
        KeyPlatform::Windows => "windows",
        KeyPlatform::Linux => "linux",
    })
}

fn read() -> State {
    let mut overrides: HashMap<String, String> = crate::config::entries("shortcuts").into_iter().filter(|(id, _)| !PLATFORMS.contains(&id.as_str())).collect();
    overrides.extend(crate::config::entries(&table()));
    let p = KeyPlatform::current();
    let current = commands::all()
        .iter()
        .map(|c| (c.id(), overrides.get(c.id()).and_then(|k| parse(k)).unwrap_or_else(|| defaults(c, p))))
        .collect();
    State { overrides, current }
}

fn state() -> &'static RwLock<State> {
    static STATE: OnceLock<RwLock<State>> = OnceLock::new();
    STATE.get_or_init(|| RwLock::new(read()))
}

/// The settings file changed: its shortcuts in use, and in the menu bar.
pub fn reread() {
    if let Ok(mut st) = state().write() {
        *st = read();
    }
    crate::menu::refresh();
}

/// Command `id`'s chords now, the one menus show first.
pub fn chords(id: &str) -> Vec<Chord> {
    state().read().ok().and_then(|s| s.current.get(id).cloned()).unwrap_or_default()
}

/// `chord` as the menu bar and global shortcuts take it.
pub fn shortcut(chord: &Chord) -> Option<Shortcut> {
    Shortcut::parse_on(&chord.to_string(), KeyPlatform::current()).ok()
}

/// `chord`'s keycaps as menus draw them on `p`, their names in the interface's language off
/// macOS (Strg, Umschalt: `i18n::keycap`). Using `KeyPlatform` at runtime rather than
/// `cfg!(target_os = "macos")` ensures macOS browsers show `⌘S` instead of `Super+S`.
pub(crate) fn keycaps_on(chord: &Chord, p: KeyPlatform) -> Vec<String> {
    chord
        .keycaps_on(p)
        .into_iter()
        .map(|cap| {
            match cap.as_str() {
                "Enter" => crate::i18n::keycap("Return"),
                "Insert" => crate::i18n::keycap("Ins"),
                other => crate::i18n::keycap(other),
            }
            .to_owned()
        })
        .collect()
}

/// `chord`'s keycaps as menus draw them, their names in the interface's language off macOS
/// (Strg, Umschalt: `i18n::keycap`).
pub fn keycaps(chord: &Chord) -> Vec<String> {
    keycaps_on(chord, KeyPlatform::current())
}

/// `chord` as menus and tooltips write it on `p`: "⇧⌘G" on macOS, "Ctrl+Shift+G" elsewhere.
pub(crate) fn caps_on(chord: &Chord, p: KeyPlatform) -> String {
    keycaps_on(chord, p).join(if p == KeyPlatform::Mac { "" } else { "+" })
}

/// `chord` as menus and tooltips write it here: "⇧⌘G" on macOS, "Ctrl+Shift+G" elsewhere.
pub fn caps(chord: &Chord) -> String {
    caps_on(chord, KeyPlatform::current())
}

/// The chords command `id` shows: its own, else the ones the system runs it by
/// (`Command::system_keys`: Quit's ⌘Q on macOS), which the keymap never hears.
pub fn shown(id: &str) -> Vec<Chord> {
    let own = chords(id);
    if !own.is_empty() {
        return own;
    }
    commands::by_id(id).and_then(|c| parse(c.system_keys().on(KeyPlatform::current()))).unwrap_or_default()
}

/// Whether command `id`'s chords are the system's here, shown but not changed.
pub fn system_owned(id: &str) -> bool {
    chords(id).is_empty() && !shown(id).is_empty()
}

/// Command `id`'s first chord as a menu or tooltip writes it, or "" without one.
pub fn label(id: &str) -> String {
    shown(id).first().map(caps).unwrap_or_default()
}

/// Whether `id` has the person's chords rather than its default.
pub fn is_changed(id: &str) -> bool {
    state().read().is_ok_and(|s| s.overrides.contains_key(id))
}

pub fn any_changed() -> bool {
    state().read().is_ok_and(|s| !s.overrides.is_empty())
}

/// Gives command `id` the chords `to` (none: no chord) here, in the settings file and the menu
/// bar. Its default again removes the override (or, where `[shortcuts]` changes it for every
/// platform, writes the default for this one).
pub fn set(id: &str, to: &[Chord]) {
    let p = KeyPlatform::current();
    let Some(c) = commands::by_id(id) else { return };
    let shared = crate::config::entries("shortcuts").into_iter().any(|(k, _)| k == id);
    let write = |chords: &[Chord]| if chords.is_empty() { "none".to_string() } else { chords.iter().map(Chord::to_string).collect::<Vec<_>>().join(", ") };
    let spec = match to == defaults(c, p).as_slice() {
        true if !shared => None,
        _ => Some(write(to)),
    };
    crate::config::set(&format!("{}.{id}", table()), spec.as_deref());
    reread();
}

/// Every command back to its default here: this platform's table, and what `[shortcuts]`
/// changes for every platform (the other platforms' tables stay).
pub fn reset_all() {
    for (id, _) in crate::config::entries("shortcuts").into_iter().filter(|(id, _)| !PLATFORMS.contains(&id.as_str())) {
        crate::config::set(&format!("shortcuts.{id}"), None::<&str>);
    }
    crate::config::set(&table(), None::<&str>);
    reread();
}

/// The shortcuts in the settings file that are ignored, in words: an id that isn't a command, or
/// chords that don't read.
pub fn problems() -> Vec<String> {
    let mut out = Vec::new();
    for table in ["shortcuts".to_string(), table()] {
        for (id, k) in crate::config::entries(&table) {
            if table == "shortcuts" && PLATFORMS.contains(&id.as_str()) {
                continue;
            }
            let key = format!("{table}.{id}");
            if commands::by_id(&id).is_none() {
                out.push(t::settings_file_not_command(&key));
            } else if parse(&k).is_none() {
                out.push(t::settings_file_not_shortcut(&key, &k));
            }
        }
    }
    out
}

// ---- What a chord can't be ----

/// Chords the system or desktop keeps (Apple's "Mac keyboard shortcuts" and HIG, Microsoft's
/// "Keyboard shortcuts in Windows", GNOME's HIG and Ubuntu's defaults), with who has them.
/// Defaults never use them, and Settings refuses them. Any chord with the Windows key or Super
/// is the system's too (`reserved`).
const RESERVED: &[(KeyPlatform, &str, Msg)] = &[
    (KeyPlatform::Mac, "cmd+q", msg::QUIT),
    (KeyPlatform::Mac, "cmd+h", msg::SYS_HIDE),
    (KeyPlatform::Mac, "alt+cmd+h", msg::HIDE_OTHERS),
    (KeyPlatform::Mac, "cmd+m", msg::MINIMIZE),
    (KeyPlatform::Mac, "alt+cmd+m", msg::SYS_MINIMIZE_ALL),
    (KeyPlatform::Mac, "cmd+space", msg::SYS_SPOTLIGHT),
    (KeyPlatform::Mac, "alt+cmd+space", msg::SYS_SPOTLIGHT),
    (KeyPlatform::Mac, "ctrl+cmd+space", msg::EMOJI_AND_SYMBOLS),
    (KeyPlatform::Mac, "ctrl+space", msg::SYS_INPUT_SOURCES),
    (KeyPlatform::Mac, "ctrl+alt+space", msg::SYS_INPUT_SOURCES),
    (KeyPlatform::Mac, "cmd+tab", msg::SYS_APP_SWITCHER),
    (KeyPlatform::Mac, "shift+cmd+tab", msg::SYS_APP_SWITCHER),
    (KeyPlatform::Mac, "cmd+backquote", msg::SYS_WINDOW_SWITCHER),
    (KeyPlatform::Mac, "shift+cmd+backquote", msg::SYS_WINDOW_SWITCHER),
    (KeyPlatform::Mac, "alt+cmd+escape", msg::SYS_FORCE_QUIT),
    (KeyPlatform::Mac, "shift+cmd+3", msg::SYS_SCREENSHOT),
    (KeyPlatform::Mac, "shift+cmd+4", msg::SYS_SCREENSHOT),
    (KeyPlatform::Mac, "shift+cmd+5", msg::SYS_SCREENSHOT),
    (KeyPlatform::Mac, "ctrl+shift+cmd+3", msg::SYS_SCREENSHOT),
    (KeyPlatform::Mac, "ctrl+shift+cmd+4", msg::SYS_SCREENSHOT),
    (KeyPlatform::Mac, "shift+cmd+q", msg::SYS_LOG_OUT),
    (KeyPlatform::Mac, "ctrl+cmd+q", msg::SYS_LOCK_SCREEN),
    (KeyPlatform::Mac, "ctrl+cmd+f", msg::SYS_FULL_SCREEN),
    (KeyPlatform::Mac, "alt+cmd+d", msg::SYS_DOCK),
    (KeyPlatform::Mac, "cmd+f5", msg::SYS_VOICEOVER),
    (KeyPlatform::Mac, "shift+cmd+slash", msg::SYS_HELP),
    (KeyPlatform::Mac, "ctrl+left", msg::SYS_SPACES),
    (KeyPlatform::Mac, "ctrl+right", msg::SYS_SPACES),
    (KeyPlatform::Mac, "ctrl+up", msg::SYS_MISSION_CONTROL),
    (KeyPlatform::Mac, "ctrl+down", msg::SYS_MISSION_CONTROL),
    (KeyPlatform::Mac, "ctrl+f1", msg::SYS_KEYBOARD_ACCESS),
    (KeyPlatform::Mac, "ctrl+f2", msg::SYS_KEYBOARD_ACCESS),
    (KeyPlatform::Mac, "ctrl+f3", msg::SYS_KEYBOARD_ACCESS),
    (KeyPlatform::Mac, "ctrl+f4", msg::SYS_KEYBOARD_ACCESS),
    (KeyPlatform::Mac, "ctrl+f5", msg::SYS_KEYBOARD_ACCESS),
    (KeyPlatform::Mac, "ctrl+f6", msg::SYS_KEYBOARD_ACCESS),
    (KeyPlatform::Mac, "ctrl+f7", msg::SYS_KEYBOARD_ACCESS),
    (KeyPlatform::Mac, "ctrl+f8", msg::SYS_KEYBOARD_ACCESS),
    (KeyPlatform::Windows, "alt+tab", msg::SYS_TASK_SWITCHER),
    (KeyPlatform::Windows, "alt+shift+tab", msg::SYS_TASK_SWITCHER),
    (KeyPlatform::Windows, "ctrl+alt+tab", msg::SYS_TASK_SWITCHER),
    (KeyPlatform::Windows, "alt+escape", msg::SYS_WINDOWS),
    (KeyPlatform::Windows, "alt+f4", msg::SYS_CLOSE_WINDOW),
    (KeyPlatform::Windows, "alt+space", msg::SYS_WINDOW_MENU),
    (KeyPlatform::Windows, "ctrl+escape", msg::SYS_START),
    (KeyPlatform::Windows, "ctrl+shift+escape", msg::SYS_TASK_MANAGER),
    (KeyPlatform::Windows, "ctrl+alt+delete", msg::SYS_WINDOWS_SECURITY),
    (KeyPlatform::Windows, "shift+f10", msg::SYS_CONTEXT_MENU),
    (KeyPlatform::Windows, "printscreen", msg::SYS_SCREENSHOT),
    (KeyPlatform::Linux, "alt+tab", msg::SYS_APP_SWITCHER),
    (KeyPlatform::Linux, "alt+shift+tab", msg::SYS_APP_SWITCHER),
    (KeyPlatform::Linux, "ctrl+alt+tab", msg::SYS_SYSTEM_AREAS),
    (KeyPlatform::Linux, "alt+f4", msg::SYS_CLOSE_WINDOW),
    (KeyPlatform::Linux, "alt+f5", msg::SYS_UNMAXIMIZE),
    (KeyPlatform::Linux, "alt+f6", msg::SYS_WINDOW_SWITCHER),
    (KeyPlatform::Linux, "alt+f7", msg::SYS_MOVE_WINDOW),
    (KeyPlatform::Linux, "alt+f8", msg::SYS_RESIZE_WINDOW),
    (KeyPlatform::Linux, "alt+space", msg::SYS_WINDOW_MENU),
    (KeyPlatform::Linux, "ctrl+alt+delete", msg::SYS_POWER_OFF),
    (KeyPlatform::Linux, "ctrl+alt+t", msg::SYS_TERMINAL),
    (KeyPlatform::Linux, "ctrl+alt+left", msg::SYS_WORKSPACES),
    (KeyPlatform::Linux, "ctrl+alt+right", msg::SYS_WORKSPACES),
    (KeyPlatform::Linux, "ctrl+alt+up", msg::SYS_WORKSPACES),
    (KeyPlatform::Linux, "ctrl+alt+down", msg::SYS_WORKSPACES),
    (KeyPlatform::Linux, "ctrl+shift+u", msg::SYS_UNICODE_INPUT),
    (KeyPlatform::Linux, "shift+f10", msg::SYS_CONTEXT_MENU),
    (KeyPlatform::Linux, "printscreen", msg::SYS_SCREENSHOT),
];

/// A tap of Alt alone opens the ≡ menu on Windows and Linux, as F10 does (the menu command):
/// Alt down from nothing, then up with no key between (`run` lets go of it), no other modifier,
/// and no pane moved alone by it (a synced split's Alt), all while the window has the keys. The
/// menu opens on the next frame (`alt_menu`), not here: leaving with Alt+Tab, Windows clears the
/// modifiers just before the window hears it lost focus, which looked like a tap (#561), and
/// within one frame Rune hands them over only after it. True when it was a tap.
pub fn alt_tap(s: &mut App, m: rune::Mods) -> bool {
    let before = std::mem::replace(&mut s.last_mods, m);
    if KeyPlatform::current() == KeyPlatform::Mac || !s.window_focused {
        return false;
    }
    let alt_only = rune::Mods { alt: true, ..Default::default() };
    if m == alt_only {
        s.alt_tap = before == rune::Mods::default();
        return false;
    }
    let moved = s.split.as_ref().is_some_and(|sp| sp.adjusted);
    if !(std::mem::take(&mut s.alt_tap) && before == alt_only && m == rune::Mods::default() && !moved) {
        return false;
    }
    s.alt_menu = true;
    true
}

/// The window gained or lost the keys (`App::on_focus`): Alt let go or still down across it is
/// no tap. The next change starts from the modifiers Rune holds now, so Alt held over from the
/// switcher isn't one either.
pub fn alt_focus(s: &mut App, focused: bool, tx: &Tx) {
    s.window_focused = focused;
    s.alt_tap = false;
    s.alt_menu = false;
    s.last_mods = tx.mods();
}

/// The ≡ menu for a tap of Alt the window kept the keys past (`alt_tap`), from `app::poll`.
pub fn alt_menu(s: &mut App, tx: &mut Tx) -> bool {
    if !(std::mem::take(&mut s.alt_menu) && s.window_focused) {
        return false;
    }
    match commands::by_id("menu").and_then(|c| c.action()) {
        Some(f) => {
            f(s, tx);
            true
        }
        None => false,
    }
}

/// Who keeps `chord` on `p`, if the system does.
pub fn reserved(chord: &Chord, p: KeyPlatform) -> Option<&'static str> {
    if chord.has(ChordMod::Super) && p != KeyPlatform::Mac {
        return Some(if p == KeyPlatform::Windows { t::sys_windows_itself() } else { t::sys_the_desktop() });
    }
    RESERVED.iter().find(|(q, k, _)| *q == p && k.parse::<Chord>().is_ok_and(|r| r.same_keys(chord, p))).map(|(_, _, who)| who.text())
}

/// Why `chord` would type rather than run a command on `p`, if it would: Ctrl+Alt with a
/// character on Windows is AltGr, which types on most non-US layouts; on macOS Option alone with
/// a character types one (⌥J is ∆), so a text field would lose it. Elsewhere, and with Shift or
/// another modifier, Alt is fine.
pub fn types_instead(chord: &Chord, p: KeyPlatform) -> Option<&'static str> {
    if !matches!(chord.key(), ChordKey::Char(_)) || !chord.has(ChordMod::Alt) {
        return None;
    }
    let mods = chord.mods_on(p);
    match p {
        KeyPlatform::Windows if mods.contains(&ChordMod::Primary) => Some(t::shortcuts_altgr()),
        KeyPlatform::Mac if mods.iter().all(|m| matches!(m, ChordMod::Alt | ChordMod::Shift)) => Some(t::shortcuts_option_types()),
        _ => None,
    }
}

/// Keys that belong to moving around and never take a command: Esc (each layer's own), F6 (the
/// next region) and Tab, except where moving to the next place is what Tab does there (the next
/// form field; the outline, where Tab indents as in every outliner).
pub fn fixed(chord: &Chord, layer: Layer) -> bool {
    match chord.key() {
        ChordKey::Escape | ChordKey::Function(6) => true,
        ChordKey::Tab => chord.mods_on(KeyPlatform::current()).iter().all(|m| *m == ChordMod::Shift) && !matches!(layer, Layer::FormField | Layer::Outline),
        _ => false,
    }
}

/// Whether commands `a` and `b` can both hear the key `chord` on `p` at once: in the same layer,
/// or in layers open together where the higher doesn't block the lower nor stands in for it
/// (`instead_of`), and where focus can be for both (`dispatch`'s rules).
pub fn clash(a: &Command, b: &Command, chord: &Chord, p: KeyPlatform) -> bool {
    let at = |c: &Command| ORDER.iter().position(|l| *l == c.layer()).unwrap_or(ORDER.len());
    let (hi, lo) = if at(a) <= at(b) { (a, b) } else { (b, a) };
    if hi.layer() == lo.layer() {
        return true;
    }
    if hi.instead_of().contains(&lo.id()) || hi.layer().exclusive(lo.layer()) {
        return false;
    }
    let blocked = ORDER[at(hi)..at(lo)].iter().any(|l| l.blocks()) && !lo.always();
    if blocked {
        return false;
    }
    let (rh, rl) = (hi.layer().regions(), lo.layer().regions());
    let bare = chord.mods_on(p).iter().all(|m| *m == ChordMod::Shift) && !matches!(chord.key(), ChordKey::Function(_));
    match (rh.is_empty(), rl.is_empty()) {
        // Two parts of the window: only if they overlap.
        (false, false) => rh.iter().any(|r| rl.contains(r)),
        // A part and the page's layers: a chord with ⌘, Ctrl or Alt works anywhere in the page's.
        _ if !bare => true,
        _ => hi.layer().shares_region(lo.layer()),
    }
}

impl Layer {
    /// Layers that are never open together.
    fn exclusive(self, other: Layer) -> bool {
        use Layer::*;
        let pair = |a, b| (self == a && other == b) || (self == b && other == a);
        // One sidebar list has focus at a time.
        pair(Thumbnails, Outline)
            // Crop and a markup tool, the split chooser and the scan row each leave the others.
            || [Snapshot, Crop, Markup, Sign, SplitChooser, Scan].contains(&self) && [Snapshot, Crop, Markup, Sign, SplitChooser, Scan].contains(&other) && self != other
    }

    /// Two layers' regions overlap: keys without modifiers can reach both.
    fn shares_region(self, other: Layer) -> bool {
        let (a, b) = (self.regions(), other.regions());
        let page = |r: &[&str]| r.is_empty() || r.contains(&"document");
        (page(a) && page(b)) || a.iter().any(|r| b.contains(r))
    }
}

/// What `chord` is taken by now, other than command `except`: a command that can hear it at the
/// same time (`clash`), a key that moves around, or the system.
pub enum Taken {
    Command(&'static Command),
    Fixed,
    System(&'static str),
}

/// Whose `chord` is, the system's, for command `c`: none for the system's menu keys when `c` is
/// the menu for what's selected (`Command::is_menu_key`), as a window's content answers them.
fn reserved_for(chord: &Chord, c: &Command, p: KeyPlatform) -> Option<&'static str> {
    let menu_key = chord.key() == ChordKey::ContextMenu || (chord.key() == ChordKey::Function(10) && chord.mods_on(p) == [ChordMod::Shift]);
    reserved(chord, p).filter(|_| !(c.is_menu_key() && menu_key))
}

pub fn taken(chord: &Chord, except: &Command) -> Option<Taken> {
    let p = KeyPlatform::current();
    if let Some(who) = reserved_for(chord, except, p) {
        return Some(Taken::System(who));
    }
    if fixed(chord, except.layer()) {
        return Some(Taken::Fixed);
    }
    commands::all().iter().filter(|c| c.id() != except.id()).find(|c| chords(c.id()).iter().any(|k| k.same_keys(chord, p)) && clash(c, except, chord, p)).map(Taken::Command)
}

/// The US characters a shifted digit or symbol types, for a press reported by what it typed.
const SHIFTED: &[(char, char)] = &[('!', '1'), ('@', '2'), ('#', '3'), ('$', '4'), ('%', '5'), ('^', '6'), ('&', '7'), ('*', '8'), ('(', '9'), (')', '0'), ('_', '-'), ('+', '='), ('{', '['), ('}', ']'), ('|', '\\'), (':', ';'), ('"', '\''), ('<', ','), ('>', '.'), ('?', '/'), ('~', '`')];

/// The chord a key press is, as a command's would be written: its modifiers and the key itself,
/// never the character Shift or Option made of it (⇧⌘J is mod+shift+j, Ctrl+Shift+5 is
/// ctrl+shift+5, though they type `J` and `%`). The key is the one the layout types without
/// modifiers (`Tx::key_base`), else the US key in its place (`Tx::physical_key`), else what was
/// typed with Shift taken off a letter or a US symbol (a script, or an input that reports
/// neither). `None` for a key that can't be one (a modifier alone, or a character none of those
/// name, as ⌥J's ∆ with nothing else to go by).
pub fn chord_of(ev: &KeyEvent, tx: &Tx) -> Option<Chord> {
    let key = match &ev.key {
        Key::Text(_) | Key::Command(_) => {
            let typed = match &ev.key {
                Key::Command(c) => Some(*c),
                Key::Text(t) if t.chars().count() == 1 => t.chars().next(),
                _ => None,
            };
            let physical = || {
                let name = Shortcut::from_physical_key(tx.physical_key()?, rune::Mods::default()).ok()?.to_string();
                match name.parse::<Chord>().ok()?.key() {
                    ChordKey::Char(c) => Some(c),
                    _ => None,
                }
            };
            let unshifted = || {
                let c = typed?;
                if c.is_ascii_alphanumeric() {
                    return Some(c.to_ascii_lowercase());
                }
                if ev.mods.shift { SHIFTED.iter().find(|(s, _)| *s == c).map(|(_, b)| *b) } else { (c.is_ascii_graphic() || c == ' ').then_some(c) }
            };
            let c = tx.key_base().filter(|c| !c.is_control()).or_else(physical).or_else(unshifted)?;
            ChordKey::Char(c.to_ascii_lowercase())
        }
        Key::Enter => ChordKey::Enter,
        Key::Tab => ChordKey::Tab,
        Key::Escape => ChordKey::Escape,
        Key::Backspace => ChordKey::Backspace,
        Key::Delete => ChordKey::Delete,
        Key::Insert => ChordKey::Insert,
        Key::Home => ChordKey::Home,
        Key::End => ChordKey::End,
        Key::PageUp => ChordKey::PageUp,
        Key::PageDown => ChordKey::PageDown,
        Key::Left => ChordKey::Left,
        Key::Right => ChordKey::Right,
        Key::Up => ChordKey::Up,
        Key::Down => ChordKey::Down,
        Key::Function(n) => ChordKey::Function(*n),
        _ => return None,
    };
    let m = ev.mods;
    let mac = KeyPlatform::current() == KeyPlatform::Mac;
    let mut chord = Chord::new(key);
    for (held, with) in [(m.cmd, ChordMod::Primary), (mac && m.ctrl, ChordMod::Ctrl), (m.alt, ChordMod::Alt), (m.shift, ChordMod::Shift), (!mac && m.logo, ChordMod::Super)] {
        if held {
            chord = chord.with(with);
        }
    }
    Some(chord)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_shortcuts_format_by_runtime_platform() {
        let save = parse("mod+s").unwrap().remove(0);
        assert_eq!(caps_on(&save, KeyPlatform::Mac), "⌘S");
        assert_eq!(caps_on(&save, KeyPlatform::Windows), "Ctrl+S");
        assert_eq!(caps_on(&save, KeyPlatform::Linux), "Ctrl+S");

        let find_prev = parse("mod+shift+g").unwrap().remove(0);
        assert_eq!(caps_on(&find_prev, KeyPlatform::Mac), "⇧⌘G");
        assert_eq!(caps_on(&find_prev, KeyPlatform::Windows), "Ctrl+Shift+G");
        assert_eq!(caps_on(&find_prev, KeyPlatform::Linux), "Ctrl+Shift+G");
    }

    /// The command a press with ⌘ (Ctrl off macOS) runs with a document open on `p` by the
    /// default chords: the character typed with Shift but not ⌘ or Ctrl, as every platform
    /// reports it, the key's own character (`Tx::key_base`) and the US key in its place.
    fn runs(p: KeyPlatform, typed: char, shift: bool, base: Option<char>, at: rune::PhysicalKeyCode) -> Option<&'static str> {
        let ev = KeyEvent { key: Key::Command(typed), mods: rune::Mods { cmd: true, shift, ..Default::default() } };
        let layer = |l: Layer| pick(commands::all().iter().filter(move |c| c.layer() == l), |c| hit(&defaults(c, p), &ev, |ch| ch.matches_with(&ev, base, Some(at), None, p)));
        layer(Layer::Document).or_else(|| layer(Layer::Global)).map(Command::id)
    }

    /// Ctrl++ didn't zoom in on Windows with a US layout (#408): Ctrl+= ran nothing, and
    /// Ctrl+Shift+= (the + key with Shift) turned the page, Rotate Right's chord there. The
    /// standard zoom keys on every platform, US and German layouts and the keypad.
    #[test]
    fn zoom_keys_on_every_layout_and_the_keypad() {
        use rune::PhysicalKeyCode as K;
        for p in [KeyPlatform::Mac, KeyPlatform::Windows, KeyPlatform::Linux] {
            // US = alone and with Shift (+), German +, the keypad's +.
            for (typed, shift, base, at) in [('=', false, '=', K::Equal), ('+', true, '=', K::Equal), ('+', false, '+', K::BracketRight), ('+', false, '+', K::NumpadAdd)] {
                assert_eq!(runs(p, typed, shift, Some(base), at), Some("zoom-in"), "{p:?}: {typed} shift {shift} at {at:?}");
            }
            // US -, German - (on the US /), the keypad's -.
            for at in [K::Minus, K::Slash, K::NumpadSubtract] {
                assert_eq!(runs(p, '-', false, Some('-'), at), Some("zoom-out"), "{p:?}: - at {at:?}");
            }
            // 0, and the keypad's, whose own character is none (Insert without Num Lock).
            let zero = if p == KeyPlatform::Windows { "fit-page" } else { "fit-width" };
            assert_eq!(runs(p, '0', false, Some('0'), K::Digit0), Some(zero), "{p:?}: 0");
            assert_eq!(runs(p, '0', false, None, K::Numpad0), Some(zero), "{p:?}: keypad 0");
            // Menus and tooltips still show ⌘+ and Ctrl++.
            let zoom_in = commands::by_id("zoom-in").unwrap();
            assert_eq!(caps_on(&defaults(zoom_in, p)[0], p), if p == KeyPlatform::Mac { "⌘+" } else { "Ctrl++" });
        }
        // German Ctrl+Shift+0 types "=": the chord it is, Linux's Automatic layout, over Zoom In's "mod+equal".
        assert_eq!(runs(KeyPlatform::Linux, '=', true, Some('0'), K::Digit0), Some("automatic-layout"));
    }

    /// Alt+Tab on Windows opened the ≡ menu (#561): the switcher takes the Tab, and Windows
    /// clears the modifiers just before the window hears it lost focus, which looked like a tap.
    /// The keys in the order Rune's hosts send them; a tap of Alt alone still opens the menu.
    #[test]
    fn alt_tab_away_or_back_is_no_tap() {
        use rune::{PhysicalInput, PhysicalKeyCode};
        crate::init_headless_process();
        let (alt, none) = (rune::Mods { alt: true, ..Default::default() }, rune::Mods::default());
        let alt_key = |pressed: bool| PhysicalInput::Key { key: PhysicalKeyCode::AltLeft, mods: if pressed { alt } else { none }, pressed, repeat: false, text: None, consumed_mods: Default::default() };
        let mut rt = crate::build_headless_app((1180.0, 860.0)).headless_runtime((1180.0, 860.0), rune::Env::new(true, 1.0));
        let step = |rt: &mut rune::Runtime<App>| rt.frame(1.0 / 60.0);
        rt.window_focus(true);
        step(&mut rt);
        // Alt down, the Tab to the switcher, then the window let go: modifiers cleared, focus lost.
        rt.physical_with_fallback(PhysicalInput::Modifiers(alt), None);
        rt.physical_with_fallback(alt_key(true), None);
        step(&mut rt);
        rt.physical_with_fallback(PhysicalInput::Modifiers(none), None);
        rt.window_focus(false);
        step(&mut rt);
        assert!(rt.state.own_menu.is_none(), "Alt+Tab away opened the menu");
        // The same within one frame, the view waiting to be built: Rune queues the modifiers for
        // the frame, after the window heard it lost focus.
        rt.window_focus(true);
        step(&mut rt);
        rt.invalidate();
        rt.physical_with_fallback(PhysicalInput::Modifiers(alt), None);
        rt.physical_with_fallback(alt_key(true), None);
        rt.physical_with_fallback(PhysicalInput::Modifiers(none), None);
        rt.window_focus(false);
        step(&mut rt);
        step(&mut rt);
        assert!(rt.state.own_menu.is_none(), "a quick Alt+Tab away opened the menu");
        // Back with Alt still down from the switcher, then its release.
        rt.physical_with_fallback(PhysicalInput::Modifiers(alt), None);
        rt.window_focus(true);
        step(&mut rt);
        rt.physical_with_fallback(PhysicalInput::Modifiers(none), None);
        rt.physical_with_fallback(alt_key(false), None);
        step(&mut rt);
        assert!(rt.state.own_menu.is_none(), "Alt+Tab back opened the menu");
        // A tap: Windows sends the modifiers before each key, macOS and X11 after.
        for windows in [true, false] {
            for pressed in [true, false] {
                let mods = PhysicalInput::Modifiers(if pressed { alt } else { none });
                if windows {
                    rt.physical_with_fallback(mods, None);
                    rt.physical_with_fallback(alt_key(pressed), None);
                } else {
                    rt.physical_with_fallback(alt_key(pressed), None);
                    rt.physical_with_fallback(mods, None);
                }
                step(&mut rt);
            }
            assert_eq!(rt.state.own_menu.is_some(), KeyPlatform::current() != KeyPlatform::Mac, "a tap of Alt alone (Windows' order: {windows})");
            rt.key(KeyEvent { key: Key::Escape, mods: none });
            step(&mut rt);
            assert!(rt.state.own_menu.is_none());
        }
    }
}
