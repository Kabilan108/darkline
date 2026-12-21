//! Tab groups and the vertical tab bar's actions: the group header's menu, adding a tab to a
//! group from its menu, renaming, colouring, folding, moving and closing a group. The layout and
//! the groups themselves live on the session and in `reader_core::tabs`.

use crate::app::App;
use crate::own_menu::{Item, Row, Rows};
use reader_core::tabs::{GROUP_COLORS_LIGHT, TabGroup};
use reader_i18n::t;
use rune::{Color, El, PointerPress, TextEdit, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, TextInput};
use rune_theme_opencode::icons as ic;

/// The group being renamed: its id and the field's text.
pub struct Edit {
    pub group: u64,
    pub name: TextEdit,
}

/// Whether the rename dialog is open (it blocks the page's keys and shortcuts).
pub fn dialog_open(s: &App) -> bool {
    s.rail.edit.is_some()
}

/// A group colour from its index (0..7) for the current appearance.
pub fn color(index: u8, dark: bool) -> Color {
    let rgb = if dark {
        reader_core::tabs::GROUP_COLORS_DARK[index as usize % 8]
    } else {
        GROUP_COLORS_LIGHT[index as usize % 8]
    };
    let channel = |shift: u32| rune::color::srgb_decode(((rgb >> shift) & 0xff) as f32 / 255.0);
    Color {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.0,
    }
}

fn color_name(index: u8) -> &'static str {
    match index % 8 {
        0 => t::group_teal(),
        1 => t::group_blue(),
        2 => t::group_purple(),
        3 => t::group_pink(),
        4 => t::group_red(),
        5 => t::group_orange(),
        6 => t::group_yellow(),
        _ => t::group_green(),
    }
}

fn group_title(group: &TabGroup) -> String {
    if group.name.trim().is_empty() {
        format!("{} {}", t::new_tab_group(), group.id)
    } else {
        group.name.clone()
    }
}

/// Switch between the horizontal tab strip and the vertical tab bar.
pub fn toggle_vertical(s: &mut App, tx: &mut Tx) {
    // The centred title and the strip occupy the same band. Retire the old labels
    // with the old workspace, rather than fading them across the new title.
    tx.instant();
    s.rail.peek = false;
    s.tab_drag = Default::default();
    s.reveal_tab = true;
    s.tab_layout.vertical = !s.tab_layout.vertical;
    s.mark_tabs_changed();
}

/// Pin the vertical tab bar open or let it collapse.
pub fn toggle_pin(s: &mut App) {
    s.rail.peek = false;
    s.tab_layout.pinned = !s.tab_layout.pinned;
    s.mark_tabs_changed();
}

/// Put tab `id` in a new group, at the first colour no group uses (else the next in order).
pub fn new_group(s: &mut App, id: u64) {
    if !s.tabs.iter().any(|tab| tab.id == id) {
        return;
    }
    set_group(s, id, None);
    let gid = (1..).find(|id| !s.tab_groups.iter().any(|g| g.id == *id)).unwrap();
    let used = |c: u8| s.tab_groups.iter().any(|g| g.color % 8 == c);
    let color = (0..8).find(|&c| !used(c)).unwrap_or((gid % 8) as u8);
    if let Some(tab) = s.tabs.iter_mut().find(|tab| tab.id == id) {
        tab.group = Some(gid);
    }
    s.tab_groups.push(TabGroup {
        id: gid,
        name: format!("{} {gid}", t::new_tab_group()),
        color,
        collapsed: false,
    });
    s.prune_tab_groups();
    s.mark_tabs_changed();
}

/// Put tab `id` in group `group`, or in none (`None`).
pub fn set_group(s: &mut App, id: u64, group: Option<u64>) {
    if let Some(g) = group
        && !s.tab_groups.iter().any(|x| x.id == g)
    {
        return;
    }
    let Some(i) = s.tabs.iter().position(|tab| tab.id == id) else {
        return;
    };
    let old = s.tabs[i].group;
    match group {
        Some(g) if old != Some(g) => {
            // Join the group at the end of its contiguous range, as the phones' model does.
            let end = s
                .tabs
                .iter()
                .position(|tab| tab.group == Some(g))
                .map(|start| {
                    let end = start
                        + s.tabs[start..]
                            .iter()
                            .take_while(|tab| tab.group == Some(g))
                            .count();
                    end - usize::from(i < end)
                })
                .unwrap_or(s.tabs.len().saturating_sub(1));
            if s.tabs.len() > 1 {
                s.reorder_tab(i, end.min(s.tabs.len() - 1));
            }
            if let Some(tab) = s.tabs.iter_mut().find(|tab| tab.id == id) {
                tab.group = Some(g);
            }
        }
        None if old.is_some() => {
            // Leaving from the middle must not split the old group into two headers.
            let last = s.tabs.iter().rposition(|t| t.group == old).unwrap_or(i);
            s.tabs[i].group = None;
            s.reorder_tab(i, last);
        }
        _ => return,
    }
    s.prune_tab_groups();
    s.mark_tabs_changed();
}

/// Fold or unfold group `group`'s tabs.
pub fn toggle_group(s: &mut App, group: u64) {
    let Some(g) = s.tab_groups.iter_mut().find(|g| g.id == group) else {
        return;
    };
    g.collapsed = !g.collapsed;
    s.mark_tabs_changed();
}

/// Move group `group`'s tabs together so they come before tab index `to`.
pub fn move_group(s: &mut App, group: u64, to: usize) {
    let ids: Vec<u64> = s.tabs.iter().map(|tab| tab.id).collect();
    let members: Vec<u64> = s
        .tabs
        .iter()
        .filter(|tab| tab.group == Some(group))
        .map(|tab| tab.id)
        .collect();
    if members.is_empty() {
        return;
    }
    let is_member = |id: u64| members.contains(&id);
    let mut desired: Vec<u64> = ids.iter().copied().filter(|id| !is_member(*id)).collect();
    let at = to.min(desired.len());
    for (i, id) in members.iter().enumerate() {
        desired.insert(at + i, *id);
    }
    for (want, id) in desired.iter().enumerate() {
        let Some(now) = s.tabs.iter().position(|tab| tab.id == *id) else {
            break;
        };
        if now != want {
            s.reorder_tab(now, want);
        }
    }
    s.mark_tabs_changed();
}

fn ungroup(s: &mut App, group: u64) {
    for tab in &mut s.tabs {
        if tab.group == Some(group) {
            tab.group = None;
        }
    }
    s.tab_groups.retain(|g| g.id != group);
    s.prune_tab_groups();
    s.mark_tabs_changed();
}

fn close_group(s: &mut App, group: u64) {
    let ids: Vec<u64> = s
        .tabs
        .iter()
        .filter(|tab| tab.group == Some(group))
        .map(|tab| tab.id)
        .collect();
    s.rail.closing = ids;
    s.rail.closing.reverse();
    continue_close(s);
}

/// Stop at the first unsaved document. The ordinary save/discard continuation resumes
/// this queue only after that tab has actually closed.
pub fn continue_close(s: &mut App) {
    while let Some(id) = s.rail.closing.pop() {
        s.close_tab_id(id);
        if s.tabs.iter().any(|t| t.id == id) {
            if s.edit.closing.is_none() {
                s.rail.closing.clear();
            }
            return;
        }
    }
}

fn set_color(s: &mut App, group: u64, color: u8) {
    let Some(g) = s.tab_groups.iter_mut().find(|g| g.id == group) else {
        return;
    };
    g.color = color % 8;
    s.mark_tabs_changed();
}

fn start_rename(s: &mut App, group: u64) {
    let Some(g) = s.tab_groups.iter().find(|g| g.id == group) else {
        return;
    };
    let mut name = TextEdit::new(g.name.clone());
    name.set_selection(0, g.name.len());
    s.rail.edit = Some(Edit { group, name });
    s.mark_dirty();
}

fn commit_rename(s: &mut App) {
    let Some(edit) = s.rail.edit.as_ref() else {
        return;
    };
    let name = edit.name.text.trim().to_string();
    if name.is_empty() {
        return;
    }
    let group = edit.group;
    s.rail.edit = None;
    if let Some(g) = s.tab_groups.iter_mut().find(|g| g.id == group) {
        g.name = name;
    }
    s.mark_tabs_changed();
}

/// A group header's context menu: open in group, rename, colour, fold, ungroup and close.
pub fn menu(s: &mut App, group: u64, p: PointerPress) {
    let Some(g) = s.tab_groups.iter().find(|g| g.id == group) else {
        return;
    };
    let (label, chosen, collapsed) = (group_title(g), g.color % 8, g.collapsed);
    let colors: Vec<Row> = (0..8u8)
        .map(|i| {
            Row::Item(
                Item::new(format!("color-{i}"), color_name(i))
                    .swatch(color(i, false))
                    .checked(i == chosen),
            )
        })
        .collect();
    let rows = Rows::new()
        .item(Item::new("open-in-group", t::open_in_group()).icon(&ic::OPEN_FILE))
        .item(Item::new("rename", t::rename_tab_group()).icon(&ic::EDIT))
        .item(
            Item::new("color", t::change_group_color())
                .swatch(color(chosen, false))
                .submenu(colors),
        )
        .item(
            Item::new(
                "toggle",
                if collapsed {
                    t::expand_tab_group()
                } else {
                    t::collapse_tab_group()
                },
            )
            .icon(if collapsed {
                &ic::CHEVRON_RIGHT
            } else {
                &ic::CHEVRON_DOWN
            }),
        )
        .group()
        .item(Item::new("ungroup", t::ungroup_tabs()))
        .group()
        .item(
            Item::new("close-group", t::close_tab_group())
                .icon(&ic::CLOSE)
                .danger(),
        )
        .done();
    crate::own_menu::open(s, label, rows, p, move |s, picked, tx| match picked {
        "open-in-group" => crate::rail::open_in(s, group, tx),
        "rename" => start_rename(s, group),
        "toggle" => toggle_group(s, group),
        "ungroup" => ungroup(s, group),
        "close-group" => close_group(s, group),
        picked if picked.starts_with("color-") => {
            if let Ok(i) = picked["color-".len()..].parse::<u8>() {
                set_color(s, group, i);
            }
        }
        _ => {}
    });
}

/// The tab menu's group rows: Add to group (each group, its swatch and check), Add to new group,
/// and Remove from group when the tab is in one.
pub fn tab_items(s: &App, id: u64, rows: Rows) -> Rows {
    let Some(tab) = s.tabs.iter().find(|tab| tab.id == id) else {
        return rows;
    };
    let mut rows = rows.group();
    if !s.tab_groups.is_empty() {
        let items: Vec<Row> = s
            .tab_groups
            .iter()
            .map(|g| {
                Row::Item(
                    Item::new(format!("to-group-{}", g.id), group_title(g))
                        .swatch(color(g.color, false))
                        .checked(tab.group == Some(g.id)),
                )
            })
            .collect();
        rows = rows.item(Item::new("add-to-group", t::add_to_group()).submenu(items));
    }
    rows = rows.item(Item::new("new-group", t::add_new_tab_group()));
    if tab.group.is_some() {
        rows = rows.item(Item::new("remove-from-group", t::remove_from_group()));
    }
    rows
}

/// What a picked tab-menu group row does; false when `picked` isn't one of them.
pub fn pick(s: &mut App, id: u64, picked: &str, _tx: &mut Tx) -> bool {
    match picked {
        "new-group" => new_group(s, id),
        "remove-from-group" => set_group(s, id, None),
        picked if picked.starts_with("to-group-") => {
            let Ok(group) = picked["to-group-".len()..].parse::<u64>() else {
                return false;
            };
            set_group(s, id, Some(group));
        }
        _ => return false,
    }
    true
}

/// The rename dialog, over the window's other layers.
pub fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(edit) = &s.rail.edit else { return };
    let group = edit.group;
    let empty = edit.name.text.trim().is_empty();
    let input = TextInput::new(&edit.name)
        .label(t::tab_group_name())
        .width(None)
        .autofocus()
        .invalid(empty)
        .on_edit(move |s: &mut App| {
            let edit = s.rail.edit.get_or_insert_with(|| Edit {
                group,
                name: TextEdit::new(""),
            });
            &mut edit.name
        })
        .on_submit(|s: &mut App, _: &mut Tx| commit_rename(s));
    let actions = rune::row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .justify_end()
        .child(
            Button::new(t::cancel())
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| s.rail.edit = None)
                .build(k)
                .key("tab-group-name-cancel"),
        )
        .child(
            Button::new(t::save())
                .variant(ButtonVariant::Submit)
                .shortcut("↩")
                .on_press(commit_rename)
                .build(k)
                .key("tab-group-name-save")
                .default_button(),
        );
    Dialog::new("tab-group-name", t::rename_tab_group())
        .close_button(false)
        .width(420.0)
        .fit()
        .open(true)
        .on_close(|s: &mut App| s.rail.edit = None)
        .child(
            rune::row()
                .w_full()
                .px(16.0)
                .pb(4.0)
                .child(input.build(k).key("tab-group-name-input").grow(1.0)),
        )
        .child(actions)
        .build(k, layer);
}
