//! Open tabs, each tab's page and zoom, saved off the UI thread and restored on launch.

use reader_core::tabs::{TabGroup, TabLayout};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const VERSION: u32 = 1;

/// Settings ▸ General: whether a launch brings back the tabs left open (on by default).
const REOPEN: &str = "reopen-documents";

pub fn reopens() -> bool {
    crate::config::switch(REOPEN).unwrap_or(true)
}

/// The switch turned: the session saved again, with the tabs or without them.
pub fn set_reopens(s: &mut crate::app::App, on: bool) {
    crate::config::set(REOPEN, (!on).then_some(false));
    s.mark_dirty();
}

/// The saved session as a launch uses it: without its tabs (nor their split) when they don't
/// reopen, and without the files closed last when none are kept. Unsaved changes don't live
/// here: a crash's are offered back from their journals either way (recovery.rs).
pub fn for_launch(mut s: Session) -> Session {
    if !reopens() {
        (s.tabs, s.split, s.active) = (Vec::new(), None, 0);
    }
    if !crate::recents::enabled() {
        (s.recent, s.recent_meta) = (Vec::new(), Vec::new());
    }
    s
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SavedTab {
    pub path: PathBuf,
    /// 0-based page at the top of the view, and how far down it the view starts (0..1).
    pub page: usize,
    pub page_offset: f32,
    pub zoom: f32,
    /// `"width"`, `"page"` or `"none"`.
    pub fit: String,
    /// Pages per row (1, 2, 4, 8 or 16), and the spread options the reader chose (unset: as
    /// the file asks).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub per_row: u8,
    /// Whether the reader locked `per_row` (false: Auto, zooming steps between counts).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_row_locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r2l: Option<bool>,
    /// The tab group it belongs to, if any (`Session::tab_groups`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u64>,
    /// The second view of a document split against itself (`Session::split`): its camera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<Box<SavedTab>>,
}

/// Two panes (split.rs): their tabs (indices in `Session::tabs`, the same twice for one
/// document split against itself), which is focused, stacked or side by side, the left (top)
/// pane's share, and the sync offset (pages, page widths) when locked.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SavedSplit {
    pub tabs: [usize; 2],
    pub focus: usize,
    pub stacked: bool,
    pub ratio: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync: Option<[f32; 2]>,
    /// A comparison: left old, right new (it runs again on launch).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub compare: bool,
}

fn one() -> u8 {
    1
}

fn tab_layout_default(l: &TabLayout) -> bool {
    *l == TabLayout::default()
}

fn is_one(n: &u8) -> bool {
    *n == 1
}

impl SavedTab {
    pub fn restore(&self) -> crate::tab::Restore {
        let per_row = if crate::layout::Arrange::COUNTS.contains(&self.per_row) { self.per_row } else { 1 };
        crate::tab::Restore { page: self.page, page_offset: self.page_offset, zoom: self.zoom, per_row, per_row_locked: self.per_row_locked, cover: self.cover, r2l: self.r2l }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Session {
    pub version: u32,
    pub active: usize,
    pub sidebar: bool,
    /// The sidebar panel the reader prefers (`"outline"`, `"layers"`, or empty for Pages).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sidebar_panel: String,
    pub tabs: Vec<SavedTab>,
    /// Files closed most recently, newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent: Vec<PathBuf>,
    /// What the start screen shows of them (recents.rs), by path: a list beside `recent` rather
    /// than in it, so a build from before it still reads the session.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recent_meta: Vec<RecentMeta>,
    /// Outline entries the reader folded or unfolded, per document, newest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folds: Vec<Folds>,
    /// Documents left in reading mode, newest first: they reopen in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reading: Vec<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<SavedSplit>,
    /// The last split of two documents was left synced: the next one starts so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sync_two: bool,
    /// The Settings page last open (its id), opened first next time.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub settings_page: String,
    /// The tab strip's layout (vertical or horizontal tabs, the rail's width and pinning).
    #[serde(default, skip_serializing_if = "tab_layout_default")]
    pub tab_layout: TabLayout,
    /// The tab groups, in the order they were made.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tab_groups: Vec<TabGroup>,
    /// The window as it was left: it opens there again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<SavedWindow>,
    /// The view the reader last chose: a document opened for the first time starts in it, as
    /// most readers do (Preview, Evince, SumatraPDF), rather than at the fit to width.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<LastView>,
}

/// The window's place when it isn't maximized, as Rune reports it (`rune::WindowPlacement`,
/// physical pixels): the frame's top-left, the content's size and the display's scale, and
/// whether it was maximized over it, so that un-maximizing later goes back to that place.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SavedWindow {
    #[serde(default)]
    pub position: (i32, i32),
    #[serde(default)]
    pub size: (u32, u32),
    #[serde(default)]
    pub scale: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub maximized: bool,
}

impl SavedWindow {
    /// The place to keep: while maximized, the one un-maximizing returns to (Windows keeps it).
    pub fn of(p: &rune::WindowPlacement) -> SavedWindow {
        let (position, size) = p.restore.unwrap_or((p.position, p.content_size));
        SavedWindow { position, size, scale: p.scale, maximized: p.maximized }
    }

    /// The place to reopen at (`rune::App::window_placement`).
    pub fn placement(&self) -> rune::WindowPlacement {
        rune::WindowPlacement { position: self.position, content_size: self.size, scale: self.scale, maximized: self.maximized, ..Default::default() }
    }

    /// The content's size in points: the window's size as it opens.
    pub fn size_points(&self) -> (f32, f32) {
        self.placement().logical_content_size()
    }

    /// A place worth restoring: a real scale, and at least the window's minimum size.
    pub fn valid(&self) -> bool {
        let (w, h) = self.size_points();
        self.scale.is_finite() && self.scale > 0.0 && w >= 480.0 && h >= 360.0
    }
}

/// The fit, zoom and pages per row of the view last used (`SavedTab`'s, without a place).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct LastView {
    #[serde(default)]
    pub fit: String,
    #[serde(default)]
    pub zoom: f32,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub per_row: u8,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub per_row_locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<bool>,
}

impl LastView {
    /// A new document's start: its first page, in this view (right to left as the file asks).
    pub fn restore(&self) -> crate::tab::Restore {
        let per_row = if crate::layout::Arrange::COUNTS.contains(&self.per_row) { self.per_row } else { 1 };
        crate::tab::Restore { page: 0, page_offset: 0.0, zoom: if self.zoom.is_finite() && self.zoom > 0.0 { self.zoom } else { 1.0 }, per_row, per_row_locked: self.per_row_locked, cover: self.cover, r2l: None }
    }

    pub fn fit(&self) -> crate::tab::Fit {
        crate::tab::Fit::parse(&self.fit)
    }
}

/// A recent file's page count and its thumbnail's name (recents.rs), as it was when it closed.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct RecentMeta {
    pub path: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pages: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
}

/// A document's outline entries whose open state the reader changed from the file's (rows in
/// the sidebar's order), kept while the outline has `rows` entries.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Folds {
    pub path: PathBuf,
    pub rows: usize,
    pub changed: Vec<u32>,
}

pub fn file(state_dir: &Path) -> PathBuf {
    state_dir.join("session.json")
}

pub fn load(state_dir: &Path) -> Option<Session> {
    let bytes = std::fs::read(file(state_dir)).ok()?;
    let s: Session = match serde_json::from_slice(&bytes) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("the saved session in {} doesn't read, starting without it: {e}", file(state_dir).display());
            return None;
        }
    };
    tracing::debug!("restoring {} tab(s)", s.tabs.len());
    Some(s)
}

/// Write atomically (temp file and rename). Call off the UI thread, or at quit.
pub fn save(state_dir: &Path, s: &Session) -> std::io::Result<()> {
    // A temporary file under a random name, created new: never one a fixed name lets someone
    // plant ahead (a symlink there would be written through), nor one two instances share.
    reader_core::private::dir(state_dir)?;
    reader_core::private::write(&file(state_dir), &serde_json::to_vec_pretty(s).map_err(std::io::Error::other)?)
}

/// The saved session for a launch (`for_launch`). One that still keeps what the settings now say
/// not to (turned off in a settings file edited or copied while the app was closed) is written
/// again without it rather than left on disk until the next save: here, before any later save
/// could be overtaken by it, and only that once (a few kilobytes).
pub fn load_for_launch(state_dir: &Path) -> Option<Session> {
    let s = load(state_dir)?;
    let stale = (!reopens() && (!s.tabs.is_empty() || s.split.is_some())) || (!crate::recents::enabled() && (!s.recent.is_empty() || !s.recent_meta.is_empty()));
    let s = for_launch(s);
    if stale {
        save_or_log(state_dir, &s);
    }
    Some(s)
}

pub fn save_or_log(state_dir: &Path, s: &Session) {
    if let Err(e) = save(state_dir, s) {
        tracing::warn!("can't save the session in {}: {e}", state_dir.display());
    }
}

/// Browser-only UI flags from the session (`sidebar`, `sidebar_panel`, `sync_two`,
/// `settings_page`, `tab_layout`). Never stores documents, file paths, recent files, tabs, tab
/// groups, outline folds or reading-mode document lists.
#[cfg(target_arch = "wasm32")]
type WebUi = (bool, String, bool, String, TabLayout);

#[cfg(target_arch = "wasm32")]
static LAST_WEB_UI: std::sync::Mutex<Option<WebUi>> = std::sync::Mutex::new(None);

#[cfg(target_arch = "wasm32")]
pub fn load_web() -> Option<Session> {
    let st = crate::config::state();
    let sidebar = st.get::<bool>("sidebar").unwrap_or(false);
    let sidebar_panel = st.get::<String>("sidebar_panel").unwrap_or_default();
    let sync_two = st.get::<bool>("sync_two").unwrap_or(false);
    let settings_page = st.get::<String>("settings_page").unwrap_or_default();
    let tab_layout = st.get::<TabLayout>("tab_layout").unwrap_or_default();
    *LAST_WEB_UI.lock().unwrap_or_else(|e| e.into_inner()) = Some((sidebar, sidebar_panel.clone(), sync_two, settings_page.clone(), tab_layout));
    if !sidebar && sidebar_panel.is_empty() && !sync_two && settings_page.is_empty() && tab_layout == TabLayout::default() {
        return None;
    }
    Some(Session { version: VERSION, sidebar, sidebar_panel, sync_two, settings_page, tab_layout, ..Default::default() })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_web() -> Option<Session> {
    None
}

/// Persists only the non-document UI flags in the browser when one of them actually changed,
/// so scrolling or zooming a document never touches `localStorage`.
#[cfg(target_arch = "wasm32")]
pub fn save_web_ui(sidebar: bool, sidebar_panel: String, sync_two: bool, settings_page: String, tab_layout: TabLayout) {
    let next = (sidebar, sidebar_panel, sync_two, settings_page, tab_layout);
    let prev = {
        let mut last = LAST_WEB_UI.lock().unwrap_or_else(|e| e.into_inner());
        if last.as_ref() == Some(&next) {
            return;
        }
        last.replace(next.clone())
    };
    let mut st = crate::config::state();
    if prev.as_ref().is_none_or(|p| p.0 != next.0) {
        let _ = st.set("sidebar", &next.0);
    }
    if prev.as_ref().is_none_or(|p| p.1 != next.1) {
        let _ = st.set("sidebar_panel", &next.1);
    }
    if prev.as_ref().is_none_or(|p| p.2 != next.2) {
        let _ = st.set("sync_two", &next.2);
    }
    if prev.as_ref().is_none_or(|p| p.3 != next.3) {
        let _ = st.set("settings_page", &next.3);
    }
    if prev.as_ref().is_none_or(|p| p.4 != next.4) {
        let _ = st.set("tab_layout", &next.4);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_web_ui(_sidebar: bool, _sidebar_panel: String, _sync_two: bool, _settings_page: String, _tab_layout: TabLayout) {}

// Its one test plants a Unix symlink.
#[cfg(all(test, unix))]
mod layout_tests {
    use super::*;

    /// A symlink planted where a fixed temporary name would go is never written through, and the
    /// session still saves (and saves again over itself).
    #[cfg(unix)]
    #[test]
    fn saving_never_writes_through_a_planted_link() {
        let dir = std::env::temp_dir().join(format!("reader-session-{}", std::process::id()));
        let state = dir.join("state");
        std::fs::create_dir_all(&state).unwrap();
        let victim = dir.join("victim");
        std::fs::write(&victim, b"keep").unwrap();
        std::os::unix::fs::symlink(&victim, state.join("session.json.tmp")).unwrap();
        let s = Session { version: VERSION, ..Default::default() };
        save(&state, &s).unwrap();
        save(&state, &s).unwrap();
        let victim_after = std::fs::read(&victim).unwrap();
        let back = load(&state);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(victim_after, b"keep", "the link's target was overwritten");
        assert_eq!(back, Some(s));
    }

}

#[cfg(test)]
mod saved_tests {
    use super::*;

    /// #522, #529: a session saved before the switches were turned off (in a settings file
    /// edited while the app was closed) loses the recent files and tabs on disk at the launch,
    /// not only on screen.
    #[test]
    fn a_launch_with_the_switches_off_scrubs_the_saved_session() {
        let state = std::env::temp_dir().join(format!("reader-session-scrub-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&state);
        let old = Session { version: VERSION, tabs: vec![SavedTab { path: "/a.pdf".into(), ..Default::default() }], recent: vec!["/b.pdf".into()], ..Default::default() };
        save(&state, &old).unwrap();
        crate::config::with_test("version = 1\n", || assert_eq!(load_for_launch(&state), Some(old.clone())));
        assert_eq!(load(&state), Some(old), "the defaults rewrote the session");
        crate::config::with_test("version = 1\nreopen-documents = false\nrecent-files = false\n", || {
            let s = load_for_launch(&state).unwrap();
            assert!(s.tabs.is_empty() && s.recent.is_empty());
        });
        let on_disk = load(&state).unwrap();
        let _ = std::fs::remove_dir_all(&state);
        assert!(on_disk.tabs.is_empty() && on_disk.recent.is_empty());
    }

    fn tab(per_row: u8, per_row_locked: bool) -> SavedTab {
        SavedTab { per_row, per_row_locked, zoom: 0.25, ..Default::default() }
    }

    /// A locked count survives a round trip, and a session written before it existed reads as
    /// Auto (one page per row, unlocked).
    #[test]
    fn a_locked_count_round_trips_and_older_sessions_read_as_auto() {
        for (n, locked) in [(1, true), (2, true), (1, false), (8, true)] {
            let s = Session { version: VERSION, tabs: vec![tab(n, locked)], ..Default::default() };
            let bytes = serde_json::to_vec(&s).unwrap();
            let back: Session = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(back, s);
            assert_eq!((back.tabs[0].per_row, back.tabs[0].per_row_locked), (n, locked));
            assert_eq!(back.tabs[0].restore().per_row_locked, locked);
        }
        let older: Session = serde_json::from_slice(br#"{"version":1,"active":0,"sidebar":false,"tabs":[{"path":"a.pdf","page":0,"page_offset":0.0,"zoom":1.0,"fit":"width"}]}"#).unwrap();
        assert_eq!((older.tabs[0].per_row, older.tabs[0].per_row_locked), (1, false));
    }
}
