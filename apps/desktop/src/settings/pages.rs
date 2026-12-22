//! Settings' pages besides Keyboard shortcuts: General, Appearance (theme colour, tab position,
//! dark pages), Text recognition (Windows: its models), Troubleshooting (debug logs, the log
//! file) and About.

use super::{Page, section, setting};
use crate::app::App;
use reader_i18n::t;
use rune::{El, Tx, col, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, SegmentedControl, Switch};
use rune_theme_opencode::icons as ic;

pub(super) const GENERAL: Page = Page { id: "general", title: t::general, icon: &ic::SLIDERS, shown: |_| true, view: general };
pub(super) const APPEARANCE: Page = Page { id: "appearance", title: t::mobile_appearance, icon: &ic::APPEARANCE, shown: |_| true, view: appearance };
pub(super) const TEXT_RECOGNITION: Page = Page { id: "text-recognition", title: t::ocr_models, icon: &ic::OUTLINE_TEXT, shown: |_| cfg!(all(any(windows, target_os = "linux"), feature = "ocr-native")), view: text_recognition };
pub(super) const TROUBLESHOOTING: Page = Page { id: "troubleshooting", title: t::troubleshooting, icon: &ic::HELP, shown: |_| true, view: troubleshooting };
pub(super) const ABOUT: Page = Page { id: "about", title: t::about_back, icon: &ic::INFO, shown: |_| true, view: about };

/// What showing a file is called here (as the tab's menu says it).
pub(crate) fn reveal_words() -> &'static str {
    match () {
        _ if cfg!(target_os = "macos") => t::reveal_finder(),
        _ if cfg!(target_os = "windows") => t::reveal_explorer(),
        _ => t::reveal_folder(),
    }
}

/// A path as the platform writes it for people: `~/Library/…` on macOS and Linux, `%APPDATA%\…`
/// on Windows (where `~` means nothing), else whole.
fn shown(path: &std::path::Path) -> String {
    let sep = std::path::MAIN_SEPARATOR;
    let (var, name) = if cfg!(windows) { ("APPDATA", "%APPDATA%") } else { ("HOME", "~") };
    let base = std::env::var_os(var).map(std::path::PathBuf::from);
    match base.as_deref().and_then(|b| path.strip_prefix(b).ok()) {
        Some(rest) => format!("{name}{sep}{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The default PDF reader: whether it's this app, else the button that makes it so (and what
/// came of it). Not shown where this copy can't be chosen.
#[cfg(feature = "fs")]
fn default_app(k: &Kit) -> Option<El> {
    use crate::default_app::{Note, Status, state};
    let (status, busy, note) = state();
    let about = |words: String, color| text(words).font(k.ty.small).color(color).wrap().w_full();
    let (about, button) = match (status?, note) {
        (Status::Unavailable, _) => return None,
        (Status::Default, _) => (about(t::default_app_is(crate::brand::NAME), k.c.text_muted), false),
        (Status::Other, Some(Note::Failed(why))) => (about(t::default_app_failed(crate::brand::NAME, why), k.c.danger.fg), true),
        (Status::Other, Some(Note::Choose)) => (about(t::default_app_choose(crate::brand::NAME), k.c.text_muted), true),
        // Windows: why the button opens its settings rather than setting it.
        (Status::Other, None) => (about(if cfg!(windows) { t::default_app_other_windows() } else { t::default_app_other() }.to_string(), k.c.text_muted), true),
    };
    // A running action keeps its button, with a spinner.
    let control = button.then(|| {
        let b = Button::new(t::default_app_set()).control_size(ControlSize::Regular);
        let b = if busy { b.variant(ButtonVariant::Loading) } else { b.variant(ButtonVariant::Neutral).on_press(crate::default_app::set) };
        b.build(k).key("default-app-set")
    });
    Some(super::setting_with(k, "default-app", t::default_app(), Some(about), control))
}

/// Windows and Linux: text recognition's models, fetched when a scan first needs them, or here.
#[cfg(all(any(windows, target_os = "linux"), feature = "ocr-native"))]
fn ocr_models(k: &Kit) -> Option<El> {
    use crate::ocr_models::{Status, start, status};
    let button = |label: String| Button::new(label).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(|_: &mut App| start()).build(k).key("ocr-models-get");
    let (about, control) = match status() {
        Status::Ready => (t::ocr_models_about().to_string(), text(t::ocr_models_ready()).font(k.ty.ui).color(k.c.text_muted)),
        Status::Missing => (t::ocr_models_about().to_string(), button(t::ocr_models_download().to_string())),
        // A running action keeps its button, with a spinner and how far it is.
        Status::Downloading(n) => (t::ocr_models_about().to_string(), Button::new(t::ocr_models_percent(Status::percent(n))).variant(ButtonVariant::Loading).control_size(ControlSize::Regular).build(k).key("ocr-models-get")),
        Status::Failed(why) => (t::ocr_models_row_failed(why), button(t::ocr_models_try_again().to_string())),
    };
    let color = if matches!(status(), Status::Failed(_)) { k.c.danger.fg } else { k.c.text_muted };
    Some(super::setting_with(k, "ocr-models", t::ocr_models_row_title(), Some(text(about).font(k.ty.small).color(color).wrap().w_full()), Some(control)))
}

#[cfg(not(all(any(windows, target_os = "linux"), feature = "ocr-native")))]
fn ocr_models(_: &Kit) -> Option<El> {
    None
}

fn general(s: &App, k: &Kit) -> El {
    let language = Button::new(crate::i18n::choice_name())
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Regular)
        .on_press(crate::i18n::menu)
        .build(k)
        .key("language");
    let mut rows = vec![setting(k, "language", t::language(), Some(t::language_about()), Some(language))];
    #[cfg(feature = "fs")]
    rows.extend(default_app(k));
    // The browser reopens no tabs (session::load_web): the switch is where a launch does.
    #[cfg(feature = "fs")]
    rows.push(reopen(k));
    rows.push(recent_files(k));
    #[cfg(feature = "printing")]
    {
        use crate::print::Orientation;
        let auto = Orientation::configured() == Orientation::Auto;
        let switch = Switch::new(auto)
            .label(t::print_auto_orientation())
            .hide_label()
            .on_toggle(move |_: &mut App| Orientation::set_auto(!auto))
            .build(crate::chrome::switch_kit(k.dark))
            .key("print-auto-orientation-switch");
        rows.push(setting(k, "print-auto-orientation", t::print_auto_orientation(), None, Some(switch)));
    }
    // Off unless switched on: it writes the person's files without their asking each time.
    let auto_save = Switch::new(crate::edit::autosave::enabled())
        .label(t::auto_save())
        .hide_label()
        .on_toggle(|_: &mut App| crate::config::set(crate::edit::autosave::SETTING, (!crate::edit::autosave::enabled()).then_some(true)))
        .build(crate::chrome::switch_kit(k.dark))
        .key("auto-save-switch");
    rows.push(setting(k, "auto-save", t::auto_save(), Some(t::auto_save_about()), Some(auto_save)));
    rows.push(settings_file(s, k));
    // Active content: document scripts, embedded audio/video, and interactive 3D (all on by default).
    let mut active = vec![crate::js::setting(s, k), crate::media::setting(s, k), crate::scene3d::setting(s, k)];
    if crate::scene3d::enabled() {
        let auto_3d = Switch::new(crate::scene3d::opens_automatically())
            .label(t::settings_3d_open())
            .hide_label()
            .on_toggle(|_: &mut App| crate::scene3d::set_opens_automatically(!crate::scene3d::opens_automatically()))
            .build(crate::chrome::switch_kit(k.dark))
            .key("open-3d-switch");
        active.push(setting(k, "open-3d", t::settings_3d_open(), Some(t::settings_3d_open_about()), Some(auto_3d)));
    }
    col()
        .w_full()
        .gap(24.0)
        .child(section(k, "general", None, rows))
        .child(section(k, "active-content", Some(t::settings_active_content()), active))
        .children(crate::synctex::settings(s, k))
        .children(crate::updater::view::settings(s, k))
        .child(crate::edit::stamping::settings(s, k))
}

/// Whether a launch brings back the tabs left open (session.rs).
#[cfg(feature = "fs")]
fn reopen(k: &Kit) -> El {
    let on = crate::session::reopens();
    let switch = Switch::new(on)
        .label(t::settings_reopen())
        .hide_label()
        .on_toggle(move |s: &mut App| crate::session::set_reopens(s, !on))
        .build(crate::chrome::switch_kit(k.dark))
        .key("reopen-documents-switch");
    setting(k, "reopen-documents", t::settings_reopen(), Some(t::settings_reopen_about()), Some(switch))
}

/// Whether the files closed last are kept and shown (recents.rs).
fn recent_files(k: &Kit) -> El {
    let on = crate::recents::enabled();
    let switch = Switch::new(on)
        .label(t::settings_recent_files())
        .hide_label()
        .on_toggle(move |s: &mut App| crate::recents::set_enabled(s, !on))
        .build(crate::chrome::switch_kit(k.dark))
        .key("recent-files-switch");
    setting(k, "recent-files", t::settings_recent_files(), Some(t::settings_recent_files_about()), Some(switch))
}

/// Tabs across the top or down the side, a choice that applies at once.
fn tab_position(s: &App, k: &Kit) -> El {
    let labels = [t::tabs_on_top(), t::tabs_on_side()];
    let side = usize::from(s.tab_layout.vertical);
    let control = SegmentedControl::new(&labels, Some(side))
        .fit()
        .label(t::tab_position())
        .on_pick(|s: &mut App, i, tx: &mut Tx| {
            if (i == 1) != s.tab_layout.vertical {
                crate::groups::toggle_vertical(s, tx);
            }
        })
        .build(k)
        .key("tab-position");
    setting(k, "tab-position", t::tab_position(), None, Some(control))
}

fn appearance(s: &App, k: &Kit) -> El {
    let dark = crate::tab::default_page_theme() == reader_core::PageTheme::Night;
    let switch = Switch::new(dark)
        .flat()
        .label(t::dark_pages_default())
        .hide_label()
        .on_toggle(move |s: &mut App| {
            crate::config::set("dark-pages", (!dark).then_some(true));
            s.apply_page_theme_default();
        })
        .build(crate::chrome::switch_kit(k.dark))
        .key("dark-pages-switch");
    let pages = setting(k, "dark-pages", t::dark_pages_default(), Some(t::mobile_dark_pages_about()), Some(switch));
    section(k, "appearance", None, vec![crate::theme_color::setting(k), tab_position(s, k), pages])
}

/// The settings file: where it is, Show, Import… and Export…, and under it what in the file is
/// ignored (an entry kept as it is, or the whole file while it doesn't read).
fn settings_file(s: &App, k: &Kit) -> El {
    let button = |label: &str, key: &str, f: fn(&mut App, &mut Tx)| Button::new(label.to_string()).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(f).build(k).key(key);
    let mut buttons = rune::row().gap(8.0);
    // Show in folder where there's a folder (the browser gives the app none).
    if crate::config::path().is_some() {
        buttons = buttons.child(button(reveal_words(), "settings-file-show", |_, tx| {
            if let Some(f) = crate::config::ensure()
                && let Err(e) = tx.reveal_path(&f)
            {
                tracing::warn!("can't show {}: {e:?}", f.display());
            }
        }));
    }
    let buttons = buttons
        .child(button(t::settings_file_import(), "settings-file-import", import))
        .child(button(t::settings_file_export(), "settings-file-export", export));
    let mut about = rune::col().w_full().gap(4.0).child(text(t::settings_file_about()).font(k.ty.small).color(k.c.text_muted).wrap().w_full());
    if let Some(p) = crate::config::path() {
        // A path reads left to right in every language (right to left its "~/" landed at the end),
        // on one line cut in the middle (DESIGN.md): wrapped, it broke mid-name over two or three
        // lines. Copying and its tooltip keep it whole.
        let path = shown(&p);
        about = about.child(text(path.clone()).font(k.ty.small).color(k.c.text_muted).truncate_middle().help(path).selectable(true).selection_copy_html(|_| None).w_full().dir(rune::Direction::Ltr));
    }
    let storage_note = crate::store::unavailable().then(|| t::settings_storage_unavailable_about().to_string());
    for p in storage_note.into_iter().chain(s.settings.file_note.iter().cloned()).chain(crate::config::problems()).chain(crate::keymap::problems()) {
        about = about.child(text(p).font(k.ty.small).color(k.c.danger.fg).wrap().w_full());
    }
    super::setting_with(k, "settings-file", t::settings_file(), Some(about), Some(buttons))
}

fn import(_: &mut App, tx: &mut Tx) {
    let options = rune::FileDialogOptions { title: t::settings_file_import_title().into(), ..Default::default() }.filter("TOML", &["toml"]);
    crate::files::ask_open(tx, options, |s: &mut App, paths, _tx| {
        let Some(from) = paths.first() else { return };
        let before = crate::app::agents_prefs();
        let text = crate::files::read_text(from);
        crate::files::release(from);
        s.settings.file_note = match text.map_err(|e| e.to_string()).and_then(|text| crate::config::import(&text)) {
            Ok(()) => {
                crate::app::apply_config(s, before);
                None
            }
            Err(why) => Some(t::settings_file_import_failed(from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), why)),
        };
    });
}

fn export(_: &mut App, tx: &mut Tx) {
    let options = rune::FileDialogOptions { title: t::settings_file_export_title().into(), file_name: Some(crate::config::FILE.into()), ..Default::default() }.filter("TOML", &["toml"]);
    crate::files::ask_save(tx, options, |s: &mut App, to, _tx| {
        s.settings.file_note = crate::files::write(&to, crate::config::export().as_bytes()).err().map(t::settings_file_export_failed);
    });
}

fn troubleshooting(_: &App, k: &Kit) -> El {
    let switch = Switch::new(reader_log::debug())
        .label(t::debug_logs())
        .hide_label()
        .on_toggle(|_: &mut App| crate::logs::set_debug(!reader_log::debug()))
        .build(crate::chrome::switch_kit(k.dark))
        .key("debug-logs-switch");
    let file = reader_log::file();
    let show = Button::new(reveal_words())
        .variant(ButtonVariant::Neutral)
        .control_size(ControlSize::Regular)
        .on_press(|_: &mut App, tx: &mut Tx| {
            if let Some(f) = reader_log::file() {
                tracing::debug!("showing {} in the file manager", f.display());
                if let Err(e) = tx.reveal_path(f) {
                    tracing::warn!("can't show {}: {e:?}", f.display());
                }
            }
        })
        .build(k)
        .key("show-logs");
    let where_ = file.map_or_else(|| t::log_not_written().to_string(), shown);
    // Show in folder once there's a file to show (DESIGN.md: no greyed-out buttons).
    let log = super::setting_with(k, "logs", t::log_file(), Some(text(where_).font(k.ty.small).color(k.c.text_muted).wrap_anywhere().selectable(true).w_full()), file.is_some().then_some(show));
    let mut rows = vec![setting(k, "debug-logs", t::debug_logs(), Some(t::debug_logs_about()), Some(switch))];
    // The browser has no log file: its log is the console (logs.rs).
    if cfg!(feature = "fs") {
        rows.push(log);
    }
    section(k, "troubleshooting", None, rows)
}

fn text_recognition(_: &App, k: &Kit) -> El {
    section(k, "text-recognition", None, ocr_models(k).into_iter().collect())
}

/// The About card's front, laid out for the page (`about::page`).
fn about(s: &App, k: &Kit) -> El {
    crate::about::page(s, k)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Active-content switches (document scripts, audio/video, 3D models) are grouped in Settings
    /// ▸ General, default to on, persist through `config.rs`, and gate active features cleanly.
    #[test]
    fn active_content_settings_default_on_and_gate_features() {
        let mut app = crate::app::init();
        crate::config::with_test("version = 1\n", || {
            crate::js::reread(&mut app);
            assert!(crate::js::enabled(&app), "scripts default on");
            assert!(crate::media::enabled(), "media defaults on");
            assert!(crate::scene3d::enabled(), "3D models default on");
            assert!(!crate::scene3d::opens_automatically(), "3D auto-open defaults off");
        });

        // Turning each off through config disables it and suppresses 3D auto-open.
        crate::config::with_test("version = 1\nscripts = false\nmedia = false\nmodels-3d = false\nopen-3d-automatically = true\n", || {
            crate::js::reread(&mut app);
            crate::media::reread(&mut app);
            crate::scene3d::reread(&mut app);
            assert!(!crate::js::enabled(&app));
            assert!(!crate::media::enabled());
            assert!(!crate::scene3d::enabled());
            assert!(!crate::scene3d::opens_automatically(), "3D auto-open must stay off while 3D models are off");
            assert!(!crate::media::click(&mut app, 0, [0.0, 0.0]));
            assert!(!crate::scene3d::click(&mut app, 0, [0.0, 0.0]));

            // Settings ▸ General mounts all three active-content switches.
            fn view(s: &App, _: &mut rune::Cx<App>) -> El {
                general(s, crate::chrome::kit(false))
            }
            let mut rt = rune::Runtime::new(app, view, (900.0, 800.0), rune::Env::new(false, 1.0));
            rt.frame(0.0);
            assert!(rt.find("scripts-switch").is_some());
            assert!(rt.find("media-switch").is_some());
            assert!(rt.find("models-3d-switch").is_some());
            assert!(rt.find("open-3d-switch").is_none(), "auto-open hidden while 3D models are off");
            // Beside them, the launch's and the recent files' switches (#529, #522).
            assert_eq!(rt.find("reopen-documents-switch").is_some(), cfg!(feature = "fs"));
            assert!(rt.find("recent-files-switch").is_some());
        });
    }
}