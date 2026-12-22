//! The toolbar's tool group, between the page number and the layout: the tools as labelled
//! buttons (Highlight ▾, Note, Draw ▾, Edit text, Add text ▾, Sign ▾, Stamp ▾ by default), the ▾
//! menus beside five of them, the ⋯ menu after Find (Insert after page n, Pages, Add, Document, then Customize toolbar…,
//! Settings… and All commands…), and customising the group: Customize toolbar… (⋯, View, a right-click on the
//! toolbar) shows a grid of every tool to drag into the group, out of it or along it, or click to
//! add, with Reset to default. Only the group changes; the ends stay. Each tool is a command with a tool id in the
//! one table (`menu.rs`), so the group runs what the menus and the palette do and adds no logic.
//! A narrow toolbar folds its last tool into ⋯, then drops the labels, then folds more tools from
//! the end.

use reader_i18n::t;
use crate::app::App;
use crate::edit::markup::{self, Tool};
use crate::commands::{self, Command};
use crate::plugins::{self, Hook};
use rune::{Drag, El, Icon, Live, Phase, PointerPress, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, IconButton, IconButtonVariant, Kit, Menu, MenuItem, Placement};
use rune_theme_opencode::icons as ic;

/// The group by default: the most-used marks, changing the page's own text beside adding a text
/// box (with only Add text in view, people took it for the way to change text and found none),
/// then signing.
pub const DEFAULT: &[&str] = &["highlight", "note", "draw", "edit-text", "text-box", "sign", "stamps"];

/// The theme has the clockwise turn only; this is its mirror.
pub static ROTATE_LEFT: Icon = Icon { name: "rotate-counterclockwise", view: 16.0, body: r#"<g transform="matrix(-1 0 0 1 16 0)"><path d="M14.1992 8C14.1992 9.18669 13.8473 10.3467 13.188 11.3334C12.5288 12.3201 11.5917 13.0892 10.4953 13.5433C9.39897 13.9974 8.19257 14.1162 7.02868 13.8847C5.86479 13.6532 4.7957 13.0818 3.95658 12.2426C3.11747 11.4035 2.54602 10.3344 2.31451 9.17054C2.083 8.00666 2.20182 6.80026 2.65594 5.7039C3.11007 4.60754 3.87911 3.67047 4.8658 3.01118C5.85249 2.35189 7.01253 2 8.19922 2C9.87922 2 11.4859 2.66667 12.6926 3.82667L14.1992 5.33333M10.866 5.33333L14.1992 5.33333L14.1993 2" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/></g>"# };

// The theme lacks these; drawn in its 16 pt stroke style. Each says what it does: a stamp for
// Stamp (not a "T"), "#" for page numbers (not a list), a page with an arrow out for Extract (not
// a share box), arrows pressing in for Reduce (not a collapse chevron), a page with a plus for
// Insert (not a folder).
/// A scanner, lid open (the theme has none).
pub static SCANNER: Icon = Icon {
    name: "scanner",
    view: 16.0,
    body: r#"<rect x="1.5" y="8.5" width="13" height="5" rx="1.2" fill="none" stroke="currentColor"/><path d="M2.5 8.5L12.5 3.5" fill="none" stroke="currentColor" stroke-linecap="round"/><path d="M4 11H8" fill="none" stroke="currentColor" stroke-linecap="round"/>"#,
};
pub static PRINTER: Icon = Icon { name: "printer", view: 16.0, body: r#"<path d="M4.5 6V2.5H11.5V6M4.5 11.5H2.5V6H13.5V11.5H11.5M4.5 9.5H11.5V13.5H4.5V9.5Z" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
pub static STAMP: Icon = Icon { name: "stamp", view: 16.0, body: r#"<path d="M6.5 8.5V6.8C6.5 6 5.5 5.5 5.5 4C5.5 2.9 6.6 2 8 2C9.4 2 10.5 2.9 10.5 4C10.5 5.5 9.5 6 9.5 6.8V8.5M2.5 11.5V10C2.5 9.2 3.2 8.5 4 8.5H12C12.8 8.5 13.5 9.2 13.5 10V11.5H2.5ZM3.5 13.5H12.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
pub static NUMBER: Icon = Icon { name: "page-numbers", view: 16.0, body: r#"<path d="M2.5 6H13.5M2.5 10H13.5M6.5 2.5L5.5 13.5M10.5 2.5L9.5 13.5" fill="none" stroke="currentColor" stroke-linecap="square"/>"# };
pub static EXTRACT: Icon = Icon { name: "extract-pages", view: 16.0, body: r#"<path d="M8 13.5H3.5V2.5H9L11.5 5V7.5M8.5 2.5V5.5H11.5M9.5 11H14M12 9L14 11L12 13" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
pub static REDUCE: Icon = Icon { name: "reduce", view: 16.0, body: r#"<path d="M2.5 2.5L6 6M6 3V6H3M13.5 2.5L10 6M10 3V6H13M2.5 13.5L6 10M6 13V10H3M13.5 13.5L10 10M10 13V10H13" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
// The page menu's: a blank page (Insert's page without its plus), two runs of pages merging into
// one for Interleave and one splitting into two for Deinterleave.
pub static BLANK_PAGE: Icon = Icon { name: "blank-page", view: 16.0, body: r#"<path d="M9 2.5H3.5V13.5H12.5V6L9 2.5ZM8.5 2.5V6.5H12.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
pub static INTERLEAVE: Icon = Icon { name: "interleave", view: 16.0, body: r#"<path d="M3.5 2.5V6L8 9.5L12.5 6V2.5M8 9.5V13.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
pub static DEINTERLEAVE: Icon = Icon { name: "deinterleave", view: 16.0, body: r#"<path d="M8 2.5V6.5M8 6.5L3.5 10V13.5M8 6.5L12.5 10V13.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
pub static INSERT: Icon = Icon { name: "insert-pages", view: 16.0, body: r#"<path d="M9 2.5H3.5V13.5H12.5V6L9 2.5ZM8.5 2.5V6.5H12.5M8 8V12M6 10H10" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
pub static SPLIT_PAGES: Icon = Icon { name: "split-pages", view: 16.0, body: r#"<path d="M6.5 2.5H2.5V13.5H6.5M9.5 2.5H13.5V13.5H9.5M8 1.5V4M8 6.5V9.5M8 12V14.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
pub static REVERSE: Icon = Icon { name: "reverse", view: 16.0, body: r#"<path d="M4.5 2.5V13M2 10.5L4.5 13L7 10.5M11.5 13.5V3M9 5.5L11.5 3L14 5.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
pub static FLATTEN: Icon = Icon { name: "flatten", view: 16.0, body: r#"<path d="M2.5 2.5H13.5V4.5H2.5V2.5ZM4 6.5H12V8.5H4V6.5ZM8 9.5V13.5M6 11.5L8 13.5L10 11.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
pub static SNAPSHOT: Icon = Icon { name: "snapshot", view: 16.0, body: r#"<path d="M2.5 5.5V2.5H5.5M10.5 2.5H13.5V5.5M13.5 10.5V13.5H10.5M5.5 13.5H2.5V10.5M7 2.5H9M7 13.5H9M2.5 7V9M13.5 7V9" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
pub static PAPERCLIP: Icon = Icon { name: "paperclip", view: 16.0, body: r#"<path d="M11.5 4V10.5A3.5 3.5 0 0 1 4.5 10.5V3.5A2.5 2.5 0 0 1 9.5 3.5V10A1.5 1.5 0 0 1 6.5 10V4.5" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/>"# };
/// An open padlock, for "Not protected" on the Security tab (the theme has only the closed one).
pub static LOCK_OPEN: Icon = Icon { name: "lock-open", view: 16.0, body: r#"<path d="M3.5 7.5H12.5V13.5H3.5V7.5ZM8 10V11M5.5 7.5V4.5C5.5 3.4 6.4 2.5 7.5 2.5C8.6 2.5 9.5 3.4 9.5 4.5V5.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
/// A page with rules at its head and foot, for Header and footer.
pub static HEADER_FOOTER: Icon = Icon { name: "header-footer", view: 16.0, body: r#"<path d="M3.5 2.5H12.5V13.5H3.5V2.5ZM5.5 5H10.5M5.5 11H10.5" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"# };
/// A figure in a circle, for Check standards and accessibility.
pub static ACCESSIBILITY: Icon = Icon {
    name: "accessibility",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="6" fill="none" stroke="currentColor"/><circle cx="8" cy="5" r="1.1" fill="none" stroke="currentColor"/><path d="M5 7.5H11M8 6.1V9.5M8 9.5L6.2 12.2M8 9.5L9.8 12.2" fill="none" stroke="currentColor" stroke-linecap="square" stroke-linejoin="round"/>"#,
};

/// Whether the settings file asks for large toolbar icons (`[toolbar] large-icons = true`).
pub fn large_icons_configured() -> bool {
    crate::config::switch("toolbar.large-icons") == Some(true)
}

/// The toolbar as the settings file has it (`[toolbar]`): its own tools, their words, and icon size.
pub fn load(s: &mut App) {
    s.tool_ids = crate::config::list("toolbar.tools");
    s.hide_labels = crate::config::switch("toolbar.labels") == Some(false);
    s.large_icons = large_icons_configured();
}

/// The toolbar into the settings file: only what differs from the default.
fn keep(s: &App) {
    crate::config::set("toolbar.tools", s.tool_ids.as_ref().map(|v| crate::config::array(v.iter().map(String::as_str))));
    crate::config::set("toolbar.labels", s.hide_labels.then_some(false));
    crate::config::set("toolbar.large-icons", s.large_icons.then_some(true));
}

/// The group's tools in order: the user's list or the default, ids no entry has skipped.
fn items(s: &App) -> Vec<&'static Command> {
    let own = s.tool_ids.as_ref().map(|v| v.iter().map(String::as_str).collect::<Vec<_>>());
    own.unwrap_or_else(|| DEFAULT.to_vec()).into_iter().filter_map(commands::tool).collect()
}

fn icon_metrics(k: &Kit) -> rune_kit::IconButtonMetrics {
    k.metrics.icon_button.unwrap_or_else(|| rune_kit::IconButtonMetrics::kit(k)).get(ControlSize::Large)
}

fn btn_metrics(k: &Kit) -> rune_kit::ButtonMetrics {
    k.metrics.button.unwrap_or_else(|| rune_kit::ButtonMetrics::kit(k)).get(ControlSize::Large)
}

/// A toolbar icon button's side in `k` (28 pt, or the large icons' 44).
pub fn icon_side(k: &Kit) -> f32 {
    icon_metrics(k).size
}

fn icon_step(k: &Kit) -> f32 {
    icon_side(k) + 2.0
}

/// Width of a tool's ▾ trigger: square at the default size, and 32 pt wide when large icons are on
/// so the chevron stays grouped beside its tool instead of adding extra horizontal gap.
fn arrow_w(k: &Kit) -> f32 {
    let side = icon_metrics(k).size;
    if side > BUTTON { 32.0 } else { side }
}

/// The toolbar's ends and a tool's button with and without its words, as wide as they draw (each
/// icon button plus its 2 pt gap; a labelled one its words in its type, its padding and icon):
/// what fits is worked out from these without reading the layout back. The group sits in the
/// middle, so it has what's left of twice the wider end.
fn tool_w(k: &Kit, e: &Command, labels: bool) -> f32 {
    let bm = btn_metrics(k);
    // Highlight, Draw, Add text, Sign and Stamp have a ▾ beside them, their words 4 from it rather
    // than `bm.padding_x` (`tool_button`).
    let arrow = if matches!(e.tool, Some(("highlight" | "draw" | "text-box" | "sign" | "stamps", _))) {
        let aw = arrow_w(k);
        if labels { (aw - (bm.padding_x - 4.0)).max(0.0) } else { aw }
    } else {
        0.0
    };
    arrow + if labels { button_w(k, label(e), true) + 2.0 } else { icon_step(k) }
}

/// A large ghost button's width with these words (rune-kit's `Button`): the words in the
/// interface's type, its padding, and its icon and the gap after it.
fn button_w(k: &Kit, words: &str, icon: bool) -> f32 {
    let m = btn_metrics(k);
    let words = rune::text::measure(words, &[], k.ty.ui.features(crate::chrome::TNUM), None).0.ceil();
    words + 2.0 * m.padding_x + if icon { m.icon + 6.0 } else { 0.0 }
}

/// The toolbar's ends with the group's words or without. The left holds the sidebar, page,
/// signatures, Read, Undo and Redo. The right holds page layout, zoom, Find, Notes and ⋯.
fn ends(s: &App, k: &Kit, labels: bool) -> (f32, f32) {
    let zoom = s.tab().map_or(1.0, |t| t.view.zoom());
    ends_as(s, k, labels, crate::chrome::narrow_frame(s), zoom)
}

/// The width the toolbar needs for zoom − and +, Reading mode's button and Notes: both ends whole
/// (the group's tools go into ⋯ first), its padding and the gaps around the group, where the ends
/// share what the group leaves (chrome::toolbar). At 100%, so zooming doesn't move the line.
pub fn wide_w(s: &App, k: &Kit) -> f32 {
    let (lead, trail) = ends_as(s, k, false, false, 1.0);
    8.0 + 16.0 + (lead + trail).max(2.0 * lead)
}

fn ends_as(s: &App, k: &Kit, labels: bool, narrow: bool, zoom: f32) -> (f32, f32) {
    let n = s.tab().map_or(1, |t| t.view.layout.len());
    let step = icon_step(k);
    let read = match (narrow, labels) {
        (true, _) => 0.0,
        (false, true) => button_w(k, t::reading_read(), true) + 2.0,
        (false, false) => step,
    };
    let signatures = if cfg!(feature = "fs") && s.tab().is_some_and(|t| t.edit.signed) { step } else { 0.0 };
    // Undo and Redo, outside Reading mode: their room is kept while they're hidden, so the
    // first edit doesn't change what fits (`chrome::toolbar`).
    let history = if s.tab().is_some_and(|t| t.reading.on) { 0.0 } else { 2.0 * step };
    let lead = 6.0 + step + button_w(k, &format!("{n} / {n}"), false) + 2.0 + signatures + read + history;
    // Page layout, Find and ⋯, with zoom out and in and Notes when there's room; the zoom between.
    let notes = match crate::edit::notes::count(s) {
        _ if narrow => 0.0,
        0 => step,
        c => button_w(k, &c.to_string(), true) + 2.0,
    };
    // Width beside Page Layout while drawing (`markup::width_button`).
    let buttons = if narrow { 3.0 } else { 5.0 } + if s.edit.mk.tool.draws() { 1.0 } else { 0.0 };
    let pct = t::zoom_percent(format_args!("{:.0}", zoom * 100.0));
    let trail = buttons * step + button_w(k, &pct, false).max(56.0) + 2.0 + notes + 6.0;
    (lead, trail)
}

/// The trailing end's width: it keeps it, so the leading end gives way before it does.
pub fn trail_w(s: &App, k: &Kit) -> f32 {
    ends(s, k, false).1
}

fn end_w(s: &App, k: &Kit, labels: bool) -> f32 {
    let (lead, trail) = ends(s, k, labels);
    lead.max(trail)
}

fn label(e: &Command) -> &'static str {
    e.title().trim_end_matches('…').trim_end()
}

/// How the group fits the toolbar now: with words or not, and how many tools before the rest
/// go into ⋯.
fn fit(s: &App, k: &Kit, tools: &[&'static Command]) -> (bool, usize) {
    // Before the first layout the width isn't known: everything, until it is.
    if s.canvas[0] <= 0.0 {
        return (!s.hide_labels, tools.len());
    }
    let room = |labels: bool| s.canvas[0] - 2.0 * end_w(s, k, labels) - 16.0;
    let all = |labels: bool| tools.iter().map(|e| tool_w(k, e, labels)).sum::<f32>();
    if !s.hide_labels {
        if all(true) <= room(true) {
            return (true, tools.len());
        }
        // The words go only when folding the last tool into ⋯ isn't enough: Edit text and Add text
        // are told apart by them (their icons alone read alike), and at 1280 pt the default group
        // is one tool too wide for them.
        let last = tools.last().map_or(0.0, |e| tool_w(k, e, true));
        if all(true) - last <= room(true) {
            return (true, tools.len().saturating_sub(1));
        }
    }
    let room = room(false);
    let mut used = 0.0;
    let n = tools.iter().take_while(|e| {
        used += tool_w(k, e, false);
        used <= room
    }).count();
    (false, n)
}

/// Whether the toolbar's buttons show their words now: Reading mode's follows the group's,
/// in reading mode too (where the group isn't shown), so it keeps its width as it toggles.
pub fn labels(s: &App, k: &Kit) -> bool {
    fit(s, k, &items(s)).0
}

/// What the toolbar's tool runs: the command, but Highlight makes the mark its ▾ picked.
fn run(s: &mut App, e: &'static Command, tx: &mut Tx) {
    match e.id() {
        "highlight" => {
            crate::reading::leave(s);
            markup::command(s, s.edit.mk.mark)
        }
        _ => e.run(s, tx),
    }
}

fn tool_button(s: &App, k: &Kit, e: &'static Command, labels: bool) -> El {
    let Some((id, glyph)) = e.tool else { return el() };
    let on = markup::pressed(s, id);
    let keys = crate::keymap::label(id);
    let k = if on { crate::chrome::toolbar_on_kit(k.dark, s.large_icons) } else { k };
    // One control, two targets: the words give up their trailing padding to the ▾ beside them,
    // keeping one inset (4), so the two read as one. When the tool is on, one pressed capsule
    // spans both (the row paints it; the two buttons paint nothing of their own), so the pill
    // keeps the ▾'s inset on the right instead of ending 4 pt after the words.
    let joined = joined_pill(s, k, id);
    let main = if labels {
        let b = Button::new(label(e)).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Large).icon(glyph).pressed(on).help(e.name()).shortcut(keys).on_press(move |s: &mut App, tx: &mut Tx| run(s, e, tx));
        let b = if joined { b.skin_with(quiet) } else { b };
        b.build(k)
    } else {
        IconButton::new(glyph).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Large).pressed(on).help(e.name()).shortcut(keys).on_press(move |s: &mut App, tx: &mut Tx| run(s, e, tx)).build(k)
    };
    let main = main.key(format!("tool-{id}")).preserve_focus_on_press(true);
    let arrow = match id {
        "sign" => Some(crate::edit::sign::arrow(s, k, joined)),
        "stamps" => Some(crate::edit::stamping::arrow(s, k, joined)),
        "text-box" => Some(markup::text_box_arrow(s, k, joined)),
        "highlight" | "draw" => Some(options(s, k, id, joined).build(k, &mut Vec::new())),
        _ => None,
    };
    match arrow {
        Some(a) => {
            let r = row().key(format!("tool-wrap-{id}")).center_y().child(if labels { main.pr(4.0) } else { main }).child(a);
            if joined {
                let radius = k.metrics.button.unwrap_or_else(|| rune_kit::ButtonMetrics::kit(k)).get(ControlSize::Large).radius;
                r.radius(radius).fill(k.c.pressed)
            } else {
                r
            }
        }
        None => main,
    }
}

/// A labelled dropdown tool that is on: its pressed capsule spans the tool and its ▾ together.
pub(crate) fn joined_pill(s: &App, k: &Kit, id: &str) -> bool {
    matches!(id, "sign" | "stamps" | "text-box" | "highlight" | "draw") && markup::pressed(s, id) && labels(s, k)
}

/// A button in a joined pill paints no surface of its own: the row's capsule is the only fill,
/// and the buttons drop their hover and press washes so the capsule keeps one shape.
fn quiet(mut s: rune_kit::ButtonSkin) -> rune_kit::ButtonSkin {
    s.fill = rune::Color::TRANSPARENT;
    (s.hover, s.pressed) = (rune::Color::TRANSPARENT, rune::Color::TRANSPARENT);
    s
}

/// A tool's ▾: its options' trigger, as large a target as the toolbar's other buttons. `joined`
/// when the tool's row already paints the pressed capsule across both targets (`tool_button`).
pub fn arrow_button(k: &Kit, key: &str, name: &str, open: bool, joined: bool, f: impl Fn(&mut App) + 'static) -> El {
    let mut b = IconButton::new(&ic::CHEVRON_DOWN).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Large).help(t::tool_options(name)).expanded(open).on_press(f);
    let aw = arrow_w(k);
    if (aw - icon_metrics(k).size).abs() > 0.5 {
        b = b.width(aw);
    }
    let b = if joined { b.skin_with(quiet) } else { b };
    b.build(k).key(key.to_string()).preserve_focus_on_press(true)
}

/// Highlight's and Draw's ▾ menus: the mark or the drawing tool, and the colour; with Rectangle
/// or Ellipse, its fill too. Picking one turns the tool on with it.
fn options(s: &App, k: &Kit, id: &'static str, joined: bool) -> Menu {
    let key = format!("{id}-options");
    let open = s.custom.menu == Some(id);
    let name = crate::commands::tool(id).map_or("", label);
    let trigger = arrow_button(k, &format!("{id}-arrow"), name, open, joined, move |s: &mut App| s.custom.menu = if s.custom.menu == Some(id) { None } else { Some(id) });
    let mut m = Menu::new(key).label(name).trigger(trigger).open(open).placement(Placement::BottomStart).on_close(|s: &mut App| s.custom.menu = None);
    // Closed, the trigger is all the frame needs: the rows and their swatches are built only while shown.
    if !open {
        return m;
    }
    let mk = &s.edit.mk;
    let draw = id == "draw";
    let kinds: Vec<(Tool, &'static str)> = if draw {
        vec![(Tool::Ink, t::pen()), (Tool::Rect, t::markup_rectangle()), (Tool::Ellipse, t::markup_ellipse()), (Tool::Arrow, t::markup_arrow()), (Tool::Line, t::markup_line())]
    } else {
        vec![(Tool::Highlight, t::markup_highlight()), (Tool::Underline, t::markup_underline()), (Tool::StrikeOut, t::markup_strike_through())]
    };
    let current = if draw { mk.pen } else { mk.mark };
    m = m.group_label(if draw { t::draw() } else { t::stamp_style() });
    for (tool, words) in kinds {
        m = m.item(MenuItem::new(words).checked(tool == current).on_select(move |s: &mut App| {
            s.custom.menu = None;
            if tool.draws() {
                markup::set_tool(s, tool);
            } else {
                s.edit.mk.mark = tool;
                markup::command(s, tool);
            }
        }));
    }
    m = m.separator().group_label(t::colour());
    let at = if draw { mk.ink } else { mk.color };
    for (i, (name, _)) in markup::COLORS.iter().enumerate() {
        let swatch = markup::swatch(markup::color(i, !draw), 14.0, crate::chrome::kit(false));
        m = m.item(MenuItem::new(name.text()).lead(swatch).checked(i == at).on_select(move |s: &mut App| {
            s.custom.menu = None;
            if draw {
                s.edit.mk.ink = i;
                if !s.edit.mk.tool.draws() {
                    let pen = s.edit.mk.pen;
                    markup::set_tool(s, pen);
                }
            } else {
                s.edit.mk.color = i;
                let mark = s.edit.mk.mark;
                if s.edit.mk.tool != mark {
                    markup::command(s, mark);
                }
            }
        }));
    }
    if draw && matches!(mk.pen, Tool::Rect | Tool::Ellipse) {
        let pen = mk.pen;
        m = m.separator().group_label(t::markup_fill());
        for f in std::iter::once(None).chain((0..markup::FILLS).map(Some)) {
            let name = f.map_or(t::markup_fill_none(), markup::fill_name);
            let swatch = markup::fill_swatch(f, 14.0, crate::chrome::kit(false));
            m = m.item(MenuItem::new(name).lead(swatch).checked(f == mk.fill).on_select(move |s: &mut App| {
                s.custom.menu = None;
                s.edit.mk.fill = f;
                if s.edit.mk.tool != pen {
                    markup::set_tool(s, pen);
                }
            }));
        }
    }
    m
}

/// The tool group, between the toolbar's ends; while it's customised, its tools to drag. The
/// tools a narrow toolbar has no room for go into ⋯ (returned).
pub fn group(s: &App, k: &Kit) -> (El, Vec<&'static Command>) {
    let tools = items(s);
    if s.custom.open {
        let r = row().key("tool-group").padding(2.0).radius(9.0).border(1.0, k.c.border_strong).child(edit_row(s, k));
        return (r, Vec::new());
    }
    let (labels, n) = fit(s, k, &tools);
    let g = row().key("tool-group").gap(2.0).center_y().children(tools[..n].iter().map(|e| tool_button(s, k, e, labels)));
    (g, tools[n..].to_vec())
}

/// ⋯ after Find, the document's menu: tools the toolbar had no room for, then Insert after page n,
/// Pages, Add and Document, then Customize toolbar…. The app's items are the titlebar's ≡'s.
pub fn more(s: &App, k: &Kit, rest: &[&'static Command]) -> Menu {
    let open = s.custom.menu == Some("more");
    let trigger = IconButton::new(&ic::OUTLINE_DOTS)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Large)
        .help(t::more())
        .expanded(open)
        .on_press(|s: &mut App| s.custom.menu = if s.custom.menu == Some("more") { None } else { Some("more") })
        .build(k)
        .key("more")
        .preserve_focus_on_press(true);
    let item = |e: &'static Command| {
        let mut i = MenuItem::new(e.title()).key(format!("more-{}", e.id())).on_select_tx(move |s: &mut App, tx: &mut Tx| {
            s.custom.menu = None;
            run(s, e, tx);
        });
        if let Some((_, glyph)) = e.tool {
            i = i.icon(glyph);
        }
        let keys = crate::keymap::label(e.id());
        if keys.is_empty() { i } else { i.shortcut(keys) }
    };
    let mut m = Menu::new("more-menu").label(t::more()).trigger(trigger).open(open).placement(Placement::BottomEnd).min_width(220.0).on_close(|s: &mut App| s.custom.menu = None);
    // Closed, the trigger is all the frame needs: the rows are built only while shown.
    if !open {
        return m;
    }
    // Reading mode, when a narrow toolbar has no room for its button.
    if crate::chrome::narrow_frame(s) {
        let keys = crate::keymap::label("reading-mode");
        let i = MenuItem::new(t::reading_mode()).key("more-reading-mode").icon(&crate::reading::view::READER).checked(crate::reading::active(s)).on_select(|s: &mut App| {
            s.custom.menu = None;
            crate::nav::jump(s, crate::reading::toggle);
        });
        m = m.item(if keys.is_empty() { i } else { i.shortcut(keys) }).separator();
    }
    if let Some(e) = crate::commands::by_id("dark-pages").filter(|e| e.is_enabled(s)) {
        m = m.item(item(e).icon(&ic::APPEARANCE).checked(s.dark_pages())).separator();
    }
    // Show notes, checked while markers show; before it the
    // notes' list, when a narrow toolbar has no room for its button.
    if s.tab().is_some_and(|t| t.doc.is_some()) {
        if crate::chrome::narrow_frame(s) {
            let keys = crate::keymap::label("notes");
            let i = MenuItem::new(t::notes()).key("more-notes").icon(&ic::COMMENT).checked(s.edit.nt.open).on_select(|s: &mut App| {
                s.custom.menu = None;
                crate::edit::notes::toggle(s);
            });
            m = m.item(if keys.is_empty() { i } else { i.shortcut(keys) });
        }
        let keys = crate::keymap::label("show-notes");
        let i = MenuItem::new(t::show_notes()).key("more-show-notes").icon(&ic::COMMENT).checked(crate::edit::notes::markers_on()).on_select(|s: &mut App| {
            s.custom.menu = None;
            crate::edit::notes::toggle_markers(s);
        });
        m = m.item(if keys.is_empty() { i } else { i.shortcut(keys) }).separator();
    }
    for e in rest {
        m = m.item(item(e));
    }
    if !rest.is_empty() {
        m = m.separator();
    }
    // The inserts under where they go, and the page dialogs (`page_commands`: Extract, which acts
    // on selected pages, is the strip's).
    if s.tab().is_some_and(|t| t.doc.is_some()) {
        use crate::edit::page_commands::{self, Scope};
        let close = |s: &mut App| s.custom.menu = None;
        m = page_commands::add_to(m.group_label(t::insert_after_page(page_commands::insert_gap(s))), s, |c| c.scope == Scope::Gap, None, close).separator();
        m = page_commands::add_to(m.group_label(t::pages()), s, |c| c.scope == Scope::Document, None, close).separator();
    }
    let groups: [(&str, &[&str]); 2] = [(t::more_add(), &["image"]), (t::more_document(), &["reduce", "encrypt", "flatten-forms-and-markup", "print"])];
    for (title, ids) in groups {
        m = m.group_label(title);
        for e in ids.iter().filter_map(|id| crate::commands::by_id(id)) {
            m = m.item(item(e));
        }
        m = m.separator();
    }
    let plugin_tools = plugins::actions(s, Hook::Tool);
    if !plugin_tools.is_empty() {
        m = m.group_label(t::plugins_title());
        for action in plugin_tools {
            let key = format!("more-plugin-{}", action.key);
            m = m.item(MenuItem::new(action.label.clone()).key(key).icon(&ic::EXTENSIONS).on_select_tx(move |s: &mut App, tx: &mut Tx| {
                s.custom.menu = None;
                plugins::invoke(s, &action, tx);
            }));
        }
        m = m.separator();
    }
    // No tool icon: its own, so its words line up with the rows above. The app's items (Settings,
    // All commands, the update) are the titlebar's ≡'s.
    if let Some(e) = crate::commands::by_id("customize-toolbar") {
        m = m.item(item(e).icon(&ic::OUTLINE_SLIDERS));
    }
    m
}

/// The open ▾ or ⋯ menu, in the window's layer.
pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let tk = crate::chrome::toolbar_kit(k.dark, s.large_icons);
    match s.custom.menu {
        Some("more") => {
            let rest = if crate::reading::active(s) { Vec::new() } else { group(s, tk).1 };
            let _ = more(s, k, &rest).build(k, layer);
        }
        Some(id @ ("highlight" | "draw")) => {
            let _ = options(s, k, id, joined_pill(s, tk, id)).build(k, layer);
        }
        _ => {}
    }
    layer.extend(drag_el(s, k));
}

/// A right-click on the toolbar: Customize toolbar…, Show tool labels, and Large icons.
pub fn context(s: &mut App, p: PointerPress, _tx: &mut Tx) {
    use crate::own_menu::{Item, Rows};
    let rows = Rows::new()
        .item(Item::new("customize", t::customize_toolbar()).icon(&rune_theme_opencode::icons::OUTLINE_SLIDERS))
        .item(Item::new("labels", t::show_tool_labels()).checked(!s.hide_labels))
        .item(Item::new("large-icons", t::large_toolbar_icons()).checked(s.large_icons))
        .done();
    crate::own_menu::open(s, t::customize_toolbar(), rows, p, |s, picked, tx| match picked {
        "customize" => customize(s),
        "labels" => {
            s.hide_labels = !s.hide_labels;
            keep(s);
        }
        "large-icons" => {
            s.large_icons = !s.large_icons;
            keep(s);
            // Changing toolbar height resizes the pages below it: land at once (DESIGN.md).
            tx.instant();
        }
        _ => {}
    });
}

// ---- Customising the group ----

/// The group being customised (the grid of tools open, and a tool being dragged between them), and
/// the ▾ or ⋯ menu open.
#[derive(Default)]
pub struct Custom {
    pub open: bool,
    pub menu: Option<&'static str>,
    drag: Option<Dragging>,
    /// The row's tiles and the grid, as last laid out, in window points: `[x, y, w, h]`.
    row_at: [f32; 4],
    grid_at: [f32; 4],
    tiles_at: [f32; 4],
}

/// A tool picked up: from the row (its index there) or the grid.
struct Dragging {
    id: &'static str,
    from: Option<usize>,
    /// The overlay's place at the press (the tool's square, in window points), the pointer's
    /// there, and the travel since.
    origin: [f32; 2],
    pointer: [f32; 2],
    travel: Live<[f32; 2]>,
    started: bool,
    zone: Zone,
}

/// Where a dragged tool would go if let go now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zone {
    /// Into the row, before the tool at this index (of the row without it).
    Row(usize),
    /// Just off the row: it shows as a ghost in its slot and goes back there.
    Ghost,
    /// Over the grid: back to it.
    Grid,
    /// Far enough off the row to be removed.
    Trash,
    /// From the grid, nowhere it can go.
    Away,
}

/// How far off the row a tool is dragged before it turns into the trash.
const THRESHOLD: f32 = 44.0;
/// Pointer travel before a press becomes a drag.
const SLOP: f32 = 4.0;
/// The grid's tiles: the tool's button over its name.
const TILE_W: f32 = 100.0;
// Room for a name on three lines under its button: translations run longer than a tile is wide.
const TILE_H: f32 = 82.0;
const TILE_GAP: f32 = 4.0;

/// A tool's square in the grid and, by default, in the row being customised.
const BUTTON: f32 = 28.0;

fn row_button(s: &App) -> f32 {
    if s.large_icons { crate::chrome::TOOLBAR_BTN_LARGE } else { BUTTON }
}

fn row_step(s: &App) -> f32 {
    row_button(s) + 2.0
}

fn row_icon(s: &App) -> f32 {
    if s.large_icons { crate::chrome::TOOLBAR_ICON_LARGE } else { 16.0 }
}

/// Customize toolbar…: the grid opens under the toolbar, its group's tools to drag.
pub fn customize(s: &mut App) {
    s.custom.menu = None;
    s.custom.open = true;
    s.mark_dirty();
}

/// Closes the grid (Done, Esc, the customise button).
pub fn close(s: &mut App) {
    s.custom.open = false;
    s.custom.drag = None;
}

/// Every tool in the commands' table, in its order: what the grid offers.
fn all_tools() -> impl Iterator<Item = &'static Command> {
    crate::commands::all().iter().filter(|e| e.tool.is_some())
}

/// The group's tool ids as it shows them.
fn list(s: &App) -> Vec<&'static str> {
    items(s).into_iter().filter_map(|e| e.tool.map(|(id, _)| id)).collect()
}

/// The row without the tool being dragged from it.
fn base(s: &App, d: &Dragging) -> Vec<&'static str> {
    let mut ids = list(s);
    if let Some(i) = d.from
        && i < ids.len()
    {
        ids.remove(i);
    }
    ids
}

/// The ids for the settings file: none while they're the default's.
fn save(s: &mut App, ids: Vec<&'static str>) {
    let ids: Vec<String> = ids.into_iter().map(String::from).collect();
    s.tool_ids = if ids.iter().map(String::as_str).eq(DEFAULT.iter().copied()) { None } else { Some(ids) };
    keep(s);
}

fn inside(r: [f32; 4], p: [f32; 2], pad: [f32; 2]) -> bool {
    p[0] >= r[0] - pad[0] && p[0] <= r[0] + r[2] + pad[0] && p[1] >= r[1] - pad[1] && p[1] <= r[1] + r[3] + pad[1]
}

/// Where the tool would go with the pointer at `p` (window points).
fn zone(s: &App, d: &Dragging, p: [f32; 2]) -> Zone {
    let r = s.custom.row_at;
    let n = base(s, d).len();
    let (btn, step) = (row_button(s), row_step(s));
    let band = [r[0], r[1], (n as f32 * step).max(r[2]), r[3]];
    if inside(band, p, [24.0, 10.0]) {
        let at = p[0] - r[0];
        return Zone::Row((0..n).filter(|i| *i as f32 * step + btn / 2.0 < at).count());
    }
    // Just off the row it stays the row's (a ghost); past the threshold, over the grid it goes
    // back there, anywhere else to the trash.
    let off = |v: f32, lo: f32, hi: f32| if v < lo { lo - v } else if v > hi { v - hi } else { 0.0 };
    let far = off(p[1], band[1], band[1] + band[3]).max(off(p[0], band[0], band[0] + band[2]));
    match (d.from, far > THRESHOLD, inside(s.custom.grid_at, p, [0.0, 0.0])) {
        (Some(_), false, _) => Zone::Ghost,
        (_, _, true) => Zone::Grid,
        (Some(_), true, false) => Zone::Trash,
        (None, _, false) => Zone::Away,
    }
}

/// A press and drag on a tool, in the row (`from`) or the grid. Moves only move the live
/// travel unless the target changes, so a drag draws no new view on most frames.
/// `elem` is the pressed element's place and `origin` its square's, in window points.
fn on_drag(s: &mut App, d: &mut Drag, tx: &mut Tx, id: &'static str, from: Option<usize>, elem: [f32; 2], origin: [f32; 2]) {
    match d.phase {
        Phase::Down => {
            let pointer = [elem[0] + d.start_x, elem[1] + d.start_y];
            s.custom.drag = Some(Dragging { id, from, origin, pointer, travel: Live::new([0.0, 0.0]), started: false, zone: Zone::Ghost });
            tx.live_only();
        }
        Phase::Move => {
            let Some(drag) = &s.custom.drag else { return };
            if !drag.started && d.dx.hypot(d.dy) < SLOP {
                tx.live_only();
                return;
            }
            drag.travel.set([d.dx, d.dy]);
            let p = [drag.pointer[0] + d.dx, drag.pointer[1] + d.dy];
            let z = zone(s, drag, p);
            let Some(drag) = &mut s.custom.drag else { return };
            if drag.started && z == drag.zone {
                tx.live_only();
                return;
            }
            drag.started = true;
            drag.zone = z;
        }
        Phase::Up => {
            let Some(drag) = s.custom.drag.take() else { return };
            if !drag.started || d.cancelled() {
                return;
            }
            let mut ids = base(s, &drag);
            match (drag.zone, drag.from) {
                (Zone::Row(at), _) => {
                    ids.insert(at.min(ids.len()), drag.id);
                    save(s, ids);
                }
                (Zone::Grid | Zone::Trash, Some(_)) => save(s, ids),
                _ => {}
            }
        }
    }
}

/// The row's tool with the keyboard on it, by its place.
fn focused_tile(s: &App, tx: &Tx) -> Option<usize> {
    let id = tx.focused()?.strip_prefix("tile-")?;
    list(s).iter().position(|t| *t == id)
}

/// ⌫ on a tool in the row being customised: back to the grid.
pub fn remove_focused(s: &mut App, tx: &mut Tx) {
    let Some(i) = focused_tile(s, tx) else { return };
    let mut ids = list(s);
    ids.remove(i);
    save(s, ids);
}

/// ⌥← and ⌥→ on a tool in the row being customised: one place along, the keyboard with it.
pub fn move_focused(s: &mut App, tx: &mut Tx, forward: bool) {
    let Some(i) = focused_tile(s, tx) else { return };
    let mut ids = list(s);
    let to = if forward { i + 1 } else { i.wrapping_sub(1) };
    if to < ids.len() {
        ids.swap(i, to);
        save(s, ids);
    }
}

/// A tool's square, as the row, grid and dragged overlay draw it.
fn square(k: &Kit, icon: &'static Icon, side: f32, glyph: f32) -> El {
    let c = &k.c;
    let radius = if side > BUTTON { 10.0 } else { k.radius.md };
    el().size(side, side).radius(radius).center().child(rune::icon(icon, glyph).color(c.icon_base))
}

fn icon_of(id: &str) -> &'static Icon {
    crate::commands::tool(id).and_then(|e| e.tool).map_or(&ic::OUTLINE_DOTS, |(_, i)| i)
}

/// The row being customised: every tool at its place, the gap a dragged one would land in (or
/// its ghost, in its slot), neighbours springing aside as the gap moves. The tool being dragged
/// keeps its element (it holds the pointer) as the ghost, or unseen; only its square takes a new
/// key, so it mounts again as the drag ends and flies from the pointer to where it lands.
fn edit_row(s: &App, k: &Kit) -> El {
    let drag = s.custom.drag.as_ref().filter(|d| d.started);
    let ids = match drag {
        Some(d) => base(s, d),
        None => list(s),
    };
    let gap = drag.and_then(|d| match (d.zone, d.from) {
        (Zone::Row(at), _) => Some(at),
        (Zone::Ghost, Some(i)) => Some(i),
        _ => None,
    });
    let (btn, step, glyph) = (row_button(s), row_step(s), row_icon(s));
    let radius = if s.large_icons { 10.0 } else { k.radius.md };
    // Each tool's x, a tool's room left at the gap.
    let x = |i: usize| (i + gap.is_some_and(|g| g <= i) as usize) as f32 * step;
    let end = (ids.len() + gap.is_some() as usize) as f32 * step;
    let mut tiles = el().key("tools-buttons").size(end.max(btn), btn).animated_changes().on_layout_tx(|s: &mut App, r: [f32; 4], tx: &mut Tx| {
        s.custom.row_at = r;
        tx.live_only();
    });
    let tile = |id: &'static str, key: String, at: f32, from: usize, square_key: &'static str, shown: f32| {
        let mut sq = square(k, icon_of(id), btn, glyph).key(square_key);
        if square_key == "square" {
            sq = sq.matched(format!("tool-{id}"));
        }
        // Its focus ring inside it: the row clips to the tools' height.
        let t = el().key(key).focusable(true).focus_ring(2.0, -2.0, k.c.border_focus).focus_ring_radius(radius).absolute(at, 0.0).size(btn, btn).opacity(shown).cursor(rune::Cursor::Grab).child(sq).on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| {
            // Where it was when pressed: its place in the row as it was then.
            let at = [s.custom.row_at[0] + from as f32 * row_step(s), s.custom.row_at[1]];
            on_drag(s, d, tx, id, Some(from), at, at)
        });
        t.role("button").label(crate::commands::tool(id).map_or_else(|| id.to_string(), |e| e.name()))
    };
    // Indices in the full row, for the drag each tile starts.
    let from = drag.and_then(|d| d.from);
    for (i, id) in ids.iter().copied().enumerate() {
        let full = match from {
            Some(f) if i >= f => i + 1,
            _ => i,
        };
        tiles = tiles.child(tile(id, format!("tile-{id}"), x(i), full, "square", 1.0));
    }
    if let Some(d) = drag
        && let Some(f) = d.from
    {
        let ghost = d.zone == Zone::Ghost;
        let at = gap.map_or(0.0, |g| g as f32 * step);
        tiles = tiles.child(tile(d.id, format!("tile-{}", d.id), at, f, "ghost", if ghost { 0.3 } else { 0.0 }));
    }
    tiles
}

/// The grid under the toolbar while customising: every tool not in the group, to drag into it;
/// the group's own come back here when dragged off it.
pub fn grid_el(s: &App, k: &Kit) -> Option<El> {
    if !s.custom.open || s.tab().is_none_or(|t| t.doc.is_none()) {
        return None;
    }
    let c = &k.c;
    let in_row = list(s);
    let pool: Vec<(&'static str, String, &'static Icon)> =
        all_tools().filter_map(|e| e.tool.map(|(id, icon)| (id, e.name(), icon))).filter(|(id, _, _)| !in_row.contains(id)).collect();
    let dragging = s.custom.drag.as_ref().filter(|d| d.started);
    let width = (s.canvas[0] - 2.0 * crate::chrome::INSET - 24.0).max(TILE_W);
    let cols = ((width + TILE_GAP) / (TILE_W + TILE_GAP)).floor().max(1.0) as usize;
    let rows = pool.len().div_ceil(cols);
    let mut grid = el()
        .key("tools-grid-tiles")
        .size(cols as f32 * (TILE_W + TILE_GAP) - TILE_GAP, rows as f32 * (TILE_H + TILE_GAP) - TILE_GAP)
        .animated_changes()
        .on_layout_tx(|s: &mut App, r: [f32; 4], tx: &mut Tx| {
            s.custom.tiles_at = r;
            tx.live_only();
        });
    for (n, (id, name, icon)) in pool.into_iter().enumerate() {
        let (x, y) = ((n % cols) as f32 * (TILE_W + TILE_GAP), (n / cols) as f32 * (TILE_H + TILE_GAP));
        let lifted = dragging.is_some_and(|d| d.from.is_none() && d.id == id);
        // Keyed apart while lifted, so it mounts again as it's let go and the tool flies home.
        let mut sq = square(k, icon, BUTTON, 16.0).fill(c.layer_02).key(if lifted { "lifted" } else { "square" });
        if !lifted {
            sq = sq.matched(format!("tool-{id}-grid"));
        }
        let tile = col()
            .key(format!("grid-{id}"))
            .absolute(x, y)
            .size(TILE_W, TILE_H)
            .pt(6.0)
            .gap(4.0)
            .items_center()
            .radius(k.radius.md)
            .opacity(if lifted { 0.3 } else { 1.0 })
            .role("button")
            .label(t::tools_add(&name))
            .help(t::tools_add_help(&name))
            .cursor(rune::Cursor::Grab)
            .focusable(true)
            .focus_ring(2.0, 1.0, c.border_focus)
            .focus_ring_radius(k.radius.md)
            .preserve_focus_on_press(true)
            .on_press(move |s: &mut App| {
                let mut ids = list(s);
                ids.push(id);
                save(s, ids);
            })
            .on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| {
                let tile = [s.custom.tiles_at[0] + x, s.custom.tiles_at[1] + y];
                on_drag(s, d, tx, id, None, tile, [tile[0] + (TILE_W - BUTTON) / 2.0, tile[1] + 6.0])
            })
            .child(sq)
            .child(text(name.clone()).font(k.ty.small).color(c.text_muted).max_lines(3).align(rune::Align::Center).max_w(TILE_W - 8.0));
        grid = grid.child(tile);
    }
    let over = dragging.is_some_and(|d| d.zone == Zone::Grid);
    let head = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(text(t::tools_customize_note()).font(k.ty.ui).color(c.text_muted).grow(1.0).truncate())
        .child(Checkbox::new(!s.hide_labels).label(t::show_tool_labels()).on_toggle(|s: &mut App| {
            s.hide_labels = !s.hide_labels;
            keep(s);
        }).build(k).key("tools-labels"))
        .child(Checkbox::new(s.large_icons).label(t::large_toolbar_icons()).on_toggle_tx(|s: &mut App, tx: &mut Tx| {
            s.large_icons = !s.large_icons;
            keep(s);
            tx.instant();
        }).build(k).key("tools-large-icons"))
        .children(s.tool_ids.is_some().then(|| Button::new(t::reset_to_default()).variant(ButtonVariant::Ghost).on_press(|s: &mut App| {
            s.tool_ids = None;
            keep(s);
        }).build(k).key("tools-reset").preserve_focus_on_press(true)))
        .child(Button::new(t::done()).variant(ButtonVariant::Submit).on_press(close).build(k).key("tools-done").preserve_focus_on_press(true));
    let panel = col()
        .key("tools-grid")
        .pin(Some(crate::chrome::INSET), Some(crate::chrome::INSET), Some(crate::chrome::INSET), None)
        .padding(12.0)
        .gap(12.0)
        .radius(10.0)
        .fill(c.bg_base)
        .border(if over { 2.0 } else { 1.0 }, if over { c.border_focus } else { c.border_base })
        .hit()
        .animated_changes()
        .on_layout_tx(|s: &mut App, r: [f32; 4], tx: &mut Tx| {
            s.custom.grid_at = r;
            tx.live_only();
        })
        .child(head)
        .child(grid);
    Some(k.elevate(panel, &k.elevation.floating))
}

/// The dragged tool, over everything, following the pointer through its live travel: its
/// square, or the trash once it's far enough off the row to be removed.
fn drag_el(s: &App, k: &Kit) -> Option<El> {
    let d = s.custom.drag.as_ref().filter(|d| d.started)?;
    let c = &k.c;
    let trash = d.zone == Zone::Trash;
    let (side, glyph) = if d.from.is_some() { (row_button(s), row_icon(s)) } else { (BUTTON, 16.0) };
    let radius = if side > BUTTON { 10.0 } else { k.radius.md };
    let sq = if trash {
        el().size(side, side).radius(radius).center().fill(c.danger.bg).border(1.0, c.danger.border).child(rune::icon(&ic::TRASH, glyph).color(c.danger.fg))
    } else {
        square(k, icon_of(d.id), side, glyph).fill(c.bg_base).border(1.0, c.border_base)
    };
    // Its flight id: the row's tile where it lands (or goes back), else the grid's.
    let id = match (d.zone, d.from) {
        (Zone::Row(_), _) | (Zone::Ghost, Some(_)) => format!("tool-{}", d.id),
        _ => format!("tool-{}-grid", d.id),
    };
    let e = sq.key("tool-drag").absolute(d.origin[0], d.origin[1]).live_offset(&d.travel).matched(id).cursor(rune::Cursor::Grabbing);
    Some(k.elevate(e, &k.elevation.floating))
}
