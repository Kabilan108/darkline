//! The desktop reader: a thin Rune shell over reader-core.
//!
//! What a browser can't do is behind cargo features (Cargo.toml): with one off, its module is
//! swapped for one of the same name in src/off that does nothing, so the rest of the app is the
//! same in every build.
pub mod about;
#[cfg(feature = "agents")]
pub mod agents;
#[cfg(not(feature = "agents"))]
#[path = "off/agents.rs"]
pub mod agents;
pub mod app;
#[cfg(feature = "scanner")]
pub mod scan;
#[cfg(not(feature = "scanner"))]
#[path = "off/scan.rs"]
pub mod scan;
pub mod arrange;
pub mod background;
pub mod boot;
pub mod brand;
pub mod chrome;
pub mod commands;
pub mod compare;
// The frame's compositor: GPU pages where they are on, and 3D viewports, on every build.
pub mod compositor;
pub mod config;
#[cfg(feature = "fs")]
pub mod default_app;
#[cfg(not(feature = "fs"))]
#[path = "off/default_app.rs"]
pub mod default_app;
// Google Drive's Open with and New in the browser build (assets/web/drive.js): only a visit Drive
// opened (`?state=`) loads anything for it.
#[cfg(any(test, target_arch = "wasm32"))]
pub mod drive;
pub mod edit;
pub mod export;
pub mod files;
pub mod frames;
pub mod gpu;
pub mod groups;
pub mod rail;
pub mod i18n;
pub mod image_export;
pub mod js;
pub mod plugins;
pub mod keymap;
pub mod launch;
pub mod layers;
pub use reader_view_core::{layout, releases};
pub mod logs;
// Media: the documents' videos and sounds, their controls, and each platform's player.
pub mod media;
pub mod menu;
pub mod nav;
// The offers' queue: the default PDF reader's, then Connect OpenCode's.
#[cfg(feature = "fs")]
pub mod offers;
pub mod open_url;
#[cfg(feature = "ocr-native")]
pub mod ocr;
// The browser build: text recognition in its own module beside the page (assets/web/ocr),
// loaded only when a page turns out to be a scan.
#[cfg(all(not(feature = "ocr-native"), target_arch = "wasm32"))]
#[path = "ocr_web.rs"]
pub mod ocr;
#[cfg(all(not(feature = "ocr-native"), not(target_arch = "wasm32")))]
#[path = "off/ocr.rs"]
pub mod ocr;
// The browser prompt's states, shared by every build (src/ocr_types.rs), and its pill.
pub mod ocr_types;
pub mod ocr_view;
// Text recognition's models, fetched when a scan first needs them (Windows and Linux).
#[cfg(all(any(windows, target_os = "linux"), feature = "ocr-native"))]
pub mod ocr_models;
pub mod outline;
pub mod own_menu;
pub mod palette;
// Presenting: full screen, one page at a time (src/present.rs), and how it's drawn.
pub mod present;
pub mod present_view;
// The browser build's page: its service worker and launch queue (assets/web/pwa.js).
#[cfg(target_arch = "wasm32")]
pub mod pwa;
#[cfg(windows)]
pub mod portable;
#[cfg(feature = "printing")]
pub mod print;
#[cfg(not(feature = "printing"))]
#[path = "off/print.rs"]
pub mod print;
pub mod reading;
pub mod recents;
pub mod recovery;
pub mod repair;
pub mod rest;
// A page's 3D viewport: its model, camera and the decode behind it.
pub mod scene3d;
pub mod session;
pub mod settings;
#[cfg_attr(not(feature = "fs"), path = "web_sign.rs")]
pub(crate) mod signatures;
pub mod snapshot;
// The agents' sounds (taking and giving back control).
#[cfg(feature = "agents")]
pub mod sounds;
pub mod split;
pub mod start;
pub mod store;
#[cfg(feature = "fs")]
pub mod synctex;
#[cfg(not(feature = "fs"))]
#[path = "off/synctex.rs"]
pub mod synctex;
#[cfg(feature = "updates")]
pub mod updater;
// The browser's: a new build of the page, through its service worker.
#[cfg(all(not(feature = "updates"), target_arch = "wasm32"))]
#[path = "updater/web.rs"]
pub mod updater;
#[cfg(all(not(feature = "updates"), not(target_arch = "wasm32")))]
#[path = "off/updater.rs"]
pub mod updater;
pub mod tab;
pub mod theme_color;
pub mod tiles;
pub mod tools;
pub mod viewer;
pub mod whats_new;
// The browser's files beside app_bg.wasm (i18n locales, standard fonts and cmaps): installed
// before the first words are drawn.
#[cfg(target_arch = "wasm32")]
pub mod web_assets;
#[cfg(target_arch = "wasm32")]
mod mobile_web;

use app::App;
#[doc(hidden)]
pub use rune;
#[doc(hidden)]
pub use rune_kit;
use rune::{AppSpec, Cx, El, PopupMenuRequest, Tx, col};

/// The window size the app opens at the first time (then the session's: `boot::window_size`).
pub const WINDOW: (f32, f32) = (1180.0, 860.0);

pub fn view(s: &App, cx: &mut Cx<App>) -> El {
    edit::sign::graph::motion(s, cx.is_reduced_motion());
    s.reduced_motion.set(cx.is_reduced_motion());
    #[cfg(target_arch = "wasm32")]
    edit::sign::graph::position(s,cx);
    launch::mark("app.view.first");
    let dark = cx.system_dark();
    let insets = cx.chrome_insets();
    // The strip's width matters only while the tabs can't all have their full width.
    let fits = chrome::full_strip_w(s.tabs.len());
    let strip_w = cx.layout_with(chrome::STRIP, move |r| (r[2] < fits).then_some(r[2])).flatten();
    let k = chrome::kit(dark);
    launch::mark("app.kit");
    cx.caption_color(chrome::caption(k));
    cx.help_look(chrome::help_look(k));
    // Return presses the focused button on Windows and Linux, as Win32 and GTK buttons do; macOS
    // keeps AppKit's, where Return goes to the default button and Space presses the focused one.
    if !cfg!(target_os = "macos") {
        cx.press_on_return();
    }
    // Tab into a scrolled list starts at its first row in view, a popover the keys open takes
    // focus, and Option-Tab reaches every control on macOS, as Safari's does.
    cx.tab_into_view();
    cx.focus_into_popovers();
    cx.option_tab();
    #[allow(unused_mut)]
    let mut root = col()
        .key("root")
        .w_full()
        .h_full()
        .fill(k.c.bg_deep)
        .on_drop_hover(|s: &mut App, over: bool, tx: &mut Tx| {
            tx.instant();
            s.drop_hover = over;
        });
    // Desktop path drops filter by extension; browser handle drops (`files::drop_target`) must
    // receive extensionless files unfiltered so `files/memory.rs` can sniff `%PDF-` headers.
    #[cfg(feature = "fs")]
    {
        root = root
            .on_drop_files(|s: &mut App, files: &[std::path::PathBuf], tx: &mut Tx| {
                s.drop_hover = false;
                // A file dropped on a split's chooser with ⌥ (Alt) held is compared (it's old).
                if tx.mods().alt
                    && let Some(sp) = &mut s.split
                    && sp.choosing()
                {
                    sp.compare_pick = true;
                }
                // Images on an empty window or a Start tab: a new document of them (with a document open, images
                // go on a page or in the sidebar, which take them first).
                let (images, other): (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) = files.iter().cloned().partition(|f| edit::image_pages::is_image(f));
                if !images.is_empty() && (s.tabs.is_empty() || s.start_active()) {
                    edit::image_pages::new_document(s, &images);
                }
                let pdfs: Vec<std::path::PathBuf> = other.iter().filter(|f| files::is_pdf_file(f)).cloned().collect();
                if !pdfs.is_empty() {
                    for f in pdfs {
                        s.open_path(f);
                    }
                } else if images.is_empty()
                    && let Some(first) = other.into_iter().next()
                {
                    // Only non-PDF file(s) dropped: open the first so the viewer displays a clear
                    // "This file isn't a PDF." (or folder/empty) error instead of failing silently.
                    s.open_path(first);
                }
            })
            .accepts_drag(|s: &App, paths: &[std::path::PathBuf]| s.tabs.is_empty() || s.start_active() || paths.iter().any(|p| !edit::image_pages::is_image(p)));
    }
    let root = root
        .on_key_up(keymap::key_up)
        .on_window_focus(|s: &mut App, focused: bool, tx: &mut Tx| {
            if focused {
                tx.live_only();
            } else {
                s.clear_bars();
            }
        })
        .on_any_press(|s: &mut App, _, _, _| s.keyed = false)
        // Nothing fades, scales or slides in (DESIGN.md); leaving keeps its motion.
        .instant_entrances()
        .on_button(nav::on_button)
        .child(chrome::tab_bar(s, k, insets, strip_w))
        // Changing tab orientation replaces the body's parent. An exiting copy would
        // paint its old paper over the live page while the GPU slot has already moved.
        .child(rail::body(s, k, cx.window_size(), cx.layout_with("body", |r| r[1]).unwrap_or(chrome::TITLEBAR_H), viewer::viewer(s, k, dark)).transition(rune::Transition::none()));
    let root = files::drop_target(root);
    // Linux has no native pop-up menus: Rune hands them over and rune-kit draws them.
    let mut layer = Vec::new();
    // Settings' screen, over the document below the titlebar and under every dialog.
    settings::screen(s, k, cx.layout_with("root", |r| (r[2], r[3])).unwrap_or_default(), &mut layer);
    // Under every dialog: the offer to be the PDF reader (default_app.rs).
    layer.extend(default_app::toast(s, k, cx.layout_with("root", |r| r[2])));
    layer.extend(agents::view::offer(s, k, cx.layout_with("root", |r| r[2])));
    let width = cx.layout_with("root", |r| r[2]);
    layer.extend(updater::view::toast(s, k, width).or_else(|| whats_new::toast(s, k, width)));
    layer.extend(store::toast(s, k, cx.layout_with("root", |r| r[2])));
    #[cfg(target_arch = "wasm32")]
    layer.extend(drive::toast(s, k, cx.layout_with("root", |r| r[2])));
    // The toolbar's menus (and the palette, later, over them).
    tools::layers(s, k, &mut layer);
    edit::pages::layers(s, k, &mut layer);
    edit::markup::layers(s, k, &mut layer);
    arrange::layers(s, k, &mut layer);
    reading::view::layers(s, k, &mut layer);
    scan::layers(s, k, &mut layer);
    // A presentation over the window, under the dialogs (a document link's question shows over it).
    present_view::layer(s, cx, &mut layer);
    edit::redact::dialog(s, k, &mut layer);
    edit::dialogs(s, k, &mut layer);
    groups::dialog(s, k, &mut layer);
    print::dialog(s, k, &mut layer);
    signatures::dialog(s, k, &mut layer, cx.window_size(), insets, cx.is_reduced_motion());
    export::dialog(s, k, &mut layer);
    image_export::layers(s, k, &mut layer);
    edit::closing_dialog(s, k, &mut layer);
    // Google Drive's sign-in, asked before Google's own window opens.
    #[cfg(target_arch = "wasm32")]
    drive::dialog(s, k, &mut layer);
    #[cfg(target_arch = "wasm32")]
    drive::name_dialog(s, k, &mut layer);
    // A document script's alert or question, or a link or reset it asked for.
    js::dialogs(s, k, &mut layer);
    // A document link's question: a file outside the folder, or the file to choose.
    chrome::gotor_dialog(s, k, &mut layer);
    synctex::dialog(s, k, &mut layer);
    about::dialog(s, k, &mut layer);
    whats_new::dialog(s, k, &mut layer);
    // Connect OpenCode, as it goes (agents/connect.rs).
    agents::connect::dialog(s, k, cx.is_reduced_motion(), &mut layer);
    recovery::dialog(s, k, &mut layer);
    recovery::failed_dialog(s, k, &mut layer);
    recovery::changed_dialog(s, k, &mut layer);
    recovery::result_dialog(s, k, &mut layer);
    reading::images::layer(s, cx.layout_with("root", |r| [r[2], r[3]]), insets, cx.is_reduced_motion(), &mut layer);
    // A video in full screen, and the question before a clip on the web is opened.
    media::layers(s, k, &mut layer);
    // A 3D model filling the window (over the image viewer's place), and its toolbar's popovers.
    scene3d::view::layer(s, k, cx.layout_with("root", |r| [r[2], r[3]]), &mut layer);
    palette::layer(s, k, cx.layout_with("root", |r| [r[2], r[3]]), &mut layer);
    // The app's own pop-up menu (a right-click's, a button's), over everything but Rune's own.
    let under = match s.own_menu.as_ref().map(|o| o.at.clone()) {
        // Window coordinates: `layout_with` ignores enclosing scroll viewports (Settings' page
        // scroll), which would put a menu under a scrolled button below the window.
        Some(own_menu::At::Under(key)) => cx.window_layout_with(key.as_str(), |r| [r[0], r[1], r[2], r[3]]),
        Some(own_menu::At::Selection(key)) => cx.selection_rects().last().copied().or_else(|| cx.window_layout_with(key.as_str(), |r| [r[0], r[1], r[2], r[3]])),
        _ => None,
    };
    own_menu::layer(s, k, under, cx.layout_with("root", |r| r[2]), &mut layer);
    // Last, so a menu a dialog opens (Settings' Language) is over the dialog, not under its scrim.
    if let Some(req) = &s.popup {
        let _ = rune_kit::Menu::from_popup_menu("popup", req, |s: &mut App, picked, tx: &mut Tx| {
            s.popup = None;
            tx.resolve_popup_menu(picked);
        })
        .build(k, &mut layer);
    }
    let layer: Vec<El> = layer.into_iter().map(|e| chrome::overlay(e, s.keyed)).collect();
    launch::mark("app.view.built");
    // The window lays out in the interface's language's direction (the pages keep the PDF's).
    // A paste with no field focused (the browser's ⌘V, macOS's Edit ▸ Paste): a text box copied
    // here while the clipboard holds its words (edit/text_box.rs), else what the clipboard holds,
    // for an image on the page (edit/picture.rs).
    rune_kit::root(root, layer).dir(i18n::direction()).on_paste_content(edit::text_box::on_paste)
}


/// The parts of a launch that touch the process rather than a window: the language, the log and
/// the frame timing switches. A tear host opens many trials in one process, so they run once.
pub fn init_headless_process() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        i18n::start();
        // The panic hook first, so a panic later in the run is in the log.
        logs::init();
        frames::init();
        i18n::init();
    });
}

/// A Rune app over this window's state with no window: Rune's headless runtime drives `view` and
/// every hook exactly as the window does, without a compositor, a titlebar or a GPU warm-up. The
/// runtime owns the app on its own thread (a `Runtime` is not `Send`).
pub fn build_headless_app(size: (f32, f32)) -> rune::App<app::App> {
    let spec = AppSpec {
        setup: Some(app::setup),
        poll: Some(app::poll),
        // The page's keys without modifiers, once the focused control passed them on (keymap.rs).
        on_key: Some(keymap::after),
        min_size: Some((480.0, 360.0)),
        ..AppSpec::new(brand::NAME, size, app::init_headless, view)
    };
    rune::App::new(spec)
        // Tab and Shift+Tab visit every control, as the window has them.
        .tab_visits_controls(true)
        // Every key goes to the keymap first, before whatever has focus (keymap.rs).
        .on_key_capture(keymap::dispatch)
        // Option (Alt) held moves one pane of a synced split alone; a tap of Alt alone opens the
        // ≡ menu off macOS.
        .on_modifiers(|s: &mut App, m: rune::Mods, tx: &mut Tx| {
            let tapped = keymap::alt_tap(s, m);
            if !split::alt(s, m.alt) && !tapped {
                tx.live_only();
            }
        })
        .on_open_files(|s: &mut App, files: &[std::path::PathBuf], _tx: &mut Tx| {
            for f in files {
                s.open_path(f.clone());
            }
        })
        .on_quit(|s: &mut App, _tx: &mut Tx| {
            s.plugins.entries.clear();
            s.save_session(true);
            recovery::flush(s);
            updater::on_quit(s.updates.restarting);
            gpu::settle();
            reader_log::flush();
        })
        .on_popup_menu(|s: &mut App, req: PopupMenuRequest, _tx: &mut Tx| s.popup = Some(req))
        .on_focus(|s: &mut App, focused: bool, tx: &mut Tx| {
            keymap::alt_focus(s, focused, tx);
            if focused {
                app::reload_config(s);
                default_app::focused(s);
            }
        })
        .on_rest(rest::on_rest)
        .on_close_request(edit::on_close_request)
        .on_quit_request(edit::on_quit_request)
}

/// The running window, shared by file launches and menu refreshes.
static WINDOW_HANDLE: std::sync::OnceLock<rune::AppHandle<App>> = std::sync::OnceLock::new();

#[cfg(any(windows, target_os = "linux"))]
fn reopen() {
    // Unlike a focus request, open consumes the launcher's activation token on Linux.
    if let Some(window) = WINDOW_HANDLE.get() {
        window.open();
    }
}

/// The desktop application: the window, its menu bar and the event loop.
pub fn run() {

    // The portable app's folders beside it, when a marker asks for them there: before anything
    // reads one.
    #[cfg(windows)]
    portable::dirs();
    // An agent app starting this as its MCP server (agents/local.rs): before anything of the
    // window's, so it costs a launch one look at the arguments.
    if std::env::args_os().nth(1).is_some_and(|a| a == "--mcp") {
        std::process::exit(agents::local::bridge());
    }
    // Direct `--synctex-forward` handed to an already-running instance over `synctex.sock` before
    // any GPU/AppKit initialization, or saved for jump-on-open if launching cold.
    if synctex::handle_cli_early() {
        return;
    }
    #[cfg(any(windows, target_os = "linux"))]
    if !boot::primary() {
        return;
    }
    reader_core::memtag::set(reader_core::memtag::Tag::Ui);
    launch::start();
    // First, so a panic anywhere after it is in the log.
    // The interface's language is worked out beside the rest of the launch (`i18n::init` below).
    i18n::start();
    logs::init();
    launch::mark("logs.started");
    // Wayland app_id and X11 WM_CLASS: desktops match it to the .desktop entry and its icon
    // (scripts/package-linux.sh names both after it).
    rune::set_app_id(brand::BUNDLE_ID);
    // The windows' icon where the desktop doesn't take it from the bundle or the desktop entry:
    // the executable's own icon on Windows (build.rs), on Linux the
    // 256 px PNG (X11, and Wayland compositors with xdg-toplevel-icon).
    #[cfg(windows)]
    rune::set_app_icon_resource(1);
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = rune::set_app_icon(include_bytes!("../assets/icon/png/icon-256.png"));
    #[cfg(target_arch = "wasm32")]
    if mobile_web::selected() {
        web_assets::start();
        i18n::init();
        return mobile_web::run();
    }
    frames::init();
    // The theme's kit is parsed from its tokens once per appearance; do it while AppKit starts.
    let _ = crate::background::spawn("kit", || {
        chrome::kit(true);
        chrome::kit(false);
    });
    // The GPU device is made on a thread while AppKit starts. Not the page pipelines: built
    // beside AppKit's launch they put the window on screen ~10 ms later (src/gpu.rs).
    // Windows: the GPU's memory in 4 MiB blocks rather than blocks doubling up to 64 MiB, which
    // an integrated GPU's are (it shares the system's RAM). Bigger resources get their own. Before
    // the device is made.
    #[cfg(windows)]
    rune::set_gpu_memory_policy(rune::GpuMemoryPolicy::Manual { block_size: (4 << 20)..(4 << 20) });
    // The DXC the app carries, unpacked on its first launch: before the device is made.
    #[cfg(windows)]
    {
        portable::dxc();
        launch::mark("dxc.ready");
    }
    // Headless captures create their own device. A speculative Vulkan worker can otherwise
    // still be starting while the process exits after a CPU capture.
    let cpu_only = cfg!(any(target_os = "linux", windows)) && !gpu::enabled();
    if !cpu_only && !rune::is_headless() && std::env::var_os(brand::env_var("NO_PREWARM")).is_none() {
        rune::prewarm_gpu();
    }
    // Open the document the first frame shows before Rune starts (not for headless runs).
    if !rune::is_headless() && std::env::var_os(brand::env_var("NO_BOOT")).is_none() {
        boot::start(true);
    }
    let spec = AppSpec {
        setup: Some(app::setup),
        poll: Some(app::poll),
        // The page's keys without modifiers, once the focused control passed them on (keymap.rs).
        on_key: Some(keymap::after),
        min_size: Some((480.0, 360.0)),
        ..AppSpec::new(brand::NAME, boot::window_size(), app::init, view)
    };
    // The tabs sit in the titlebar band, the traffic lights centred on them.
    let app = rune::App::new(spec)
        // `--settle`: the capture waits for the pages' renders, OCR and scenes (`App::settled`).
        .settle_ready(std::time::Duration::from_secs(30), App::settled)
        .titlebar(rune::Titlebar::new(chrome::TITLEBAR_H).traffic_lights(chrome::TRAFFIC_LIGHTS.0, chrome::TRAFFIC_LIGHTS.1))
        // Tab and Shift+Tab visit every control on macOS too, whatever its Keyboard navigation
        // setting (off by default, Tab there reaches only text fields and lists): the window is
        // driven by the keyboard throughout, as VS Code's and Chrome's are.
        .tab_visits_controls(true)
        // Every key goes to the keymap first, before whatever has focus (keymap.rs).
        .on_key_capture(keymap::dispatch)
        // ⌥ (Alt) held moves one pane of a synced split alone; a tap of Alt alone opens the ≡
        // menu off macOS.
        .on_modifiers(|s: &mut App, m: rune::Mods, tx: &mut Tx| {
            let tapped = keymap::alt_tap(s, m);
            if !split::alt(s, m.alt) && !tapped {
                tx.live_only();
            }
        })
        // Where the window is, for the session (`App::placed`).
        .on_placement(App::placed);
    // The window reopens where the session left it, maximized if it was: Rune places it before
    // its first frame, and opens it where a new window would if no display shows that spot.
    let app = match boot::placement() {
        Some(p) => app.window_placement(p),
        None => app,
    };
    // Pages on the GPU (where the feature is built in and READER_GPU allows it) and 3D viewports
    // draw in Rune's frame through the compositor, on every build: the browser has no page engine
    // but still shows a page's 3D viewport. A frame with neither is Rune's own.
    let app = app.compositor(compositor::compositor(std::env::var_os(brand::env_var("TRACE")).is_some()));
    // On Linux and Windows a CPU-only page renderer needs no background device:
    // Rune will still promote the window on demand for GPU-only content such as 3D.
    let app = if cpu_only { app.cpu_first(rune::CpuFirst::Only) } else { app };
    // The print dialogs' parent window (none in the browser, which takes no native window hooks).
    let app = print::attach(app);
    let app = app
        .on_open_files(|s: &mut App, files: &[std::path::PathBuf], _tx: &mut rune::Tx| {
            for f in files {
                s.open_path(f.clone());
            }
            // D-Bus Open delivers files without a secondary process's arguments.
            #[cfg(target_os = "linux")]
            reopen();
        })
        .on_quit(|s: &mut App, _tx: &mut rune::Tx| {
            synctex::stop();
            s.plugins.entries.clear();
            s.save_session(true);
            recovery::flush(s);
            for t in s.tabs.iter().filter(|t| t.edit.untitled) {
                edit::image_pages::forget(&t.path);
            }
            // A staged update goes in now, and Restart to update opens it once this process is gone.
            updater::on_quit(s.updates.restarting);
            // The process may end inside Rune's quit (macOS): no GPU build may outlive it.
            gpu::settle();
            reader_log::flush();
        })
        .on_popup_menu(|s: &mut App, req: PopupMenuRequest, _tx: &mut Tx| s.popup = Some(req))
        .on_focus(|s: &mut App, focused: bool, tx: &mut Tx| {
            keymap::alt_focus(s, focused, tx);
            if focused {
                // The settings file again, if it was edited while the window was away.
                app::reload_config(s);
                default_app::focused(s);
            }
        })
        .on_rest(rest::on_rest)
        .on_close_request(edit::on_close_request)
        .on_quit_request(edit::on_quit_request)
        .on_frame_encoded(|f| {
            launch::on_encoded(f);
            frames::on_encoded(f);
        })
        .on_frame_presented(|p| {
            launch::on_presented(p);
            frames::on_presented(p);
        });
    // The menu bar names the window's commands (`menu.rs`).
    // Elsewhere Rune has no menu bar; the titlebar's ≡ opens the same commands.
    #[cfg(target_arch = "wasm32")]
    web_assets::start();
    i18n::init();
    launch::mark("i18n.started");
    let app = if cfg!(target_os = "macos") { menu::items(None).into_iter().fold(app, rune::App::menu_item) } else { app };
    // Minimised, the working set goes back to Windows (rest.rs).
    #[cfg(windows)]
    let app = app.on_visibility(rest::on_visibility);
    #[cfg(any(windows, target_os = "linux"))]
    let app = app.on_open_args(|app, launch, _| {
        if boot::open_args(app, launch) {
            reopen();
        }
    });
    let _ = WINDOW_HANDLE.set(app.handle());
    app.run();
    // A run that returns (headless, and Linux windows) exits next: no GPU build may outlive it.
    gpu::settle();
}
