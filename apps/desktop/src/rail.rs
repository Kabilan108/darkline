//! The outer document navigator. Keep the reserved width separate from the painted width:
//! peeking at an unpinned strip never changes the PDF's viewport or requests new tiles.

use crate::{app::App, chrome, groups, own_menu::{Item, Rows}};
use reader_core::tabs::{TabGroup, TabLayout};
use reader_i18n::t;
use rune::{Cursor, Direction, Drag, El, FileDialogOptions, Icon, Phase, PointerPress, Tx, col, el, icon, row, text};
use rune_kit::{ControlSize, IconButton, IconButtonVariant, Kit, shell};
use rune_theme_opencode::icons as ic;
use std::collections::HashMap;

const COMPACT: f32 = 48.0;
/// How far the divider stops short of the body's top and bottom: a little inside the frame's own
/// inset (`chrome::INSET`), so it reads as part of the sidebar's column, not a window-high rule.
const LINE_INSET: f32 = 12.0;
static TOP: Icon = Icon { name: "tabs-top", view: 16.0, body: r#"<rect x="2" y="2" width="12" height="12" rx="2" fill="none" stroke="currentColor"/><path d="M2 6h12M6 2v4" stroke="currentColor"/>"# };
static SIDE: Icon = Icon { name: "tabs-side", view: 16.0, body: r#"<rect x="2" y="2" width="12" height="12" rx="2" fill="none" stroke="currentColor"/><path d="M6 2v12M2 6h4M2 10h4" stroke="currentColor"/>"# };
static PIN: Icon = Icon { name: "pin-tabs", view: 16.0, body: r#"<path d="M5 2h6l-1 5 3 3H3l3-3zM8 10v4" stroke="currentColor" stroke-linejoin="round" fill="none"/>"# };

#[derive(Default)]
pub struct State {
    pub edit: Option<groups::Edit>,
    pub peek: bool,
    /// The resize edge under the pointer, or being dragged: what lights its handle.
    pub edge: bool,
    pub resizing: bool,
    pub closing: Vec<u64>,
    rows: HashMap<Target, [f32; 4]>,
    over: Option<Target>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Target {
    Tab(u64),
    Group(u64),
}

impl State {
    pub fn prune(&mut self, tabs: &[crate::tab::Tab], groups: &[TabGroup]) {
        self.rows.retain(|key, _| match key {
            Target::Tab(id) => tabs.iter().any(|t| t.id == *id),
            Target::Group(id) => groups.iter().any(|g| g.id == *id),
        });
    }
}

fn rtl() -> bool { crate::i18n::direction() == Direction::Rtl }

pub fn orientation_label(s: &App) -> &'static str {
    if s.tab_layout.vertical { t::switch_horizontal_tabs() } else { t::switch_vertical_tabs() }
}

pub fn leading(s: &App, k: &Kit, menu: El) -> El {
    let toggle = IconButton::new(if s.tab_layout.vertical { &TOP } else { &SIDE })
        .variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Large)
        .help(orientation_label(s)).shortcut(crate::keymap::label("toggle-vertical-tabs"))
        .on_press(groups::toggle_vertical)
        .build(k).key("tabs-orientation").preserve_focus_on_press(true);
    let mut buttons = row().center_y().gap(2.0).child(menu).child(toggle);
    if s.tab_layout.vertical {
        let pin = IconButton::new(&PIN).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Large)
            .help(if s.tab_layout.pinned { t::collapse_tab_rail() } else { t::expand_tab_rail() })
            .on_press(|s: &mut App, _: &mut Tx| groups::toggle_pin(s))
            .build(k).key("tabs-pin").preserve_focus_on_press(true);
        buttons = buttons.child(if s.tab_layout.pinned { pin.fill(k.c.pressed) } else { pin });
    }
    buttons
}

pub fn context(s: &mut App, p: PointerPress, _: &mut Tx) {
    let rows = Rows::new().item(Item::new("orientation", orientation_label(s)).shortcut_of("toggle-vertical-tabs")).done();
    crate::own_menu::open(s, t::tabs(), rows, p, |s, _, tx| groups::toggle_vertical(s, tx));
}

pub fn open_in(_: &mut App, group: u64, tx: &mut Tx) {
    let options = FileDialogOptions { title: t::open_dialog_title().into(), ..Default::default() }.filter("PDF", &["pdf"]);
    crate::files::ask_open(tx, options, move |s: &mut App, paths, _| {
        if paths.is_empty() { return; }
        for path in paths {
            s.open_path(path);
            if let Some(id) = s.tab().map(|tab| tab.id) {
                groups::set_group(s, id, Some(group));
            }
        }
        if let Some(g) = s.tab_groups.iter_mut().find(|g| g.id == group && g.collapsed) {
            g.collapsed = false;
            s.mark_tabs_changed();
        }
    });
}

/// The first render must use the same width as the live pane; otherwise launch queues
/// a full window's worth of tiles, then throws them away as soon as the rail mounts.
pub fn reserved(layout: TabLayout, window: f32) -> f32 {
    if !layout.vertical { 0.0 } else if layout.pinned { layout.width.clamp(180.0, (window - 360.0).clamp(180.0, 420.0)) } else { COMPACT }
}

pub fn body(s: &App, k: &Kit, window: (f32, f32), y: f32, viewer: El) -> El {
    if !s.tab_layout.vertical {
        return chrome::body(s, k, k.dark, window, y, viewer);
    }
    let layout = s.tab_layout;
    let limit = (window.0 - 360.0).clamp(180.0, 420.0);
    let width = layout.width.clamp(180.0, limit);
    let reserved = reserved(layout, window.0);
    let compact = !layout.pinned && !s.rail.peek;
    let peeking = !layout.pinned && s.rail.peek;
    let painted = if compact { COMPACT } else { width };
    let content = chrome::body(s, k, k.dark, (window.0 - reserved, window.1), y, viewer);
    // Rune mirrors the start/end pins along with the spacer under RTL.
    let mut rail = col().key("tab-rail").role("navigation").label(t::tabs())
        .pin(Some(0.0), Some(0.0), None, Some(0.0))
        .w(painted).px(6.0).py(8.0).gap(6.0).fill(k.c.bg_deep)
        .on_hover_change(|s: &mut App, over, tx: &mut Tx| {
            // A menu opened from the rail blocks it, which reads as the pointer leaving: the rail
            // stays open under its menu and folds when the menu closes (`own_menu::closed`).
            if !over && s.own_menu.is_some() {
                tx.live_only();
                return;
            }
            if !s.tab_layout.pinned && s.rail.peek != over {
                s.rail.peek = over;
                tx.instant();
            } else {
                tx.live_only();
            }
        })
        .on_secondary_press(context)
        .child(chrome::strip(s, k, None, true, compact));
    // Centred on the rail's last column of points, `inset` from the body's top and bottom.
    let edge = |w: f32, inset: f32| {
        let x = (1.0 - w) / 2.0;
        el().pin(None, Some(inset), Some(x), Some(inset)).w(w)
    };
    // The frame is a rounded card of its own, so beside it the rail needs no line: the gap is
    // the edge. Only an open sidebar, which shares the rail's background, gets a quiet divider;
    // the resize edge hovered or dragged shows a 2 pt accent handle in its place.
    if layout.pinned && (s.rail.edge || s.rail.resizing) {
        rail = rail.child(edge(2.0, LINE_INSET).key("tab-rail-handle").radius(1.0).fill(k.c.bg_accent));
    } else if chrome::sidebar_open(s) && !peeking {
        rail = rail.child(edge(1.0, LINE_INSET).key("tab-rail-line").radius(0.5).fill(k.c.border_muted));
    }
    if layout.pinned {
        rail = rail.child(edge(9.0, 0.0).key("tab-rail-resize").cursor(Cursor::ResizeColumn)
            .label(t::resize_tab_rail()).help(t::resize_tab_rail()).role("separator")
            .touch_drags_at_once().touch_drag_axis(true)
            .on_hover_change(|s: &mut App, over, tx: &mut Tx| {
                if s.rail.edge != over {
                    s.rail.edge = over;
                    tx.instant();
                }
            })
            .on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| {
                if d.phase == Phase::Down {
                    d.data = if d.clicks == 2 { TabLayout::default().width } else { width };
                }
                let resizing = d.phase != Phase::Up;
                if s.rail.resizing != resizing {
                    s.rail.resizing = resizing;
                    tx.instant();
                }
                let dx = if rtl() { -d.dx } else { d.dx };
                let next = (d.data + dx).clamp(180.0, limit);
                if s.tab_layout.width != next {
                    s.tab_layout.width = next;
                    s.mark_tabs_changed();
                    tx.instant();
                }
            }));
    }
    // A peeking rail floats over the frame: a shadow, not a line, marks its edge.
    if peeking {
        rail = k.elevate(rail, &k.elevation.floating);
    }
    let workspace = row().key("workspace").w_full().grow(1.0).min_h(0.0).instant_changes()
        .child(el().w(reserved)).child(col().grow(1.0).min_w(0.0).h_full().child(content));
    workspace.child(if s.settings.open { rail.inert() } else { rail })
}

pub fn row_height() -> f32 { 32.0 }

pub fn headers(s: &App, k: &Kit, vertical: bool, compact: bool) -> Vec<shell::TabGroup> {
    let mut headers = Vec::with_capacity(s.tab_groups.len());
    let mut i = 0;
    while i < s.tabs.len() {
        let start = i;
        let Some(id) = s.tabs[i].group else { i += 1; continue };
        while i < s.tabs.len() && s.tabs[i].group == Some(id) { i += 1; }
        let Some(g) = s.tab_groups.iter().find(|g| g.id == id) else { continue };
        let active = (start..i).contains(&s.active);
        let (header, length) = header(s, k, g, i-start, active, vertical, compact);
        headers.push(shell::TabGroup::new(id.to_string(), start..i, header, length)
            .collapsed(g.collapsed).color(groups::color(g.color, k.dark))
            .decorate(move |e| target(e, Target::Group(id)).role("button").focusable(true)
                .on_secondary_press(move |s: &mut App, p: PointerPress, _: &mut Tx| groups::menu(s, id, p))));
    }
    headers
}

fn header(s: &App, k: &Kit, g: &TabGroup, count: usize, active: bool, vertical: bool, compact: bool) -> (El, f32) {
    let id = g.id;
    let accent = groups::color(g.color, k.dark);
    let height = if vertical { row_height() } else { 26.0 };
    let name = &g.name;
    let badge = if g.collapsed { format!(" {count}") } else { String::new() };
    let length = if vertical { height } else { (rune::text::measure(&format!("{name}{badge}"), &[], k.ty.small_medium, None).0.ceil() + if g.collapsed { 86.0 } else { 70.0 }).clamp(96.0, 224.0) };
    let selected = (g.collapsed && active) || s.rail.over == Some(Target::Group(id));
    let mut chip = row().h(height).gap(4.0).center_y().radius(k.radius.md)
        .fill(accent.alpha(if selected { 0.24 } else { 0.11 }))
        .help(name.clone()).label(format!("{name} {count}"));
    if selected { chip = chip.border(1.0, accent); }
    chip = if vertical { chip.w_full() } else { chip.w(length) };
    let dot = el().size(8.0, 8.0).radius(4.0).fill(accent);
    if compact { return (chip.justify_center().child(dot), length); }
    let fold = if !g.collapsed { &ic::CHEVRON_DOWN } else if rtl() { &ic::CHEVRON_LEFT } else { &ic::CHEVRON_RIGHT };
    // As the strip's `+`: a Start tab, here in the group; the file picked from it stays in it.
    let plus = IconButton::new(&ic::PLUS).variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Small).help(t::new_tab_in_group())
        .on_press(move |s: &mut App| s.new_start_tab(Some(id)))
        .build(k).key(format!("open-in-{id}")).preserve_focus_on_press(true);
    chip = chip.px(5.0).child(icon(fold, 14.0).color(k.c.icon_muted)).child(dot)
        .child(text(name.clone()).font(k.ty.small_medium).color(k.c.text_strong).truncate().min_w(0.0).grow(1.0).shrink());
    if g.collapsed {
        chip = chip.child(text(count.to_string()).font(k.ty.small.features(chrome::TNUM)).color(k.c.text_base).px(5.0).radius(8.0).fill(k.c.bg_base));
    }
    (chip.child(plus), length)
}

// The kit reorders whole groups but confines each tab to its original range. While groups
// exist, use the same slots as drop targets so a single gesture can change membership too.
fn target(e: El, key: Target) -> El {
    e.on_layout_tx(move |s: &mut App, rect, tx: &mut Tx| {
        s.rail.rows.insert(key, rect);
        tx.live_only();
    })
}

pub fn decorate(s: &App, e: El, id: u64, vertical: bool, k: &Kit) -> El {
    if s.tab_groups.is_empty() { return e; }
    let mut e = target(e, Target::Tab(id));
    if s.rail.over == Some(Target::Tab(id)) { e = e.border(1.0, k.c.border_focus).radius(k.radius.md); }
    e.claims_drag_axis(!vertical).drag_threshold(5.0).on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| {
        if d.phase == Phase::Down { return; }
        let [x,y] = d.window_point();
        let hit = |key| s.rail.rows.get(&key).is_some_and(|&[l,t,w,h]| x >= l && x < l+w && y >= t && y < t+h);
        let over = s.tab_groups.iter().map(|g| Target::Group(g.id)).find(|&key| hit(key))
            .or_else(|| s.tabs.iter().filter(|t| !s.tab_groups.iter().any(|g| Some(g.id) == t.group && g.collapsed))
                .map(|t| Target::Tab(t.id)).find(|&key| hit(key)));
        if d.phase == Phase::Move {
            s.rail.over = over;
            crate::split::tear_move(s, [x,y], over.is_none());
        } else {
            s.rail.over = None;
            if d.cancelled() {
                s.split_drop = None;
                return;
            }
            if over.is_some() { s.split_drop = None; }
            match over {
                Some(Target::Group(g)) => groups::set_group(s, id, Some(g)),
                Some(Target::Tab(other)) => {
                    let index = |id| s.tabs.iter().position(|t| t.id == id);
                    if let (Some(from), Some(to)) = (index(id), index(other)) { s.move_tab(from, to); }
                }
                None => crate::split::tear_out(s, &id.to_string(), Some([x,y])),
            }
        }
        tx.instant();
    })
}
