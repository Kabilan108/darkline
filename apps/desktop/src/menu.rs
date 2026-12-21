//! The window's commands as menus: the native menu bar on macOS, and on every OS the ≡ menu at
//! the titlebar's start (`chrome::tab_bar`), as OpenCode does. Both are built from the commands'
//! table (`commands::all`), those with a menu. ≡ is the app's: an update, opening and saving
//! files and the app-wide items (macOS's app menu), and off macOS, where Rune has no menu bar,
//! File, Edit, View, Bookmarks and Window, and Quit; the toolbar's ⋯ is the document's
//! (`tools::more`). Menu-bar items are `keys_first`, so the keymap (`keymap::dispatch`) hears
//! their keys first and an item runs only when it's picked. On macOS Rune adds the standard Edit
//! and Window items; the pop-up carries its own Edit basics and Quit.

use crate::app::App;
use crate::commands::{self, Command};
use crate::keymap::Layer;
use crate::own_menu::{Item, Row, Rows};
use reader_i18n::{Msg, t};
use rune::{MenuItem, Tx};
use rune_kit::glyphs;
use rune_theme_opencode::icons as ic;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// What a menu is called in the current language. The ids stay English: the macOS menu bar
/// takes these names through Rune's labels (`Label::Menu`), the ≡ menu from here.
pub fn menu_name(id: &str) -> &'static str {
    match id {
        "File" => t::menu_file(),
        "Edit" => t::menu_edit(),
        "View" => t::menu_view(),
        "Bookmarks" => t::menu_bookmarks(),
        "Window" => t::menu_window(),
        _ => "",
    }
}

/// The menus in the order the pop-up shows them (off macOS).
const MENUS: [&str; 5] = ["File", "Edit", "View", "Bookmarks", "Window"];

/// The ≡ menu's own commands by id, group by group, with their icons: opening and saving files
/// above the menus, the app's own below them (macOS's app menu, and View ▸ All commands). The
/// menus leave these out, and Quit (Exit on Windows) comes last, off macOS.
const TOP: [&[(&str, Option<&rune::Icon>)]; 3] = [
    &[("open", Some(&ic::FOLDER)), ("open-recent", Some(&ic::FILE_DOCUMENT)), ("new-from-scanner", Some(&crate::tools::SCANNER))],
    // Saving at the top, not in File (owner): Save, the browser's Save as (Drive)… and Save as…;
    // on a Google Drive file's tab Save (Drive), Save as (Drive)… and Download… (`icon_now`).
    &[("save", Some(&ic::DOWNLOAD)), ("save-as-drive", Some(&ic::CLOUD_UPLOAD)), ("save-as", None)],
    // The kit's keyboard: the theme's KEYBOARD is an arrow up, which reads as Shift.
    &[("all-commands", Some(&ic::MAGNIFYING_GLASS_MENU)), ("settings", Some(&ic::SETTINGS_GEAR)), ("keyboard-shortcuts", Some(&glyphs::KEYBOARD)), ("whats-new", Some(&ic::OUTLINE_LIST_CHANGELOG)), ("check-for-updates", None), ("about", Some(&ic::INFO))],
];
const QUIT: [&str; 2] = ["quit", "exit"];

fn on_top(id: &str) -> bool {
    TOP.iter().any(|g| g.iter().any(|(t, _)| *t == id)) || QUIT.contains(&id)
}

/// The menu bar wants building again (`sync`): a shortcut, a language or an item's words changed.
static STALE: AtomicBool = AtomicBool::new(false);
/// What the menu bar was last built from (`shown`); 0 before it was.
static SHOWN: AtomicU64 = AtomicU64::new(0);

/// macOS: the menu bar again, with the shortcuts and words as they are now, at the next poll
/// (`sync`). The ≡ menu reads them as it opens.
pub fn refresh() {
    STALE.store(true, Ordering::Relaxed);
    if let Some(h) = crate::WINDOW_HANDLE.get() {
        h.wake();
    }
}

/// What the menu bar shows that changes with the window: enabled items, checked items and the
/// recent files.
fn shown(s: &App) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    for c in commands::all().iter().filter(|c| c.is_placed() && c.is_command()) {
        c.is_enabled(s).hash(&mut h);
    }
    s.dark_pages().hash(&mut h);
    s.recent.hash(&mut h);
    // The tab commands' titles and whether they show follow these.
    s.tab_layout.vertical.hash(&mut h);
    s.tab_layout.pinned.hash(&mut h);
    s.tab().and_then(|t| t.group).hash(&mut h);
    for g in &s.tab_groups {
        g.id.hash(&mut h);
        g.collapsed.hash(&mut h);
    }
    h.finish() | 1
}

/// macOS, after every turn (`app::poll`): the menu bar again when what it shows changed. Its items
/// are enabled as the ≡ menu and the palette offer them (AppKit can't ask the app as a menu opens),
/// so with no document File ▸ Save waits for one rather than doing nothing.
pub fn sync(s: &App) {
    if !cfg!(target_os = "macos") {
        return;
    }
    let now = shown(s);
    if SHOWN.swap(now, Ordering::Relaxed) == now && !STALE.swap(false, Ordering::Relaxed) {
        return;
    }
    STALE.store(false, Ordering::Relaxed);
    if let Some(h) = crate::WINDOW_HANDLE.get()
        && let Err(e) = h.set_menu(items(Some(s)))
    {
        tracing::warn!("can't update the menu bar: {e}");
    }
}

/// `c`'s key equivalent in the menu bar: only a command whose keys work anywhere in the window.
/// One that works in a part of it (Return in the outline, ⌫ on selected pages) would run from
/// the menu bar whenever the keymap left the key.
fn equivalent(m: MenuItem<App>, c: &Command) -> MenuItem<App> {
    if !matches!(c.layer(), Layer::Global | Layer::Document) {
        return m;
    }
    match crate::keymap::chords(c.id()).first().and_then(crate::keymap::shortcut) {
        Some(sc) => m.key_equivalent(sc),
        None => m,
    }
}

/// A recent file's name, and the folder it's in.
fn name_and_folder(path: &Path) -> (String, String) {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = path.parent().and_then(|d| d.file_name()).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    (name, dir)
}

/// The macOS menu bar, its items enabled as `s` has them (all of them before there's a state).
pub fn items(s: Option<&App>) -> Vec<MenuItem<App>> {
    let on = |c: &Command| s.is_none_or(|s| c.is_enabled(s));
    let title = |c: &'static Command| match s {
        Some(s) => c.title_for(s),
        None => c.title(),
    };
    // Picked, it runs as from the palette (`Command::run`): only if it still can.
    let run = |c: &'static Command| MenuItem::with_action(title(c), move |s: &mut App, tx: &mut Tx| c.run(s, tx)).id(c.id()).keys_first();
    let recent = |c: &'static Command| {
        let files = s.map_or(&[][..], |s| s.recent.as_slice()).iter().enumerate().map(|(i, path)| {
            let open = path.clone();
            MenuItem::with_action(name_and_folder(path).0, move |s: &mut App, _: &mut Tx| s.open_path(open.clone())).id(format!("{}-{i}", c.id()))
        });
        MenuItem::submenu(c.title(), files.collect::<Vec<_>>()).id(c.id())
    };
    let one = |c: &'static Command| {
        let m = match (c.action(), c.is_app_menu()) {
            // Its id is the command's (`Command::id`), the same in every language, so scripts
            // and tools name it once (`{"menu": "compare-with"}`).
            (Some(action), true) if c.is_about() => MenuItem::about(c.title(), action).id(c.id()),
            (Some(_), true) => run(c),
            (Some(_), false) if c.id() == "open-recent" => recent(c).menu(c.menu()),
            (Some(_), false) => run(c).menu(c.menu()),
            (None, true) => MenuItem::separator(),
            (None, false) => MenuItem::separator().menu(c.menu()),
        };
        let m = equivalent(m, c).enabled(on(c));
        let m = if c.id() == "dark-pages" { m.checked(s.is_some_and(App::dark_pages)) } else { m };
        match c.after() {
            Some(a) => m.after(a),
            None => m,
        }
    };
    let mut out: Vec<MenuItem<App>> = Vec::new();
    // The submenu being filled: its title, menu, anchor, items, and whether any can run.
    type Open = Option<(Msg, &'static str, Option<&'static str>, Vec<MenuItem<App>>, bool)>;
    let mut open: Open = None;
    let close = |open: &mut Open, out: &mut Vec<MenuItem<App>>| {
        if let Some((sub, menu, after, items, any)) = open.take() {
            let m = MenuItem::submenu(sub.text(), items).id(sub.english()).menu(menu).enabled(any);
            out.push(match after {
                Some(a) => m.after(a),
                None => m,
            });
        }
    };
    for c in commands::all().iter().filter(|c| c.is_placed() && !c.is_popup_only()) {
        match c.sub() {
            Some(sub) => {
                if open.as_ref().is_none_or(|(s, ..)| *s != sub) {
                    close(&mut open, &mut out);
                    open = Some((sub, c.menu(), c.after(), Vec::new(), false));
                }
                // Inside a submenu an item has no menu of its own.
                let m = equivalent(run(c), c).enabled(on(c));
                if let Some((.., items, any)) = open.as_mut() {
                    items.push(m);
                    *any |= on(c);
                }
            }
            None => {
                close(&mut open, &mut out);
                out.push(one(c));
            }
        }
    }
    close(&mut open, &mut out);
    out
}

/// The ≡ menu: the update, opening and saving files, off macOS the menus (one submenu each), the
/// app's own items, then off macOS Quit. An item's id is its place in `commands::all`, for
/// `pick`; what can't run now is left out (a submenu with nothing in it too), not greyed.
pub fn popup(s: &App) -> Vec<Row> {
    let all = commands::all();
    let item_of = |i: usize, c: &Command| {
        // Undo names an agent's edit while one is next (agents.rs). macOS's Edit ▸ Undo is
        // AppKit's own item, which the table can't retitle: there the strip's Undo its changes does.
        let title = (c.id() == "undo").then(crate::agents::undo_title_now).flatten().unwrap_or_else(|| c.title_for(s).to_string());
        let item = Item::new(i.to_string(), title).shortcut_of(c.id());
        if c.id() == "dark-pages" {
            return item.checked(s.dark_pages());
        }
        match c.tool {
            Some((_, icon)) => item.icon(icon),
            None => item,
        }
    };
    // An update first, with its action (updater/view.rs); Check for updates then stands down.
    let update = crate::updater::view::popup_item();
    let updating = update.is_some();
    let mut rows = match update {
        Some(update) => Rows::new().item(update).group(),
        None => Rows::new(),
    };
    for (n, group) in TOP.iter().enumerate() {
        if n == TOP.len() - 1 && !cfg!(target_os = "macos") {
            rows = menus(s, rows, &item_of).group();
        }
        for (id, icon) in group.iter() {
            let Some((i, c)) = all.iter().enumerate().find(|(_, c)| c.is_command() && c.id() == *id) else { continue };
            if !c.is_enabled(s) || (updating && *id == "check-for-updates") {
                continue;
            }
            let item = if *id == "open-recent" { recent(s, c) } else { item_of(i, c) };
            rows = rows.item(match icon_now(id).or(*icon) {
                Some(icon) => item.icon(icon),
                None => item,
            });
        }
        rows = rows.group();
    }
    if !cfg!(target_os = "macos")
        && let Some((i, c)) = all.iter().enumerate().find(|(_, c)| c.is_command() && QUIT.contains(&c.id()))
    {
        rows = rows.item(item_of(i, c));
    }
    rows.done()
}

/// On a Google Drive file's tab in the browser, Save goes to Drive and Save as downloads
/// (`drive::menu_title`): their icons say so.
fn icon_now(_id: &str) -> Option<&'static rune::Icon> {
    #[cfg(target_arch = "wasm32")]
    if crate::drive::menu_title(reader_i18n::msg::SAVE).is_some() {
        return match _id {
            "save" => Some(&ic::CLOUD_UPLOAD),
            "save-as" => Some(&ic::DOWNLOAD),
            _ => None,
        };
    }
    None
}

/// Open recent ▸, the files closed last with their folders.
fn recent(s: &App, c: &Command) -> Item {
    let files = s.recent.iter().enumerate().fold(Rows::new(), |rows, (i, path)| {
        let (name, dir) = name_and_folder(path);
        rows.item(Item::new(format!("recent-{i}"), name).icon(&ic::FILE_DOCUMENT).description(dir))
    });
    Item::new(c.id(), c.title()).submenu(files.done())
}

/// Off macOS, the menu bar's menus as submenus of `rows`, without what ≡ has on its own.
fn menus(s: &App, rows: Rows, item_of: &dyn Fn(usize, &Command) -> Item) -> Rows {
    let all = commands::all();
    MENUS.iter().fold(rows, |menu, name| {
        let mine: Vec<(usize, &Command)> = all.iter().enumerate().filter(|(_, c)| c.menu() == *name && !(c.is_app_menu() && !c.is_command()) && !on_top(c.id())).collect();
        let mut sub = Rows::new();
        let mut k = 0;
        while k < mine.len() {
            let (i, c) = mine[k];
            match (c.is_command(), c.sub()) {
                (false, _) => sub = sub.group(),
                (true, None) => sub = sub.item_if(c.is_enabled(s), item_of(i, c)),
                // A submenu of the neighbouring entries that share it.
                (true, Some(title)) => {
                    let mut inner = Rows::new();
                    while k < mine.len() && mine[k].1.sub() == Some(title) {
                        inner = inner.item_if(mine[k].1.is_enabled(s), item_of(mine[k].0, mine[k].1));
                        k += 1;
                    }
                    let inner = inner.done();
                    sub = sub.item_if(!inner.is_empty(), Item::new(format!("sub-{i}"), title.text()).submenu(inner));
                    continue;
                }
            }
            k += 1;
        }
        let sub = sub.done();
        menu.item_if(!sub.is_empty(), Item::new(*name, menu_name(name)).submenu(sub))
    })
}

/// An item picked from `popup`.
pub fn pick(s: &mut App, id: &str, tx: &mut Tx) {
    if id == "update" {
        return crate::updater::view::update_now(s, tx);
    }
    if let Some(path) = id.strip_prefix("recent-").and_then(|i| i.parse::<usize>().ok()).and_then(|i| s.recent.get(i).cloned()) {
        return s.open_path(path);
    }
    if let Some(c) = id.parse::<usize>().ok().and_then(|i| commands::all().get(i)) {
        c.run(s, tx);
    }
}
