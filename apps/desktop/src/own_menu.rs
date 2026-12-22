//! The app's own pop-up menus: rune-kit's Menu, as the toolbar's ⋯ and the tools' option menus,
//! for every right-click and button menu (the system's grey, icon-less menus are gone; macOS's
//! menu bar stays native). One open at a time: `open` sets it, `layer` draws it over the window.
//! Rows that can't act now are left out, not greyed (DESIGN.md).

use crate::app::App;
use rune::{El, Icon, Tx};
use rune_kit::{Kit, Menu, MenuEntry, MenuItem};
use std::rc::Rc;

/// A row: an item or a rule between groups.
pub enum Row {
    Item(Item),
    Separator,
}

/// What a row says and does: its id (handed to the menu's pick), label, icon, shortcut, check and
/// the rows of its submenu.
pub struct Item {
    id: String,
    label: String,
    icon: Option<&'static Icon>,
    shortcut: String,
    checked: Option<bool>,
    /// A colour's swatch in the icon's place (a highlight colour).
    swatch: Option<rune::Color>,
    /// It destroys something (Delete): drawn in the danger colour.
    danger: bool,
    /// A line under its label (an update's version).
    description: Option<String>,
    sub: Vec<Row>,
}

impl Item {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Item { id: id.into(), label: label.into(), icon: None, shortcut: String::new(), checked: None, swatch: None, danger: false, description: None, sub: Vec::new() }
    }
    pub fn icon(mut self, i: &'static Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// Command `id`'s chord, as the menu bar writes it (the person's own, if changed).
    pub fn shortcut_of(mut self, id: &str) -> Self {
        self.shortcut = crate::keymap::label(id);
        self
    }
    pub fn swatch(mut self, c: rune::Color) -> Self {
        self.swatch = Some(c);
        self
    }
    pub fn checked(mut self, on: bool) -> Self {
        self.checked = Some(on);
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    pub fn description(mut self, d: impl Into<String>) -> Self {
        self.description = Some(d.into());
        self
    }
    pub fn submenu(mut self, rows: Vec<Row>) -> Self {
        self.sub = rows;
        self
    }
}

/// Rows built group by group: a rule only between groups that have rows.
#[derive(Default)]
pub struct Rows(Vec<Row>);

impl Rows {
    pub fn new() -> Self {
        Rows(Vec::new())
    }
    /// `it` in the current group.
    pub fn item(mut self, it: Item) -> Self {
        self.0.push(Row::Item(it));
        self
    }
    /// `it` when `shown`.
    pub fn item_if(self, shown: bool, it: Item) -> Self {
        if shown { self.item(it) } else { self }
    }
    /// The next group starts here (a rule, once it has a row after one before).
    pub fn group(mut self) -> Self {
        if matches!(self.0.last(), Some(Row::Item(_))) {
            self.0.push(Row::Separator);
        }
        self
    }
    pub fn done(mut self) -> Vec<Row> {
        while matches!(self.0.last(), Some(Row::Separator)) {
            self.0.pop();
        }
        self.0
    }
}

/// Where a menu opens: at a right-click's point, or under the element with this key (a button).
#[derive(Clone)]
pub enum At {
    Point(f32, f32),
    Under(String),
    /// Under the text selection's last line (reading mode's column), else under the element keyed
    /// so (the selection's last text) once the selection's gone.
    Selection(String),
}

impl From<rune::PointerPress> for At {
    fn from(p: rune::PointerPress) -> Self {
        At::Point(p.x, p.y)
    }
}

/// An empty icon: a row without one, in a menu where others have one, keeps its label in line.
static BLANK: Icon = Icon { name: "blank", view: 16.0, body: "" };

/// Whether any of `rows` has a leading icon or swatch (then the others get `BLANK`).
fn inset(rows: &[Row]) -> bool {
    rows.iter().any(|r| matches!(r, Row::Item(it) if it.icon.is_some() || it.swatch.is_some()))
}

/// What the picked item's id does.
type Pick = Rc<dyn Fn(&mut App, &str, &mut Tx)>;

/// The menu open: its name for screen readers, rows, place, the submenus open (each one's row,
/// from the top) and what a pick does.
pub struct Open {
    label: String,
    rows: Vec<Row>,
    pub at: At,
    sub: Vec<usize>,
    pick: Pick,
}

impl Open {
    /// Top-level item ids in the currently open menu, in display order.
    pub fn item_ids(&self) -> Vec<&str> {
        self.rows
            .iter()
            .filter_map(|r| match r {
                Row::Item(it) => Some(it.id.as_str()),
                Row::Separator => None,
            })
            .collect()
    }

    /// Whether the currently open menu contains a top-level item with `id`.
    pub fn has_item(&self, id: &str) -> bool {
        self.rows.iter().any(|r| matches!(r, Row::Item(it) if it.id == id))
    }

    /// Invoke the menu's pick callback for `id` and close the menu (for tests and headless driving).
    pub fn select(s: &mut App, id: &str, tx: &mut Tx) -> bool {
        let Some(o) = s.own_menu.as_ref() else { return false };
        if !o.has_item(id) {
            return false;
        }
        let pick = o.pick.clone();
        closed(s);
        pick(s, id, tx);
        true
    }
}

/// The menu gone, picked from or dismissed. A rail that peeked open for it folds: the menu's
/// block read as the pointer leaving, and Rune reports the pointer over the rail again if it is.
fn closed(s: &mut App) {
    s.own_menu = None;
    s.rail.peek = false;
}

/// Opens `rows` at `at`, `pick` running with the picked item's id (the menu closed first).
pub fn open(s: &mut App, label: impl Into<String>, rows: Vec<Row>, at: impl Into<At>, pick: impl Fn(&mut App, &str, &mut Tx) + 'static) {
    if rows.is_empty() {
        return;
    }
    s.own_menu = Some(Open { label: label.into(), rows, at: at.into(), sub: Vec::new(), pick: Rc::new(pick) });
    s.mark_dirty();
}

/// The open menu with its submenu `id` shown (a row at its top level).
pub fn show_sub(s: &mut App, id: &str) {
    if let Some(o) = &mut s.own_menu
        && let Some(i) = o.rows.iter().position(|r| matches!(r, Row::Item(it) if it.id == id && !it.sub.is_empty()))
    {
        o.sub = vec![i];
    }
}

/// Whether the open menu is the one under the element keyed `key` (its button): the button holds
/// its pressed fill while it's open (`.expanded`), as the triggers of Rune's own menus do.
pub fn open_under(s: &App, key: &str) -> bool {
    s.own_menu.as_ref().is_some_and(|o| matches!(&o.at, At::Under(k) if k == key))
}

/// The gap under a menu's or popover's button, Rune's `Menu`'s: with 4 one under the toolbar
/// covered the toolbar's foot and its hairline.
pub const GUTTER: f32 = 6.0;

/// A window narrower than this can't hold a menu and its submenu side by side (a menu with
/// shortcuts is about 300 pt wide, and a squeezed submenu cuts its words to a letter): there a
/// submenu opens in its menu's place, as the phones' menus do, under a row back to its parent.
const IN_PLACE_BELOW: f32 = 600.0;

/// The open menu, over the window. `under`: the box an `At::Under` or `At::Selection` menu opens
/// beneath, in window coordinates (none yet: it opens next frame); `window_w`: the window's width.
pub fn layer(s: &App, k: &Kit, under: Option<[f32; 4]>, window_w: Option<f32>, layer: &mut Vec<El>) {
    let Some(o) = &s.own_menu else { return };
    let mut m = Menu::new("own-menu").label(o.label.clone()).open(true).min_width(200.0).on_close(closed);
    match &o.at {
        At::Point(x, y) => m = m.at(*x, *y),
        At::Under(_) | At::Selection(_) => {
            let Some([x, y, w, h]) = under else { return };
            // A synthetic trigger in window coordinates, so the menu flips and stays inside the
            // window instead of overflowing below a button inside a scrolled page.
            layer.push(rune::el().key("own-menu-trigger").absolute(x, y).size(w, h).unmirrored().a11y_hidden());
            m = m.gutter(GUTTER);
        }
    }
    if window_w.is_some_and(|w| w < IN_PLACE_BELOW) {
        // The submenu open (`o.sub`, from the top) in the menu's place, under its parent's name.
        let (mut rows, mut parent) = (&o.rows, None);
        for &i in &o.sub {
            let Some(Row::Item(it)) = rows.get(i) else { break };
            if it.sub.is_empty() {
                break;
            }
            (rows, parent) = (&it.sub, Some(it));
        }
        if let Some(p) = parent {
            let back = rune::icon(&rune_theme_opencode::icons::CHEVRON_LEFT, k.text_size(14.0)).color(k.c.icon_base).mirror_in_rtl();
            m = m
                .item(MenuItem::new(p.label.clone()).key("own-menu-back").lead(back).on_select(|s: &mut App| {
                    if let Some(o) = &mut s.own_menu {
                        o.sub.pop();
                    }
                }))
                .separator();
        }
        let pad = inset(rows);
        for (i, row) in rows.iter().enumerate() {
            m = match row {
                Row::Separator => m.separator(),
                Row::Item(it) if it.sub.is_empty() => m.item(leaf(it, pad, k, &o.pick)),
                Row::Item(it) => {
                    let path = [o.sub.as_slice(), &[i]].concat();
                    // Its chevron, with nothing beside it: picked, the submenu takes the menu's place.
                    m.item(base(it, pad, k).submenu(Vec::new(), false).on_select(move |s: &mut App| {
                        if let Some(o) = &mut s.own_menu {
                            o.sub = path.clone();
                        }
                    }))
                }
            };
        }
        m.build_overlay(k, layer);
        return;
    }
    let pad = inset(&o.rows);
    for (i, row) in o.rows.iter().enumerate() {
        m = match row {
            Row::Separator => m.separator(),
            Row::Item(it) => m.item(item(it, pad, k, vec![i], &o.sub, &o.pick)),
        };
    }
    m.build_overlay(k, layer);
}

/// Row `it` at `path` (its index in each menu from the top), `pad` when a row beside it has an
/// icon or swatch; `open` the submenus open.
fn item(it: &Item, pad: bool, k: &Kit, path: Vec<usize>, open: &[usize], pick: &Pick) -> MenuItem {
    if it.sub.is_empty() {
        return leaf(it, pad, k, pick);
    }
    let sub_pad = inset(&it.sub);
    let entries = it
        .sub
        .iter()
        .enumerate()
        .map(|(j, r)| match r {
            Row::Separator => MenuEntry::Separator,
            Row::Item(sub) => MenuEntry::item(item(sub, sub_pad, k, [path.as_slice(), &[j]].concat(), open, pick)),
        })
        .collect();
    let shown = open.starts_with(&path);
    base(it, pad, k).submenu(entries, shown).on_submenu(move |s: &mut App, on| {
        if let Some(o) = &mut s.own_menu {
            if on {
                o.sub = path.clone();
            } else if o.sub.starts_with(&path) {
                o.sub.truncate(path.len() - 1);
            }
        }
    })
}

/// A row's look: label, icon or swatch (or room for one, `pad`), shortcut and check.
fn base(it: &Item, pad: bool, k: &Kit) -> MenuItem {
    let mut m = MenuItem::new(it.label.clone()).key(format!("own-menu-{}", it.id));
    match (it.swatch, it.icon) {
        (Some(c), _) => m = m.lead(crate::edit::markup::swatch(c, 14.0, k)),
        (None, Some(i)) => m = m.icon(i),
        (None, None) if pad => m = m.icon(&BLANK),
        (None, None) => {}
    }
    if !it.shortcut.is_empty() {
        m = m.shortcut(it.shortcut.clone());
    }
    if let Some(c) = it.checked {
        m = m.checked(c);
    }
    if let Some(d) = &it.description {
        m = m.description(d.clone());
    }
    m.danger(it.danger)
}

fn leaf(it: &Item, pad: bool, k: &Kit, pick: &Pick) -> MenuItem {
    let (id, pick) = (it.id.clone(), pick.clone());
    base(it, pad, k).on_select_tx(move |s: &mut App, tx: &mut Tx| {
        closed(s);
        pick(s, &id, tx);
    })
}
