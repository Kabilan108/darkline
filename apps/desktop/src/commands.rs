//! Every action the person can take, in one table (`all`): its id, its words, the layer its
//! keys work in, its default keys on macOS, Windows and Linux, what it runs and when it can, and
//! where it shows (a menu, the palette, the toolbar). The menus (`menu.rs`), the palette,
//! toolbar tooltips and Settings read it; `keymap.rs` turns key presses into its commands.

use crate::app::App;
use crate::edit::bookmarks;
use crate::keymap::{Keys, Layer, per, same};
use crate::tab::Fit;
use reader_i18n::{Msg, msg, t};
use rune::{FileDialogOptions, Icon, Tx};
use rune_theme_opencode::icons as ic;
use std::sync::{Mutex, OnceLock};

/// What a command is called.
#[derive(Clone, Copy)]
enum Title {
    Msg(Msg),
    /// Show tab n, by its place.
    Tab(u8),
    /// Theme colour n (0: Auto; `theme_color`).
    Colour(u8),
    /// Switch the tab strip between the top and the side.
    Vertical,
    /// Collapse or expand the vertical tab rail.
    TabRail,
    /// Collapse or expand the current tab's group.
    TabGroup,
}

/// What a build can do that another can't (Cargo.toml's features, and the browser). A command
/// that needs what the build left out isn't in it: in no menu, toolbar, palette, keys or Settings
/// (`all`), and the pages' menus ask `built` for theirs. DESIGN.md: no greyed or do-nothing items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Needs {
    Scanner,
    Printing,
    Agents,
    /// A release build, which checks for updates (src/updater).
    Updates,
    /// An app of its own to quit: not a page in the browser, which closes it (Quit would stop
    /// the page's app and leave it frozen).
    Quit,
    /// The browser's text recognition, asked for (src/ocr_web.rs); a desktop's is automatic.
    WebOcr,
    /// A desktop's own text recognition (src/ocr.rs), for a page the person asks to recognise.
    NativeOcr,
    /// The browser's Google Drive files (src/drive).
    Drive,
}

impl Needs {
    const fn built(self) -> bool {
        match self {
            Needs::Updates => crate::updater::BUILT,
            Needs::Scanner => cfg!(feature = "scanner"),
            Needs::Printing => cfg!(feature = "printing"),
            Needs::Agents => cfg!(feature = "agents"),
            Needs::Quit => !cfg!(target_arch = "wasm32"),
            Needs::WebOcr => cfg!(all(not(feature = "ocr-native"), target_arch = "wasm32")),
            Needs::NativeOcr => cfg!(feature = "ocr-native"),
            Needs::Drive => cfg!(target_arch = "wasm32"),
        }
    }
}

/// One command, or a separator in a menu (no action).
pub struct Command {
    /// The menu it's in ("" for none: its keys, the palette and Settings reach it).
    menu: &'static str,
    title: Title,
    /// Its name in Settings and the settings file: the tool id, else the title as a slug.
    id: &'static str,
    /// Where its keys work.
    layer: Layer,
    /// Its default chords on macOS, Windows and Linux (`keymap.rs`).
    keys: Keys,
    /// Chords the system runs it by itself (macOS's app menu ⌘Q, Windows' Alt+F4): shown in the
    /// palette, the ≡ menu and Settings, read-only there, never heard by the keymap.
    system: Keys,
    action: Option<fn(&mut App, &mut Tx)>,
    /// Commands in lower layers it stands in for while its layer is open (the thumbnails' ⌘A for
    /// Select all): the conflict test lets them share a key.
    instead_of: &'static [&'static str],
    /// It still hears its keys under a dialog, a menu or Settings (Settings, All commands, Quit).
    always: bool,
    /// It runs when its key is let go, not pressed (Space, which pans while held).
    release: bool,
    /// It's the window's menu for what's selected, so it answers the system's menu keys
    /// (Shift+F10, the Menu key), which the reserved list keeps from every other command.
    menu_key: bool,
    /// In the palette: every command in a menu, and those that say so.
    palette: bool,
    /// In a submenu of `menu` (File ▸ Export): its title. Neighbouring entries with the same
    /// one share it.
    sub: Option<Msg>,
    /// Its full name where the submenu's isn't beside it (Settings, tooltips): "Export as Text".
    long: Option<Msg>,
    /// macOS: right after this standard item (`selectAll:`, after Rune's Edit items; `copy:`)
    /// instead of the menu's end.
    after: Option<&'static str>,
    /// Only in the pop-up: on macOS these are Rune's standard items or the app menu's.
    popup_only: bool,
    /// macOS: in the app menu (after About) instead of `menu`, which places it in the pop-up.
    app_menu: bool,
    /// About: the app menu's first item on macOS (`MenuItem::about`), titled with the app's name.
    about: bool,
    /// Its id and icon in the toolbar's tool group (`tools::DEFAULT`, or the person's own list).
    pub tool: Option<(&'static str, &'static Icon)>,
    /// Whether it can run now; always when unset.
    enabled: Option<fn(&App) -> bool>,
    /// What the build must do for it to be there at all.
    needs: Option<Needs>,
    /// Extra words the palette matches it by, besides its name: synonyms and forms.
    keywords: Option<Msg>,
}

fn item(menu: &'static str, title: Msg, keys: Keys, action: fn(&mut App, &mut Tx)) -> Command {
    Command { keys, ..plain(menu, title, action) }
}

/// A command whose title changes with the window's state.
fn dynamic(menu: &'static str, title: Title, action: fn(&mut App, &mut Tx)) -> Command {
    Command { title, ..plain(menu, Msg::EMPTY, action) }
}

fn dynamic_item(menu: &'static str, title: Title, keys: Keys, action: fn(&mut App, &mut Tx)) -> Command {
    Command { keys, ..dynamic(menu, title, action) }
}

fn plain(menu: &'static str, title: Msg, action: fn(&mut App, &mut Tx)) -> Command {
    Command {
        menu,
        title: Title::Msg(title),
        id: "",
        layer: Layer::Global,
        keys: Keys::NONE,
        system: Keys::NONE,
        action: Some(action),
        instead_of: &[],
        always: false,
        release: false,
        menu_key: false,
        palette: !menu.is_empty(),
        sub: None,
        long: None,
        after: None,
        popup_only: false,
        app_menu: false,
        about: false,
        tool: None,
        enabled: None,
        needs: None,
        keywords: None,
    }
}

/// A command in no menu: its keys in `layer`, and Settings.
fn key(layer: Layer, title: Msg, keys: Keys, action: fn(&mut App, &mut Tx)) -> Command {
    Command { layer, ..item("", title, keys, action) }
}

fn separator(menu: &'static str) -> Command {
    Command { action: None, ..plain(menu, Msg::EMPTY, |_, _| {}) }
}

/// File's Save and Save as on a Google Drive file's tab in the browser (`drive::menu_title`).
fn drive_title(_m: Msg) -> Option<&'static str> {
    #[cfg(target_arch = "wasm32")]
    if let Some(title) = crate::drive::menu_title(_m) {
        return Some(title);
    }
    None
}

/// Save as (Drive)… for the active tab: a Google Drive file the person may change, or any
/// document once Drive is connected in this browser (src/drive).
fn drive_save_as_offered(_s: &App) -> bool {
    #[cfg(target_arch = "wasm32")]
    if _s.tab().is_some_and(|t| t.doc.is_some() && crate::drive::save_as_offered(&t.path)) {
        return true;
    }
    false
}

/// Google Drive is connected in this browser (a token kept, src/drive).
fn drive_connected(_s: &App) -> bool {
    #[cfg(target_arch = "wasm32")]
    if crate::drive::connected() {
        return true;
    }
    false
}

fn drive_disconnect(_s: &mut App, _: &mut Tx) {
    #[cfg(target_arch = "wasm32")]
    crate::drive::disconnect(_s);
}

/// Save as…; on a Google Drive file's tab in the browser, Download…: a copy on the device, the
/// tab staying on the Drive file.
fn save_as(s: &mut App, tx: &mut Tx) {
    #[cfg(target_arch = "wasm32")]
    if s.tab().is_some_and(|t| crate::drive::on_drive(&t.path)) {
        crate::edit::download_copy(s, tx);
        return;
    }
    crate::edit::save_as_dialog(s, tx);
}

/// Save as's chords, in the browser (`web`) or the app: ⇧⌘S on macOS, Ctrl+Shift+S elsewhere,
/// with Shift+Alt+S beside it off macOS (as Dark pages' and Split view's go there). In a browser
/// off macOS Shift+Alt+S comes first: Edge keeps Ctrl+Shift+S for its Web Capture on Windows and
/// Linux, so the page never hears it there (other browsers pass it on: it stays as the second).
/// Ctrl+Alt+S would be AltGr+S on Windows, which types on many layouts (`keymap.rs`); F12 is
/// Outline on Windows and the browser's developer tools.
pub const fn save_as_keys(web: bool) -> Keys {
    if web { per("mod+shift+s", "shift+alt+s, ctrl+shift+s", "shift+alt+s, ctrl+shift+s") } else { per("mod+shift+s", "ctrl+shift+s, shift+alt+s", "ctrl+shift+s, shift+alt+s") }
}

fn drive_save_as(_s: &mut App, _: &mut Tx) {
    #[cfg(target_arch = "wasm32")]
    crate::drive::save_as(_s);
}

fn has_document(s: &App) -> bool {
    s.tab().is_some_and(|t| t.doc.is_some())
}

/// Presenting shows the document's pages: there must be at least one.
fn presentable(s: &App) -> bool {
    s.tab().and_then(|t| t.doc.as_ref()).is_some_and(|d| d.page_count() > 0)
}

fn reading(s: &App) -> bool {
    s.tab().is_some_and(|t| t.reading.shows())
}

/// Copy takes the pages' selection, out of sight while reading: there the key reaches the
/// column's own selection (Rune copies it).
fn copies_pages(s: &App) -> bool {
    crate::export::has_selection(s) && !reading(s)
}

/// While reading, the column's selection as Markdown, not the pages'.
fn copy_markdown(s: &mut App, tx: &mut Tx) {
    match crate::reading::copy::selected(s) {
        Some(sel) => crate::reading::copy::copy_markdown(s, &sel, tx),
        None => s.copy_markdown(),
    }
}

/// While reading, all of the column's text (reading/view.rs's one selection), not the pages'.
fn select_all(s: &mut App, tx: &mut Tx) {
    if reading(s) {
        // Its copy is the whole document's (reading/copy.rs).
        if let Some(t) = s.tab_mut() {
            t.reading.all.on = true;
        }
        tx.select_all_text("reading-rows");
    } else {
        s.select_all();
    }
}

impl Command {
    /// A tool for the toolbar: it acts on the open document, so it waits for one.
    fn tool(self, id: &'static str, icon: &'static Icon) -> Self {
        Self { tool: Some((id, icon)), enabled: Some(has_document), layer: Layer::Document, ..self }
    }
    /// Enabled only while `f` says so.
    fn when(self, f: fn(&App) -> bool) -> Self {
        Self { enabled: Some(f), ..self }
    }
    /// Its keys work while a document is open, and it can run only then (the palette and the ≡
    /// menu leave it out without one), unless `when` says more.
    fn doc(self) -> Self {
        Self { layer: Layer::Document, enabled: self.enabled.or(Some(has_document)), ..self }
    }
    fn layer_(self, layer: Layer) -> Self {
        Self { layer, ..self }
    }
    fn id_(self, id: &'static str) -> Self {
        Self { id, ..self }
    }
    fn keywords_(mut self, k: Msg) -> Self {
        self.keywords = Some(k);
        self
    }
    fn instead(self, ids: &'static [&'static str]) -> Self {
        Self { instead_of: ids, ..self }
    }
    fn always_(self) -> Self {
        Self { always: true, ..self }
    }
    /// In the palette too, though in no menu.
    fn listed(self) -> Self {
        Self { palette: true, ..self }
    }
    fn menu_key(self) -> Self {
        Self { menu_key: true, ..self }
    }
    pub fn is_menu_key(&self) -> bool {
        self.menu_key
    }
    fn on_release_(self) -> Self {
        Self { release: true, ..self }
    }
    pub fn title(&self) -> &'static str {
        match self.title {
            _ if self.about => crate::about::title(),
            Title::Msg(m) if m == msg::WHATS_NEW => whats_new_title(),
            // Restart to update, or Download update, once there's one (updater/view.rs).
            Title::Msg(m) if m == msg::CHECK_FOR_UPDATES => crate::updater::view::menu_title(),
            // On a Google Drive file's tab in the browser, Save (Drive) and Download… (src/drive).
            Title::Msg(m) => drive_title(m).unwrap_or_else(|| m.text()),
            Title::Vertical => msg::SWITCH_VERTICAL_TABS.text(),
            Title::TabRail => msg::COLLAPSE_TAB_RAIL.text(),
            Title::TabGroup => msg::COLLAPSE_TAB_GROUP.text(),
            Title::Tab(_) | Title::Colour(_) => "",
        }
    }
    /// Its title in `s`: the tabs, rail and group commands say what picking them does now.
    pub fn title_for(&self, s: &App) -> &'static str {
        match self.title {
            Title::Vertical if s.tab_layout.vertical => msg::SWITCH_HORIZONTAL_TABS.text(),
            Title::Vertical => msg::SWITCH_VERTICAL_TABS.text(),
            Title::TabRail if s.tab_layout.pinned => msg::COLLAPSE_TAB_RAIL.text(),
            Title::TabRail => msg::EXPAND_TAB_RAIL.text(),
            Title::TabGroup if current_group_collapsed(s) => msg::EXPAND_TAB_GROUP.text(),
            Title::TabGroup => msg::COLLAPSE_TAB_GROUP.text(),
            _ => self.title(),
        }
    }
    /// What Settings, the palette and tooltips call it, without the menu's ellipsis.
    pub fn name(&self) -> String {
        match (self.long, self.title) {
            (Some(l), _) => l.text().to_string(),
            (None, Title::Tab(n)) => t::show_tab_n(n),
            (None, Title::Colour(n)) => t::theme_colour_named(crate::theme_color::name(n.into())),
            (None, Title::Vertical | Title::TabRail | Title::TabGroup) => self.title().trim_end_matches('…').trim_end().to_string(),
            // German sets a space before it ("Signieren …").
            (None, Title::Msg(_)) => self.title().trim_end_matches('…').trim_end().to_string(),
        }
    }
    /// Its name in `s`, for titles that change with the window's state.
    pub fn name_for(&self, s: &App) -> String {
        match self.title {
            Title::Vertical | Title::TabRail | Title::TabGroup if self.long.is_none() => self.title_for(s).trim_end_matches('…').trim_end().to_string(),
            _ => self.name(),
        }
    }
    pub fn id(&self) -> &'static str {
        self.id
    }
    pub fn keywords(&self) -> Option<&'static str> {
        self.keywords.map(Msg::text)
    }
    pub fn layer(&self) -> Layer {
        self.layer
    }
    pub fn instead_of(&self) -> &'static [&'static str] {
        self.instead_of
    }
    pub fn always(&self) -> bool {
        self.always
    }
    pub fn on_release(&self) -> bool {
        self.release
    }
    pub fn in_palette(&self) -> bool {
        self.palette
    }
    /// In a menu (the macOS menu bar or the ≡ pop-up).
    pub fn is_placed(&self) -> bool {
        !self.menu.is_empty()
    }
    /// A command, not a separator.
    pub fn is_command(&self) -> bool {
        self.action.is_some()
    }
    pub fn default_keys(&self) -> Keys {
        self.keys
    }
    pub fn system_keys(&self) -> Keys {
        self.system
    }
    /// The system's to run on this platform: shown read-only, never set here.
    fn system_(self, keys: Keys) -> Self {
        Self { system: keys, ..self }
    }
    pub fn menu(&self) -> &'static str {
        self.menu
    }
    pub fn sub(&self) -> Option<Msg> {
        self.sub
    }
    pub fn after(&self) -> Option<&'static str> {
        self.after
    }
    pub fn action(&self) -> Option<fn(&mut App, &mut Tx)> {
        self.action
    }
    pub fn is_app_menu(&self) -> bool {
        self.app_menu
    }
    pub fn is_about(&self) -> bool {
        self.about
    }
    /// Where it lives, as the palette says it: its submenu, else its menu, else its scope.
    pub fn place(&self) -> String {
        match self.sub {
            Some(sub) => sub.text().to_string(),
            None if self.menu.is_empty() => self.layer.scope().name().to_string(),
            None => crate::menu::menu_name(self.menu).to_string(),
        }
    }
    /// Where it is, beside its name: its submenu, or its menu when the submenu's name is its own
    /// (Split view ▸ Toggle split view reads "Split view", in View).
    pub fn group(&self) -> String {
        match self.place() {
            p if p == self.name() => crate::menu::menu_name(self.menu).to_string(),
            p => p,
        }
    }
    pub fn is_popup_only(&self) -> bool {
        self.popup_only
    }
    pub fn is_enabled(&self, s: &App) -> bool {
        self.enabled.is_none_or(|f| f(s))
    }
    pub fn run(&self, s: &mut App, tx: &mut Tx) {
        if let Some(action) = self.action
            && self.is_enabled(s)
        {
            // A page tool while reading (its shortcut, a menu, the palette): the pages first,
            // as on iOS and Android, where the tools are.
            if self.tool.is_some() {
                crate::reading::leave(s);
            }
            action(s, tx);
        }
    }
    fn after_standard(self) -> Self {
        Self { after: Some("selectAll:"), ..self }
    }
    /// macOS: right after the standard item with this AppKit action.
    fn after_(self, action: &'static str) -> Self {
        Self { after: Some(action), ..self }
    }
    /// In submenu `sub`, called `long` where the submenu isn't beside it.
    fn sub_(self, sub: Msg, long: Msg) -> Self {
        Self { sub: Some(sub), long: Some(long), ..self }
    }
    /// In submenu `sub`, keeping its own name instead of the submenu's.
    fn sub_only(self, sub: Msg) -> Self {
        Self { sub: Some(sub), ..self }
    }
    fn needs(self, needs: Needs) -> Self {
        Self { needs: Some(needs), ..self }
    }
    fn popup_only_(self) -> Self {
        Self { popup_only: true, ..self }
    }
    fn app_menu_(self) -> Self {
        Self { app_menu: true, ..self }
    }
    fn about_(self) -> Self {
        Self { about: true, app_menu: true, ..self }
    }
}

/// Every command, built once.
pub fn all() -> &'static [Command] {
    static ALL: OnceLock<Vec<Command>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut list = table();
        for c in list.iter_mut().filter(|c| c.action.is_some() && c.id.is_empty()) {
            c.id = match (c.tool, c.sub, c.title) {
                (Some((id, _)), _, _) => id,
                (None, Some(sub), Title::Msg(m)) => Box::leak(slug(&format!("{} {}", sub.english(), m.english())).into_boxed_str()),
                (None, None, Title::Msg(m)) => Box::leak(slug(m.english()).into_boxed_str()),
                (_, _, Title::Vertical | Title::TabRail | Title::TabGroup) => unreachable!("dynamic commands name their ids"),
                (_, _, Title::Tab(n)) => Box::leak(format!("show-tab-{n}").into_boxed_str()),
                (_, _, Title::Colour(n)) => Box::leak(format!("theme-colour-{}", crate::theme_color::id(n.into())).into_boxed_str()),
            };
        }
        let (list, out): (Vec<Command>, Vec<Command>) = list.into_iter().partition(|c| c.needs.is_none_or(Needs::built));
        let _ = LEFT_OUT.set(out.iter().map(|c| c.id).collect());
        if out.is_empty() { list } else { tidy(list) }
    })
}

/// The ids of the commands this build left out (`Needs`).
static LEFT_OUT: OnceLock<Vec<&'static str>> = OnceLock::new();

/// Whether the command `id` is in this build: false for one that needs what it left out. The
/// pages' menus (edit/page_commands.rs) go by it.
pub fn built(id: &str) -> bool {
    all();
    !LEFT_OUT.get().is_some_and(|out| out.contains(&id))
}

/// The table with commands taken out: in each menu, a separator with nothing kept before it, or
/// nothing after it, or right after another, goes. A menu's items needn't sit together in the
/// table, and commands in no menu (`key`'s) don't count.
fn tidy(list: Vec<Command>) -> Vec<Command> {
    let mut gone = vec![false; list.len()];
    // Per menu: whether an item is kept yet, and the separator waiting for the next item.
    let mut menus: Vec<(&'static str, bool, Option<usize>)> = Vec::new();
    for (i, c) in list.iter().enumerate().filter(|(_, c)| !c.menu.is_empty()) {
        let k = menus.iter().position(|m| m.0 == c.menu).unwrap_or_else(|| {
            menus.push((c.menu, false, None));
            menus.len() - 1
        });
        let (_, items, waiting) = &mut menus[k];
        if c.action.is_some() {
            *items = true;
            *waiting = None;
        } else if !*items || waiting.is_some() {
            gone[i] = true;
        } else {
            *waiting = Some(i);
        }
    }
    for i in menus.into_iter().filter_map(|m| m.2) {
        gone[i] = true;
    }
    list.into_iter().zip(gone).filter(|(_, g)| !g).map(|(c, _)| c).collect()
}

/// "Go to page…" as "go-to-page".
fn slug(title: &str) -> String {
    let words: Vec<String> = title.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    words.join("-")
}

/// Like About, the command needs a static title. Keep just one per language.
fn whats_new_title() -> &'static str {
    static TITLES: Mutex<Vec<(reader_i18n::Language, &'static str)>> = Mutex::new(Vec::new());
    let lang = reader_i18n::Language::current();
    let mut titles = TITLES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, title)) = titles.iter().find(|(l, _)| *l == lang) {
        return title;
    }
    let title: &'static str = Box::leak(t::whats_new_in(crate::releases::current().version).into_boxed_str());
    titles.push((lang, title));
    title
}

/// The command with id `id`.
pub fn by_id(id: &str) -> Option<&'static Command> {
    all().iter().find(|c| c.action.is_some() && c.id == id)
}

/// The command standing for a tool id.
pub fn tool(id: &str) -> Option<&'static Command> {
    all().iter().find(|c| c.tool.is_some_and(|(t, _)| t == id))
}

// ---- Actions that live nowhere else ----

pub fn open_dialog(tx: &mut Tx) {
    let options = FileDialogOptions { title: t::open_dialog_title().into(), ..Default::default() }.filter("PDF", &["pdf"]);
    crate::files::ask_open(tx, options, |s: &mut App, paths, _tx| {
        for p in paths {
            s.open_path(p);
        }
    });
}

pub fn open_search(s: &mut App, tx: &mut Tx) {
    if s.tab().is_none_or(|t| t.doc.is_none()) {
        return;
    }
    s.search_open = true;
    if let Some(q) = s.tab().map(|t| t.search.query.clone()) {
        s.search_edit = rune::TextEdit::new(q);
    }
    tx.focus("search", false);
}

pub fn close_search(s: &mut App) {
    s.search_open = false;
    crate::edit::replace::dismiss(s);
    if let Some(tab) = s.tab_mut() {
        tab.search.stop();
        tab.search = Default::default();
    }
}

pub fn open_goto(s: &mut App, tx: &mut Tx) {
    if s.tab().is_none_or(|t| t.doc.is_none()) {
        return;
    }
    s.goto_open = true;
    s.goto_edit = rune::TextEdit::new("");
    tx.focus("goto", false);
}

/// The go-to-page field's Return: the page typed, and the field closes.
fn goto_typed(s: &mut App) {
    if let Ok(p) = s.goto_edit.text.trim().parse::<usize>()
        && p >= 1
    {
        // While reading, the column's page (its first block), as the phones go; it stayed on the
        // page it was at, the pages moving out of sight.
        let reading = crate::reading::active(s);
        crate::nav::jump(s, move |s| if reading { crate::reading::go(s, p - 1, None) } else { s.go_to_page(p - 1, None) });
    }
    s.goto_open = false;
}

fn step_tab(s: &mut App, forward: bool) {
    // One document split against itself: its other pane first.
    if crate::split::step(s, forward) {
        return;
    }
    let n = s.tabs.len();
    if n > 1 {
        let next = if forward { (s.active + 1) % n } else { (s.active + n - 1) % n };
        s.activate(next);
    }
}

/// Another tab, or another pane of a split, to go to.
fn more_than_one(s: &App) -> bool {
    s.tabs.len() > 1 || crate::split::shown(s)
}

/// Tab `i` by its place, `usize::MAX` for the last.
fn show_tab(s: &mut App, i: usize) {
    let i = i.min(s.tabs.len().saturating_sub(1));
    if i < s.tabs.len() {
        s.activate(i);
    }
}

/// A screen of the page view, or of reading mode's column.
fn screen(s: &mut App, tx: &mut Tx, down: bool) {
    if crate::reading::active(s) {
        tx.scroll_page("reading", if down { 1 } else { -1 });
    } else {
        let h = s.viewport[1] - 40.0;
        s.scroll_by(0.0, if down { h } else { -h });
    }
}

/// The document's first or last page, in the pages or reading mode's column.
fn end(s: &mut App, last: bool) {
    if crate::reading::active(s) {
        let n = s.tab().and_then(|t| t.doc.as_ref()).map_or(0, |d| d.page_count().saturating_sub(1));
        if last { crate::reading::go(s, n, Some(f32::MAX)) } else { crate::reading::go(s, 0, None) }
    } else {
        let n = s.tab().map(|t| t.view.layout.len().saturating_sub(1)).unwrap_or(0);
        s.go_to_page(if last { n } else { 0 }, None);
    }
}

/// The page before or after the current one, in the pages or reading mode's column.
fn by_page(s: &mut App, next: bool) {
    let viewport = s.viewport;
    let Some(tab) = s.tab() else { return };
    let reading = crate::reading::active(s);
    let now = if reading { crate::reading::current_page(s).unwrap_or(0) } else { tab.view.current_page(viewport) };
    let n = tab.view.layout.len();
    let to = if next { (now + 1).min(n.saturating_sub(1)) } else { now.saturating_sub(1) };
    if reading { crate::reading::go(s, to, None) } else { s.go_to_page(to, None) }
}

/// Interleaving takes two pages or more.
fn two_selected(s: &App) -> bool {
    crate::edit::page_commands::count(s) >= 2
}

/// The page view's own keys: not in reading mode, whose column is a scroll view of its own.
fn on_pages(s: &App) -> bool {
    !crate::reading::active(s)
}

/// A line's scroll by the arrows.
const LINE: f32 = 48.0;

/// The active tab's group id, when that group exists.
fn current_group(s: &App) -> Option<u64> {
    let group = s.tab()?.group?;
    s.tab_groups.iter().any(|g| g.id == group).then_some(group)
}

/// Whether the active tab's group is collapsed.
fn current_group_collapsed(s: &App) -> bool {
    current_group(s).and_then(|id| s.tab_groups.iter().find(|g| g.id == id)).is_some_and(|g| g.collapsed)
}

fn table() -> Vec<Command> {
    use Layer::*;
    #[allow(unused_mut)]
    let mut list = vec![
        item("File", msg::OPEN, same("mod+o"), |_, tx| open_dialog(tx)),
        // A Start tab, as the tab strip's +: its recent files, Open… and a place to drop PDFs.
        item("File", msg::MOBILE_NEW_TAB, same("mod+t"), |s, _| s.new_start_tab(None)).id_("new-tab"),
        // The files closed last, a submenu the menus fill (`menu.rs`); from the palette or a key,
        // the ≡ menu opens on it.
        plain("File", msg::OPEN_RECENT, crate::chrome::open_recent).when(|s| !s.recent.is_empty()),
        plain("File", msg::SCAN_NEW, crate::scan::new_document).needs(Needs::Scanner),
        plain("File", msg::MERGE_PDFS, crate::edit::split_merge::open_merge).id_("merge-pdfs"),
        plain("File", msg::CREATE_PDF_FROM_IMAGES, crate::edit::split_merge::create_from_images).id_("create-pdf-from-images"),
        item("File", msg::CLOSE_TAB, same("mod+w"), |s, _| {
            // Split: the focused pane (only its view, for one document split against itself).
            if crate::split::close_focused(s) {
                return;
            }
            let i = s.active;
            s.close_tab(i);
        })
        .when(|s| !s.tabs.is_empty()),
        separator("File"),
        item("File", msg::SAVE, same("mod+s"), crate::edit::save_command).doc(),
        // The browser's Google Drive: a new file in Drive, from a Drive file's tab (where Save is
        // Save (Drive) and Save as a download, `drive_title`; a file the person can only view has
        // Save do this) or, once Drive is connected, from any document.
        plain("File", msg::DRIVE_MENU_SAVE_AS, drive_save_as).when(drive_save_as_offered).doc().needs(Needs::Drive),
        // In All commands while Drive is connected: forgets its kept sign-in.
        plain("", msg::DRIVE_DISCONNECT, drive_disconnect).listed().when(drive_connected).needs(Needs::Drive),
        item("File", msg::SAVE_AS, save_as_keys(cfg!(target_arch = "wasm32")), save_as).doc(),
        plain("File", msg::SAVE_AS_PDFA, crate::edit::pdfa::open).id_("save-as-pdfa").keywords_(msg::KW_PDFA).when(has_document).doc(),
        plain("File", msg::SAVE_REPAIRED_COPY, crate::repair::save_copy_dialog).when(crate::repair::is_repaired).doc(),
        // The browser's text recognition, which waits to be asked (src/ocr_web.rs).
        plain("File", msg::OCR_RECOGNIZE_ALL, |s, _| crate::ocr::recognize_all(s)).doc().needs(Needs::WebOcr),
        plain("File", msg::OCR_SAVE_SEARCHABLE, crate::ocr::save_searchable_pdf).doc().needs(Needs::WebOcr),
        // A desktop's recognition is automatic, for scans; this reads the page in view whole when
        // it draws an image, whatever text it has (a screenshot, a text layer that reads as nonsense).
        plain("File", msg::OCR_RECOGNIZE_PAGE, |s, _| crate::ocr::recognize_page(s)).when(crate::ocr::can_recognize_page).doc().needs(Needs::NativeOcr),
        separator("File"),
        plain("File", msg::REDUCE_FILE_SIZE, |s, tx| crate::edit::document::pick(s, "reduce", tx)).tool("reduce", &crate::tools::REDUCE).keywords_(msg::KW_SIZE),
        plain("File", msg::ENCRYPT, |s, tx| crate::edit::document::pick(s, "encrypt", tx)).tool("encrypt", &ic::LOCK),
        separator("File"),
        // Preview's Inspector; Alt+Enter as Explorer's and GNOME's Properties.
        item("File", msg::PROPERTIES, per("mod+i", "alt+enter", "alt+enter"), |s, tx| crate::edit::document::pick(s, "properties", tx)).tool("properties", &ic::INFO),
        plain("File", msg::CHECK_ACCESSIBILITY, |s, tx| crate::edit::accessibility::open(s, crate::edit::accessibility::Pane::Findings, tx)).id_("check-accessibility").tool("check-accessibility", &crate::tools::ACCESSIBILITY).keywords_(msg::CHECK_ACCESSIBILITY_WORDS).when(has_document).doc(),
        separator("File"),
        plain("File", msg::SAVE_AS_PDF, crate::print::save_as_pdf).doc().needs(Needs::Printing),
        plain("File", msg::EXPORT_MARKDOWN, |s, _| crate::export::open(s, crate::export::Kind::Markdown)).sub_(msg::EXPORT, msg::EXPORT_AS_MARKDOWN).when(has_document).doc(),
        plain("File", msg::EXPORT_TEXT, |s, _| crate::export::open(s, crate::export::Kind::Text)).sub_(msg::EXPORT, msg::EXPORT_AS_TEXT).when(has_document).doc(),
        plain("File", msg::EXPORT_WORD, |s, _| crate::export::open(s, crate::export::Kind::Word)).sub_(msg::EXPORT, msg::EXPORT_AS_WORD).when(has_document).doc(),
        plain("File", msg::EXPORT_EXCEL, |s, _| crate::export::open(s, crate::export::Kind::Excel)).sub_(msg::EXPORT, msg::EXPORT_AS_EXCEL).when(has_document).doc(),
        plain("File", msg::EXPORT_PAGE_IMAGES, |s, _| crate::image_export::open_pages(s)).sub_(msg::EXPORT, msg::EXPORT_AS_IMAGES).id_("export-images").tool("export-images", &ic::PHOTO).when(has_document).doc(),
        plain("File", msg::EXPORT_EMBEDDED_IMAGES, |s, _| crate::image_export::open_embedded(s)).sub_(msg::EXPORT, msg::EXPORT_AS_EMBEDDED_IMAGES).id_("export-embedded-images").when(has_document).doc(),
        item("File", msg::PRINT, same("mod+p"), crate::print::open).tool("print", &crate::tools::PRINTER).needs(Needs::Printing),
        separator("File").popup_only_(),
        // Titled "About <the app>" (`about::title`); its words here give it the id `about`.
        plain("File", msg::ABOUT_BACK, crate::about::open).about_(),
        plain("File", msg::WHATS_NEW, crate::whats_new::open).app_menu_().id_("whats-new"),
        plain("File", msg::CHECK_FOR_UPDATES, crate::updater::view::menu_action).app_menu_().needs(Needs::Updates),
        item("File", msg::SETTINGS_MENU, same("mod+comma"), crate::settings::open).app_menu_().always_(),
        // Settings ▸ Keyboard shortcuts. Off macOS Ctrl+?, as GNOME's apps; none on macOS, where ⇧⌘?
        // is the system's.
        item("File", msg::SHORTCUTS_TITLE, per("", "ctrl+shift+slash", "ctrl+shift+slash"), crate::settings::open_shortcuts).app_menu_().always_(),
        separator("File").app_menu_(),
        // macOS: the app menu's own ⌘Q; Windows: Alt+F4, the window's.
        item("File", if cfg!(target_os = "windows") { msg::EXIT } else { msg::QUIT }, per("", "", "ctrl+q"), |_, tx| tx.request_quit()).popup_only_().always_().system_(per("cmd+q", "alt+f4", "")).needs(Needs::Quit),
        item("Edit", msg::UNDO, same("mod+z"), |s, _| crate::edit::undo(s)).popup_only_().when(crate::edit::can_undo),
        // Off macOS both redo chords word-processors give it work (Ctrl+Y as Word's and
        // Notepad's, Ctrl+Shift+Z as most editors'); macOS keeps ⇧⌘Z alone.
        item("Edit", msg::REDO, per("mod+shift+z", "ctrl+y, ctrl+shift+z", "ctrl+y, ctrl+shift+z"), |s, _| crate::edit::redo(s)).popup_only_().when(crate::edit::can_redo),
        separator("Edit").popup_only_(),
        item("Edit", msg::COPY, same("mod+c"), |s, _| s.copy()).popup_only_().when(copies_pages),
        // A text box copied here (edit/text_box.rs), else an image on the page in view
        // (edit/picture.rs). ⌘V reads the clipboard on purpose, so an image kept here pastes even
        // when the system's clipboard reads back nothing; the browser serves ⌘V with its own paste
        // event instead (Rune's root paste: no permission prompt). A focused field takes ⌘V first
        // either way.
        #[cfg(not(target_arch = "wasm32"))]
        item("Edit", msg::PASTE, same("mod+v"), crate::edit::text_box::paste_command).popup_only_().when(crate::edit::picture::pastes),
        #[cfg(target_arch = "wasm32")]
        plain("Edit", msg::PASTE, crate::edit::text_box::paste_command).popup_only_().system_(same("mod+v")).when(crate::edit::picture::pastes),
        item("Edit", msg::COPY_AS_MARKDOWN, per("mod+alt+c", "ctrl+shift+c", "ctrl+shift+c"), copy_markdown).after_("copy:").when(|s| copies_pages(s) || crate::reading::copy::selected(s).is_some()).doc(),
        item("Edit", msg::TAKE_SNAPSHOT, per("ctrl+cmd+4", "ctrl+shift+a", "ctrl+shift+a"), |s, _| crate::snapshot::open(s)).after_("copy:").id_("take-snapshot").tool("snapshot", &crate::tools::SNAPSHOT).when(has_document).doc(),
        item("Edit", msg::SELECT_ALL, same("mod+a"), select_all).popup_only_().when(has_document),
        plain("Edit", msg::SELECT_ODD_PAGES, |s, _| crate::edit::split_merge::select_parity(s, true)).after_("selectAll:").id_("select-odd-pages").when(has_document).doc(),
        plain("Edit", msg::SELECT_EVEN_PAGES, |s, _| crate::edit::split_merge::select_parity(s, false)).after_("selectAll:").id_("select-even-pages").when(has_document).doc(),
        separator("Edit").after_standard(),
        // Off macOS Ctrl+← and Ctrl+→, as in Evince: Ctrl+Shift+= is Ctrl++ on a US layout, Zoom In's.
        item("Edit", msg::ROTATE_LEFT, per("mod+l", "ctrl+left", "ctrl+left"), |s, _| crate::edit::rotate(s, -90)).after_standard().tool("rotate-left", &crate::tools::ROTATE_LEFT),
        item("Edit", msg::ROTATE_RIGHT, per("mod+r", "ctrl+right", "ctrl+right"), |s, _| crate::edit::rotate(s, 90)).after_standard().tool("rotate-right", &ic::OUTLINE_ROTATE_CLOCKWISE),
        // The page commands (edit/page_commands.rs, which builds the pages' menus by these ids): on
        // the selection, the pages-selected layer (Rotate's keys stay the document's, since it
        // turns the page in view with nothing selected); into a gap or on the document, the
        // document's (an insert with no gap pointed at goes where `page_commands::insert_gap` says).
        plain("Edit", msg::DUPLICATE_PAGES, |s, _| crate::edit::duplicate(s)).after_standard().layer_(PagesSelected).when(has_document),
        plain("Edit", msg::REVERSE_PAGES, |s, _| crate::edit::split_merge::reverse_pages(s)).after_standard().id_("reverse-pages").when(|s| s.tab().is_some_and(|t| t.view.layout.len() >= 2)).doc(),
        plain("Edit", msg::INSERT_BLANK_PAGE, |s, _| crate::edit::insert_blank(s)).after_standard().doc(),
        // ⇧⌘I, Ctrl+Shift+I off macOS: the chord PDF editors commonly give it.
        item("Edit", msg::INSERT_FROM_FILE, same("mod+shift+i"), crate::edit::insert_dialog).after_standard().tool("insert", &crate::tools::INSERT),
        plain("Edit", msg::SCAN_INSERT, crate::scan::insert).after_standard().tool("scan", &crate::scan::SCANNER).needs(Needs::Scanner),
        plain("Edit", msg::EXTRACT_PAGES, crate::edit::extract_dialog).after_standard().tool("extract", &crate::tools::EXTRACT).layer_(PagesSelected),
        plain("Edit", msg::SPLIT_PDF, crate::edit::split_merge::open_split).after_standard().id_("split").tool("split", &crate::tools::SPLIT_PAGES).when(|s| s.tab().is_some_and(|t| t.view.layout.len() >= 2)).doc(),
        plain("Edit", msg::CROP, crate::edit::crop::open).after_standard().tool("crop", &crate::edit::crop::ICON),
        plain("Edit", msg::PAGE_SIZE, crate::edit::crop::open_size).after_standard().doc(),
        plain("Edit", msg::ARRANGE_ON_SHEETS, |s, tx| crate::edit::impose::open(s, crate::edit::impose::Mode::NUp, tx)).after_standard().id_("arrange-on-sheets").keywords_(msg::KW_ARRANGE).when(has_document).doc(),
        separator("Edit").after_standard(),
        // Edit ▸ Mark up: every markup tool a command, with a shortcut (off macOS no Ctrl+Alt, see
        // keymap.rs; Linux keeps Ctrl+Shift+U for typing a character by its code).
        item("Edit", msg::MARKUP_HIGHLIGHT, per("ctrl+cmd+h", "ctrl+shift+h", "ctrl+shift+h"), |s, _| crate::edit::markup::command(s, crate::edit::markup::Tool::Highlight)).after_standard().tool("highlight", &crate::edit::markup::HIGHLIGHT).sub_(msg::MARK_UP, msg::MARKUP_HIGHLIGHT),
        item("Edit", msg::MARKUP_UNDERLINE, per("ctrl+cmd+u", "ctrl+shift+u", "ctrl+shift+l"), |s, _| crate::edit::markup::command(s, crate::edit::markup::Tool::Underline)).after_standard().tool("underline", &crate::edit::markup::UNDERLINE).sub_(msg::MARK_UP, msg::MARKUP_UNDERLINE),
        item("Edit", msg::MARKUP_STRIKE_THROUGH, per("ctrl+cmd+s", "ctrl+shift+x", "ctrl+shift+x"), |s, _| crate::edit::markup::command(s, crate::edit::markup::Tool::StrikeOut)).after_standard().tool("strike-through", &crate::edit::markup::STRIKE).sub_(msg::MARK_UP, msg::MARKUP_STRIKE_THROUGH),
        item("Edit", msg::MARKUP_NOTE, per("ctrl+cmd+n", "ctrl+shift+m", "ctrl+shift+m"), |s, _| crate::edit::markup::command(s, crate::edit::markup::Tool::Note)).after_standard().tool("note", &ic::COMMENT).sub_(msg::MARK_UP, msg::ADD_NOTE),
        item("Edit", msg::DRAW, per("ctrl+cmd+d", "ctrl+shift+d", "ctrl+shift+d"), |s, _| crate::edit::markup::command(s, crate::edit::markup::Tool::Ink)).after_standard().tool("draw", &ic::PENCIL_LINE).sub_(msg::MARK_UP, msg::DRAW),
        item("Edit", msg::TEXT_BOX, per("ctrl+cmd+t", "ctrl+shift+t", "ctrl+shift+t"), |s, _| crate::edit::markup::command(s, crate::edit::markup::Tool::TextBox)).after_standard().tool("text-box", &ic::OUTLINE_TEXT).sub_(msg::MARK_UP, msg::ADD_TEXT_BOX),
        item("Edit", msg::MARKUP_REDACT, per("shift+cmd+r", "ctrl+shift+r", "ctrl+shift+r"), |s, _| crate::edit::markup::command(s, crate::edit::markup::Tool::Redact)).after_standard().tool("redact", &crate::edit::markup::REDACT).sub_(msg::MARK_UP, msg::MARKUP_REDACT),
        item("Edit", msg::MARKUP_EDIT_TEXT, per("ctrl+cmd+e", "ctrl+shift+e", "ctrl+shift+e"), |s, _| crate::edit::markup::command(s, crate::edit::markup::Tool::Text)).after_standard().tool("edit-text", &crate::edit::text_edit::ICON).sub_(msg::MARK_UP, msg::MARKUP_EDIT_TEXT),
        item("Edit", msg::SIGN, per("ctrl+cmd+k", "ctrl+shift+k", "ctrl+shift+k"), |s, _| crate::edit::sign::start(s)).after_standard().tool("sign", &crate::edit::sign::SIGN),
        #[cfg(feature = "fs")]
        plain("Edit", msg::CERT_COMMAND, |s, _| crate::edit::sign::certificate::open(s)).after_standard().doc(),
        #[cfg(not(feature = "fs"))]
        plain("Edit", msg::CERT_COMMAND, |s, _| crate::signatures::sign(s)).after_standard().doc(),
        item("Edit", msg::STAMPS, per("ctrl+cmd+j", "ctrl+shift+j", "ctrl+shift+j"), |s, _| crate::edit::stamping::start(s)).after_standard().tool("stamps", &crate::edit::stamping::ICON),
        plain("Edit", msg::STAMP, |s, tx| crate::edit::document::pick(s, "stamp", tx)).after_standard().tool("stamp", &crate::tools::STAMP),
        plain("Edit", msg::REMOVE_WATERMARKS, crate::edit::watermarks::open).after_standard().id_("remove-watermarks").keywords_(msg::KW_WATERMARKS).when(has_document).doc(),
        plain("Edit", msg::HEADER_FOOTER, |s, tx| crate::edit::document::pick(s, "header-footer", tx)).after_standard().tool("header-footer", &crate::tools::HEADER_FOOTER).keywords_(msg::KW_HEADER_FOOTER).when(has_document).doc(),
        plain("Edit", msg::NUMBER_PAGES, |s, tx| crate::edit::document::pick(s, "number", tx)).after_standard().tool("number", &crate::tools::NUMBER),
        plain("Edit", msg::ADD_IMAGE, crate::edit::picture::add_dialog).after_standard().tool("image", &ic::PHOTO),
        plain("Edit", msg::FLATTEN_FORMS_AND_MARKUP, crate::edit::flatten::open).after_standard().id_("flatten-forms-and-markup").tool("flatten", &crate::tools::FLATTEN).when(crate::edit::flatten::can_flatten).doc(),
        plain("Edit", msg::CONVERT_TO_GREYSCALE, crate::edit::greyscale::open).after_standard().id_("convert-to-greyscale").keywords_(msg::KW_GREYSCALE).when(has_document).doc(),
        // Command palette only: properties, permissions and crop shortcuts.
        plain("", msg::REPAIR_ACCESSIBILITY, |s, tx| crate::edit::accessibility::open(s, crate::edit::accessibility::Pane::Repair, tx)).id_("repair-accessibility").listed().keywords_(msg::REPAIR_ACCESSIBILITY_WORDS).when(has_document).doc(),
        plain("", msg::REMOVE_METADATA_CMD, |s, tx| crate::edit::document::open_properties_tab(s, crate::edit::document::PropsTab::Info, true, tx)).id_("remove-metadata").listed().when(has_document).doc(),
        plain("", msg::RESTRICT_PERMISSIONS_CMD, crate::edit::document::open_encrypt_restrict).id_("restrict-permissions").listed().when(has_document).doc(),
        plain("", msg::CROP_TRIM_MARGINS, |s, _| crate::edit::crop::trim_margins_direct(s)).id_("trim-margins").listed().when(has_document).doc(),
        plain("", msg::SHOW_SECURITY, |s, tx| crate::edit::document::open_properties_tab(s, crate::edit::document::PropsTab::Security, false, tx)).id_("show-security").listed().when(has_document).doc(),
        plain("", msg::SHOW_FONTS, |s, tx| crate::edit::document::open_properties_tab(s, crate::edit::document::PropsTab::Fonts, false, tx)).id_("show-fonts").listed().when(has_document).doc(),
        plain("", msg::SHOW_ATTACHMENTS, |s, tx| crate::edit::document::open_properties_tab(s, crate::edit::document::PropsTab::Attachments, false, tx)).id_("show-attachments").listed().when(has_document).doc(),
        plain("", msg::SHOW_PAGE_BOXES, |s, tx| crate::edit::document::open_properties_tab(s, crate::edit::document::PropsTab::Pages, false, tx)).id_("show-page-boxes").listed().when(has_document).doc(),
        plain("", msg::MAKE_BOOKLET_CMD, |s, tx| crate::edit::impose::open(s, crate::edit::impose::Mode::Booklet, tx)).id_("make-booklet").keywords_(msg::KW_ARRANGE).listed().when(has_document).doc(),
        plain("", msg::ADD_MARGINS_CMD, crate::edit::crop::open_margins).id_("add-margins").keywords_(msg::KW_MARGINS).listed().when(has_document).doc(),
        plain("", msg::SHOW_SIZE_BREAKDOWN, |s, tx| crate::edit::document::open_reduce(s, 0, false, tx)).id_("show-size-breakdown").keywords_(msg::KW_SIZE).listed().when(has_document).doc(),
        plain("", msg::SAVE_FAST_WEB_VIEW_COPY, |s, tx| crate::edit::document::open_reduce(s, 0, true, tx)).id_("save-fast-web-view-copy").keywords_(msg::KW_FAST_WEB).listed().when(has_document).doc(),
        plain("", msg::SHOW_COLOUR_SPACES, |s, tx| crate::edit::document::open_properties_section(s, crate::edit::document::PropsTab::Pages, crate::edit::document::PropsSection::Colour, tx)).id_("show-colour-spaces").listed().when(has_document).doc(),
        plain("", msg::SHOW_ANNOTATION_COUNTS, |s, tx| crate::edit::document::open_properties_section(s, crate::edit::document::PropsTab::Pages, crate::edit::document::PropsSection::Annotations, tx)).id_("show-annotation-counts").listed().when(has_document).doc(),
        separator("Edit").after_standard(),
        item("Edit", msg::FIND_MENU, same("mod+f"), open_search).after_standard().doc(),
        // Off macOS Ctrl+H is Reading mode's (below); Ctrl+Shift+F, free, instead.
        item("Edit", msg::REPLACE_MENU, per("cmd+alt+f", "ctrl+shift+f", "ctrl+shift+f"), crate::edit::replace::toggle).after_standard().doc(),
        item("Edit", msg::FIND_NEXT, per("mod+g", "f3", "ctrl+g"), |s, _| s.next_hit(true)).after_standard().doc(),
        item("Edit", msg::FIND_PREVIOUS, per("mod+shift+g", "shift+f3", "ctrl+shift+g"), |s, _| s.next_hit(false)).after_standard().doc(),
        // Destructive items last, after a separator (DESIGN.md). ⌫ while pages are selected, in
        // the sidebar or the grid.
        separator("Edit").after_standard(),
        item("Edit", msg::DELETE_PAGES, same("backspace, delete"), crate::edit::pages::delete_selected).after_standard().layer_(PagesSelected).when(crate::edit::page_commands::deletable),
        separator("Edit").after_standard(),
        item("Edit", msg::AGENTS_STOP_MENU, same("mod+period"), |s, _| crate::agents::stop(s)).after_standard().when(crate::agents::working).needs(Needs::Agents),
        plain("Edit", msg::AGENTS_RESUME_MENU, |s, _| crate::agents::resume(s)).after_standard().when(crate::agents::stopped_now).needs(Needs::Agents),
        // Reading mode (Page | Text): the same id, reading-mode, on every platform. Off macOS
        // Ctrl+H, as on Android's hardware keyboards (Ctrl+Alt is AltGr).
        item("View", msg::READING_MODE, per("mod+alt+r", "ctrl+h", "ctrl+h"), |s, _| crate::nav::jump(s, crate::reading::toggle)).when(has_document).doc(),
        item("View", msg::USE_DARK_PAGES, per("mod+shift+d", "shift+alt+d", "shift+alt+d"), |s, tx| {
            tx.instant();
            s.set_dark_pages(s.active, !s.dark_pages());
        }).id_("dark-pages").when(|s| has_document(s) && !reading(s) && !crate::present::is_active(s)).doc(),
        // ⌘+ and ⌘− are these while reading (`App::zoom_step`).
        plain("View", msg::READING_BIGGER, |s, _| crate::reading::bigger(s)).when(crate::reading::active).layer_(Reading),
        plain("View", msg::READING_SMALLER, |s, _| crate::reading::smaller(s)).when(crate::reading::active).layer_(Reading),
        // Full screen, one page at a time, with the document's transitions (src/present.rs).
        item("View", msg::PRESENT, per("mod+alt+p", "f5", "f5"), crate::present::enter).when(presentable).doc(),
        separator("View"),
        // ⌘= too, as in browsers: on a US layout the + key types = without Shift. "mod+plus" is
        // that key with Shift, a + key of its own (German) and the keypad's.
        item("View", msg::ZOOM_IN, same("mod+plus, mod+equal"), |s, _| s.zoom_step(true)).doc(),
        item("View", msg::ZOOM_OUT, same("mod+minus"), |s, _| s.zoom_step(false)).doc(),
        separator("View"),
        item("View", msg::FIT_WIDTH, per("mod+0", "ctrl+2", "ctrl+0"), |s, _| s.fit(Fit::Width)).doc(),
        item("View", msg::FIT_PAGE, per("mod+alt+0", "ctrl+0", "ctrl+alt+0"), |s, _| s.fit(Fit::Page)).doc(),
        separator("View"),
        item("View", msg::AUTOMATIC_LAYOUT, per("ctrl+cmd+0", "ctrl+5", "ctrl+shift+0"), |s, _| crate::arrange::set_auto(s)).doc(),
        item("View", msg::SINGLE_PAGE, per("ctrl+cmd+1", "ctrl+6", "ctrl+shift+1"), |s, _| crate::arrange::set(s, 1)).tool("single-page", &crate::arrange::SINGLE),
        item("View", msg::TWO_PAGES, per("ctrl+cmd+2", "ctrl+7", "ctrl+shift+2"), |s, _| crate::arrange::set(s, 2)).tool("two-pages", &crate::arrange::TWO),
        item("View", msg::PAGE_GRID, per("ctrl+cmd+3", "ctrl+8", "ctrl+shift+3"), |s, _| crate::arrange::set(s, crate::arrange::per_row(s).max(4))).tool("page-grid", &crate::arrange::GRID),
        plain("View", msg::COVER_PAGE_ALONE, |s, _| crate::arrange::toggle_cover(s)).tool("cover-page", &crate::arrange::COVER),
        plain("View", msg::RIGHT_TO_LEFT, |s, _| crate::arrange::toggle_r2l(s)).tool("right-to-left", &crate::arrange::R2L),
        separator("View"),
        item("View", msg::GO_TO_PAGE, per("mod+alt+g", "ctrl+shift+n", "ctrl+l"), open_goto).doc(),
        item("View", msg::BACK, per("mod+bracketleft", "alt+left", "alt+left"), |s, _| crate::nav::back(s)).tool("back", &ic::ARROW_LEFT).when(crate::nav::can_back),
        item("View", msg::FORWARD, per("mod+bracketright", "alt+right", "alt+right"), |s, _| crate::nav::forward(s)).tool("forward", &ic::ARROW_RIGHT).when(crate::nav::can_forward),
        item("View", msg::TOGGLE_SIDEBAR, per("mod+alt+1", "f4", "f9"), |s, _| crate::edit::toggle_sidebar(s)).doc(),
        item("View", msg::PAGES, per("mod+alt+2", "", "ctrl+alt+2"), |s, _| crate::edit::show_panel(s, crate::edit::Panel::Pages)).doc(),
        item("View", msg::OUTLINE, per("mod+alt+3", "f12", "ctrl+alt+3"), |s, _| crate::edit::show_panel(s, crate::edit::Panel::Outline)).doc(),
        // Only for a document with layers, as Next change only while comparing.
        item("View", msg::LAYERS, per("mod+alt+5", "ctrl+shift+6", "ctrl+alt+5"), |s, _| crate::layers::show(s)).when(crate::layers::available).doc(),
        #[cfg(feature = "fs")]
        plain("View", msg::SIGNATURES_TITLE, |s, _| crate::signatures::open(s)).doc().id_("signatures"),
        #[cfg(not(feature = "fs"))]
        plain("View", msg::WEB_SIGN_VERIFY, |s, _| crate::signatures::open(s)).doc().id_("signatures"),
        // Preview's key for its notes; the list is on the right (edit::notes). Ctrl+Alt types
        // characters on Windows (AltGr), so Ctrl+Shift there.
        item("View", msg::NOTES, per("mod+alt+4", "ctrl+shift+4", "ctrl+alt+4"), |s, _| crate::edit::notes::toggle(s)).doc().id_("notes"),
        item("View", msg::SHOW_NOTES, per("shift+mod+alt+4", "ctrl+shift+5", "ctrl+alt+shift+4"), |s, _| crate::edit::notes::toggle_markers(s)).doc().id_("show-notes"),
        // Next/Previous comment as in Pages and Keynote (⌥⌘K, ⇧⌥⌘K) and LibreOffice (Ctrl+Alt+Page Down/Up).
        item("View", msg::NEXT_NOTE, per("mod+alt+k", "ctrl+alt+pagedown", "ctrl+alt+pagedown"), |s, _| crate::edit::notes::step(s, true)).doc().id_("next-note"),
        item("View", msg::PREVIOUS_NOTE, per("shift+mod+alt+k", "ctrl+alt+pageup", "ctrl+alt+pageup"), |s, _| crate::edit::notes::step(s, false)).doc().id_("previous-note"),
        plain("View", msg::CUSTOMIZE_TOOLBAR, |s, _| crate::tools::customize(s)).when(has_document),
        // VS Code's chord first (the one shown), then ⌘K (Ctrl+K), as web apps and SumatraPDF.
        item("View", msg::ALL_COMMANDS, same("mod+shift+p, mod+k"), crate::palette::open).always_(),
        separator("View"),
        // Tab strip position and tab groups. The titles of the toggles follow the window's state
        // (`title_for`), so the menu and the palette always say what picking one does now.
        dynamic_item("View", Title::Vertical, same("mod+shift+v"), crate::groups::toggle_vertical).id_("toggle-vertical-tabs").sub_only(msg::TABS),
        dynamic("View", Title::TabRail, |s, _| crate::groups::toggle_pin(s)).id_("toggle-tab-rail").sub_only(msg::TABS).when(|s| s.tab_layout.vertical),
        plain("View", msg::NEW_TAB_GROUP, |s, _| {
            if let Some(id) = s.tab().map(|t| t.id) {
                crate::groups::new_group(s, id);
            }
        })
        .id_("new-tab-group")
        .sub_only(msg::TABS)
        .when(|s| s.tab().is_some()),
        dynamic("View", Title::TabGroup, |s, _| {
            if let Some(group) = current_group(s) {
                crate::groups::toggle_group(s, group);
            }
        })
        .id_("toggle-tab-group")
        .sub_only(msg::TABS)
        .when(|s| current_group(s).is_some()),
        plain("View", msg::REMOVE_FROM_GROUP, |s, _| {
            if let Some(id) = s.tab().map(|t| t.id) {
                crate::groups::set_group(s, id, None);
            }
        })
        .id_("remove-from-group")
        .sub_only(msg::TABS)
        .when(|s| s.tab().is_some_and(|t| t.group.is_some())),
        separator("View"),
        item("View", msg::TOGGLE_SPLIT_VIEW, per("mod+alt+n", "shift+alt+n", "shift+alt+n"), |s, _| crate::split::toggle(s)).tool("split-view", &ic::SPLIT).sub_(msg::SPLIT_VIEW, msg::SPLIT_VIEW),
        plain("View", msg::SYNC_SCROLLING, |s, _| crate::split::toggle_sync(s)).sub_(msg::SPLIT_VIEW, msg::SYNC_SCROLLING).when(crate::split::two),
        plain("View", msg::MATCH_PAGES, |s, _| crate::split::match_pages(s)).sub_(msg::SPLIT_VIEW, msg::MATCH_PAGES).when(crate::split::two),
        plain("View", msg::SWAP_SIDES, |s, _| crate::split::swap_sides(s)).sub_(msg::SPLIT_VIEW, msg::SWAP_SIDES).when(|s| crate::split::two(s) && !s.split.as_ref().is_some_and(|sp| sp.choosing())),
        // The menu bar can't retitle an item: both, the one for the other arrangement enabled.
        plain("View", msg::STACK_TOP_AND_BOTTOM, |s, _| crate::split::toggle_stacked(s)).sub_(msg::SPLIT_VIEW, msg::STACK_TOP_AND_BOTTOM).when(|s| crate::split::two(s) && !s.split.as_ref().is_some_and(|sp| sp.stacked)),
        plain("View", msg::SIDE_BY_SIDE, |s, _| crate::split::toggle_stacked(s)).sub_(msg::SPLIT_VIEW, msg::SIDE_BY_SIDE).when(|s| crate::split::two(s) && s.split.as_ref().is_some_and(|sp| sp.stacked)),
        plain("View", msg::SEPARATE_VIEWS, |s, _| crate::split::separate(s)).sub_(msg::SPLIT_VIEW, msg::SEPARATE_VIEWS).when(crate::split::shown),
        plain("View", msg::CLOSE_PANE, |s, _| {
            crate::split::close_focused(s);
        })
        .sub_(msg::SPLIT_VIEW, msg::CLOSE_PANE)
        .when(crate::split::two),
        plain("View", msg::COMPARE_WITH, |s, _| crate::split::compare_with(s)).sub_(msg::SPLIT_VIEW, msg::COMPARE_WITH).when(has_document),
        item("View", msg::NEXT_CHANGE, per("mod+alt+down", "f7", "f7"), |s, _| crate::compare::next(s)).when(crate::compare::active).doc(),
        item("View", msg::PREVIOUS_CHANGE, per("mod+alt+up", "shift+f7", "shift+f7"), |s, _| crate::compare::previous(s)).when(crate::compare::active).doc(),
        plain("View", msg::STOP_COMPARING, |s, _| crate::compare::stop(s)).when(crate::compare::active).doc(),
        item("Bookmarks", msg::ADD_BOOKMARK, same("mod+d"), |s, _| bookmarks::add(s)).tool("bookmark", &ic::PLUS),
        // Return, ⌫, Tab and ⇧Tab while the outline has the keyboard.
        item("Bookmarks", msg::RENAME_BOOKMARK, same("enter"), |s, _| {
            if let Some(i) = bookmarks::target(s) {
                bookmarks::rename(s, i);
            }
        })
        .when(bookmarks::has_bookmark)
        .layer_(Outline),
        plain("Bookmarks", msg::SET_BOOKMARK_TO_CURRENT_VIEW, |s, _| bookmarks::retarget(s)).when(bookmarks::has_bookmark).doc(),
        separator("Bookmarks"),
        item("Bookmarks", msg::INDENT_BOOKMARK, same("tab"), |s, _| bookmarks::indent(s)).when(bookmarks::has_bookmark).layer_(Outline),
        item("Bookmarks", msg::OUTDENT_BOOKMARK, same("shift+tab"), |s, _| bookmarks::outdent(s)).when(bookmarks::has_bookmark).layer_(Outline),
        separator("Bookmarks"),
        plain("Bookmarks", msg::EXPAND_ALL, |s, _| crate::outline::set_all(s, true)).when(crate::outline::has_folds).doc(),
        plain("Bookmarks", msg::COLLAPSE_ALL, |s, _| crate::outline::set_all(s, false)).when(crate::outline::has_folds).doc(),
        item("Bookmarks", msg::FILTER_OUTLINE, same("mod+f"), crate::outline::filter_open).when(has_document).layer_(Outline).instead(&["find"]),
        separator("Bookmarks"),
        plain("Bookmarks", msg::GENERATE_OUTLINE, |s, _| bookmarks::generate(s)).tool("outline-generate", &ic::OUTLINE_LIST_CHANGELOG),
        plain("Bookmarks", msg::GENERATE_OUTLINE_FROM_CONTENTS, |s, _| bookmarks::generate_from(s, reader_core::outline::GenerateFrom::Toc)).doc(),
        plain("Bookmarks", msg::GENERATE_OUTLINE_FROM_HEADINGS, |s, _| bookmarks::generate_from(s, reader_core::outline::GenerateFrom::Headings)).doc(),
        plain("Bookmarks", msg::USE_GENERATED_OUTLINE, |s, _| bookmarks::accept(s)).when(|s| bookmarks::preview(s).is_some()).doc(),
        plain("Bookmarks", msg::DISCARD_GENERATED_OUTLINE, |s, _| bookmarks::dismiss(s)).when(|s| bookmarks::preview(s).is_some()).doc(),
        separator("Bookmarks"),
        item("Bookmarks", msg::DELETE_BOOKMARK, same("backspace, delete"), |s, _| bookmarks::delete(s)).when(bookmarks::has_bookmark).layer_(Outline),
        separator("Window"),
        item("Window", msg::SHOW_NEXT_TAB, same("ctrl+tab"), |s, _| step_tab(s, true)).when(more_than_one),
        item("Window", msg::SHOW_PREVIOUS_TAB, same("ctrl+shift+tab"), |s, _| step_tab(s, false)).when(more_than_one),
        // ---- In no menu: the keys that move around and work in a part of the window ----
        // A tab by its place: ⌘1–8 and ⌘9 for the last, as browsers; Alt on Windows, as
        // SumatraPDF, where Ctrl+0 and Ctrl+2 fit the page.
        key(Global, msg::SHOW_LAST_TAB, per("mod+9", "alt+9", "mod+9"), |s, _| show_tab(s, usize::MAX)),
        // The ≡ menu, as a menu bar's key opens it on Windows and Linux (a tap of Alt too:
        // keymap::alt_tap); macOS has the system's menu bar, which Ctrl+F2 reaches.
        key(Global, msg::MAIN_MENU, per("", "f10", "f10"), |s, tx| crate::chrome::open_menu(s, tx, true)).id_("menu").system_(per("ctrl+f2", "", "")),
        // The page view: arrows by a line, Page Up and Down and Space by a screen (Space pans
        // while held, so it pages when let go), Home and End to the ends; ⌘↑ and ⌘↓ on macOS
        // (Safari, Finder).
        key(Document, msg::SCROLL_UP, same("up"), |s, _| {
            s.scroll_by(0.0, -LINE);
        }).when(on_pages),
        key(Document, msg::SCROLL_DOWN, same("down"), |s, _| {
            s.scroll_by(0.0, LINE);
        }).when(on_pages),
        key(Document, msg::SCROLL_LEFT, same("left"), |s, _| {
            s.scroll_by(-LINE, 0.0);
        }).when(on_pages),
        key(Document, msg::SCROLL_RIGHT, same("right"), |s, _| {
            s.scroll_by(LINE, 0.0);
        }).when(on_pages),
        key(Document, msg::PREVIOUS_SCREEN, same("pageup, shift+space"), |s, tx| screen(s, tx, false)),
        key(Document, msg::NEXT_SCREEN, same("pagedown"), |s, tx| screen(s, tx, true)),
        key(Document, msg::NEXT_SCREEN_OR_PAN, same("space"), |s, tx| screen(s, tx, true)).on_release_().id_("next-screen-or-pan"),
        // Off macOS Ctrl+Home and Ctrl+End too (Evince); a page at a time with ⌥↑ and
        // ⌥↓ (Preview), Ctrl+Page Up and Down elsewhere (Evince).
        key(Document, msg::FIRST_PAGE, per("home, mod+up", "home, ctrl+home", "home, ctrl+home"), |s, _| end(s, false)),
        key(Document, msg::LAST_PAGE, per("end, mod+down", "end, ctrl+end", "end, ctrl+end"), |s, _| end(s, true)),
        key(Document, msg::PREVIOUS_PAGE, per("alt+up", "ctrl+pageup", "ctrl+pageup"), |s, _| by_page(s, false)),
        key(Document, msg::NEXT_PAGE, per("alt+down", "ctrl+pagedown", "ctrl+pagedown"), |s, _| by_page(s, true)),
        // The selection's page commands in no menu bar menu (the pages' menus have them).
        key(PagesSelected, msg::PAGES_INTERLEAVE, Keys::NONE, |s, _| crate::edit::interleave::interleave(s, crate::edit::interleave::Order::Interleave)).when(two_selected).listed().id_("interleave"),
        key(PagesSelected, msg::PAGES_INTERLEAVE_REVERSED, Keys::NONE, |s, _| crate::edit::interleave::interleave(s, crate::edit::interleave::Order::BacksReversed)).when(two_selected).listed().id_("interleave-reversed"),
        key(PagesSelected, msg::PAGES_DEINTERLEAVE, Keys::NONE, |s, _| crate::edit::interleave::interleave(s, crate::edit::interleave::Order::Deinterleave)).when(two_selected).listed().id_("deinterleave"),
        key(PagesSelected, msg::RESCAN_SELECTED_PAGES, Keys::NONE, crate::scan::rescan).when(has_document).listed().id_("rescan-pages").needs(Needs::Scanner),
        // The selection's menu from the keyboard, under its last line: the system's menu keys on
        // Windows and Linux (macOS has none for a window's content; the palette has it).
        key(TextSelection, msg::SELECTION_MENU, per("", "shift+f10, contextmenu", "shift+f10, contextmenu"), crate::chrome::selection_menu).when(crate::export::has_selection).listed().menu_key().id_("selection-menu"),
        // Reading mode's selection has its own (reading/copy.rs), under its last line.
        key(Reading, msg::SELECTION_MENU, per("", "shift+f10, contextmenu", "shift+f10, contextmenu"), |s, _| crate::reading::copy::menu_under_selection(s)).when(|s| crate::reading::copy::selected(s).is_some()).listed().menu_key().id_("reading-selection-menu"),
        // The page grid: arrows by a cell (mirrored right to left), Return opens the page.
        // Reading mode's image viewer: the document's pictures in reading order (← and → as they
        // lie, mirrored right to left; Space and Shift+Space onward and back), zoom, save, copy.
        key(ImageViewer, msg::IMAGE_LEFT, same("left"), |s, _| crate::reading::images::left(s)),
        key(ImageViewer, msg::IMAGE_RIGHT, same("right"), |s, _| crate::reading::images::right(s)),
        key(ImageViewer, msg::IMAGE_NEXT, same("space"), |s, _| crate::reading::images::step(s, 1)),
        key(ImageViewer, msg::IMAGE_PREVIOUS, same("shift+space"), |s, _| crate::reading::images::step(s, -1)),
        key(ImageViewer, msg::IMAGE_FIRST, same("home"), |s, _| crate::reading::images::first(s)),
        key(ImageViewer, msg::IMAGE_LAST, same("end"), |s, _| crate::reading::images::last(s)),
        key(ImageViewer, msg::ZOOM_IN, same("mod+plus, mod+equal, plus, equal"), crate::reading::images::zoom_in).id_("image-zoom-in"),
        key(ImageViewer, msg::ZOOM_OUT, same("mod+minus, minus"), crate::reading::images::zoom_out).id_("image-zoom-out"),
        key(ImageViewer, msg::IMAGE_FIT, same("mod+0, 0"), crate::reading::images::fit).id_("image-fit"),
        key(ImageViewer, msg::IMAGE_SAVE, same("mod+s"), crate::reading::images::save).id_("image-save"),
        key(ImageViewer, msg::IMAGE_COPY, same("mod+c"), crate::reading::images::copy).id_("image-copy"),
        // Presenting: the arrows, Space and Return turn the page (Esc leaves; its layer's), P
        // pauses the automatic advance. In no menu, Settings and the HUD's buttons name them.
        key(Presentation, msg::NEXT_SLIDE, same("space, right, down, pagedown, enter"), |s, tx| crate::present::step_event(s, tx, reader_core::PresentationEvent::Next)).id_("present-next"),
        key(Presentation, msg::PREVIOUS_SLIDE, same("left, up, pageup, backspace"), |s, tx| crate::present::step_event(s, tx, reader_core::PresentationEvent::Prev)).id_("present-prev"),
        key(Presentation, msg::FIRST_PAGE, same("home"), |s, tx| crate::present::step_event(s, tx, reader_core::PresentationEvent::First)).id_("present-first"),
        key(Presentation, msg::LAST_PAGE, same("end"), |s, tx| crate::present::step_event(s, tx, reader_core::PresentationEvent::Last)).id_("present-last"),
        key(Presentation, msg::PAUSE_AUTO_ADVANCE, same("p"), |s, tx| crate::present::step_event(s, tx, reader_core::PresentationEvent::TogglePause)).id_("present-toggle-pause"),
        // A video or sound playing, its keys while it has the keyboard (one Tab stop) or nothing
        // does: Space plays or pauses, ← and → seek 5 s, M mutes, F fills the window; Esc is its
        // layer's (`keymap::Layer::escape`). The pointer's controls are on its bar.
        key(Media, msg::MEDIA_PLAY_OR_PAUSE, same("space"), crate::media::play_pause).when(crate::media::active).instead(&["next-screen-or-pan"]).listed().id_("media-play-pause"),
        key(Media, msg::MEDIA_SEEK_BACK, same("left"), crate::media::seek_back).when(crate::media::active).instead(&["scroll-left", "grid-left"]).listed().id_("media-seek-back"),
        key(Media, msg::MEDIA_SEEK_FORWARD, same("right"), crate::media::seek_forward).when(crate::media::active).instead(&["scroll-right", "grid-right"]).listed().id_("media-seek-forward"),
        key(Media, msg::MEDIA_MUTE_OR_UNMUTE, same("m"), crate::media::toggle_mute).when(crate::media::active).listed().id_("media-mute"),
        key(Media, msg::MEDIA_PLAY_FULL_SCREEN, same("f"), crate::media::toggle_full).when(crate::media::has_picture).listed().id_("media-full-screen"),
        key(Media, msg::MEDIA_OPEN_FLOATING, Keys::NONE, crate::media::toggle_floating).when(crate::media::has_picture).listed().id_("media-floating"),
        // A page's 3D model, open (focus in it): turn it, move closer or back, reset its view,
        // fill the window or go back to the page (Esc closes it: `keymap::Layer::escape`).
        key(Scene3D, msg::SCENE3D_RESET, same("r"), |s, _| {
            crate::scene3d::reset(s);
        })
        .id_("scene3d-reset"),
        key(Scene3D, msg::SCENE3D_EXPAND, same("f"), |s, tx| {
            crate::scene3d::toggle_expanded(s);
            tx.focus_when_shown(crate::scene3d::view::VIEW, true);
        })
        .id_("scene3d-expand"),
        key(Scene3D, msg::SCENE3D_ORBIT_LEFT, same("left"), |s, _| crate::scene3d::key_orbit(s, -1.0, 0.0)).id_("scene3d-orbit-left"),
        key(Scene3D, msg::SCENE3D_ORBIT_RIGHT, same("right"), |s, _| crate::scene3d::key_orbit(s, 1.0, 0.0)).id_("scene3d-orbit-right"),
        key(Scene3D, msg::SCENE3D_ORBIT_UP, same("up"), |s, _| crate::scene3d::key_orbit(s, 0.0, -1.0)).id_("scene3d-orbit-up"),
        key(Scene3D, msg::SCENE3D_ORBIT_DOWN, same("down"), |s, _| crate::scene3d::key_orbit(s, 0.0, 1.0)).id_("scene3d-orbit-down"),
        key(Scene3D, msg::SCENE3D_ZOOM_IN, same("plus, equal"), |s, _| crate::scene3d::key_zoom(s, true)).id_("scene3d-zoom-in"),
        key(Scene3D, msg::SCENE3D_ZOOM_OUT, same("minus"), |s, _| crate::scene3d::key_zoom(s, false)).id_("scene3d-zoom-out"),
        key(Grid, msg::PAGE_ABOVE, same("up"), |s, _| crate::arrange::step(s, 0, -1)).instead(&["scroll-up"]).id_("grid-up"),
        key(Grid, msg::PAGE_BELOW, same("down"), |s, _| crate::arrange::step(s, 0, 1)).instead(&["scroll-down"]).id_("grid-down"),
        key(Grid, msg::PAGE_LEFT, same("left"), |s, _| crate::arrange::step(s, -1, 0)).instead(&["scroll-left"]).id_("grid-left"),
        key(Grid, msg::PAGE_RIGHT, same("right"), |s, _| crate::arrange::step(s, 1, 0)).instead(&["scroll-right"]).id_("grid-right"),
        key(Grid, msg::OPEN_THE_PAGE, same("enter"), |s, _| crate::arrange::open_current(s)).id_("grid-open"),
        // The thumbnails with the keyboard on one.
        key(Thumbnails, msg::SELECT_PAGE_BEFORE, same("up"), |s, tx| crate::edit::pages::step(s, tx, false, false)).id_("thumbnail-previous"),
        key(Thumbnails, msg::SELECT_PAGE_AFTER, same("down"), |s, tx| crate::edit::pages::step(s, tx, true, false)).id_("thumbnail-next"),
        key(Thumbnails, msg::ADD_PAGE_BEFORE, same("shift+up"), |s, tx| crate::edit::pages::step(s, tx, false, true)).id_("thumbnail-extend-previous"),
        key(Thumbnails, msg::ADD_PAGE_AFTER, same("shift+down"), |s, tx| crate::edit::pages::step(s, tx, true, true)).id_("thumbnail-extend-next"),
        key(Thumbnails, msg::OPEN_THE_PAGE, same("enter, space"), crate::edit::pages::go_focused).id_("thumbnail-open"),
        key(Thumbnails, msg::SELECT_ALL_PAGES, same("mod+a"), |s, _| crate::edit::pages::select_all(s)).instead(&["select-all"]),
        // The outline with the keyboard on it.
        key(Outline, msg::FOLD_OR_PARENT, same("left"), |s, _| bookmarks::fold(s, false, false)).id_("outline-fold"),
        key(Outline, msg::UNFOLD_OR_CHILD, same("right"), |s, _| bookmarks::fold(s, true, false)).id_("outline-unfold"),
        key(Outline, msg::FOLD_ALL_INSIDE, same("alt+left"), |s, _| bookmarks::fold(s, false, true)).instead(&["back"]).id_("outline-fold-all"),
        key(Outline, msg::UNFOLD_ALL_INSIDE, same("alt+right"), |s, _| bookmarks::fold(s, true, true)).instead(&["forward"]).id_("outline-unfold-all"),
        key(Outline, msg::ADD_ENTRY_ABOVE, same("shift+up"), |s, tx| crate::outline::extend(s, tx, false)).id_("outline-extend-up"),
        key(Outline, msg::ADD_ENTRY_BELOW, same("shift+down"), |s, tx| crate::outline::extend(s, tx, true)).id_("outline-extend-down"),
        // What's picked on the page, and the tools.
        key(TextEdit, msg::SELECTION_MENU, per("", "shift+f10, contextmenu", "shift+f10, contextmenu"), |s, _| crate::edit::markup::typing_menu_from_keys(s)).when(crate::edit::text_box::typing).listed().menu_key().instead(&["selection-menu", "picked-menu"]).id_("text-box-menu"),
        key(Picked, msg::SELECTION_MENU, per("", "shift+f10, contextmenu", "shift+f10, contextmenu"), |s, _| crate::edit::markup::menu_from_keys(s)).listed().menu_key().instead(&["selection-menu"]).id_("picked-menu"),
        key(Picked, msg::IMAGE_COPY, same("mod+c"), crate::edit::picture::copy).when(crate::edit::picture::picked_image).instead(&["copy"]).id_("copy-picked-image"),
        key(Picked, msg::DELETE_SELECTED, same("backspace, delete"), |s, _| crate::edit::markup::delete_selected(s)).instead(&["delete-pages", "remove-last-mark"]).id_("delete-selected"),
        key(Picked, msg::MARKUP_EDIT_TEXT, same("enter"), |s, _| crate::edit::markup::edit_picked(s)).when(crate::edit::markup::picked_text_box).instead(&["grid-open", "apply-crop", "place-text-box", "choose", "scan-next-page", "stamp-place-middle"]).id_("edit-text-box"),
        // A point at a time, ten with Shift.
        key(Picked, msg::MARKUP_MOVE_LEFT, same("left"), |s, _| crate::edit::markup::nudge(s, [-1.0, 0.0])).when(crate::edit::markup::nudgeable).instead(&["scroll-left", "grid-left"]).id_("move-picked-left"),
        key(Picked, msg::MARKUP_MOVE_RIGHT, same("right"), |s, _| crate::edit::markup::nudge(s, [1.0, 0.0])).when(crate::edit::markup::nudgeable).instead(&["scroll-right", "grid-right"]).id_("move-picked-right"),
        key(Picked, msg::MARKUP_MOVE_UP, same("up"), |s, _| crate::edit::markup::nudge(s, [0.0, -1.0])).when(crate::edit::markup::nudgeable).instead(&["scroll-up", "grid-up", "choose-previous"]).id_("move-picked-up"),
        key(Picked, msg::MARKUP_MOVE_DOWN, same("down"), |s, _| crate::edit::markup::nudge(s, [0.0, 1.0])).when(crate::edit::markup::nudgeable).instead(&["scroll-down", "grid-down", "choose-next"]).id_("move-picked-down"),
        key(Picked, msg::MARKUP_MOVE_LEFT, same("shift+left"), |s, _| crate::edit::markup::nudge(s, [-10.0, 0.0])).when(crate::edit::markup::nudgeable).id_("move-picked-left-far"),
        key(Picked, msg::MARKUP_MOVE_RIGHT, same("shift+right"), |s, _| crate::edit::markup::nudge(s, [10.0, 0.0])).when(crate::edit::markup::nudgeable).id_("move-picked-right-far"),
        key(Picked, msg::MARKUP_MOVE_UP, same("shift+up"), |s, _| crate::edit::markup::nudge(s, [0.0, -10.0])).when(crate::edit::markup::nudgeable).id_("move-picked-up-far"),
        key(Picked, msg::MARKUP_MOVE_DOWN, same("shift+down"), |s, _| crate::edit::markup::nudge(s, [0.0, 10.0])).when(crate::edit::markup::nudgeable).id_("move-picked-down-far"),
        key(Markup, msg::ADD_TEXT_BOX, same("enter"), |s, _| crate::edit::markup::place_in_view(s)).when(crate::edit::markup::boxing).instead(&["grid-open", "choose", "scan-next-page"]).id_("place-text-box"),
        // A picked text box copied, to paste into this document or another (Edit ▸ Paste,
        // edit/text_box.rs); a focused field keeps ⌘C.
        key(Picked, msg::COPY, same("mod+c"), crate::edit::text_box::copy).when(crate::edit::text_box::copies).instead(&["copy"]).id_("copy-text-box"),
        // A stamp (or signature) picked: Option or Alt with the arrows resizes it, R turns one placed
        // here; one waiting to be placed goes in the middle with Return.
        key(Picked, msg::PICKED_GROW, same("alt+right, alt+up"), |s, _| crate::edit::stamping::grow(s, 1.05)).when(crate::edit::stamping::picked_movable).instead(&["forward", "previous-page", "outline-unfold-all"]).id_("picked-grow"),
        key(Picked, msg::PICKED_SHRINK, same("alt+left, alt+down"), |s, _| crate::edit::stamping::grow(s, 1.0 / 1.05)).when(crate::edit::stamping::picked_movable).instead(&["back", "next-page", "outline-fold-all"]).id_("picked-shrink"),
        key(Picked, msg::STAMPS_TURN_RIGHT, same("r"), |s, _| crate::edit::stamping::turn_by(s, 15.0)).when(crate::edit::stamping::picked_stamp).id_("stamp-turn"),
        key(Picked, msg::STAMPS_TURN_LEFT, same("shift+r"), |s, _| crate::edit::stamping::turn_by(s, -15.0)).when(crate::edit::stamping::picked_stamp).id_("stamp-turn-back"),
        key(Sign, msg::STAMPS_PLACE_MIDDLE, same("enter"), |s, _| crate::edit::sign::place_middle(s)).instead(&["grid-open"]).id_("stamp-place-middle"),
        key(Markup, msg::REMOVE_LAST_MARK, same("backspace, delete"), |s, _| {
            crate::edit::redact::remove_last(s);
        })
        .when(crate::edit::markup::redacting)
        .instead(&["delete-pages"])
        .id_("remove-last-mark"),
        key(Crop, msg::CROP_BUTTON, same("enter"), |s, _| crate::edit::crop::apply(s)).instead(&["grid-open"]).id_("apply-crop"),
        key(Snapshot, msg::SNAPSHOT_COPY, same("enter"), crate::snapshot::copy).instead(&["grid-open"]).id_("snapshot-copy"),
        key(SplitChooser, msg::PREVIOUS_CHOICE, same("up"), |s, _| crate::split::chooser_step(s, false)).instead(&["scroll-up", "grid-up"]).id_("choose-previous"),
        key(SplitChooser, msg::NEXT_CHOICE, same("down"), |s, _| crate::split::chooser_step(s, true)).instead(&["scroll-down", "grid-down"]).id_("choose-next"),
        key(SplitChooser, msg::CHOOSE, same("enter"), |s, _| crate::split::chooser_pick(s)).instead(&["grid-open"]).id_("choose"),
        key(Scan, msg::SCAN_NEXT_PAGE, same("enter"), |s, _| crate::scan::next_page(s)).when(crate::scan::can_next_page).instead(&["grid-open"]).needs(Needs::Scanner),
        // macOS's "stop" over Stop agents while scanning; elsewhere Esc stops.
        key(Scan, msg::STOP_SCANNING, per("mod+period", "", ""), |s, _| crate::scan::stop(s)).when(crate::scan::scanning).instead(&["stop-the-agent"]).id_("stop-scanning").listed().needs(Needs::Scanner),
        // Fields that belong to something.
        key(Find, msg::NEXT_MATCH, same("enter"), |s, _| s.next_hit(true)).id_("find-bar-next"),
        key(Find, msg::PREVIOUS_MATCH, same("shift+enter"), |s, _| s.next_hit(false)).id_("find-bar-previous"),
        key(GoTo, msg::OPEN_THE_PAGE, same("enter"), |s, _| goto_typed(s)).id_("go-to-typed-page"),
        key(OutlineFilter, msg::FIRST_MATCH, same("enter"), |s, _| crate::outline::filter_jump(s)).id_("outline-filter-jump"),
        key(TextEdit, msg::FINISH_EDITING, same("mod+enter"), |s, tx| {
            crate::edit::text_edit::commit(s);
            tx.blur();
        })
        // Return inserts a new line; Cmd/Ctrl+Return (or clicking elsewhere) finishes editing.
        .when(|s| s.edit.te.open.is_some()),
        // Tab and ⇧Tab while a field is being filled (elsewhere Tab moves through the window's
        // controls); from the palette, a document's fields to fill. Their ids from before "form"
        // was in their names, which the settings file's shortcuts go by.
        key(FormField, msg::NEXT_FIELD, same("tab"), |s, tx| crate::edit::forms::step(s, true, tx)).when(crate::edit::forms::has_fillable).listed().id_("next-field"),
        key(FormField, msg::PREVIOUS_FIELD, same("shift+tab"), |s, tx| crate::edit::forms::step(s, false, tx)).when(crate::edit::forms::has_fillable).listed().id_("previous-field"),
        key(FormField, msg::PRESS_FIELD, same("enter, space"), |s, _| crate::edit::forms::act(s))
            .when(crate::edit::forms::on_widget)
            .instead(&["next-screen-or-pan", "grid-open", "apply-crop", "choose", "scan-next-page", "edit-text-box", "place-text-box", "stamp-place-middle"])
            .id_("press-field"),
        // The palette, Settings, the toolbar being customised and the dialogs.
        key(Palette, msg::PREVIOUS_COMMAND, same("up"), |s, tx| crate::palette::step(s, tx, false)).id_("palette-previous"),
        key(Palette, msg::NEXT_COMMAND, same("down"), |s, tx| crate::palette::step(s, tx, true)).id_("palette-next"),
        key(Palette, msg::RUN_COMMAND, same("enter"), crate::palette::run_current).id_("palette-run"),
        key(ShortcutList, msg::SWAP_SHORTCUTS, same("enter"), |s, _| crate::settings::swap(s)).when(crate::settings::swap_offered),
        key(ShortcutList, msg::PREVIOUS_SHORTCUT, same("up"), |s, tx| crate::settings::step_shortcut(s, tx, false)),
        key(ShortcutList, msg::NEXT_SHORTCUT, same("down"), |s, tx| crate::settings::step_shortcut(s, tx, true)),
        key(Settings, msg::PREVIOUS_SETTINGS_PAGE, same("up"), |s, tx| crate::settings::step(s, tx, false)).id_("settings-previous-page"),
        key(Settings, msg::NEXT_SETTINGS_PAGE, same("down"), |s, tx| crate::settings::step(s, tx, true)).id_("settings-next-page"),
        key(Customize, msg::REMOVE_TOOL, same("backspace, delete"), crate::tools::remove_focused),
        key(Customize, msg::MOVE_TOOL_LEFT, same("alt+left"), |s, tx| crate::tools::move_focused(s, tx, false)).instead(&["back", "picked-shrink"]),
        key(Customize, msg::MOVE_TOOL_RIGHT, same("alt+right"), |s, tx| crate::tools::move_focused(s, tx, true)).instead(&["forward", "picked-grow"]),
        key(Dialog, msg::CLOSE_ABOUT, same("mod+w"), |s, _| crate::about::close(s)).when(|s| s.about.open).id_("close-about"),
        key(Dialog, msg::CLOSE, same("mod+w"), |s, _| crate::whats_new::close(s)).when(|s| s.whats_new.open).id_("close-whats-new"),
        key(Dialog, msg::CLOSE, same("mod+w"), |s, _| crate::signatures::close(s)).when(crate::signatures::active).id_("close-signatures"),
    ];
    // Tabs 1–8 by place, after the last (Show last tab is ⌘9).
    for n in 1..=8u8 {
        let keys = [("mod+1", "alt+1"), ("mod+2", "alt+2"), ("mod+3", "alt+3"), ("mod+4", "alt+4"), ("mod+5", "alt+5"), ("mod+6", "alt+6"), ("mod+7", "alt+7"), ("mod+8", "alt+8")][usize::from(n - 1)];
        list.push(Command { title: Title::Tab(n), ..key(Global, Msg::EMPTY, per(keys.0, keys.1, keys.0), SHOW_N[usize::from(n - 1)]) });
    }
    // The theme colours, Auto first, from the palette (and keys of one's own, in Settings).
    for (n, set) in (0u8..).zip(SET_COLOUR) {
        list.push(Command { title: Title::Colour(n), ..key(Global, Msg::EMPTY, Keys::NONE, set).listed() });
    }
    list
}

/// Theme colour n's actions, Auto first (a command's action is a plain function).
const SET_COLOUR: [fn(&mut App, &mut Tx); 1 + crate::theme_color::ALL.len()] = [
    |_, tx| crate::theme_color::set(0, tx),
    |_, tx| crate::theme_color::set(1, tx),
    |_, tx| crate::theme_color::set(2, tx),
    |_, tx| crate::theme_color::set(3, tx),
    |_, tx| crate::theme_color::set(4, tx),
    |_, tx| crate::theme_color::set(5, tx),
    |_, tx| crate::theme_color::set(6, tx),
    |_, tx| crate::theme_color::set(7, tx),
    |_, tx| crate::theme_color::set(8, tx),
    |_, tx| crate::theme_color::set(9, tx),
];

/// Show tab n's actions (a command's action is a plain function).
const SHOW_N: [fn(&mut App, &mut Tx); 8] = [|s, _| show_tab(s, 0), |s, _| show_tab(s, 1), |s, _| show_tab(s, 2), |s, _| show_tab(s, 3), |s, _| show_tab(s, 4), |s, _| show_tab(s, 5), |s, _| show_tab(s, 6), |s, _| show_tab(s, 7)];

#[cfg(test)]
mod tests {
    use super::*;

    /// A build that leaves commands out (the browser's) shows no empty group in a menu: a
    /// separator that ends its menu or follows another goes; commands in no menu don't count.
    #[test]
    fn left_out_commands_leave_no_stray_separators() {
        let nothing = |_: &mut App, _: &mut Tx| {};
        let list = vec![
            separator("Edit"),
            plain("File", msg::OPEN, nothing),
            separator("File"),
            plain("", msg::CLOSE_TAB, nothing),
            separator("File"),
            plain("Edit", msg::SAVE_AS, nothing),
            plain("File", msg::SAVE, nothing),
            separator("File"),
            separator("File"),
            separator("Edit"),
        ];
        let kept: Vec<(&str, bool)> = tidy(list).iter().map(|c| (c.menu, c.action.is_some())).collect();
        assert_eq!(kept, [("File", true), ("File", false), ("", true), ("Edit", true), ("File", true)]);
        assert_eq!(built("rescan-pages"), cfg!(feature = "scanner"));
    }

    /// Replace… is the find bar's own and needs nothing a build may leave out: it went from the
    /// browser's with the agents, whose document tools it ran on, though nothing of it is theirs.
    #[test]
    fn replace_is_in_a_build_without_agents() {
        assert!(by_id("replace").is_some_and(|c| c.needs.is_none()));
    }

    /// The palette found nothing for "field" or "form": Next and Previous form field were keys
    /// only. They're listed now, Tab and ⇧Tab still the form field's alone.
    #[test]
    fn form_field_steps_are_in_the_palette() {
        for (id, keys) in [("next-field", "tab"), ("previous-field", "shift+tab")] {
            let c = by_id(id).unwrap();
            assert!(c.in_palette() && matches!(c.title, Title::Msg(m) if m.english().contains("form field")), "{id}");
            assert_eq!((c.layer(), c.default_keys()), (Layer::FormField, same(keys)));
        }
    }

    /// Redo hears both chords word processors give it off macOS; macOS keeps ⇧⌘Z.
    #[test]
    fn redo_hears_both_of_its_chords_off_macos() {
        let redo = by_id("redo").expect("the redo command");
        let keys = |p| -> Vec<String> { crate::keymap::defaults(redo, p).iter().map(|c| c.to_string()).collect() };
        for p in [rune::KeyPlatform::Windows, rune::KeyPlatform::Linux] {
            let keys = keys(p);
            assert!(keys.iter().any(|k| k == "ctrl+y"), "{p:?}: {keys:?}");
            assert!(keys.iter().any(|k| k == "ctrl+shift+z"), "{p:?}: {keys:?}");
        }
        let mac = keys(rune::KeyPlatform::Mac);
        assert_eq!(mac, ["mod+shift+z"]);
    }
}
