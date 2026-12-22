//! App state and the commands the UI and keys call. PDF work goes through reader-core; this
//! only moves documents between threads and the view.

use crate::brand;
use crate::layout::{GAP, Layout};
use crate::session::{self, SavedTab, Session};
use crate::tab::{Fit, OutlineRow, SearchMsg, Tab};
use crate::tiles::{self, Shown};
use reader_core::tabs::{TabGroup, TabLayout};
use reader_core::{CancelToken, Document, FindEvent, FindRequest, OutlineItem, PageRenderer, PageTheme, Query, SearchOptions, Selection, TextPos, TileKey};
use rune::dirs::AppDirs;
use rune::{TextEdit, Tx, Waker};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use rune::time::Instant;
use std::time::Duration;

/// Bytes of rendered pixels the core keeps (previews and tiles together). Less on Windows, where
/// most machines' GPU is integrated and draws from the same RAM.
pub const RENDER_BUDGET: usize = if cfg!(windows) { 96 << 20 } else { 256 << 20 };
/// Bytes of display lists (pages interpreted once per zoom), across all open documents. Less on
/// Windows, as `RENDER_BUDGET`.
pub const DISPLAY_LIST_BUDGET: usize = if cfg!(windows) { 96 << 20 } else { 256 << 20 };

/// Maximum queued pages waiting on the background text-prefetch worker.
#[cfg(feature = "threads")]
const PREFETCH_LIMIT: usize = 16;

#[cfg(feature = "threads")]
struct PrefetchState {
    queue: std::collections::VecDeque<(Document, usize)>,
    closed: bool,
}

/// Bounded, cancellable background text-prefetch queue: drops stale entries past `PREFETCH_LIMIT`
/// and purges queued pages for closed or replaced documents immediately on `forget`.
pub struct Prefetch {
    #[cfg(feature = "threads")]
    shared: Arc<(std::sync::Mutex<PrefetchState>, std::sync::Condvar)>,
}

impl Prefetch {
    fn start() -> Self {
        #[cfg(not(feature = "threads"))]
        {
            Self {}
        }
        #[cfg(feature = "threads")]
        {
            let shared = Arc::new((
                std::sync::Mutex::new(PrefetchState { queue: std::collections::VecDeque::new(), closed: false }),
                std::sync::Condvar::new(),
            ));
            let worker = shared.clone();
            crate::background::spawn("text-prefetch", move || {
                reader_core::memtag::set(reader_core::memtag::Tag::Text);
                let (lock, cv) = &*worker;
                loop {
                    let job = {
                        let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
                        if st.queue.is_empty() && !st.closed {
                            let (guard, timeout) = cv.wait_timeout(st, Duration::from_secs(1)).unwrap_or_else(|e| e.into_inner());
                            st = guard;
                            if timeout.timed_out() && st.queue.is_empty() && !st.closed {
                                drop(st);
                                // Idle a second: let go of closed documents' render caches.
                                reader_core::trim_thread_caches();
                                continue;
                            }
                        }
                        if let Some(job) = st.queue.pop_front() {
                            Some(job)
                        } else if st.closed {
                            None
                        } else {
                            continue;
                        }
                    };
                    match job {
                        Some((doc, page)) => {
                            let _ = doc.text_page(page);
                        }
                        None => break,
                    }
                }
            })
            .expect("spawn text prefetch");
            Self { shared }
        }
    }

    pub fn send(&self, job: (Document, usize)) -> bool {
        #[cfg(not(feature = "threads"))]
        {
            let _ = job;
            true
        }
        #[cfg(feature = "threads")]
        {
            let (lock, cv) = &*self.shared;
            let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
            if st.closed {
                return false;
            }
            if st.queue.len() >= PREFETCH_LIMIT {
                st.queue.pop_front();
            }
            st.queue.push_back(job);
            cv.notify_one();
            true
        }
    }

    /// Drop any queued prefetch jobs for `doc_id` so closed documents aren't held or parsed.
    pub fn forget(&self, doc_id: u64) {
        #[cfg(not(feature = "threads"))]
        {
            let _ = doc_id;
        }
        #[cfg(feature = "threads")]
        {
            let (lock, _) = &*self.shared;
            let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
            st.queue.retain(|(d, _)| d.id() != doc_id);
        }
    }
}

impl Drop for Prefetch {
    fn drop(&mut self) {
        #[cfg(feature = "threads")]
        {
            let (lock, cv) = &*self.shared;
            let mut st = lock.lock().unwrap_or_else(|e| e.into_inner());
            st.closed = true;
            st.queue.clear();
            cv.notify_all();
        }
    }
}

/// What the open worker reports: the document as soon as it parses, its outline after.
pub enum Opened {
    Doc {
        tab: u64,
        result: Result<Document, String>,
        ms: f32,
        #[cfg(feature = "fs")]
        stamp: Option<crate::files::watch::Stamp>,
    },
    Outline { tab: u64, rows: Vec<OutlineRow> },
    /// Every page's size, for a document opened with provisional ones.
    Sizes { tab: u64, doc: u64, sizes: Vec<reader_core::Size> },
    /// The document's form fields, and whether it has scripts (its form's, pages' or catalog's).
    Form { tab: u64, source: u64, fields: Vec<reader_ops::edit::forms::FormField>, scripts: bool, signed: bool },
}

pub struct App {
    pub tabs: Vec<Tab>,
    pub active: usize,
    /// The tab strip's layout and groups, kept with the session.
    pub tab_layout: TabLayout,
    pub tab_groups: Vec<TabGroup>,
    pub next_id: u64,
    pub renderer: Arc<PageRenderer>,
    pub landed: Arc<AtomicBool>,
    pub tiles: HashMap<TileKey, Shown>,
    /// Exact replacement pixels waiting for the rest of their edited page.
    pub staged: HashMap<TileKey, Shown>,
    /// The viewer's size in points, and the display's pixels per point.
    pub viewport: [f32; 2],
    pub scale: f32,
    pub waker: Option<Waker>,
    #[cfg(feature = "fs")]
    pub(crate) watcher: crate::files::watch::Watcher,
    pub opened_tx: Sender<Opened>,
    pub opened_rx: Receiver<Opened>,
    pub prefetch: Prefetch,
    pub prefetched: HashSet<(u64, usize)>,
    pub copy_rx: Option<Receiver<String>>,
    /// File ▸ Export's sheet and its options.
    pub export: crate::export::State,
    pub image_export: crate::image_export::State,
    pub snapshot: crate::snapshot::State,
    pub sidebar: bool,
    pub search_open: bool,
    pub search_edit: TextEdit,
    pub goto_open: bool,
    pub goto_edit: TextEdit,
    /// The name typed in Save as (Drive)…, while it asks (the browser's Google Drive, src/drive).
    pub drive_name: Option<TextEdit>,
    pub session_dirty: Option<Instant>,
    pub dirs: Option<AppDirs>,
    pub trace: bool,
    pub headless: bool,
    /// Reduce Motion as the last view saw it (`Cx::is_reduced_motion`): a mouse wheel's notches
    /// land at once rather than glide.
    pub reduced_motion: std::cell::Cell<bool>,
    pub ocr: crate::ocr::Ocr,
    pub title: String,
    /// Headless frame benchmarks: don't wait for renders (`READER_BENCH`).
    pub bench: bool,
    /// A headless `--settle` run: Rune waits for the renders (`settled`), so nothing blocks for them.
    pub settle: bool,
    pub polled: bool,
    /// The (document, scale) whose on-screen tiles were last all shown, and the (document,
    /// scale) the view waits on with when it started: traced as "view sharp".
    pub sharp: Option<(u64, u32)>,
    pub sharp_since: Option<((u64, u32), Instant)>,
    /// The page a search jump went to, when, and whether it has shown yet (traced: "hit page").
    pub jump: Option<(usize, Instant, bool)>,
    /// GPU page scenes, when the GPU renderer is on (`gpu.rs`).
    pub gpu: Option<crate::gpu::Scenes>,
    /// Tabs whose documents open after the first page is on screen.
    pub deferred: Vec<(u64, PathBuf)>,
    /// Deferred work (other tabs, text, OCR) has been let go.
    pub released: bool,
    /// A tab being dragged in the tab strip.
    pub tab_drag: rune_kit::shell::TabDragState,
    /// The vertical tab rail's own state (`rail.rs`).
    pub rail: crate::rail::State,
    /// The active tab changed: scroll the tab strip to show it (on the next poll, which has a `Tx`).
    pub reveal_tab: bool,
    /// Files closed most recently, newest first: the empty window offers them.
    pub recent: Vec<PathBuf>,
    /// Their page counts and first pages, as the start screen shows them.
    pub recents: crate::recents::Recents,
    /// The start screen's own state.
    pub start: crate::start::Start,
    /// The toolbar's own list of tool ids (`tools.rs`; unset: the default), whether its tools drop
    /// their words, and whether its icons draw at the larger high-resolution size.
    pub tool_ids: Option<Vec<String>>,
    pub hide_labels: bool,
    pub large_icons: bool,
    /// Outline folding the reader changed, per document (`outline::remember`).
    pub folds: Vec<session::Folds>,
    /// Documents left in reading mode, newest first (`reading::remember`): they reopen in it.
    pub reading_docs: Vec<PathBuf>,
    /// The toolbar's group being customised, or its ▾ or ⋯ menu open (`tools::Custom`).
    pub custom: crate::tools::Custom,
    /// The command palette (`palette.rs`).
    pub palette: crate::palette::Palette,
    /// Reading mode's image viewer.
    pub viewer: crate::reading::images::Viewer,
    /// A PDF is being dragged over the window.
    pub drop_hover: bool,
    /// The keyboard put focus on the pages (F6, Tab): the frame draws the focus ring over them.
    pub document_focused: bool,
    /// A pop-up menu for the app to draw (Linux, where Rune has no native ones).
    pub popup: Option<rune::PopupMenuRequest>,
    /// The app's own pop-up menu, while one is open (`own_menu`).
    pub own_menu: Option<crate::own_menu::Open>,
    /// The last command came from a shortcut (cleared by any press): what it opened closes at
    /// once (`chrome::overlay`).
    pub keyed: bool,
    /// Space is held: Some, and true once a drag used it to pan (its release then doesn't page).
    pub space: Option<bool>,
    /// A command waiting for its key to be let go (Space, `keymap::dispatch`), and the key.
    pub held: Option<(&'static crate::commands::Command, rune::Key)>,
    /// A hand pan (Space or the middle button) in progress: where the pointer was last.
    pub panning: Option<[f32; 2]>,
    /// Two panes (split.rs), and the canvas they share: its size (`viewport` is the focused
    /// pane's) and where it is in the window.
    pub split: Option<crate::split::Split>,
    /// A comparison of the split's two documents (compare.rs).
    pub compare: Option<crate::compare::Compare>,
    pub canvas: [f32; 2],
    pub canvas_at: [f32; 2],
    /// A tab dragged off the strip over the canvas's left (0) or right (1) third, and the tab
    /// active before the last one (a press on a tab selects it, so a dragged tab is active).
    pub split_drop: Option<usize>,
    pub prev_tab: Option<u64>,
    /// Whether the last split of two documents was left synced: the next one starts so.
    pub sync_two: bool,
    /// A change the other pane takes too is being made there (`split::also`).
    pub following: bool,
    /// Input to the other pane is running as if it were focused (`split::with_other`), and
    /// whether it changed what the session keeps.
    pub in_other: Option<bool>,
    /// The window's place as the session keeps it (`App::placed`).
    pub window: Option<session::SavedWindow>,
    /// The view last used, kept for documents opened for the first time (`session::LastView`).
    pub last_view: Option<session::LastView>,
    /// Boxed: at 17 KB it was most of `App`, which a debug build copies by value through Rune's
    /// window setup, overflowing Windows' 1 MB main thread at launch.
    pub edit: Box<crate::edit::Edit>,
    pub settings: crate::settings::Settings,
    /// Document scripts: the setting, and their requests waiting for the window (src/js.rs).
    pub js: crate::js::Js,
    pub plugins: crate::plugins::State,
    /// The offer to be the default PDF reader: its pacing.
    #[cfg(feature = "fs")]
    pub default_app: crate::default_app::Offer,
    /// Agents working in the window (src/agents).
    pub agents: crate::agents::Agents,
    /// The sounds' switches and when the next one is due (src/sounds.rs).
    #[cfg(feature = "agents")]
    pub sounds: crate::sounds::Sounds,
    /// The offers' one queue.
    #[cfg(feature = "fs")]
    pub offers: crate::offers::Offers,
    pub about: crate::about::About,
    pub(crate) signatures: Box<crate::signatures::Viewer>,
    pub whats_new: crate::releases::WhatsNew,
    /// The updater's toast and Restart to update (src/updater).
    pub updates: crate::updater::view::Updates,
    #[cfg(feature = "scanner")]
    pub scan: crate::scan::Scan,
    /// Journals of unsaved edits, and those a session that didn't end left (`recovery.rs`).
    pub recovery: crate::recovery::Recovery,
    #[cfg(feature = "printing")]
    pub print: crate::print::Printing,
    /// The toolbar's Page Layout popover is open.
    pub layout_open: bool,
    /// Reading mode's type (its size, face and theme), read from the prefs the first time it opens.
    pub style: Option<crate::reading::Style>,
    /// Reading mode's Aa popover is open.
    pub aa_open: bool,
    /// The modifiers down at the last change, whether Alt went down alone and nothing has come
    /// since, whether it came up so (the ≡ menu on the next frame), and whether the window has
    /// the keys, as `App::on_focus` last said (`keymap::alt_tap`).
    pub last_mods: rune::Mods,
    pub alt_tap: bool,
    pub alt_menu: bool,
    pub window_focused: bool,
    /// The renderer's byte budget now: `RENDER_BUDGET`, or in the grid what it shows (`tiles::sync`).
    pub render_budget: usize,
    /// The document and zoom (quantized scale) the view was last sharp at, once the renderer let
    /// go of its other zooms' tiles.
    pub sharp_scale: Option<(u64, u32)>,
    /// The document and zoom the view's tiles are planned at, and since when (`tiles::sync` holds a
    /// page's new tiles back up to 150 ms of it).
    pub zoom_since: Option<(u64, u32, Instant)>,
    /// The documents' videos and sounds: the playback machine's executor and its controls.
    pub media: crate::media::Media,
    /// Presenting the active tab's document (src/present.rs): the session, its cached pages and
    /// the machine's timing.
    pub present: crate::present::PresentState,
    /// A link to another document waiting for its question (outside the folder) or its file
    /// (a sandboxed name): src/nav.rs.
    pub pending_gotor: Option<crate::nav::PendingGoToR>,
    /// The destination to apply to the file the sandboxed GoToR file picker opens next.
    pub pending_gotor_pick_dest: Option<reader_core::gotor::RemoteDest>,
    /// The last remote link that couldn't be followed, in words, for the error pill, and for a
    /// file that isn't where the link says, the picker its fix opens.
    pub gotor_notice: Option<(String, Option<crate::nav::PendingGoToR>)>,
    /// SyncTeX Settings editor fields and inverse-search notice state.
    pub synctex: crate::synctex::State,
}

/// How many recent files the empty window lists.
const RECENT: usize = 5;

pub fn process_ms() -> f64 {
    crate::launch::age_ms()
}

pub(crate) fn outline_rows(items: &[OutlineItem]) -> Vec<OutlineRow> {
    let mut flat = Vec::new();
    OutlineItem::walk(items, &mut flat, 0);
    flat.into_iter().map(|(depth, i)| OutlineRow { depth, title: i.title.clone(), page: i.page, top: i.top, open: i.open, action: i.action.clone() }).collect()
}

/// The app's folders (state, data, cache, logs).
pub fn app_dirs() -> Option<AppDirs> {
    AppDirs::new(brand::BUNDLE_ID)
}

/// The window came back: the settings file again if it changed on disk, and what it sets in use
/// at once (the language, reading style, toolbar, agents and shortcuts).
pub fn reload_config(s: &mut App) {
    let before = agents_prefs();
    if crate::config::reload() {
        apply_config(s, before);
    }
}

/// Whether OpenCode is connected and the local server on, as the settings file says.
pub fn agents_prefs() -> [bool; 2] {
    [crate::agents::PREF_OPENCODE, crate::agents::PREF_LOCAL].map(crate::agents::pref)
}

/// The settings file read again (changed on disk, or imported): what it sets in use at once.
/// `agents`: `agents_prefs` before, to start or stop only what changed.
pub fn apply_config(s: &mut App, agents: [bool; 2]) {
    crate::i18n::reread();
    crate::theme_color::reread();
    s.apply_page_theme_default();
    crate::reading::reread(s);
    crate::js::reread(s);
    crate::media::reread(s);
    crate::scene3d::reread(s);
    crate::recents::reread(s);
    crate::tools::load(s);
    crate::keymap::reread();
    crate::synctex::reread(s);
    let [opencode, local] = agents_prefs();
    if opencode != agents[0] {
        crate::agents::set_opencode(opencode);
    }
    if local != agents[1] {
        crate::agents::set_local(local);
    }
}

pub fn init() -> App {
    init_with(rune::is_headless())
}

/// A headless app: no window's session or arguments are read, and work that waits for a shown
/// page doesn't. Set before anything reads it, so the open path is headless from the first tab.
pub fn init_headless() -> App {
    init_with(true)
}

/// The app, told whether this process runs headless. The flag must be known before the session
/// is restored and before a tab's open starts (start_open opens on this thread when headless).
pub fn init_with(headless: bool) -> App {
    crate::launch::mark("app.init");
    let boot = crate::boot::get();
    let (opened_tx, opened_rx) = match boot.and_then(|b| b.rx.lock().unwrap().take().map(|rx| (b.tx.clone(), rx))) {
        Some(c) => c,
        None => channel(),
    };
    let prefetch = Prefetch::start();
    reader_core::set_display_list_budget(DISPLAY_LIST_BUDGET);
    // Text edits look for characters in the document's other subsets of a font: what was found
    // is kept with the OCR cache, by file.
    reader_ops::edit::text::set_font_cache_dir(app_dirs().map(|d| d.cache().join("fonts")));
    let mut app = App {
        tabs: Vec::new(),
        active: 0,
        tab_layout: TabLayout::default(),
        tab_groups: Vec::new(),
        next_id: 1,
        renderer: boot.map(|b| b.renderer.clone()).unwrap_or_else(|| Arc::new(crate::background::page_renderer(RENDER_BUDGET))),
        landed: Arc::new(AtomicBool::new(false)),
        tiles: HashMap::new(),
        staged: HashMap::new(),
        viewport: [0.0, 0.0],
        scale: 2.0,
        waker: None,
        #[cfg(feature = "fs")]
        watcher: Default::default(),
        opened_tx,
        opened_rx,
        prefetch,
        prefetched: HashSet::new(),
        copy_rx: None,
        agents: Default::default(),
        #[cfg(feature = "agents")]
        sounds: Default::default(),
        #[cfg(feature = "fs")]
        offers: Default::default(),
        updates: Default::default(),
        export: crate::export::State::default(),
        image_export: crate::image_export::State::default(),
        snapshot: crate::snapshot::State::default(),
        sidebar: false,
        search_open: false,
        search_edit: TextEdit::new(""),
        goto_open: false,
        goto_edit: TextEdit::new(""),
        drive_name: None,
        session_dirty: None,
        dirs: app_dirs(),
        trace: std::env::var_os(brand::env_var("TRACE")).is_some(),
        headless,
        reduced_motion: Default::default(),
        ocr: Default::default(),
        title: brand::NAME.to_string(),
        bench: std::env::var_os(brand::env_var("BENCH")).is_some(),
        settle: headless && std::env::args_os().any(|a| a == "--settle"),
        polled: false,
        sharp: None,
        sharp_since: None,
        jump: None,
        deferred: Vec::new(),
        released: false,
        tab_drag: Default::default(),
        rail: Default::default(),
        reveal_tab: true,
        edit: Default::default(),
        settings: Default::default(),
        js: Default::default(),
        plugins: Default::default(),
        #[cfg(feature = "fs")]
        default_app: Default::default(),
        about: Default::default(),
        signatures: Default::default(),
        whats_new: Default::default(),
        #[cfg(feature = "scanner")]
        scan: Default::default(),
        recovery: Default::default(),
        #[cfg(feature = "printing")]
        print: Default::default(),
        layout_open: false,
        style: None,
        aa_open: false,
        last_mods: rune::Mods::default(),
        alt_tap: false,
        alt_menu: false,
        window_focused: true,
        render_budget: RENDER_BUDGET,
        sharp_scale: None,
        zoom_since: None,
        media: Default::default(),
        present: Default::default(),
        pending_gotor: None,
        pending_gotor_pick_dest: None,
        gotor_notice: None,
        synctex: Default::default(),
        gpu: crate::gpu::Scenes::new(std::env::var_os(brand::env_var("TRACE")).is_some()),
        recent: Vec::new(),
        recents: Default::default(),
        start: Default::default(),
        tool_ids: None,
        hide_labels: false,
        large_icons: false,
        folds: Vec::new(),
        reading_docs: Vec::new(),
        custom: Default::default(),
        palette: Default::default(),
        viewer: Default::default(),
        drop_hover: false,
        document_focused: false,
        popup: None,
        own_menu: None,
        keyed: false,
        space: None,
        held: None,
        panning: None,
        split: None,
        compare: None,
        canvas: [0.0, 0.0],
        canvas_at: [0.0, 0.0],
        split_drop: None,
        prev_tab: None,
        sync_two: false,
        following: false,
        in_other: None,
        window: None,
        last_view: None,
    };
    mark(&app, "init");
    crate::launch::mark("app.state");
    crate::tools::load(&mut app);
    // A normal launch: `boot` read the session and arguments in `main` and is already opening
    // the document on screen.
    if let Some(b) = boot {
        app.sidebar = b.sidebar;
        crate::edit::restore_panel(&mut app, &b.sidebar_panel);
        app.recent = b.recent.clone();
        crate::recents::restore(&mut app, &b.recent_meta);
        app.folds = b.folds.clone();
        app.reading_docs = b.reading.clone();
        (app.window, app.last_view) = (b.window, b.view.clone());
        app.viewport = crate::boot::viewport_guess(b.sidebar, b.tab_layout);
        app.canvas = app.viewport;
        app.scale = crate::boot::scale_guess();
        app.tab_layout = b.tab_layout;
        app.tab_groups = b.tab_groups.clone();
        for t in b.tabs.lock().unwrap().drain(..) {
            let mut tab = Tab::new(t.id, t.path.clone());
            tab.view.fit = t.fit;
            tab.view.restore = t.restore;
            tab.group = t.group;
            app.next_id = app.next_id.max(t.id + 1);
            if !t.started {
                app.deferred.push((t.id, t.path));
            }
            if let Some(r) = t.second {
                let mut v = crate::tab::new_view(tab.view.page_theme);
                (v.fit, v.restore) = (Fit::parse(&r.fit), Some(r.restore()));
                tab.second = Some(v);
            }
            app.tabs.push(tab);
        }
        app.prune_tab_groups();
        app.active = b.active.min(app.tabs.len().saturating_sub(1));
        app.sync_two = b.sync_two;
        app.settings.restore(&b.settings_page);
        if let Some(sp) = &b.split {
            let ids = sp.tabs.map(|i| app.tabs.get(i).map(|t| t.id));
            if let [Some(a), Some(b)] = ids {
                crate::split::restore(&mut app, sp, [a, b]);
            }
        }
        if app.tabs.is_empty() {
            crate::launch::release();
        }
        crate::launch::mark("app.init.done");
        return app;
    }
    crate::launch::release();
    let args: Vec<PathBuf> = crate::boot::file_args(rune::extra_args()).into_iter().map(PathBuf::from).collect();
    // Restore the last session (headless runs only open what they are given).
    let restored = if app.use_session() { app.dirs.as_ref().and_then(|d| session::load_for_launch(d.state())).or_else(session::load_web) } else { None };
    if let Some(sess) = restored {
        app.sidebar = sess.sidebar;
        crate::edit::restore_panel(&mut app, &sess.sidebar_panel);
        app.tab_layout = sess.tab_layout;
        app.tab_groups = sess.tab_groups.clone();
        app.recent = sess.recent.clone();
        crate::recents::restore(&mut app, &sess.recent_meta);
        app.folds = sess.folds.clone();
        app.reading_docs = sess.reading.clone();
        // Kept for the next session, as headless runs have no window to place.
        if !app.headless {
            app.window = sess.window;
        }
        app.last_view = sess.view.clone();
        for t in &sess.tabs {
            if t.path.exists() {
                let group = t.group.filter(|g| app.tab_groups.iter().any(|x| x.id == *g));
                let id = app.add_tab(t.path.clone());
                let tab = app.tabs.last_mut().unwrap();
                tab.group = group;
                tab.view.fit = Fit::parse(&t.fit);
                tab.view.restore = Some(t.restore());
                if let Some(r) = &t.second {
                    let mut v = crate::tab::new_view(tab.view.page_theme);
                    (v.fit, v.restore) = (Fit::parse(&r.fit), Some(r.restore()));
                    tab.second = Some(v);
                }
                let _ = id;
            }
        }
        app.prune_tab_groups();
        app.active = sess.active.min(app.tabs.len().saturating_sub(1));
        app.sync_two = sess.sync_two;
        app.settings.restore(&sess.settings_page);
        // Only when every tab came back, so the indices still name the split's.
        if let Some(sp) = sess.split.as_ref().filter(|_| app.tabs.len() == sess.tabs.len()) {
            let ids = sp.tabs.map(|i| app.tabs.get(i).map(|t| t.id));
            if let [Some(a), Some(b)] = ids {
                crate::split::restore(&mut app, sp, [a, b]);
            }
        }
        let mut order: Vec<(u64, PathBuf)> = app.tabs.iter().map(|t| (t.id, t.path.clone())).collect();
        if !order.is_empty() {
            order.swap(0, app.active);
        }
        for (id, path) in order {
            app.start_open(id, path);
        }
    }
    for p in args {
        app.open_path(p);
    }
    crate::launch::mark("app.init.done");
    app
}

/// The focused view settling: pages moving to a new layout go to rest a frame after the view
/// bound them (done, their live values go), and a wheel zoom (no gesture end) commits after a
/// short pause. True when the view changed.
pub fn settle(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = false;
    // A mouse wheel's notch gliding: a frame at a time until it lands.
    if let Some(tab) = s.tabs.get_mut(s.active) {
        let moved = tab.view.step_notch(tx.clock(), s.viewport, s.scale);
        if tab.view.notching() {
            tx.wake_after(Duration::ZERO);
        }
        if moved {
            changed |= s.panned();
        }
    }
    if let Some(tab) = s.tabs.get_mut(s.active) {
        if tab.view.release_flips() {
            tx.wake_after(Duration::from_millis(1));
        } else if tab.view.flip_at.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) {
            tab.view.flips.clear();
            tab.view.flip_at = None;
            changed = true;
        } else if tab.view.flip_at.is_some() {
            tx.wake_after(Duration::from_millis(1600));
        }
    }
    if let Some(tab) = s.tabs.get(s.active)
        && let Some((at, _)) = tab.view.pinch_at
    {
        if at.elapsed() > Duration::from_millis(160) {
            s.commit_pinch();
            changed = true;
        } else {
            tx.wake_after(Duration::from_millis(40));
        }
    }
    changed
}

pub fn mark(s: &App, what: &str) {
    if s.trace {
        eprintln!("trace: {:>7.1} ms {what}", process_ms());
    }
}

pub fn setup(s: &mut App, waker: Waker) {
    crate::launch::mark("app.setup");
    mark(s, "setup");
    let landed = s.landed.clone();
    let w = waker.clone();
    let trace = s.trace;
    s.renderer.set_notify(move || {
        crate::launch::mark("tile.first.landed");
        if trace && !landed.load(Ordering::Relaxed) {
            eprintln!("trace: {:>7.1} ms tile landed", process_ms());
        }
        landed.store(true, Ordering::Release);
        w();
    });
    if let Some(g) = &s.gpu {
        g.set_waker(waker.clone());
    }
    crate::ocr::set_waker(waker.clone());
    crate::boot::set_waker(waker.clone());
    crate::updater::set_waker(waker.clone());
    crate::media::setup(&mut s.media, waker.clone());
    crate::store::start();
    if !s.headless {
        crate::synctex::start();
    }
    s.waker = Some(waker);
}

pub fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if std::mem::take(&mut s.reveal_tab)
        && let Some(t) = s.tabs.get(s.active)
    {
        tx.scroll_into_view_in("tabs-strip-scroll".to_string(), format!("t-{}", t.id));
    }
    // A note or text box just put down, or a note opened, takes the keys (`markup::open_note`).
    if std::mem::take(&mut s.edit.mk.focus_note) {
        tx.focus_when_shown("note-text", false);
    }
    // The notes list's row or field asked for the keys (opened, Return, a delete).
    if let Some(key) = crate::edit::notes::take_focus(s) {
        tx.focus_when_shown(key, false);
    }
    if std::mem::take(&mut s.edit.tb.focus) {
        tx.focus_when_shown("text-box-edit", false);
    }
    changed |= crate::keymap::alt_menu(s, tx);
    if !s.polled {
        s.polled = true;
        crate::launch::mark("app.poll.first");
        mark(s, "first poll");
    }
    if crate::store::take_config_changed() {
        reload_config(s);
        changed = true;
    }
    if crate::store::take_blobs_ready() {
        crate::edit::sign::sync_store(s);
        crate::edit::stamping::sync_store(s);
        changed = true;
    }
    // Let deferred work go once the first page is up (or after a second and a half, whatever
    // happened to it).
    if !s.released && (crate::launch::page_shown() || process_ms() > 1500.0) {
        crate::launch::release();
        s.released = true;
        if !s.headless {
            // A menu command can already have opened the dialog while the first page loaded.
            s.whats_new.notice = crate::whats_new::launch().notice && !s.whats_new.open;
            changed |= s.whats_new.notice;
        }
        crate::default_app::settle(s);
        // After the first page is up: whatever agents connection the person switched on.
        crate::agents::start();
        crate::updater::view::start();
        #[cfg(target_arch = "wasm32")]
        crate::edit::text_fonts::fetch();
        let deferred = std::mem::take(&mut s.deferred);
        if !deferred.is_empty() {
            let (renderer, tx) = (s.renderer.clone(), s.opened_tx.clone());
            crate::background::spawn("open-rest", move || {
                reader_core::memtag::set(reader_core::memtag::Tag::Open);
                    for (id, path) in deferred {
                        crate::boot::open_now(id, path, None, renderer.clone(), tx.clone());
                    }
                })
                .expect("spawn open");
        }
        changed |= tiles::sync(s);
    } else if !s.released {
        tx.wake_after(Duration::from_millis(50));
    }
    let scale = tx.scale();
    if scale > 0.0 && (scale - s.scale).abs() > 1e-3 {
        s.scale = scale;
        s.relayout();
        changed = true;
    }
    changed |= crate::edit::poll(s, tx);
    changed |= crate::signatures::poll(s, tx);
    changed |= crate::export::poll(s);
    changed |= crate::image_export::poll(s);
    changed |= crate::snapshot::poll(s);
    changed |= crate::recovery::poll(s, tx);
    changed |= crate::scan::poll(s, tx);
    // Files the browser read for an open (files/memory.rs; nothing with paths on disk).
    changed |= crate::files::poll(s, tx);
    changed |= crate::recents::poll(s);
    changed |= crate::default_app::news();
    changed |= crate::updater::view::poll(s, tx);
    changed |= crate::agents::poll(s, tx);
    changed |= crate::synctex::poll(s, tx);
    changed |= crate::reading::poll(s, tx);
    changed |= crate::reading::images::poll(s, tx);
    changed |= crate::media::poll(s, tx);
    // Presentation's rendered pages, its timers and its transitions (src/present.rs).
    changed |= crate::present::poll(s, tx);
    // A 3D model that finished decoding: its viewport shows it this frame.
    changed |= crate::scene3d::poll(s);
    // Its page scrolled away, its decode outlasting the poster's hold, a model opening by itself.
    changed |= crate::scene3d::frame(s, tx);
    #[cfg(all(any(windows, target_os = "linux"), feature = "ocr-native"))]
    {
        changed |= crate::ocr_models::news();
    }
    // The recogniser's models arrived: the pages in view that found none are asked for again now,
    // not when the view next changes.
    if crate::ocr::models_changed(s) {
        changed |= tiles::sync(s);
    }
    while let Ok(o) = s.opened_rx.try_recv() {
        s.on_opened(o);
        changed = true;
    }
    crate::edit::document::focus_password(s, tx);
    if let Some(rx) = &s.copy_rx
        && let Ok(text) = rx.try_recv()
    {
        if s.trace {
            eprintln!("trace: copied {} chars: {:?}", text.chars().count(), text.chars().take(160).collect::<String>());
        }
        tx.copy(text);
        s.copy_rx = None;
    }
    changed |= s.drain_search();
    changed |= crate::print::poll(s, tx);
    changed |= crate::js::poll(s, tx);
    changed |= crate::plugins::poll(s, tx);
    changed |= crate::edit::sign::sync_font(s);
    changed |= crate::edit::sign::graph::tick(s, tx);
    changed |= crate::about::poll(s, now, tx);
    changed |= crate::edit::replace::tick(s, tx);
    // The browser's prompt moves on its own, between inputs: the models' download starting and
    // its bytes arriving, a batch's pages, a failure. Its pill follows, as the touch surface's
    // does (`mobile_web::poll`); a frame that only woke for the bridge rebuilt nothing, and the
    // download showed no pill until something else changed.
    let prompt = crate::ocr::web_prompt(s);
    let recognised = crate::ocr::finished(s);
    if !recognised.is_empty() {
        changed = true;
        s.on_recognised(&recognised);
    }
    changed |= crate::ocr::web_prompt(s) != prompt;
    // After the first frame: prepare Vision in the background (once; see ocr::warm_up).
    if crate::launch::page_shown() {
        s.ocr.warm_up(s.headless);
    }
    // A Start tab is called New tab in the language now (one picked in Settings since it opened).
    for t in s.tabs.iter_mut().filter(|t| t.start && t.title != reader_i18n::t::mobile_new_tab()) {
        t.title = reader_i18n::t::mobile_new_tab().into();
        changed = true;
    }
    let title = match s.tab() {
        Some(t) if t.edit.dirty() => reader_i18n::t::window_title_edited(&t.title, brand::NAME),
        Some(t) => format!("{} — {}", t.title, brand::NAME),
        None => brand::NAME.to_string(),
    };
    if title != s.title {
        tx.set_title(title.clone());
        s.title = title;
    }
    // The Layers panel caught up with a document just opened or a change to its layers.
    changed |= crate::layers::poll(s);
    // macOS: the menu bar's items enabled as they can run now.
    crate::menu::sync(s);
    // What holds memory, once a second (with READER_TRACE).
    if s.trace {
        static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
        let mut last = LAST.lock().unwrap();
        if last.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
            *last = Some(Instant::now());
            let r = s.renderer.stats();
            let (lists, n) = reader_core::display_list_usage();
            let mb = |b: usize| b as f64 / 1048576.0;
            let px = |m: &HashMap<TileKey, tiles::Shown>, lent: bool| m.values().filter(|t| t.px.is_some() && (!lent || t.lent.is_some())).map(|t| t.w as usize * t.h as usize * 4).sum::<usize>();
            // Shown tiles taken from the renderer's cache aren't in `rendered` (no second copy).
            eprintln!(
                "trace: {:>7.1} ms memory: rendered {:.1} MB ({} bitmaps, {} renders so far), display lists {:.1} MB ({n}), shown {:.1} MB ({}; {:.1} MB moved out of rendered), thumbnails {:.1} MB",
                process_ms(), mb(r.bytes), r.entries, r.rendered, mb(lists), mb(px(&s.tiles, false)), s.tiles.len(), mb(px(&s.tiles, true)), mb(px(&s.edit.thumbs, false))
            );
            if reader_core::memtag::installed() {
                eprintln!("trace: {:>7.1} ms {}", process_ms(), reader_core::memtag::report());
            }
        }
    }
    changed |= settle(s, tx);
    // The other pane of a split, the same.
    changed |= crate::split::poll(s, tx);
    changed |= crate::compare::poll(s, tx);
    crate::edit::bookmarks::reveal_active(s, tx);
    if s.landed.swap(false, Ordering::AcqRel) {
        changed |= tiles::sync(s);
    }
    if s.gpu.as_ref().is_some_and(|g| g.take_landed()) {
        tiles::sync(s);
        changed = true;
    }
    if s.snapshot_blocks() && s.renderer.busy() {
        s.renderer.wait_idle(Duration::from_secs(10));
        changed |= tiles::sync(s);
    }
    // A snapshot shows recognised text (for checking selection on scans).
    if s.snapshot_blocks() && s.ocr.busy() {
        let t0 = Instant::now();
        while s.ocr.busy() && t0.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(5));
        let recognised = crate::ocr::finished(s);
        if !recognised.is_empty() {
            changed = true;
            s.on_recognised(&recognised);
        }
    }
    // Settings ▸ General's Auto-save: edits that have rested, saved.
    changed |= crate::edit::autosave::poll(s, now, tx);
    if let Some(t) = s.session_dirty
        && t.elapsed() > Duration::from_millis(800)
    {
        s.session_dirty = None;
        s.save_session(false);
    } else if let Some(t) = s.session_dirty {
        // The time left, so every poll asks for the same moment: 900 ms from each frame of an
        // animation (an agent's pill) came due as that many frames again, 900 ms later.
        tx.wake_after(Duration::from_millis(900).saturating_sub(t.elapsed()));
    }
    changed
}

impl App {
    /// A headless snapshot without `--settle` (nor `READER_BENCH`) waits for its renders on the UI
    /// thread, so the one frame it captures shows finished pages.
    pub fn snapshot_blocks(&self) -> bool {
        self.headless && !self.bench && !self.settle
    }

    /// For `--settle` (`App::settle_ready`): nothing rendering, recognising or recording, and what
    /// landed shown.
    pub fn settled(&self) -> bool {
        !self.renderer.busy()
            && !self.ocr.busy()
            && self.gpu.as_ref().is_none_or(|g| g.idle())
            && self.tabs.iter().all(|t| t.scene3d.is_idle())
            && !self.landed.load(Ordering::Acquire)
    }

    pub fn tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }
    pub fn tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active)
    }

    pub fn dark_pages(&self) -> bool {
        self.tab().is_some_and(|tab| tab.view.page_theme == PageTheme::Night)
    }

    /// Choosing the default again returns this document to following Settings.
    pub fn set_dark_pages(&mut self, tab_index: usize, dark: bool) {
        let Some(tab) = self.tabs.get_mut(tab_index) else { return };
        let default = crate::tab::default_page_theme();
        let theme = PageTheme::from_dark(dark);
        tab.page_theme_override = (theme != default).then_some(theme);
        if tab.apply_page_theme(default) {
            tiles::handoff(self);
        }
    }

    pub fn apply_page_theme_default(&mut self) {
        let default = crate::tab::default_page_theme();
        let presenting = crate::present::tab_id(self);
        let mut changed = false;
        for tab in &mut self.tabs {
            // A presentation keeps its original frames. Pick up a new default on exit.
            if Some(tab.id) != presenting || tab.page_theme_override.is_some() {
                changed |= tab.apply_page_theme(default);
            }
        }
        if changed {
            tiles::jumped(self);
        }
    }

    fn add_tab(&mut self, path: PathBuf) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(Tab::new(id, path));
        id
    }

    #[cfg(feature = "fs")]
    pub(crate) fn open_in_background(&mut self, path: PathBuf) {
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        if !self.tabs.iter().any(|t| t.path == path) {
            let id = self.add_tab(path.clone());
            self.start_open(id, path);
            self.mark_dirty();
        }
    }

    /// The tab in view is a Start tab (`new_start_tab`).
    pub fn start_active(&self) -> bool {
        self.tab().is_some_and(|t| t.start)
    }

    /// `+` and ⌘T: a Start tab, the start screen in a tab of its own, in `group` when given (its
    /// chip's `+`, which unfolds it). There's one at most: asking again brings it forward, so
    /// empty tabs never pile up; a file opened from it takes its place (`open_path`).
    pub fn new_start_tab(&mut self, group: Option<u64>) {
        crate::settings::close(self);
        let id = match self.tabs.iter().find(|t| t.start) {
            Some(t) => t.id,
            None => {
                let id = self.next_id;
                self.next_id += 1;
                self.tabs.push(Tab::start(id));
                id
            }
        };
        if let Some(g) = group {
            crate::groups::set_group(self, id, Some(g));
            if let Some(g) = self.tab_groups.iter_mut().find(|x| x.id == g && x.collapsed) {
                g.collapsed = false;
            }
        }
        if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
            self.activate(i);
        }
        self.mark_dirty();
    }

    /// Open a file in a new tab (or switch to it if it is open). From a Start tab (its recent
    /// files, Open…, a drop) the file takes that tab, in its place and group; one already open
    /// comes forward and the Start tab goes.
    pub fn open_path(&mut self, path: PathBuf) {
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        let start = self.tab().filter(|t| t.start && !crate::split::choosing(self)).map(|t| t.id);
        if let Some(i) = self.tabs.iter().position(|t| !t.start && t.path == path) {
            if !crate::split::into_chooser(self, i) {
                self.activate(i);
            }
            if let Some(j) = start.and_then(|id| self.tabs.iter().position(|t| t.id == id)) {
                self.close_tab(j);
            }
            return;
        }
        // A document opened anew starts in the view last used (`session::LastView`).
        let view = self.current_last_view();
        let id = match start.and_then(|id| self.tabs.iter().position(|t| t.id == id)) {
            Some(i) => {
                let (id, group) = (self.tabs[i].id, self.tabs[i].group);
                self.tabs[i] = Tab { group, ..Tab::new(id, path.clone()) };
                // As a new tab's would: an untitled document's cache file is named by it.
                self.next_id += 1;
                id
            }
            None => self.add_tab(path.clone()),
        };
        let i = self.tabs.iter().position(|t| t.id == id).unwrap_or(self.tabs.len() - 1);
        if let (Some(v), Some(t)) = (view, self.tabs.get_mut(i)) {
            (t.view.fit, t.view.restore) = (v.fit(), Some(v.restore()));
        }
        // Opened from the split's chooser: into its pane.
        if start.is_none() && !crate::split::into_chooser(self, i) {
            self.active = i;
            crate::split::left(self);
        }
        crate::edit::bookmarks::clear_selection(self);
        self.start_open(id, path);
        crate::edit::sync_panel(self);
        self.mark_dirty();
    }

    /// Tab `id`'s file in another tab, at the end, where the first is (page, zoom, fit and
    /// layout): its own document read from disk, so the two are read and edited apart.
    pub fn duplicate_tab(&mut self, id: u64) {
        let Some(t) = self.tabs.iter().find(|t| t.id == id && !t.start) else { return };
        let mut saved = self.camera(&t.view, &t.path);
        if let Some((page, offset)) = crate::reading::kept_place(t) {
            (saved.page, saved.page_offset) = (page, offset);
        }
        let (orig_path, title, reading_on, theme) = (t.path.clone(), t.title.clone(), t.reading.on, (t.page_theme_override, t.view.page_theme));
        #[cfg(feature = "fs")]
        let path = {
            let _ = (title, reading_on);
            orig_path
        };
        #[cfg(not(feature = "fs"))]
        let path = {
            // In the browser, give the duplicate its own virtual path in memory so Drive places
            // and FileHandle writes/retries never alias across tabs.
            let Ok(bytes) = crate::files::bytes(&orig_path) else { return };
            let name = orig_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(title);
            let copy = crate::files::hold(&name, bytes.as_ref().to_vec());
            if let Some(pw) = crate::edit::document::password(&orig_path) {
                crate::edit::document::remember_password(&copy, pw);
            }
            if reading_on && !self.reading_docs.contains(&copy) {
                self.reading_docs.insert(0, copy.clone());
            }
            copy
        };
        let new = self.add_tab(path.clone());
        let tab = self.tabs.last_mut().unwrap();
        (tab.view.fit, tab.view.restore) = (Fit::parse(&saved.fit), Some(saved.restore()));
        (tab.page_theme_override, tab.view.page_theme) = theme;
        self.activate(self.tabs.len() - 1);
        self.start_open(new, path);
        self.mark_dirty();
    }

    pub(crate) fn start_open(&mut self, id: u64, path: PathBuf) {
        let active = self.tabs.get(self.active).is_some_and(|t| t.id == id);
        let (viewport, scale, renderer) = (self.guess_viewport(), self.scale, self.renderer.clone());
        let mut view = None;
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
            #[cfg(feature = "fs")]
            {
                t.inbox = None;
            }
            t.opened_at = Instant::now();
            view = Some((t.view.fit, t.view.restore, t.view.page_theme));
        }
        let prerender = (active && !self.headless).then_some(view).flatten().map(|(f, r, theme)| (f, r, viewport, scale, theme));
        let tx = self.opened_tx.clone();
        if self.headless {
            crate::boot::open_now(id, path, None, renderer, tx);
            while let Ok(o) = self.opened_rx.try_recv() {
                self.on_opened(o);
            }
        } else {
            crate::boot::open(id, path, prerender, renderer, tx);
        }
    }

    fn on_opened(&mut self, o: Opened) {
        let (viewport, scale, trace) = (self.viewport, self.scale, self.trace);
        let (id, result, ms) = match o {
            Opened::Outline { tab, rows } => {
                // An edit or a reload since the open has already put the current outline in.
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab && !t.outline_loaded) {
                    t.outline = rows;
                    t.outline_loaded = true;
                }
                crate::outline::loaded(self, tab);
                // A document without an outline gives the Outline panel up for Pages: its
                // thumbnails are planned as show_panel's are.
                if self.tab().is_some_and(|t| t.id == tab) && crate::edit::sync_panel(self) {
                    tiles::sync(self);
                }
                return;
            }
            Opened::Sizes { tab, doc, sizes } => {
                let (viewport, scale) = (crate::split::viewport_of(self, tab).unwrap_or(self.viewport), self.scale);
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab && t.doc.as_ref().is_some_and(|d| d.id() == doc)) {
                    let sizes = Arc::new(sizes);
                    t.view.set_sizes(sizes.clone(), viewport, scale);
                    if let Some(v) = &mut t.second {
                        let vp = if v.viewport[0] > 0.0 { v.viewport } else { viewport };
                        v.set_sizes(sizes, vp, scale);
                    }
                }
                tiles::sync(self);
                return;
            }
            Opened::Form { tab, source, fields, scripts, signed } => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab)
                    && t.edit.editor.as_ref().map(|ed| ed.base.id()).or_else(|| t.doc.as_ref().map(|d| d.id())) == Some(source)
                {
                    if scripts {
                        crate::js::found(t);
                    }
                    if t.edit.editor.as_ref().is_none_or(|ed| ed.doc.revision() == 0) {
                        t.edit.fields = fields;
                        t.edit.signed = signed;
                    }
                }
                return;
            }
            Opened::Doc {
                tab, result, ms,
                #[cfg(feature = "fs")]
                stamp,
            } => {
                if result.is_ok() {
                    #[cfg(feature = "fs")]
                    if let Some(t) = self.tabs.iter_mut().find(|t| t.id == tab) {
                        self.watcher.follow(t, stamp);
                    }
                    crate::default_app::opened(self);
                }
                (tab, result, ms)
            }
        };
        mark(self, "document handed to the UI");
        // A tab opening in the other pane lays out for that pane.
        let viewport = crate::split::viewport_of(self, id).unwrap_or(viewport);
        let other = crate::split::other(self).filter(|(i, second)| *second && self.tabs[*i].id == id).map(|_| crate::split::pane_viewport(self, false));
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else { return };
        match result {
            Err(e) => {
                tab.failure = Some(crate::chrome::Failure::of(&tab.path, &e));
                tab.error = Some(e);
            }
            Ok(doc) => {
                if trace {
                    eprintln!("trace: opened {} ({} pages) in {ms:.1} ms ({:.1} ms since asked)", tab.title, doc.page_count(), tab.opened_at.elapsed().as_secs_f32() * 1000.0);
                }
                let anchor: Vec<usize> = tab.view.restore.map(|r| r.page).into_iter().collect();
                let sizes = Arc::new(doc.page_sizes_quick(&anchor).0);
                // A document opened again in its tab (reloaded, repaired): the old one's clips stop.
                crate::media::replaced(&mut self.media, tab.doc.as_ref(), &doc);
                tab.doc = Some(doc);
                // A document left in reading mode reopens in it (reading::poll, once it's shown).
                tab.reading.resume = !tab.reading.on && self.reading_docs.contains(&tab.path);
                crate::repair::check(tab);
                crate::js::opened(tab);
                tab.view.layout = Layout::new(sizes.clone(), 1.0, [viewport[0].max(1.0), viewport[1]], scale);
                if viewport[0] > 0.0 {
                    Self::place(tab, viewport, scale);
                }
                // A document split against itself in the saved session: its second view too.
                if let Some(v) = tab.second.as_mut().filter(|v| !v.placed) {
                    let vp = other.flatten().unwrap_or(viewport);
                    v.layout = Layout::new(sizes, 1.0, [vp[0].max(1.0), vp[1]], scale);
                    Self::place_second(tab, vp, scale);
                }
            }
        }
        crate::edit::sync_panel(self);
        crate::synctex::on_doc_opened(self, id);
        if self.tab().is_some_and(|t| t.id == id) && crate::launch::page_shown() {
            tiles::handoff(self);
        } else {
            tiles::sync(self);
        }
    }

    /// First placement once both the document and the viewport size are known.
    fn place(tab: &mut Tab, viewport: [f32; 2], scale: f32) {
        // The size it's laid out for is its pane's (a split swaps the app's viewport with it).
        tab.view.viewport = viewport;
        let restore = tab.view.restore.take();
        if let Some(r) = restore {
            (tab.view.cover, tab.view.r2l) = (tab.view.cover.or(r.cover), tab.view.r2l.or(r.r2l));
        }
        let arrange = tab.arrangement(restore.map_or(1, |r| r.per_row));
        let (layout, scroll) = crate::tab::initial_view(tab.view.layout.sizes.clone(), tab.view.fit, restore, arrange, viewport, scale);
        tab.view.layout = layout;
        tab.view.scroll = scroll;
        // Auto unless the reader had locked the count when it was saved.
        tab.view.per_row_locked = restore.is_some_and(|r| r.per_row_locked);
        // A restored grid rings its page and goes back to the column it was saved with.
        if let Some(r) = restore.filter(|_| arrange.grid()) {
            tab.view.current = Some(r.page);
            tab.view.back = Some((crate::layout::Arrange::default(), r.zoom, tab.view.fit, false));
            tab.view.fit = Fit::None;
        }
        tab.view.placed = true;
        tab.view.apply_scroll(viewport, scale);
        // A remote link's destination, once the document is laid out: the page it names.
        if let Some(dest) = tab.pending_remote_dest.take()
            && let Some((page, top)) = tab.doc.as_ref().and_then(|d| d.resolve_remote_dest(&dest))
        {
            tab.view.go_to(page, top, viewport, scale);
        }
    }

    /// `place` for the second view of a document split against itself (split.rs).
    fn place_second(tab: &mut Tab, viewport: [f32; 2], scale: f32) {
        let Some(v) = tab.second.as_mut() else { return };
        v.viewport = viewport;
        if viewport[0] <= 0.0 || v.layout.is_empty() {
            return;
        }
        std::mem::swap(&mut tab.view, v);
        Self::place(tab, viewport, scale);
        if let Some(v) = tab.second.as_mut() {
            std::mem::swap(&mut tab.view, v);
        }
    }

    /// The viewer's size before the first layout: the window as the spec opens it, less the
    /// chrome. Rendering for it starts while the window is still being made.
    fn guess_viewport(&self) -> [f32; 2] {
        if self.viewport[0] > 0.0 {
            return self.viewport;
        }
        let (w, h) = crate::boot::window_size();
        crate::chrome::viewport_in((w - crate::rail::reserved(self.tab_layout, w), h), self.sidebar, self.edit.cr.on, self.large_icons)
    }

    /// The viewer resized or the display scale changed: keep fit modes fitting and the
    /// reading position still.
    pub fn relayout(&mut self) {
        if self.viewport[0] <= 0.0 {
            return;
        }
        self.refit_views();
        // The pages' shown tiles stay: the zoom left behind stays under the new one until a page's
        // new tiles have all landed (`tiles::sync`). Letting go of them here left the pages on
        // their previews: the flicker opening or closing the sidebar.
        tiles::sync(self);
    }

    /// Every view fitted to its pane: the other pane's (split.rs) to its own size, the rest to
    /// the focused one's.
    pub fn refit_views(&mut self) {
        let (viewport, scale) = (self.viewport, self.scale);
        if viewport[0] <= 0.0 {
            return;
        }
        let other = crate::split::other(self).filter(|_| crate::split::two(self));
        let refit = |v: &mut crate::tab::View, vp: [f32; 2]| {
            v.viewport = vp;
            let zoom = v.fit_zoom(v.fit, vp).unwrap_or(v.layout.zoom);
            v.zoom_to(zoom, [vp[0] * 0.5, 0.0], vp, scale);
            if v.fit != Fit::None {
                v.centre_across(vp);
                v.apply_scroll(vp, scale);
            }
        };
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            if tab.doc.is_none() {
                continue;
            }
            let vp = if other == Some((i, false)) { tab.view.viewport } else { viewport };
            if !tab.view.placed {
                tab.view.viewport = vp;
                Self::place(tab, vp, scale);
            } else {
                refit(&mut tab.view, vp);
            }
            if let Some(v) = tab.second.as_mut() {
                let vp = if other == Some((i, true)) { v.viewport } else { viewport };
                if v.placed {
                    refit(v, vp);
                } else {
                    Self::place_second(tab, vp, scale);
                }
            }
        }
    }

    pub fn activate(&mut self, i: usize) {
        if i < self.tabs.len() && i != self.active {
            // One of the split's tabs: the split, with its pane focused.
            self.prev_tab = self.tabs.get(self.active).map(|t| t.id);
            if crate::split::activated(self, i) {
                return;
            }
            let was = crate::split::shown(self);
            // The tab going behind: its inline videos pause; a sound keeps playing.
            let vp = self.viewport;
            if let Some(t) = self.tabs.get_mut(self.active) {
                t.view.clear_bar(vp);
                t.view.stop_notch();
                if let Some(doc) = t.doc.as_ref().map(|d| d.id()) {
                    crate::media::hidden(&mut self.media, doc);
                }
            }
            self.active = i;
            // The pointer is over no widget of the tab now showing: whatever the old one had
            // hovered gets no Mouse Exit for a page it isn't on.
            self.edit.fm.hover = None;
            crate::default_app::acted(self);
            if was {
                crate::split::left(self);
            }
            self.reveal_tab = true;
            crate::edit::bookmarks::clear_selection(self);
            crate::edit::sync_panel(self);
            tiles::let_go(self);
            self.search_open = false;
            self.goto_open = false;
            // The tab's search was found with the layers as they were before a change: run it
            // again now that it's the one showing.
            if let Some(q) = self.tab().filter(|t| t.search.stale && !t.search.query.trim().is_empty()).map(|t| t.search.query.clone()) {
                self.start_search(q);
            }
            tiles::handoff(self);
            self.mark_dirty();
        }
    }

    pub fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() || crate::edit::ask_before_closing(self, i) {
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if crate::drive::defer_close(self, i) {
            return;
        }
        crate::js::closing(self, i);
        // The last view goes on to the next document opened, also once no tab is left.
        if let Some(v) = self.tabs.get(i).and_then(|t| self.last_view_of(&t.view)) {
            self.last_view = Some(v);
        }
        // In the split: it ends, and the tab of the other pane stays active.
        let in_split = self.split.is_some();
        let keep = crate::split::closing(self, self.tabs[i].id);
        let mut tab = self.tabs.remove(i);
        tab.search.stop();
        if tab.edit.untitled {
            crate::edit::image_pages::forget(&tab.path);
        } else if tab.error.is_none() && crate::recents::enabled() && !tab.start {
            self.recent.retain(|p| *p != tab.path);
            self.recent.insert(0, tab.path.clone());
            self.recent.truncate(RECENT);
            crate::recents::closed(self, &tab);
        }
        if let Some(doc) = &tab.doc {
            // Its clips stop and their players go now, before the document does.
            crate::media::closed(&mut self.media, doc.id());
            self.staged.retain(|k, _| k.doc != doc.id());
            self.renderer.forget(doc.id());
            self.ocr.forget(doc.id());
            if let Some(gpu) = &self.gpu {
                gpu.forget(doc.id());
            }
            let id = doc.id();
            self.prefetch.forget(id);
            self.prefetched.retain(|(d, _)| *d != id);
        }
        let tab_id = tab.id;
        // Its model's decode stops now, not when the last copy of the tab's state goes.
        crate::scene3d::on_doc_close(&mut tab);
        let still_open = self.tabs.iter().any(|t| t.path == tab.path);
        #[cfg(target_arch = "wasm32")]
        if !tab.start {
            crate::drive::tab_closed(&tab.path, still_open);
        }
        let closed_path = tab.path.clone();
        drop(tab);
        crate::synctex::on_tab_closed(&closed_path, still_open);
        crate::scan::tab_closed(self, tab_id);
        // What the document freed goes back to the system once the threads holding its caches
        // have let go of them.
        let _ = crate::background::spawn_after("trim-heap", Duration::from_millis(1500), crate::ocr::trim_heap);
        if self.active >= self.tabs.len() {
            self.active = self.tabs.len().saturating_sub(1);
        } else if i < self.active {
            self.active -= 1;
        }
        if let Some(j) = keep.and_then(|k| self.tabs.iter().position(|t| t.id == k)) {
            self.active = j;
        }
        // The split ended, or it waits behind the tab now active: the views fit their panes.
        if in_split {
            crate::split::arrange(self);
        }
        crate::edit::bookmarks::clear_selection(self);
        crate::edit::sync_panel(self);
        tiles::let_go(self);
        tiles::sync(self);
        self.prune_tab_groups();
        self.mark_dirty();
        if self.trace {
            let (lists, _) = reader_core::display_list_usage();
            eprintln!("trace: {:>7.1} ms tab closed, {} open ({} documents alive, display lists {} MB, tiles {} MB)", process_ms(), self.tabs.len(), reader_core::live_documents(), lists >> 20, self.renderer.stats().bytes >> 20);
        }
    }

    /// Move tab `from` to `to`, taking the group of the tab it is dropped on; the active tab
    /// stays active, and a group left empty goes.
    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from >= self.tabs.len() || to >= self.tabs.len() || from == to {
            return;
        }
        let group = self.tabs[to].group;
        self.raw_move_tab(from, to);
        self.tabs[to].group = group;
        self.prune_tab_groups();
        self.mark_dirty();
    }

    /// Move tab `from` to `to` as it is, keeping its group and the split and active tabs;
    /// nothing is pruned.
    pub fn reorder_tab(&mut self, from: usize, to: usize) {
        if from >= self.tabs.len() || to >= self.tabs.len() || from == to {
            return;
        }
        self.raw_move_tab(from, to);
        self.mark_dirty();
    }

    fn raw_move_tab(&mut self, from: usize, to: usize) {
        let active = self.tabs.get(self.active).map(|t| t.id);
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        if let Some(id) = active {
            self.active = self.tabs.iter().position(|t| t.id == id).unwrap_or(0);
        }
    }

    /// Drop groups no tab belongs to, and forget a tab's group when its group is gone.
    pub fn prune_tab_groups(&mut self) {
        let live: HashSet<u64> = self.tab_groups.iter().map(|g| g.id).collect();
        for tab in &mut self.tabs {
            if tab.group.is_some_and(|g| !live.contains(&g)) {
                tab.group = None;
            }
        }
        let used: HashSet<u64> = self.tabs.iter().filter_map(|t| t.group).collect();
        self.tab_groups.retain(|g| used.contains(&g.id));
        self.rail.prune(&self.tabs, &self.tab_groups);
    }

    /// The tab layout or groups changed: keep them with the session.
    pub fn mark_tabs_changed(&mut self) {
        self.mark_dirty();
    }

    pub fn close_tab_id(&mut self, id: u64) {
        if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
            self.close_tab(i);
        }
    }

    pub fn mark_dirty(&mut self) {
        if let Some(dirty) = &mut self.in_other {
            *dirty = true;
            return;
        }
        if self.headless && self.use_session() {
            self.save_session(true);
            return;
        }
        if self.dirs.is_none() {
            session::save_web_ui(self.sidebar, self.edit.preferred_panel.as_pref_str().into(), self.sync_two, self.settings.page_id(), self.tab_layout);
            return;
        }
        if self.session_dirty.is_none() {
            self.session_dirty = Some(Instant::now());
        }
    }

    /// A view's camera: where it is, its zoom, fit and layout.
    fn camera(&self, v: &crate::tab::View, path: &std::path::Path) -> SavedTab {
        let viewport = if v.viewport[0] > 0.0 { v.viewport } else { self.viewport };
        let (page, page_offset) = if v.layout.arrange.grid() {
            (v.current_page(viewport), 0.0)
        } else if !v.layout.is_empty() {
            let p = v.layout.page_at(v.scroll[1] + GAP);
            let h = v.layout.sizes[p].h * v.layout.zoom + GAP;
            (p, ((v.scroll[1] - (v.layout.tops[p] - GAP)) / h).clamp(0.0, 1.0))
        } else if let Some(r) = v.restore {
            (r.page, r.page_offset)
        } else {
            (0, 0.0)
        };
        // The grid keeps the zoom and fit it goes back to.
        let (zoom, fit) = v.back.filter(|_| v.layout.arrange.grid()).map_or((v.layout.zoom, v.fit), |b| (b.1, b.2));
        let (per_row, cover, r2l) = match (v.layout.len(), v.restore) {
            (0, Some(r)) => (r.per_row, r.cover, r.r2l),
            _ => (v.layout.arrange.per_row, v.cover, v.r2l),
        };
        let per_row_locked = match (v.layout.len(), v.restore) {
            (0, Some(r)) => r.per_row_locked,
            _ => v.per_row_locked,
        };
        SavedTab { path: path.to_path_buf(), page, page_offset, zoom: if zoom > 0.0 { zoom } else { 1.0 }, fit: fit.as_str().into(), per_row, per_row_locked, cover, r2l, group: None, second: None }
    }

    pub fn session(&self) -> Session {
        // Untitled documents live in the cache until saved: not brought back, nor Start tabs,
        // which have no file. No tab is, when they don't reopen (Settings ▸ General): none is left
        // in the session either.
        let reopen = session::reopens();
        let kept = || self.tabs.iter().filter(move |t| reopen && !t.edit.untitled && !t.start);
        let active = self.tabs.iter().take(self.active).filter(|t| reopen && !t.edit.untitled && !t.start).count();
        Session {
            version: session::VERSION,
            active,
            sidebar: self.sidebar,
            sidebar_panel: self.edit.preferred_panel.as_pref_str().into(),
            tab_layout: self.tab_layout,
            tab_groups: self.tab_groups.clone(),
            recent: self.recent.clone(),
            recent_meta: crate::recents::saved(self),
            folds: self.folds.clone(),
            reading: self.reading_docs.clone(),
            tabs: kept()
                .map(|t| {
                    let mut saved = SavedTab { group: t.group, second: t.second.as_ref().map(|v| Box::new(self.camera(v, &t.path))), ..self.camera(&t.view, &t.path) };
                    if let Some((page, offset)) = crate::reading::kept_place(t) {
                        (saved.page, saved.page_offset) = (page, offset);
                    }
                    saved
                })
                .collect(),
            split: crate::split::saved(self, |id| kept().position(|t| t.id == id)),
            sync_two: self.sync_two,
            settings_page: self.settings.page_id(),
            window: self.window.filter(session::SavedWindow::valid),
            view: self.current_last_view(),
        }
    }

    /// The view to carry into a newly opened document: the active tab's, else the last kept.
    pub fn current_last_view(&self) -> Option<session::LastView> {
        self.tabs.get(self.active).and_then(|t| self.last_view_of(&t.view)).or_else(|| self.last_view.clone())
    }

    /// A view's fit, zoom and pages per row, to start documents opened later in: none while its
    /// document is still opening, nor in the grid of pages (a passing overview).
    pub fn last_view_of(&self, v: &crate::tab::View) -> Option<session::LastView> {
        if v.layout.is_empty() || v.layout.arrange.grid() {
            return None;
        }
        let zoom = if v.layout.zoom.is_finite() && v.layout.zoom > 0.0 { v.layout.zoom } else { 1.0 };
        Some(session::LastView { fit: v.fit.as_str().into(), zoom, per_row: v.layout.arrange.per_row, per_row_locked: v.per_row_locked, cover: v.cover })
    }

    /// The window moved, resized, or was maximized (`rune::App::on_placement`): kept for the
    /// session. Full screen (presenting) and minimized aren't: the place from before them is.
    pub fn placed(s: &mut App, p: rune::WindowPlacement, _tx: &mut Tx) -> bool {
        if p.full_screen || p.minimized {
            return false;
        }
        // While maximized, prefer Rune's restore frame (Windows), else keep the normal frame we
        // already had (macOS and Linux leave `restore` unset), so un-maximizing returns to it.
        let w = match (p.maximized, p.restore, s.window) {
            (true, None, Some(prev)) => session::SavedWindow { maximized: true, ..prev },
            _ => session::SavedWindow::of(&p),
        };
        if w.valid() && s.window != Some(w) {
            s.window = Some(w);
            s.mark_dirty();
        }
        false
    }

    /// Headless runs leave the saved session alone unless `READER_SESSION` is set (tests).
    pub fn use_session(&self) -> bool {
        !self.headless || std::env::var_os(brand::env_var("SESSION")).is_some()
    }

    /// Save the session: on a worker thread, or right here when quitting (and in headless
    /// tests, which have no quit).
    pub fn save_session(&self, now: bool) {
        if !self.use_session() {
            return;
        }
        let now = now || self.headless;
        let Some(dir) = self.dirs.as_ref().map(|d| d.state().to_path_buf()) else { return };
        let sess = self.session();
        if now {
            session::save_or_log(&dir, &sess);
        } else {
            let _ = crate::background::spawn("session", move || session::save_or_log(&dir, &sess));
        }
    }

    // ---- Camera commands ----

    pub fn scroll_by(&mut self, dx: f32, dy: f32) -> bool {
        self.pan(dx, dy)
    }

    /// Scroll by (dx, dy) content points, stopping at the ends. True when the pages in view
    /// changed (the view rebuilds), false when only the live offset moved.
    pub fn pan(&mut self, dx: f32, dy: f32) -> bool {
        let (viewport, scale) = (self.viewport, self.scale);
        let Some(tab) = self.tab_mut() else { return false };
        tab.view.stop_notch();
        tab.view.pan([dx, dy], false, viewport, scale);
        self.panned()
    }

    /// A notched mouse wheel's step by (dx, dy) content points at `now`, the frame clock
    /// (`View::notch`; `settle` glides it on, Reduce Motion lands it at once); true as for `pan`.
    pub fn notch(&mut self, dx: f32, dy: f32, now: f64) -> bool {
        let (viewport, scale, glide) = (self.viewport, self.scale, !self.reduced_motion.get());
        let Some(tab) = self.tab_mut() else { return false };
        tab.view.notch([dx, dy], viewport, scale, now, glide);
        self.panned()
    }

    /// A trackpad's scroll by (dx, dy) content points, as `Tab::wheel` takes it; true as for
    /// `pan`.
    pub fn wheel(&mut self, e: &rune::WheelEvent, dx: f32, dy: f32) -> bool {
        let (viewport, scale) = (self.viewport, self.scale);
        let Some(tab) = self.tab_mut() else { return false };
        tab.view.wheel(e, [dx, dy], viewport, scale);
        self.panned()
    }

    /// Drop held/hovered scroll-bar state across visible views (for example on window blur).
    pub fn clear_bars(&mut self) {
        let vp = self.viewport;
        for t in &mut self.tabs {
            let tvp = if t.view.viewport[0] > 0.0 { t.view.viewport } else { vp };
            t.view.clear_bar(tvp);
            if let Some(v) = &mut t.second {
                let svp = if v.viewport[0] > 0.0 { v.viewport } else { vp };
                v.clear_bar(svp);
            }
        }
    }

    /// After a scroll: the overlay scroll bars show, and the view follows the pages in view.
    fn panned(&mut self) -> bool {
        let (viewport, scale) = (self.viewport, self.scale);
        let Some(tab) = self.tab_mut() else { return false };
        tab.view.show_bars();
        let changed = tiles::vis_key(&tab.view, viewport, scale) != tab.view.vis;
        // Split and synced: the other pane follows.
        let followed = crate::split::moved(self);
        if changed || followed {
            self.mark_dirty();
            tiles::sync(self);
            true
        } else {
            false
        }
    }

    pub fn set_zoom(&mut self, zoom: f32, anchor: Option<[f32; 2]>) {
        let (viewport, scale) = (self.viewport, self.scale);
        // A set zoom is a column's (or a spread's): the grid's is its own.
        if crate::arrange::grid(self) {
            crate::arrange::leave_grid(self);
        }
        let Some(tab) = self.tab_mut() else { return };
        tab.view.fit = Fit::None;
        let a = anchor.unwrap_or([viewport[0] * 0.5, viewport[1] * 0.5]);
        let was = tab.view.layout.zoom;
        tab.view.zoom_to(zoom, a, viewport, scale);
        let factor = tab.view.layout.zoom / was.max(1e-4);
        crate::split::zoomed(self, factor);
        tiles::sync(self);
        self.mark_dirty();
    }

    pub fn zoom_step(&mut self, up: bool) {
        // Reading mode: ⌘+ and ⌘− set the text's size.
        if crate::reading::active(self) {
            if up { crate::reading::bigger(self) } else { crate::reading::smaller(self) }
            return;
        }
        let Some((z, before)) = self.tab().map(|t| (t.view.zoom(), t.view.place())) else { return };
        if crate::arrange::zoom_step(self, up) {
            crate::arrange::zoomed(self, before, !up);
            return;
        }
        const STEPS: [f32; 15] = [0.25, 0.33, 0.5, 0.67, 0.75, 0.9, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 16.0];
        let next = if up { STEPS.iter().copied().find(|s| *s > z * 1.01) } else { STEPS.iter().rev().copied().find(|s| *s < z * 0.99) };
        // Out, it stops at fit page; the next ⌘− goes on to the next layout. A count the reader
        // locked has no floor: it zooms to the bottom of the ladder and stays there.
        let floor = crate::arrange::floor(self);
        match next {
            Some(n) if !up && floor.is_some_and(|f| n < f) => self.fit(Fit::Page),
            Some(n) => self.set_zoom(n, None),
            None if !up && floor.is_some_and(|f| z > f * 1.01) => self.fit(Fit::Page),
            None => {}
        }
        crate::arrange::zoomed(self, before, !up);
    }

    pub fn fit(&mut self, fit: Fit) {
        let (viewport, scale) = (self.viewport, self.scale);
        if crate::arrange::grid(self) {
            crate::arrange::leave_grid(self);
        }
        let Some(tab) = self.tab_mut() else { return };
        tab.view.fit = fit;
        if let Some(z) = tab.view.fit_zoom(fit, viewport) {
            let page = tab.view.current_page(viewport);
            tab.view.zoom_to(z, [viewport[0] * 0.5, 0.0], viewport, scale);
            tab.view.centre_across(viewport);
            if fit == Fit::Page {
                tab.view.go_to(page, None, viewport, scale);
            } else {
                tab.view.apply_scroll(viewport, scale);
            }
        }
        // Split and synced: the other pane fits its own pages, then follows.
        crate::split::also(self, |s| s.fit(fit));
        tiles::sync(self);
        self.mark_dirty();
    }

    /// A pinch step about `p` (view points): only the live camera moves.
    pub fn pinch(&mut self, delta: f32, p: [f32; 2]) {
        let (viewport, scale) = (self.viewport, self.scale);
        let Some(tab) = self.tab_mut() else { return };
        if tab.view.layout.is_empty() {
            return;
        }
        // A locked count keeps the pinch to its own zoom; the grid's count is fixed.
        if tab.view.per_row_locked && tab.view.layout.arrange.grid() {
            return;
        }
        let z = tab.view.layout.zoom;
        let f0 = tab.view.pinch;
        // The grid scales freely (it lands on a count when the fingers lift).
        let grid = tab.view.layout.arrange.grid();
        let low = if grid { 0.5 } else { crate::layout::MIN_ZOOM / z };
        let f1 = (f0 * (1.0 + delta)).clamp(low, crate::layout::MAX_ZOOM / z);
        let off = tab.view.offset.get();
        let w = [(p[0] - off[0]) / f0, (p[1] - off[1]) / f0];
        tab.view.pinch = f1;
        // Drawn where it would land if it ended now (`Tab::pinched`), so the ends and the
        // centring hold it during the pinch rather than move it when it ends.
        let free = [p[0] - f1 * w[0], p[1] - f1 * w[1]];
        if grid {
            tab.view.offset.snap(free);
        } else {
            let (_, _, at) = tab.view.pinched(f1, free, p, viewport, scale);
            tab.view.offset.snap([free[0] + at[0] - p[0], free[1] + at[1] - p[1]]);
        }
        tab.view.scale.set(f1);
        tab.view.unscale.set(1.0 / f1);
        tab.view.pinch_at = Some((Instant::now(), p));
    }

    /// The pinch ended: lay out at the new zoom, keeping what's under the fingers.
    pub fn commit_pinch(&mut self) {
        let (viewport, scale) = (self.viewport, self.scale);
        let Some(tab) = self.tab_mut() else { return };
        let anchor = tab.view.pinch_at.take().map_or([viewport[0] * 0.5, viewport[1] * 0.5], |(_, p)| p);
        if (tab.view.pinch - 1.0).abs() < 1e-4 {
            return;
        }
        let (before, out) = (tab.view.place(), tab.view.pinch < 1.0);
        // Past fit page, or in the grid: the nearest layout.
        if crate::arrange::land_pinch(self, anchor) {
            crate::arrange::zoomed(self, before, out);
            return;
        }
        let Some(tab) = self.tab_mut() else { return };
        let (layout, scroll, _) = tab.view.pinched(tab.view.pinch, tab.view.offset.get(), anchor, viewport, scale);
        let (z, was) = (layout.zoom, tab.view.layout.zoom);
        tab.view.layout = layout;
        tab.view.scroll = scroll;
        tab.view.fit = Fit::None;
        tab.view.apply_scroll(viewport, scale);
        if self.trace {
            eprintln!("trace: {:>7.1} ms zoom committed at {:.0}%", process_ms(), z * 100.0);
        }
        crate::split::zoomed(self, z / was.max(1e-4));
        tiles::sync(self);
        self.mark_dirty();
        crate::arrange::zoomed(self, before, out);
    }

    pub fn go_to_page(&mut self, page: usize, top: Option<f32>) {
        self.goto_open = false;
        let (viewport, scale) = (self.viewport, self.scale);
        if let Some(tab) = self.tab_mut() {
            tab.view.go_to(page, top, viewport, scale);
        }
        crate::edit::bookmarks::clear_selection(self);
        crate::split::moved(self);
        tiles::jumped(self);
        self.mark_dirty();
    }

    /// Pages whose OCR state changed: redraw; a search in their document runs again to take
    /// in the new words.
    fn on_recognised(&mut self, pages: &[(u64, usize)]) {
        let done: Vec<(u64, usize)> = pages.iter().copied().filter(|k| matches!(self.ocr.state(k.0, k.1), Some(crate::ocr::State::Done(n)) if n > 0)).collect();
        if done.is_empty() {
            return;
        }
        let active = self.tab().and_then(|t| t.doc.as_ref().map(|d| d.id()));
        for k in &done {
            self.prefetched.remove(k);
        }
        if let Some(id) = active
            && done.iter().any(|k| k.0 == id)
            && let Some(q) = self.tab().map(|t| t.search.query.clone())
            && !q.trim().is_empty()
        {
            self.start_search(q);
        }
    }

    // ---- Selection ----

    pub fn select_all(&mut self) {
        let pages = self.edit.pages_focused && crate::edit::pages::open(self);
        let Some(tab) = self.tab_mut() else { return };
        let n = tab.view.layout.len();
        if n == 0 {
            return;
        }
        // With the keyboard on the thumbnails: every page.
        if pages {
            tab.edit.selected = (0..n).collect();
            return;
        }
        let end = TextPos::new(n - 1, usize::MAX);
        tab.view.selection = Some(Selection { anchor_start: TextPos::new(0, 0), anchor_end: end, focus: end, granularity: reader_core::Granularity::Char });
    }

    /// Copy the selection; the text is gathered on a worker (a whole-book selection reads
    /// every page) and lands on the clipboard from `poll`.
    pub fn copy(&mut self) {
        let Some(tab) = self.tab() else { return };
        let (Some(doc), Some(sel)) = (tab.doc.clone(), tab.view.selection) else { return };
        if sel.is_empty() {
            return;
        }
        // The text is what's copied now: a paste no longer falls back to an image copied before.
        self.edit.pi.clip = None;
        let (tx, rx) = channel();
        self.copy_rx = Some(rx);
        let waker = self.waker.clone();
        let _ = crate::background::spawn("copy", move || {
            if let Ok(text) = doc.selection_text(&sel) {
                let _ = tx.send(text);
                if let Some(w) = waker {
                    w();
                }
            }
        });
    }

    /// The selection as Markdown (`reader-export`): headings, lists, code, emphasis and links.
    pub fn copy_markdown(&mut self) {
        let Some(tab) = self.tab() else { return };
        let (Some(doc), Some(sel)) = (tab.doc.clone(), tab.view.selection) else { return };
        if sel.is_empty() {
            return;
        }
        // The text is what's copied now: a paste no longer falls back to an image copied before.
        self.edit.pi.clip = None;
        let (tx, rx) = channel();
        self.copy_rx = Some(rx);
        let waker = self.waker.clone();
        let _ = crate::background::spawn("copy", move || {
            if let Ok(text) = reader_export::selection_markdown(&doc, &sel, &reader_core::CancelToken::new()) {
                let _ = tx.send(text);
                if let Some(w) = waker {
                    w();
                }
            }
        });
    }

    // ---- Search ----

    pub fn start_search(&mut self, query: String) {
        self.start_search_in(self.active, query);
    }

    pub fn start_search_in(&mut self, i: usize, query: String) {
        let (waker, trace, viewport) = (self.waker.clone(), self.trace, self.viewport);
        let Some(tab) = self.tabs.get_mut(i) else { return };
        let from = tab.view.current_page(viewport);
        tab.search.stop();
        let mut shown = std::mem::replace(&mut tab.search, crate::tab::Search::new(query.clone()));
        // What the old search showed runs again here, so its stale flag is cleared with it.
        shown.stale = false;
        let Some(doc) = tab.doc.clone() else { return };
        if query.trim().is_empty() {
            return;
        }
        let q = match Query::new(&query, SearchOptions::default()) {
            Ok(q) => q,
            Err(e) => {
                tab.search.error = Some(e.to_string());
                tab.search.done = true;
                return;
            }
        };
        let (tx, rx) = channel();
        let cancel = CancelToken::new();
        tab.search.rx = Some(rx);
        tab.search.cancel = Some(cancel.clone());
        if trace {
            eprintln!("trace: {:>7.1} ms search started {query:?} from page {}", process_ms(), from + 1);
        }
        let wake = move || {
            if let Some(w) = &waker {
                w();
            }
        };
        // Rectangles for the pages the view asks for (on screen), one page at a time.
        {
            let (doc, q, tx, cancel, wake) = (doc.clone(), q.clone(), tx.clone(), cancel.clone(), wake.clone());
            let lane = crate::background::Lane::new("search-resolve", move |page: usize| {
                reader_core::memtag::set(reader_core::memtag::Tag::Index);
                if cancel.is_cancelled() {
                    return false;
                }
                let hits = doc.find_on_page(page, &q, usize::MAX).and_then(|(_, m)| doc.resolve_matches(page, &m)).unwrap_or_default();
                if tx.send(SearchMsg::Resolved(page, hits)).is_err() {
                    return false;
                }
                wake();
                true
            })
            .expect("spawn search resolve");
            tab.search.resolve = Some(lane);
        }
        // The last query's hits, count and buttons stay until this one has something to show.
        let next = std::mem::replace(&mut tab.search, shown);
        tab.search.next = Some((Box::new(next), Instant::now()));
        // Matches on all cores, from the page on screen on, streamed in order.
        crate::background::spawn("search", move || {
                reader_core::memtag::set(reader_core::memtag::Tag::Index);
                let req = FindRequest { start: from, ..FindRequest::new(q) };
                let (mut found, mut pages, mut first) = (0usize, 0usize, false);
                let done = doc.find(&req, &cancel, |e| {
                    let msg = match e {
                        FindEvent::Page(p) => {
                            if trace {
                                found += p.count;
                                pages += 1;
                                // The search starts at the page on screen, so its first hit is
                                // also the first from that page.
                                if !std::mem::replace(&mut first, true) {
                                    eprintln!("trace: {:>7.1} ms search first hit on page {}", process_ms(), p.page + 1);
                                    if p.page >= from {
                                        eprintln!("trace: {:>7.1} ms search first hit from page {} on page {}", process_ms(), from + 1, p.page + 1);
                                    }
                                }
                            }
                            SearchMsg::Page(p)
                        }
                        FindEvent::Progress(p) => SearchMsg::Progress(p),
                    };
                    let ok = tx.send(msg).is_ok();
                    wake();
                    ok
                });
                if trace {
                    let how = if done.is_ok() { "done" } else { "stopped" };
                    eprintln!("trace: {:>7.1} ms search {how} {query:?}: {found} hits on {pages} pages", process_ms());
                }
                let _ = tx.send(SearchMsg::Done);
                wake();
            })
            .expect("spawn search");
    }

    fn drain_search(&mut self) -> bool {
        let Some(tab) = self.tab_mut() else { return false };
        let search = tab.search.next.as_ref().map_or(&tab.search, |(next, _)| &**next);
        let Some(rx) = &search.rx else { return false };
        let mut msgs = Vec::new();
        while let Ok(m) = rx.try_recv() {
            msgs.push(m);
        }
        if msgs.is_empty() {
            return false;
        }
        // A new query's results replace the last one's in one frame, once it has a page of
        // matches or is done, or after 150 ms (DESIGN.md: keep the current view while the next
        // gets ready). Cleared when it started, the frame before its first page showed no hits,
        // no count and the find bar without its buttons: a flash on every keystroke. Progress
        // dropped meanwhile is cumulative; the next one carries it.
        if let Some((_, at)) = &tab.search.next
            && at.elapsed() < Duration::from_millis(150)
            && !msgs.iter().any(|m| matches!(m, SearchMsg::Page(_) | SearchMsg::Done))
        {
            return false;
        }
        if let Some((next, _)) = tab.search.next.take() {
            tab.search = *next;
        }
        let vis = tab.view.vis.first..=tab.view.vis.last;
        let page_count = tab.view.layout.len();
        let mut first_page = false;
        for m in msgs {
            match m {
                SearchMsg::Page(p) => {
                    if p.page >= page_count {
                        continue;
                    }
                    first_page |= tab.search.pages.is_empty();
                    tab.search.pages.insert(p.page, p.count);
                    if vis.contains(&p.page) {
                        tab.search.want(p.page);
                    }
                }
                SearchMsg::Progress(p) => tab.search.progress = p,
                SearchMsg::Resolved(page, hits) => {
                    if page < page_count {
                        tab.search.resolved.insert(page, hits);
                    }
                }
                SearchMsg::Done => tab.search.done = true,
            }
        }
        // The first hit at or after the page on screen (the search starts there).
        if first_page && tab.search.current.is_none() {
            self.next_hit(true);
        }
        true
    }

    /// Go to the next (or previous) hit, wrapping; its page's rectangles are resolved here if
    /// the worker hasn't yet, to scroll to it.
    pub fn next_hit(&mut self, forward: bool) {
        let (viewport, scale, trace) = (self.viewport, self.scale, self.trace);
        let Some(tab) = self.tab_mut() else { return };
        let here = tab.spot();
        let pages = &tab.search.pages;
        let (Some((&first, _)), Some((&last, &last_n))) = (pages.first_key_value(), pages.last_key_value()) else { return };
        let next = match tab.search.current {
            None => {
                let page = tab.view.current_page(viewport);
                (pages.range(page..).next().map_or(first, |(p, _)| *p), 0)
            }
            Some((p, k)) if forward => match pages.get(&p) {
                Some(&n) if k + 1 < n => (p, k + 1),
                _ => (pages.range(p + 1..).next().map_or(first, |(p, _)| *p), 0),
            },
            Some((p, k)) => match k.checked_sub(1) {
                Some(k) if pages.contains_key(&p) => (p, k),
                _ => pages.range(..p).next_back().map_or((last, last_n.saturating_sub(1)), |(p, n)| (*p, n.saturating_sub(1))),
            },
        };
        tab.search.current = Some(next);
        tab.search.back = !forward;
        let (p, k) = next;
        if trace {
            eprintln!("trace: {:>7.1} ms jump to hit on page {}", process_ms(), p + 1);
        }
        let jump = Some((p, Instant::now(), false));
        if !tab.search.resolved.contains_key(&p)
            && let (Some(doc), Ok(q)) = (tab.doc.clone(), Query::new(&tab.search.query, SearchOptions::default()))
        {
            let t = Instant::now();
            let hits = doc.find_on_page(p, &q, usize::MAX).and_then(|(_, m)| doc.resolve_matches(p, &m)).unwrap_or_default();
            tab.search.put(p, hits);
            if trace {
                eprintln!("trace: {:>7.1} ms hit page {} resolved on the UI thread in {:.1} ms", process_ms(), p + 1, t.elapsed().as_secs_f64() * 1e3);
            }
        }
        let Some(h) = tab.search.resolved.get(&p).and_then(|v| v.get(k)).cloned() else { return };
        if let Some(r) = h.rects.first()
            && let (Some(&page_top), Some(&page_left)) = (tab.view.layout.tops.get(h.page), tab.view.layout.lefts.get(h.page))
        {
            let top = page_top + r.y0 * tab.view.layout.zoom;
            let bottom = page_top + r.y1 * tab.view.layout.zoom;
            if top < tab.view.scroll[1] || bottom > tab.view.scroll[1] + viewport[1] {
                tab.view.scroll[1] = top - viewport[1] * 0.35;
            }
            let x0 = page_left + r.x0 * tab.view.layout.zoom;
            if x0 < tab.view.scroll[0] || x0 > tab.view.scroll[0] + viewport[0] {
                tab.view.scroll[0] = x0 - viewport[0] * 0.3;
            }
            tab.view.apply_scroll(viewport, scale);
            if trace {
                eprintln!("trace: hit {p}/{k} -> scroll {:?} origin {}", tab.view.scroll, tab.view.origin_y);
            }
            crate::nav::searched(tab, here, trace);
        }
        self.jump = jump;
        crate::split::moved(self);
        tiles::jumped(self);
    }
}
