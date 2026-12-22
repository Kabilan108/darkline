//! The person's preferences, in one file they can read, edit, back up and copy to another
//! computer: `settings.toml` in the config folder (`AppDirs::config`: `~/Library/Application
//! Support/<id>`, `%APPDATA%\<id>`, `$XDG_CONFIG_HOME/<id>`). Only what differs from the
//! defaults is written, so a copied file works on another machine and picks up new defaults.
//! Machine state (offers shown, debug logs, scanners, the session) stays out of it: `state`.
//!
//! Read once, the first time a setting is asked for (a few hundred bytes: microseconds, written
//! to stderr with `READER_TRACE`), and again when the window comes back if the file changed meanwhile (`reload`, one
//! `stat`). Every change rewrites it through a temporary file and a rename, so a crash leaves the
//! old file or the new. `toml_edit` keeps the person's comments, order and any entry this
//! version doesn't know. A file that doesn't read is never written over (the defaults apply until
//! it's fixed), and an entry of the wrong kind is ignored and kept; Settings says which
//! (`problems`). `version` is written once and isn't migrated before the first release.
//!
//! ```toml
//! version = 1
//! language = "de"
//! theme-color = "rose"
//!
//! [reading]
//! size = 2
//!
//! [shortcuts]          # every platform: "mod" is ⌘ on macOS, Ctrl elsewhere
//! go-to-page = "mod+alt+g"
//!
//! [shortcuts.macos]    # one platform, over [shortcuts]
//! print = "none"
//! ```

use reader_i18n::t;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};
use toml_edit::{DocumentMut, Item, Table, Value};

pub const FILE: &str = "settings.toml";
const VERSION: i64 = 1;

/// What each known setting holds (`problems`). `shortcuts` is checked by the keymap.
const KNOWN: &[(&str, Kind)] = &[
    ("version", Kind::Integer),
    ("language", Kind::Text),
    ("theme-color", Kind::Text),
    ("dark-pages", Kind::Switch),
    ("show-notes", Kind::Switch),
    ("print.auto-orientation", Kind::Switch),
    ("scripts", Kind::Switch),
    ("media", Kind::Switch),
    ("models-3d", Kind::Switch),
    // Off by default: models marked to open with their page wait for a click (src/scene3d).
    ("open-3d-automatically", Kind::Switch),
    // Off: a launch opens only the files it's given, not the tabs left open (session.rs).
    ("reopen-documents", Kind::Switch),
    // Off: the files closed last are neither kept nor shown (recents.rs).
    ("recent-files", Kind::Switch),
    // Off by default: a file is written only when the person saves it, unless they switch this
    // on (src/edit/autosave.rs).
    ("auto-save", Kind::Switch),
    ("reading.size", Kind::Integer),
    ("reading.sans", Kind::Switch),
    ("reading.theme", Kind::Text),
    ("toolbar.tools", Kind::List),
    ("toolbar.labels", Kind::Switch),
    ("toolbar.large-icons", Kind::Switch),
    ("agents.opencode", Kind::Switch),
    // Off by default by the owner's decision: agents are opt-in (`agents::pref`).
    ("agents.local", Kind::Switch),
    // `stable` or `dev`; unset, the build's own (src/updater).
    ("updates.channel", Kind::Text),
    // On unless set off: a new version downloads by itself; off, it waits for Update now (src/updater).
    ("updates.download", Kind::Switch),
    // `quit`, `ask` or `now`: when a downloaded update installs (src/updater).
    ("updates.install", Kind::Text),
    // SyncTeX (src/synctex): editors' forward search and the socket it comes over; inverse
    // search's editor (a preset's id or `custom`), and a custom one's program and arguments.
    ("synctex.enabled", Kind::Switch),
    ("synctex.editor", Kind::Text),
    ("synctex.editor-program", Kind::Text),
    ("synctex.editor-args", Kind::List),
];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Integer,
    Text,
    Switch,
    List,
}

struct Config {
    doc: DocumentMut,
    /// Why the file doesn't read, when it doesn't: nothing is written over it.
    broken: Option<String>,
    /// Change stamp when read or written (file mtime on desktop; stored text in the browser).
    stamp: Option<crate::store::Stamp>,
}

/// Where the file is (or will be), when the platform has a config folder.
pub fn path() -> Option<PathBuf> {
    crate::store::config_path()
}

/// The document, or where and why it doesn't read ("line 3: unclosed table, expected `]`").
fn parse(text: &str) -> Result<DocumentMut, String> {
    text.parse::<DocumentMut>().map_err(|e| match e.span() {
        Some(at) => format!("line {}: {}", text[..at.start.min(text.len())].matches('\n').count() + 1, e.message()),
        None => e.message().to_string(),
    })
}

fn read() -> Config {
    let t0 = rune::time::now();
    let (doc, broken) = match crate::store::config_read() {
        crate::store::ConfigRead::Ok(text) => match parse(&text) {
            Ok(doc) => {
                // On the web there is no file editor to repair a bad version field: fall back to
                // defaults and clear the entry so subsequent changes persist cleanly.
                let bad_version = !crate::store::CONFIG_KEEP_BROKEN && item(&doc, "version").is_some_and(|v| v.as_integer() != Some(VERSION));
                if bad_version {
                    tracing::warn!("stored settings version isn't {VERSION}, using defaults");
                    crate::store::config_clear_corrupt();
                    (DocumentMut::new(), None)
                } else {
                    (doc, None)
                }
            }
            Err(why) => {
                if crate::store::CONFIG_KEEP_BROKEN {
                    if let Some(path) = path() {
                        tracing::warn!("{} doesn't read, using the defaults until it's fixed: {why}", path.display());
                    }
                    (DocumentMut::new(), Some(why))
                } else {
                    tracing::warn!("stored settings don't read, using defaults: {why}");
                    crate::store::config_clear_corrupt();
                    (DocumentMut::new(), None)
                }
            }
        },
        crate::store::ConfigRead::Missing => (DocumentMut::new(), None),
        crate::store::ConfigRead::Err(why) => (DocumentMut::new(), crate::store::CONFIG_KEEP_BROKEN.then_some(why)),
    };
    // Read before the log starts (the language is picked first): the time goes to stderr.
    if std::env::var_os(crate::brand::env_var("TRACE")).is_some() {
        eprintln!("trace: {FILE} read in {} µs", t0.elapsed().as_micros());
    }
    Config { doc, broken, stamp: crate::store::config_stamp() }
}

fn config() -> &'static RwLock<Config> {
    static CONFIG: OnceLock<RwLock<Config>> = OnceLock::new();
    CONFIG.get_or_init(|| RwLock::new(read()))
}

#[cfg(test)]
thread_local! {
    static TEST_CONFIG: std::cell::RefCell<Option<Config>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub fn with_test<R>(text: &str, f: impl FnOnce() -> R) -> R {
    let doc = parse(text).expect("valid test config");
    let prev = TEST_CONFIG.with(|cell| cell.borrow_mut().replace(Config { doc, broken: None, stamp: None }));
    let res = f();
    TEST_CONFIG.with(|cell| *cell.borrow_mut() = prev);
    res
}

fn with<R>(f: impl FnOnce(&Config) -> R) -> R {
    #[cfg(test)]
    if TEST_CONFIG.with(|cell| cell.borrow().is_some()) {
        return TEST_CONFIG.with(|cell| f(cell.borrow().as_ref().expect("test config")));
    }
    f(&config().read().unwrap_or_else(|e| e.into_inner()))
}

/// The item at a dotted key ("reading.size").
fn item<'a>(doc: &'a DocumentMut, key: &str) -> Option<&'a Item> {
    key.split('.').try_fold(doc.as_item(), |it, part| it.get(part))
}

fn value<T>(key: &str, f: impl FnOnce(&Value) -> Option<T>) -> Option<T> {
    with(|c| item(&c.doc, key).and_then(Item::as_value).and_then(f))
}

pub fn string(key: &str) -> Option<String> {
    value(key, |v| v.as_str().map(str::to_owned))
}

pub fn integer(key: &str) -> Option<i64> {
    value(key, Value::as_integer)
}

pub fn switch(key: &str) -> Option<bool> {
    value(key, Value::as_bool)
}

/// A list of text, when every entry is text.
pub fn list(key: &str) -> Option<Vec<String>> {
    value(key, |v| v.as_array()?.iter().map(|x| x.as_str().map(str::to_owned)).collect())
}

/// A table's text entries, in the file's order (the others are the keymap's `problems`).
pub fn entries(key: &str) -> Vec<(String, String)> {
    with(|c| item(&c.doc, key).and_then(Item::as_table_like).map_or_else(Vec::new, |t| t.iter().filter_map(|(k, v)| Some((k.to_string(), v.as_str()?.to_string()))).collect()))
}

/// Sets `key` (`None` removes it, and a table it leaves empty), and saves the file.
pub fn set(key: &str, v: Option<impl Into<Value>>) {
    #[cfg(test)]
    if TEST_CONFIG.with(|cell| cell.borrow().is_some()) {
        TEST_CONFIG.with(|cell| {
            if let Some(c) = cell.borrow_mut().as_mut() {
                apply_set(&mut c.doc, key, v.map(Into::into));
            }
        });
        return;
    }
    let Ok(mut c) = config().write() else { return };
    apply_set(&mut c.doc, key, v.map(Into::into));
    save(&mut c);
}

fn apply_set(doc: &mut DocumentMut, key: &str, v: Option<Value>) {
    if doc.is_empty() && v.is_some() {
        doc.insert("version", toml_edit::value(VERSION));
    }
    let parts: Vec<&str> = key.split('.').collect();
    let Some((leaf, tables)) = parts.split_last() else { return };
    match v {
        Some(v) => {
            let mut at: &mut Table = doc.as_table_mut();
            for part in tables {
                let entry = at.entry(part).or_insert_with(|| {
                    let mut t = Table::new();
                    t.set_implicit(true);
                    Item::Table(t)
                });
                let Some(t) = entry.as_table_mut() else {
                    tracing::warn!("can't set {key}: {part} in {FILE} isn't a table");
                    return;
                };
                at = t;
            }
            at.insert(leaf, Item::Value(v));
        }
        None => remove(doc.as_table_mut(), &parts),
    }
}

/// Removes the entry at `parts`, then each table that leaves empty.
fn remove(t: &mut Table, parts: &[&str]) {
    match parts {
        [] => {}
        [leaf] => {
            t.remove(leaf);
        }
        [head, rest @ ..] => {
            if let Some(inner) = t.get_mut(head).and_then(Item::as_table_mut) {
                remove(inner, rest);
                if inner.is_empty() {
                    t.remove(head);
                }
            }
        }
    }
}

/// A list of text, for `set`.
pub fn array<'a>(items: impl IntoIterator<Item = &'a str>) -> toml_edit::Array {
    items.into_iter().collect()
}

fn save(c: &mut Config) {
    if let Some(why) = &c.broken {
        tracing::warn!("not saving {FILE}: it doesn't read ({why})");
        return;
    }
    if let Some(stamp) = crate::store::config_save(&c.doc.to_string()) {
        c.stamp = Some(stamp);
    } else if !crate::store::CONFIG_KEEP_BROKEN {
        c.stamp = crate::store::config_stamp();
    }
}

/// The window came back (or another tab wrote storage): the settings again if they changed since
/// they were read or written. True when they did, for the app to apply what's in them.
pub fn reload() -> bool {
    let now = crate::store::config_stamp();
    if with(|c| c.stamp == now) {
        return false;
    }
    let fresh = read();
    *config().write().unwrap_or_else(|e| e.into_inner()) = fresh;
    if let Some(path) = path() {
        tracing::info!("{} changed on disk, read again", path.display());
    } else {
        tracing::info!("stored settings changed, read again");
    }
    true
}

/// The file `from` in place of this one, if it reads (why not, else). The app applies it next.
pub fn import(text: &str) -> Result<(), String> {
    let doc = parse(text)?;
    let stamp = crate::store::config_import(text)?;
    *config().write().unwrap_or_else(|e| e.into_inner()) = Config { doc, broken: None, stamp };
    Ok(())
}

/// The file as it is now, `version` alone while everything is the default.
fn contents(c: &Config) -> String {
    if c.doc.is_empty() { format!("version = {VERSION}\n") } else { c.doc.to_string() }
}

/// The file as it is now, for a copy of it.
pub fn export() -> String {
    with(contents)
}

/// The file, written (`version` alone) if nothing has been set yet, to show it to the person.
pub fn ensure() -> Option<PathBuf> {
    let path = path()?;
    if !path.exists() && with(|c| c.broken.is_none()) {
        let text = with(contents);
        let _ = crate::store::config_save(&text);
    }
    Some(path)
}

/// What in the file is ignored, in words: the whole file when it doesn't read, else each entry
/// that isn't a setting or holds the wrong kind of value. Shortcuts are the keymap's to check.
pub fn problems() -> Vec<String> {
    with(|c| {
        if let Some(why) = &c.broken {
            return vec![t::settings_file_broken(FILE, why.as_str())];
        }
        let mut out = Vec::new();
        if let Some(v) = item(&c.doc, "version").and_then(Item::as_integer).filter(|v| *v != VERSION) {
            out.push(t::settings_file_version(FILE, v.to_string()));
        }
        visit(c.doc.as_table(), "", &mut |key: String, it: &Item| {
            if key == "shortcuts" || key.starts_with("shortcuts.") {
                return;
            }
            let Some(&(_, kind)) = KNOWN.iter().find(|(k, _)| *k == key) else {
                // A table of known settings ("reading") is looked into, not reported.
                if !(it.is_table_like() && KNOWN.iter().any(|(k, _)| k.starts_with(&format!("{key}.")))) {
                    out.push(t::settings_file_unknown(key.as_str()));
                }
                return;
            };
            let v = it.as_value();
            let fits = match kind {
                Kind::Integer => v.is_some_and(Value::is_integer),
                Kind::Text => v.is_some_and(Value::is_str),
                Kind::Switch => v.is_some_and(Value::is_bool),
                Kind::List => v.and_then(Value::as_array).is_some_and(|a| a.iter().all(Value::is_str)),
            };
            if !fits {
                out.push(match kind {
                    Kind::Integer => t::settings_file_not_number(key.as_str()),
                    Kind::Text => t::settings_file_not_text(key.as_str()),
                    Kind::Switch => t::settings_file_not_switch(key.as_str()),
                    Kind::List => t::settings_file_not_list(key.as_str()),
                });
            }
        });
        out
    })
}

/// Every entry under `t` by dotted key, a table before what's in it.
fn visit(t: &Table, prefix: &str, f: &mut impl FnMut(String, &Item)) {
    for (k, it) in t.iter() {
        let key = if prefix.is_empty() { k.to_string() } else { format!("{prefix}.{k}") };
        f(key.clone(), it);
        if let Some(inner) = it.as_table() {
            visit(inner, &key, f);
        }
    }
}

/// The machine's own state, kept apart from the settings: `state.json` in the state folder on
/// desktop (offers shown, the debug logs switch, scanners), or `state:v1` in `localStorage` in
/// the browser.
pub fn state() -> crate::store::State {
    crate::store::state()
}
