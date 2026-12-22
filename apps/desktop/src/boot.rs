//! The first milliseconds: before Rune builds its event loop or window, `main` reads the
//! session, opens the document the first frame will show and queues that view's renders, so
//! its pixels are ready when the first frame is built. Everything else (other tabs, outline,
//! text, OCR) waits until the first page is on screen.

use crate::app::{Opened, RENDER_BUDGET};
use crate::session::{self, Session};
use crate::tab::{Fit, Restore};
use reader_core::{PageRenderer, PageTheme};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use rune::time::Instant;

/// A tab the launch will show, in order.
pub struct BootTab {
    pub group: Option<u64>,
    pub id: u64,
    pub path: PathBuf,
    pub fit: Fit,
    pub restore: Option<Restore>,
    /// Its document is already being opened.
    pub started: bool,
    /// The second view of a document split against itself.
    pub second: Option<crate::session::SavedTab>,
}

pub struct Boot {
    pub tab_layout: reader_core::tabs::TabLayout,
    pub tab_groups: Vec<reader_core::tabs::TabGroup>,
    pub renderer: Arc<PageRenderer>,
    pub tx: Sender<Opened>,
    pub rx: Mutex<Option<Receiver<Opened>>>,
    pub tabs: Mutex<Vec<BootTab>>,
    pub active: usize,
    pub sidebar: bool,
    pub sidebar_panel: String,
    pub recent: Vec<PathBuf>,
    pub recent_meta: Vec<crate::session::RecentMeta>,
    pub folds: Vec<crate::session::Folds>,
    pub reading: Vec<PathBuf>,
    /// The split the session left, and whether the next split of two documents starts synced.
    pub split: Option<crate::session::SavedSplit>,
    pub sync_two: bool,
    /// The Settings page last open.
    pub settings_page: String,
    /// The window as the session left it, and the view last used (`session::LastView`).
    pub window: Option<crate::session::SavedWindow>,
    pub view: Option<crate::session::LastView>,
}

static BOOT: OnceLock<Boot> = OnceLock::new();
/// The size the window opens at: the session's, read in `start`.
static WINDOW_SIZE: OnceLock<(f32, f32)> = OnceLock::new();

/// The window's size as it opens: as the session left it, else `WINDOW`.
pub fn window_size() -> (f32, f32) {
    WINDOW_SIZE.get().copied().unwrap_or(crate::WINDOW)
}

/// Where the window reopens: as the session left it (`rune::App::window_placement`).
pub fn placement() -> Option<rune::WindowPlacement> {
    get()?.window.map(|w| w.placement())
}
static WAKER: Mutex<Option<rune::Waker>> = Mutex::new(None);

pub fn get() -> Option<&'static Boot> {
    BOOT.get()
}

/// Wake the UI (once Rune has given the app its waker).
pub fn wake() {
    if let Some(w) = WAKER.lock().unwrap().as_ref() {
        w();
    }
}

pub fn set_waker(w: rune::Waker) {
    *WAKER.lock().unwrap() = Some(w);
}

/// The viewer's size before the first layout: the window as it opens, less the chrome.
pub fn viewport_guess(sidebar: bool, tabs: reader_core::tabs::TabLayout) -> [f32; 2] {
    let (w, h) = window_size();
    crate::chrome::viewport_in((w - crate::rail::reserved(tabs, w), h), sidebar, false, crate::tools::large_icons_configured())
}

/// The display scale the first frame is planned for (Rune reports the real one on the first
/// poll; a different one re-plans): the primary display's, as Rune reads it (Windows and macOS
/// before the window; Linux once the display connection is open, so in `init` but not before
/// `run`), else 2, as on most Macs. A wrong guess had the first document recorded and drawn
/// twice, at 2 and then at the real scale (1, 1.25 or 1.5 on most Windows and Linux displays).
pub fn scale_guess() -> f32 {
    rune::primary_display_scale().unwrap_or(2.0)
}

/// The files the command line names. Rune's own flags and their values (`--window-script FILE`)
/// and other options aren't, nor AppKit's defaults and their values (`-AppleLanguages "(de)"`,
/// `-NSRequiresAquaSystemAppearance YES`: a capital after one dash), which were opened as files.
/// After `--` every argument is a file: Windows' open command passes it so (`"…exe" -- "%1"`),
/// and a file may be named like an option.
pub fn file_args(extra: &[String]) -> Vec<&str> {
    let end = extra.iter().position(|a| a == "--").unwrap_or(extra.len());
    let mut files = Vec::new();
    let mut args = extra[..end].iter();
    while let Some(a) = args.next() {
        if a == "--synctex-forward" || a.strip_prefix('-').is_some_and(|f| f.starts_with(|c: char| c.is_ascii_uppercase())) {
            args.next();
        } else if !a.starts_with("--") {
            files.push(a.as_str());
        }
    }
    files.extend(extra.iter().skip(end + 1).map(String::as_str));
    files.retain(|a| !file_uri(a.as_ref()));
    files
}

// On Linux Rune also delivers local file URIs, decoded, to on_open_files. Don't add
// a second tab for the literal URI from the command line or a forwarded launch.
fn file_uri(arg: &std::ffi::OsStr) -> bool {
    cfg!(target_os = "linux") && arg.to_str().and_then(|s| rune::clipboard::uri_list::file_path(s.as_bytes())).is_some()
}

/// Only ordinary window launches share a session. Rune tools and scripts run independently;
/// Explorer passes `--` before the path, so a file named like an option is still a file.
/// Claim before restoring tabs: Rune serializes socket/pipe ownership and queues launches
/// that arrive before the window registers its argument handler.
#[cfg(any(windows, target_os = "linux"))]
pub fn primary() -> bool {
    // An editor's forward search goes to the window that's open, as a file does.
    let tool = |a: &std::ffi::OsString| a.as_encoded_bytes().starts_with(b"--") && !a.as_encoded_bytes().starts_with(b"--synctex-");
    if rune::is_headless() || std::env::args_os().skip(1).take_while(|a| a != "--").any(|a| tool(&a)) {
        return true;
    }
    let id = crate::brand::BUNDLE_ID;
    // Portable copies and isolated profiles keep their own tabs.
    if let Some(root) = std::env::var_os(rune::dirs::ROOT_ENV) {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        root.hash(&mut hash);
        return rune::single_instance(&format!("{id}.{:016x}", hash.finish()));
    }
    rune::single_instance(id)
}

#[cfg(any(windows, target_os = "linux"))]
pub fn open_args(app: &mut crate::app::App, launch: rune::LaunchArgs) -> bool {
    let cwd = launch.cwd.unwrap_or_default();
    let background = launch.args.iter().take_while(|a| *a != "--").any(|a| a == "--synctex-background");
    let handled_synctex = crate::synctex::handle_launch_args(&launch.args, &cwd);
    let mut files = false;
    let mut iter = launch.args.into_iter();
    while let Some(arg) = iter.next() {
        if !files && arg == "--" {
            files = true;
        } else if !files && arg == "--synctex-forward" {
            let _ = iter.next();
        } else if !file_uri(&arg) && (files || !arg.as_encoded_bytes().starts_with(b"--")) {
            app.open_path(cwd.join(arg));
        }
    }
    !handled_synctex || !background
}

/// Called first thing in `main` (not for headless runs, which open synchronously).
pub fn start(session_on: bool) {
    let args: Vec<PathBuf> = file_args(rune::extra_args()).into_iter().map(|a| std::fs::canonicalize(a).unwrap_or_else(|_| PathBuf::from(a))).collect();
    let sess: Option<Session> = if session_on {
        crate::app::app_dirs().and_then(|d| session::load_for_launch(d.state())).or_else(session::load_web)
    } else {
        None
    };
    let window = sess.as_ref().and_then(|s| s.window).filter(crate::session::SavedWindow::valid);
    if let Some(w) = window {
        let _ = WINDOW_SIZE.set(w.size_points());
    }
    let view = sess.as_ref().and_then(|s| s.view.clone());
    let sidebar = sess.as_ref().is_some_and(|s| s.sidebar);
    let (mut tabs, active) = plan(sess.as_ref(), args, view.as_ref());
    let renderer = Arc::new(crate::background::page_renderer(RENDER_BUDGET));
    let (tx, rx) = channel();
    let split = sess.as_ref().and_then(|s| s.split.clone());
    if let Some(t) = tabs.get_mut(active) {
        t.started = true;
        // In a split, the first page renders for its pane.
        let guess = viewport_guess(sidebar, sess.as_ref().map(|s| s.tab_layout).unwrap_or_default());
        let viewport = split.as_ref().filter(|sp| sp.tabs[sp.focus.min(1)] == active).map_or(guess, |sp| crate::split::guess(guess, sp));
        open(t.id, t.path.clone(), Some((t.fit, t.restore, viewport, scale_guess(), crate::tab::default_page_theme())), renderer.clone(), tx.clone());
    }
    let sidebar_panel = sess.as_ref().map(|s| s.sidebar_panel.clone()).unwrap_or_default();
    let sync_two = sess.as_ref().is_some_and(|s| s.sync_two);
    let settings_page = sess.as_ref().map(|s| s.settings_page.clone()).unwrap_or_default();
    let (recent, recent_meta, folds, reading, tab_layout, tab_groups) = sess.map(|s| (s.recent, s.recent_meta, s.folds, s.reading, s.tab_layout, s.tab_groups)).unwrap_or_default();
    let _ = BOOT.set(Boot { tab_layout, tab_groups, renderer, tx, rx: Mutex::new(Some(rx)), tabs: Mutex::new(tabs), active, sidebar, sidebar_panel, recent, recent_meta, folds, reading, split, sync_two, settings_page, window, view });
}

/// The tabs a launch shows, in order, and the one in front: the session's (none when they don't
/// reopen, `session::for_launch`), then each file the launch was given that isn't among them, in
/// the view last used (`session::LastView`). The last file given comes to the front.
fn plan(sess: Option<&Session>, args: Vec<PathBuf>, view: Option<&crate::session::LastView>) -> (Vec<BootTab>, usize) {
    let mut tabs: Vec<BootTab> = Vec::new();
    let mut active = 0;
    let mut next = 1u64;
    if let Some(s) = sess {
        for t in &s.tabs {
            tabs.push(BootTab {
                id: next,
                group: t.group,
                path: t.path.clone(),
                fit: Fit::parse(&t.fit),
                restore: Some(t.restore()),
                started: false,
                second: t.second.as_deref().cloned(),
            });
            next += 1;
        }
        active = s.active.min(tabs.len().saturating_sub(1));
    }
    for a in args {
        match tabs.iter().position(|t| t.path == a) {
            Some(i) => active = i,
            None => {
                let (fit, restore) = view.map_or((Fit::Width, None), |v| (v.fit(), Some(v.restore())));
                tabs.push(BootTab { id: next, group: None, path: a, fit, restore, started: false, second: None });
                next += 1;
                active = tabs.len() - 1;
            }
        }
    }
    (tabs, active)
}

type Prerender = (Fit, Option<Restore>, [f32; 2], f32, PageTheme);

/// Open a document on a worker: send it as soon as it parses (queuing its first view's renders
/// when `prerender` says how it will be shown), then its outline.
pub fn open(id: u64, path: PathBuf, prerender: Option<Prerender>, renderer: Arc<PageRenderer>, tx: Sender<Opened>) {
    crate::background::spawn("open", move || {
        reader_core::memtag::set(reader_core::memtag::Tag::Open);
        open_now(id, path, prerender, renderer, tx)
    }).expect("spawn open");
}

pub fn open_now(id: u64, path: PathBuf, prerender: Option<Prerender>, renderer: Arc<PageRenderer>, tx: Sender<Opened>) {
    let t0 = Instant::now();
    crate::launch::mark("doc.open.begin");
    #[cfg(feature = "fs")]
    let stamp = crate::files::watch::Stamp::read(&path);
    let result = crate::files::open_tab(&path, crate::edit::document::password(&path).as_deref());
    crate::launch::mark("doc.open.done");
    let ms = t0.elapsed().as_secs_f32() * 1000.0;
    match &result {
        Ok(doc) => tracing::debug!("opened {} ({} pages) in {ms:.1} ms", path.display(), doc.page_count()),
        Err(e) => tracing::warn!("can't open {}: {e}", path.display()),
    }
    let doc = result.as_ref().ok().cloned();
    if let (Some(doc), Some((fit, restore, viewport, scale, theme))) = (&doc, prerender) {
        // A long document is laid out with provisional sizes (exact for the restored page);
        // the UI does the same, and both re-lay out when the exact sizes arrive below.
        let anchor: Vec<usize> = restore.map(|r| r.page).into_iter().collect();
        let sizes = Arc::new(doc.page_sizes_quick(&anchor).0);
        // A restored spread or grid as the tab will show it (the file's hints read only then).
        let arrange = match restore.filter(|r| r.per_row > 1) {
            Some(r) => {
                let info = doc.info();
                crate::layout::Arrange { per_row: r.per_row, cover: r.cover.unwrap_or(info.cover_alone()), r2l: r.r2l.unwrap_or(info.right_to_left()) }
            }
            None => crate::layout::Arrange::default(),
        };
        let (layout, scroll) = crate::tab::initial_view(sizes, fit, restore, arrange, viewport, scale);
        // CPU tiles for the first frame, with the GPU on too: it draws the pages once its
        // pipelines are in and their scenes recorded (src/gpu.rs).
        renderer.want(crate::tiles::plan_themed(doc, &layout, scroll, viewport, scale, theme, &|_| false).jobs);
        crate::launch::mark("doc.prerender.queued");
    }
    // The tab menu needs an exact answer synchronously. Check dictionaries
    // here on the open worker, after queuing the first view, without filling
    // the page cache or blocking the UI on its first context menu.
    if let Some(doc) = &doc {
        let _ = doc.has_media();
    }
    let _ = tx.send(Opened::Doc {
        tab: id,
        result: result.map_err(|e| e.to_string()),
        ms,
        #[cfg(feature = "fs")]
        stamp,
    });
    wake();
    // Every page's size, for a long document whose sizes weren't known (one walk of the page
    // tree, beside the first renders).
    if let Some(doc) = &doc
        && !doc.page_sizes_known()
    {
        let sizes = doc.page_sizes();
        crate::launch::mark("doc.sizes.done");
        let _ = tx.send(Opened::Sizes { tab: id, doc: doc.id(), sizes });
        wake();
    }
    // The outline can take tens of milliseconds on a big book; it waits for the first page.
    if let Some(doc) = doc {
        crate::launch::wait_page_shown();
        let rows = crate::app::outline_rows(&doc.outline());
        let _ = tx.send(Opened::Outline { tab: id, rows });
        wake();
        let t0 = Instant::now();
        // A certification can live only in the catalog. Avoid opening an editor
        // for documents without form fields and verify signatures only on request.
        let (fields, scripts, signed) = if doc.info().has_form {
            crate::edit::forms::load(&doc, &path)
        } else {
            (Vec::new(), false, reader_ops::edit::EditDoc::has_doc_mdp(&doc))
        };
        if !fields.is_empty() || scripts || signed {
            if std::env::var_os(crate::brand::env_var("TRACE")).is_some() {
                eprintln!("trace: form: {} fields read in {:.1} ms", fields.len(), t0.elapsed().as_secs_f32() * 1000.0);
            }
            let _ = tx.send(Opened::Form { tab: id, source: doc.id(), fields, scripts, signed });
            wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::session::{SavedSplit, SavedTab, Session, for_launch};
    use std::path::PathBuf;

    /// Security (H-2): Windows' open command passes the file after `--`; from there every
    /// argument is a file, even one named like an option.
    #[test]
    fn after_a_double_dash_every_argument_is_a_file() {
        let args = ["--flag", "a.pdf", "--", "--window-script", "-b.pdf"].map(String::from);
        assert_eq!(super::file_args(&args), ["a.pdf", "--window-script", "-b.pdf"]);
    }

    fn saved() -> Session {
        let tab = |p: &str| SavedTab { path: PathBuf::from(p), zoom: 1.0, fit: "width".into(), ..Default::default() };
        Session { version: crate::session::VERSION, active: 1, tabs: vec![tab("/a.pdf"), tab("/b.pdf")], split: Some(SavedSplit { tabs: [0, 1], ratio: 0.5, ..Default::default() }), recent: vec![PathBuf::from("/c.pdf")], ..Default::default() }
    }

    fn paths(tabs: &[super::BootTab]) -> Vec<&str> {
        tabs.iter().map(|t| t.path.to_str().unwrap()).collect()
    }

    /// #529: by default a launch brings back the tabs left open (and their split), a file it's
    /// given joining them; with Reopen documents on launch off it shows only the files it's given
    /// (none: the start screen), and the files closed last stay listed. #522: with Keep recent
    /// files off, none are.
    #[test]
    fn launch_reopens_the_session_only_when_asked() {
        let d = || PathBuf::from("/d.pdf");
        crate::config::with_test("version = 1\n", || {
            let s = for_launch(saved());
            assert!(s.split.is_some());
            assert_eq!(s.recent.len(), 1);
            let (tabs, active) = super::plan(Some(&s), vec![d()], None);
            assert_eq!((paths(&tabs), active), (vec!["/a.pdf", "/b.pdf", "/d.pdf"], 2));
            let (tabs, active) = super::plan(Some(&s), Vec::new(), None);
            assert_eq!((paths(&tabs), active), (vec!["/a.pdf", "/b.pdf"], 1));
        });
        crate::config::with_test("version = 1\nreopen-documents = false\n", || {
            let s = for_launch(saved());
            assert!(s.split.is_none());
            assert_eq!(s.recent, [PathBuf::from("/c.pdf")]);
            assert!(super::plan(Some(&s), Vec::new(), None).0.is_empty());
            let (tabs, active) = super::plan(Some(&s), vec![d(), PathBuf::from("/a.pdf")], None);
            assert_eq!((paths(&tabs), active), (vec!["/d.pdf", "/a.pdf"], 1));
        });
        crate::config::with_test("version = 1\nrecent-files = false\n", || {
            let s = for_launch(saved());
            assert_eq!(s.tabs.len(), 2);
            assert!(s.recent.is_empty() && s.recent_meta.is_empty());
        });
    }

}
