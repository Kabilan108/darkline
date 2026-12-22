//! The window around the pages, drawn as OpenCode (Rune) and Deadbolt draw theirs:
//! the tabs in the titlebar, the raised frame with its toolbar, the outline
//! beside it, the find bar, the empty state, the status pill and the context menus. rune-kit
//! components on the theme both use; quiet, small and out of the way.

use crate::app::App;
use crate::tab::{Fit, Tab};
use rune::time::Instant;
use rune::{Color, Direction, El, Icon, LineCap, PointerPress, Shape, TextStyle, Tween, Tx, canvas, col, el, icon, row, text, text_input};
use std::time::Duration;
use rune_kit::shell::{Sidebar, SidebarRow, TabDensity, TabItem, TabItemStatus, TabOrientation, TabStrip, TabWords, WindowTitlebar};
use rune_kit::{Button, ButtonVariant, Checkbox, ControlSize, IconButton, IconButtonVariant, Kit, Placement, SegmentedControl};
use reader_i18n::t;
use rune_theme_opencode::icons as ic;

/// Kits by theme colour (Black and white first), appearance and blending, each built when first asked for.
type Kits = [[[std::sync::OnceLock<Kit>; 2]; 2]; 1 + crate::theme_color::ALL.len()];

const fn kits() -> Kits {
    [const { [const { [const { std::sync::OnceLock::new() }; 2] }; 2] }; 1 + crate::theme_color::ALL.len()]
}

/// The theme's kit for an appearance, in the theme colour chosen (`theme_color`): built once
/// each, then shared.
pub fn kit(dark: bool) -> &'static Kit {
    static KITS: Kits = kits();
    let srgb = rune::theme::blends_srgb();
    let colour = crate::theme_color::chosen();
    KITS[colour][dark as usize][srgb as usize].get_or_init(|| {
        let mut k = rune_theme_opencode::kit(dark).clone();
        // A theme colour in place of the primary button's (OpenCode's Submit: near-black in light,
        // near-white in dark), white on it; Black and white keeps it. Its sheen is light's 20% white in dark
        // too: dark's 60%, made for a near-white fill, washed the colour out under the white words.
        if let Some((fill, ink)) = crate::theme_color::primary(colour, dark) {
            let c = &mut k.c;
            (c.bg_icon_button_contrast, c.submit_fg, c.submit_icon) = (fill, ink, ink);
            c.submit_highlight = Color::WHITE.alpha(0.2);
        }
        // Segments sized to their labels when an equal share would cut one (a long translation),
        // and popovers that close on Escape wherever focus is.
        (k.segments_fit_labels, k.popover_escape) = (true, true);
        // A theme colour's accent in place of Rune's blue (msg-bot's --accent: 5.5:1 or more on
        // every surface), so the selection, focus rings and the current page's ring are the
        // colour's too; Black and white's neutral one (`theme_color`). The focus ring takes it too:
        // the theme's border-focus is a light blue under the 3:1 a focus indicator needs.
        if let Some(accent) = crate::theme_color::accent(colour, dark) {
            let c = &mut k.c;
            (c.bg_accent, c.text_accent, c.icon_accent, c.border_focus) = (accent, accent, accent, accent);
        }
        // A checked box in the primary button's colours, not the kit's neutral grey, which read
        // as disabled; its unchecked edge is a 3:1+ grey in both appearances (0x70 in dark on
        // #242424, 0x8A in light on #FAFAFA) instead of the faint border-weak.
        let c = &k.c;
        let unchecked_border = if dark { Color::srgb_u8(0x70, 0x70, 0x70) } else { Color::srgb_u8(0x8A, 0x8A, 0x8A) };
        k.metrics.checkbox = Some(rune_kit::CheckboxColors {
            fill: c.bg_icon_button_contrast,
            border: c.bg_icon_button_contrast,
            mark: c.submit_fg,
            unchecked_border: Some(unchecked_border),
            ..rune_kit::CheckboxColors::kit(&k)
        });
        // Checkbox labels read `std_text`, which the theme resolves to its legacy muted
        // `text-base` grey; use the app's `text_base` so labels are crisp.
        k.c.std_text = k.c.text_base;
        k
    })
}

/// The kit a switch is built with: on in the primary button's colours (the theme colour's, when
/// one is chosen), as a checked box is (`kit`), not the kit's accent, which is for selection and
/// focus.
pub fn switch_kit(dark: bool) -> &'static Kit {
    static KITS: Kits = kits();
    let srgb = rune::theme::blends_srgb();
    KITS[crate::theme_color::chosen()][dark as usize][srgb as usize].get_or_init(|| {
        let mut k = kit(dark).clone();
        k.c.bg_accent = k.c.bg_icon_button_contrast;
        k.c.knob_on = k.c.submit_fg;
        k
    })
}

/// The kit a floating bar's items are built with (DESIGN.md: bars and pills): every icon button
/// and button a capsule, its radius half its height, so inside a capsule one inset larger all
/// round each item is concentric with it (`R_inner = R_outer − inset`).
pub fn capsule_kit(dark: bool) -> &'static Kit {
    static KITS: Kits = kits();
    let srgb = rune::theme::blends_srgb();
    KITS[crate::theme_color::chosen()][dark as usize][srgb as usize].get_or_init(|| {
        let mut k = kit(dark).clone();
        let mut icons = k.metrics.icon_button.unwrap_or_else(|| rune_kit::IconButtonMetrics::kit(&k));
        let mut buttons = k.metrics.button.unwrap_or_else(|| rune_kit::ButtonMetrics::kit(&k));
        for m in [&mut icons.mini, &mut icons.small, &mut icons.regular, &mut icons.large, &mut icons.extra_large] {
            m.radius = m.size / 2.0;
        }
        for m in [&mut buttons.mini, &mut buttons.small, &mut buttons.regular, &mut buttons.large, &mut buttons.extra_large] {
            m.radius = m.height / 2.0;
        }
        (k.metrics.icon_button, k.metrics.button) = (Some(icons), Some(buttons));
        k
    })
}

/// The kit a toggle that's on is built with (the active tool, reading mode): with a theme colour,
/// its accent's words and icon over a wash of it (msg-bot's checked option); Black and white, `kit` itself.
pub fn on_kit(dark: bool) -> &'static Kit {
    static KITS: Kits = kits();
    let colour = crate::theme_color::chosen();
    if colour == 0 {
        return kit(dark);
    }
    KITS[colour][dark as usize][rune::theme::blends_srgb() as usize].get_or_init(|| {
        let mut k = kit(dark).clone();
        let c = &mut k.c;
        (c.text_base, c.text_muted, c.icon_base, c.icon_muted, c.pressed) = (c.text_accent, c.text_accent, c.icon_accent, c.icon_accent, c.bg_accent.alpha(0.14));
        k
    })
}

/// Scales `k`'s large toolbar controls for the Large icons setting: 32 pt glyphs (2× the default
/// 16 pt) in 44 pt buttons so high-DPI displays keep clear, crisp targets.
fn with_large_toolbar_icons(base: &Kit) -> Kit {
    let mut k = base.clone();
    let mut icons = k.metrics.icon_button.unwrap_or_else(|| rune_kit::IconButtonMetrics::kit(&k));
    icons.large = rune_kit::IconButtonMetrics { size: TOOLBAR_BTN_LARGE, radius: 10.0, icon: TOOLBAR_ICON_LARGE };
    let mut buttons = k.metrics.button.unwrap_or_else(|| rune_kit::ButtonMetrics::kit(&k));
    buttons.large = rune_kit::ButtonMetrics { height: TOOLBAR_BTN_LARGE, padding_x: buttons.large.padding_x, radius: 10.0, icon: TOOLBAR_ICON_LARGE };
    (k.metrics.icon_button, k.metrics.button) = (Some(icons), Some(buttons));
    k
}

/// The kit the toolbar's controls use (`kit`, or scaled for Large icons).
pub fn toolbar_kit(dark: bool, large_icons: bool) -> &'static Kit {
    if !large_icons {
        return kit(dark);
    }
    static KITS: Kits = kits();
    KITS[crate::theme_color::chosen()][dark as usize][rune::theme::blends_srgb() as usize].get_or_init(|| with_large_toolbar_icons(kit(dark)))
}

/// The kit an active toggle in the toolbar uses (`on_kit`, or scaled for Large icons).
pub fn toolbar_on_kit(dark: bool, large_icons: bool) -> &'static Kit {
    if !large_icons {
        return on_kit(dark);
    }
    static KITS: Kits = kits();
    KITS[crate::theme_color::chosen()][dark as usize][rune::theme::blends_srgb() as usize].get_or_init(|| with_large_toolbar_icons(on_kit(dark)))
}

/// A spinner's colour: the theme colour's accent, else (Black and white) `muted`.
pub fn progress(k: &Kit, muted: Color) -> Color {
    if crate::theme_color::chosen() == 0 { muted } else { k.c.text_accent }
}

/// The titlebar the window declares (`App::titlebar`), as OpenCode (Rune) does for top tabs:
/// on macOS a 36 pt band with 28 pt controls 8 pt down and the traffic lights centred on them,
/// 14 pt in; on Windows, and on Linux where Rune draws the frame, a 44 pt row with the caption
/// buttons at its end (nothing on Linux under a native frame).
pub const TITLEBAR_H: f32 = if cfg!(target_os = "macos") { 36.0 } else { 44.0 };
const TOP_ROW_PAD: f32 = 8.0;
pub const TRAFFIC_LIGHTS: (f32, f32) = (14.0, TOP_ROW_PAD + 14.0 - 7.0);
/// The width kept for the traffic lights before the first tab (`macTrafficLightsBaseWidth`).
const LIGHTS_W: f32 = 74.0;
/// The tab strip's key; its width at the last layout is what the tabs share.
pub const STRIP: &str = "tabs-strip";
/// The shell's inset around the frame: under the band and at its sides and foot (OpenCode's
/// `--shell-top-inset`).
pub(crate) const INSET: f32 = 8.0;
/// The toolbar at the frame's top, its hairline included (default and with Large icons).
pub(crate) const TOOLBAR_H: f32 = 40.0;
pub(crate) const TOOLBAR_H_LARGE: f32 = 56.0;
pub(crate) const TOOLBAR_BTN_LARGE: f32 = 44.0;
pub(crate) const TOOLBAR_ICON_LARGE: f32 = 32.0;

pub(crate) fn toolbar_h(large_icons: bool) -> f32 {
    if large_icons { TOOLBAR_H_LARGE } else { TOOLBAR_H }
}
pub const SIDEBAR_W: f32 = 260.0;
/// The frame's corners (OpenCode's session frame).
const FRAME_RADIUS: f32 = 10.0;
/// Tabular figures, so a page number or a zoom that changes keeps its width.
pub const TNUM: &str = "'tnum' 1";
/// The empty state's title (Deadbolt's card title).
pub const TITLE: TextStyle = TextStyle::new(17.0, 500.0).lh(22.0);

/// The theme has a chevron down (an up one turned) but none up.
static CHEVRON_UP: Icon = Icon { name: "chevron-up", view: 16.0, body: r#"<path d="M4.5 9.5L8 6.5L11.5 9.5" stroke-linecap="round" stroke-linejoin="round" stroke="currentColor"/>"# };

/// The viewer's size in a window `window` points large, before anything is laid out: what the
/// first page renders for while the window is made (`tests::the_viewport_guess_is_the_layout`).
pub fn viewport_in(window: (f32, f32), sidebar: bool, row: bool, large_icons: bool) -> [f32; 2] {
    let side = if sidebar { SIDEBAR_W + INSET } else { 2.0 * INSET };
    let row = if row { ROW_H } else { 0.0 };
    [window.0 - side, window.1 - TITLEBAR_H - INSET - toolbar_h(large_icons) - row - INSET]
}

/// The viewport's layout report arrives a frame after a window resize. The ordinary
/// reader has fixed chrome, so commit its new pane sizes before that frame paints
/// (the same mount phase as the presentation stage). Wrapping rows need measurement.
fn resize(s: &App, window: (f32, f32), sidebar: bool, right_width: f32) -> Option<El> {
    let tab = s.tab()?;
    if s.canvas[0] <= 0.0 || tab.doc.is_none() || tab.reading.on {
        return None;
    }
    let mut canvas = viewport_in(window, sidebar, false, s.large_icons);
    canvas[0] -= (right_width - INSET).max(0.0);
    if (canvas[0] - s.canvas[0]).abs() <= 0.5 && (canvas[1] - s.canvas[1]).abs() <= 0.5 {
        return None;
    }
    if canvas[0] <= 0.0 || canvas[1] <= 0.0 || s.edit.cr.on || crate::scan::shown(s) || crate::ocr::web_prompt(s).is_some() {
        return None;
    }
    Some(el().key("canvas-resize").absolute(0.0, 0.0).size(0.0, 0.0).on_mount(move |s: &mut App, _: &mut Tx| {
        s.canvas = canvas;
        crate::split::arrange(s);
    }))
}

/// The row a mode puts under the toolbar (Crop's, scanning's), its hairline included.
pub const ROW_H: f32 = 40.0;

/// A mode row under the toolbar (Crop, Scan): keeps `lead` on the left and `trail` on the right
/// in a single `ROW_H` line when both fit, and wraps cleanly onto additional lines when the frame
/// is narrow so children never paint underneath one another.
pub fn mode_row(key: &'static str, k: &Kit, lead: El, trail: El) -> El {
    col()
        .key(key)
        .w_full()
        .min_h(ROW_H)
        .child(
            row()
                .w_full()
                .min_h(ROW_H - 1.0)
                .px(6.0)
                .py(4.0)
                .gaps(4.0, 8.0)
                .center_y()
                .justify_between()
                .flex_wrap()
                .child(lead)
                .child(trail),
        )
        .child(el().w_full().h(1.0).fill(k.c.border_muted))
}

/// How every `El::help` tooltip looks: rune-kit's compact tooltip, drawn and timed as OpenCode's
/// (on macOS too, in place of AppKit's late plain one), with a shortcut's keycaps.
pub fn help_look(k: &Kit) -> rune::HelpLook {
    // Shown at once, leaving on a short fade (DESIGN.md: nothing fades in).
    rune_kit::TooltipStyle::from_kit(k, rune_kit::TooltipAppearance::Compact).help_look().fade(0.0, 0.08, 0.96)
}

/// A button that can be busy with its own action (DESIGN.md: a running action keeps its button's
/// width, with a spinner). It's as wide as its label with a spinner's room beside it, busy or not,
/// so nothing around it moves; busy, the spinner shows and it waits for the action in the kit's
/// busy look (`Loading`: its words at full strength, no hover, no press), never greyed out as a
/// disabled one is. At rest it's in `variant`, which is why it's given here: set after, it
/// would make a busy button pressable again.
pub fn busy_button(label: &str, busy: bool, variant: ButtonVariant, k: &Kit) -> Button {
    let label = label.to_string();
    let spin = busy.then(|| rune_kit::Spinner::new().size(12.0).color(progress(k, k.c.text_muted)).build(k));
    Button::new(label.clone()).variant(if busy { ButtonVariant::Loading } else { variant }).label_with(move |font, ink| {
        let room = row().gap(6.0).child(el().size(12.0, 12.0)).child(text(label.clone()).font(font).color(Color::TRANSPARENT)).a11y_hidden();
        let shown = row().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).gap(6.0).center().children(spin).child(text(label).font(font).color(ink)).a11y_hidden();
        el().child(room).child(shown)
    })
}

/// An icon button busy with its own action: a spinner in its icon's place, at its size.
pub fn busy_icon(k: &Kit, size: ControlSize, help: &str) -> El {
    let side = k.metrics.icon_button.unwrap_or_else(|| rune_kit::IconButtonMetrics::kit(k)).get(size).size;
    el().size(side, side).center().role("button").label(help.to_string()).child(rune_kit::Spinner::new().size(14.0).color(progress(k, k.c.icon_muted)).build(k))
}

/// An overlay (a dialog, a popover, a menu, a backdrop) as it comes and goes: whole on the next
/// frame, its contents with it, what changes inside it landing at once (a line it gains doesn't
/// grow it on a spring), and leaving on its own exit (a popover shrinks toward its trigger as it
/// fades), or gone at once when a shortcut opened it (DESIGN.md: nothing fades in; never animate
/// layout; what a shortcut opens also closes at once).
pub fn overlay(e: El, keyed: bool) -> El {
    let e = e.instant_entrances().instant_changes();
    if keyed { e.transition(rune::Transition::none()) } else { e }
}

/// The width at which `tabs` tabs at their full 224 pt, their gaps and the `+` all fit: from
/// there up the strip's width changes nothing, so the view needn't read it.
pub fn full_strip_w(tabs: usize) -> f32 {
    tabs as f32 * (224.0 + 8.0) + 96.0
}

/// The tabs in the window's titlebar, built as OpenCode (Rune)'s are: rune-kit's
/// `WindowTitlebar` keeps them clear of the window's own controls (`Cx::chrome_insets`: the
/// traffic lights on macOS, none in full screen; Rune's caption buttons on Windows and frameless
/// Wayland), and empty space moves the window (a double click zooms it per the system setting);
/// its `TabStrip` shares `strip_w` between the tabs, then scrolls, reorders by drag and closes
/// with a middle click. A right-click opens the tab's menu.
pub fn tab_bar(s: &App, k: &Kit, insets: rune::ChromeInsets, strip_w: Option<f32>) -> El {
    let c = &k.c;
    // Rune draws the window's caption buttons in this row (Windows, frameless Linux).
    let caption_row = cfg!(target_os = "windows") || (cfg!(target_os = "linux") && insets.height > 0.0);
    let (row_pad, leading_pad) = match () {
        _ if caption_row => (0.0, 14.0),
        // `WindowTitlebar` keeps the lights' own width clear; 74 and 10 more from the edge.
        _ if insets.leading > 0.0 => (TOP_ROW_PAD, (LIGHTS_W - insets.leading).max(0.0) + 10.0),
        // macOS in full screen: the band keeps its height, the lights are gone.
        _ if cfg!(target_os = "macos") => (TOP_ROW_PAD, 8.0),
        // Under a native frame (X11, KDE) the tabs sit centred in the band.
        _ => (0.0, 8.0),
    };
    let bar = WindowTitlebar::from_insets(insets)
        .key("tabs")
        // The same height under every frame, so the view below starts where `viewport_in` says.
        .height(TITLEBAR_H)
        .top_padding(row_pad)
        .leading_padding(leading_pad)
        // Right to left the tabs run from the right; the room for the window's own controls stays on their side.
        .direction(crate::i18n::direction())
        .fill(c.bg_deep);
    // The app's menu at the row's start on every OS, after the traffic lights on macOS (`menu::popup`).
    let bar = bar.leading(crate::rail::leading(s, k, menu_button(s, k)));
    let bar = if s.tab_layout.vertical {
        bar.center(text(s.tab().map_or_else(String::new, |tab| tab.title.clone())).font(k.ty.ui_medium).color(c.text_base).truncate_middle())
    } else {
        bar.tabs(strip(s, k, strip_w, false, false))
    };
    // A landmark, so F6 reaches it: the tab bar, the toolbar, the sidebar and the pages, top to
    // bottom as the window shows them (as a toolbar only Tab did).
    bar.build(k).role("navigation").label(t::tabs()).on_secondary_press(crate::rail::context)
}

// Long course handouts often share both ends. Keep the distinguishing last segment
// when even middle truncation would hide the lecture number. The tooltip keeps the full name.
fn distinct_title<'a>(title: &'a str, tabs: &[Tab], vertical: bool, width: f32) -> &'a str {
    if tabs.len() < 2 || (vertical && title.chars().count() as f32 * 7.0 <= width - 70.0) {
        return title;
    }
    if let Some((prefix, tail)) = title.rsplit_once(" - ")
        && !tail.is_empty() && prefix.len() >= 8
        && tabs.iter().any(|tab| tab.title != title && tab.title.starts_with(prefix))
    {
        return tail;
    }
    title
}

pub(crate) fn strip(s: &App, k: &Kit, strip_w: Option<f32>, vertical: bool, compact: bool) -> El {
    let c = &k.c;
    let ids: Vec<String> = s.tabs.iter().map(|t| t.id.to_string()).collect();
    let active = s.tabs.get(s.active).map(|t| t.id.to_string());
    // A split's other pane: its tab drawn as hovered, next to the focused one (one group).
    let paired = crate::split::other(s).map(|(i, _)| s.tabs[i].id).filter(|id| Some(*id) != s.tab().map(|t| t.id));
    let hover = c.hover;
    let items = s.tabs.iter().zip(&ids).map(|(tab, id)| {
        let status = match (&tab.doc, &tab.error) {
            // A Start tab isn't opening anything.
            _ if tab.start => None,
            (_, Some(_)) => Some(TabItemStatus::Failed),
            (None, None) => Some(TabItemStatus::Busy),
            // Edited (rune-kit has no edited state yet: Unread's dot, said as "Edited").
            _ if tab.edit.dirty() => Some(TabItemStatus::Unread),
            _ => None,
        };
        let tab_id = tab.id;
        let grouped = paired == Some(tab_id);
        let in_pair = grouped || (paired.is_some() && s.tab().is_some_and(|t| t.id == tab_id));
        // The speaker button must stay out of `lead()`, which hides its avatar from the
        // accessibility tree; it is painted over a transparent spacer in `decorate` instead.
        let audio_mark = crate::media::tab_mark(s, tab_id, k);
        let label = distinct_title(&tab.title, &s.tabs, vertical, s.tab_layout.width);
        let item = TabItem::new(id.as_str(), if vertical { "" } else { label })
            .drag_out(!s.tab_groups.is_empty()).help(tab.title.clone());
        // Playing/muted audio icon on the tab (or an agent working in it), seen from any tab.
        let item = match (&audio_mark, crate::agents::view::tab_mark(s, tab_id, k)) {
            (Some(_), _) => item.avatar(el().size(k.text_size(16.0), k.text_size(16.0))),
            (None, Some(mark)) => item.avatar(mark),
            (None, None) => item.icon(if in_pair { &ic::SPLIT } else { &ic::FILE_DOCUMENT }),
        };
        item
            .status(status)
            .decorate(move |e: El, density: TabDensity| {
                let e = e.on_secondary_press(move |s: &mut App, p: PointerPress, tx: &mut Tx| tab_menu(s, tab_id, p, tx));
                let e = crate::rail::decorate(s, e, tab_id, vertical, k);
                let e = if vertical {
                    let mut e = e.label(tab.title.clone());
                    if !compact {
                        let (left, right) = (32.0, 26.0);
                        let label = text(label.to_owned()).font(k.ty.ui_compact).color(if s.tab().is_some_and(|t| t.id == tab_id) { c.text_strong } else { c.text_base }).truncate_middle().w_full().a11y_hidden();
                        e = e.child(row().pin(Some(left), Some(0.0), Some(right), Some(0.0)).center_y().child(label));
                    }
                    e
                } else { e };
                let e = match audio_mark {
                    Some(mark) if vertical => e.child(row().pin(Some(7.0), Some(0.0), None, Some(0.0)).center_y().child(mark)),
                    Some(mark) => e.child(tab_audio_button(mark, density, k)),
                    None => e,
                };
                if grouped { e.fill(hover) } else { e }
            })
    });
    // A Start tab (its recent files, Open…, a drop), not the Open dialog straight away: ⌘O is that.
    let new_tab = IconButton::new(&ic::PLUS)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Large)
        .help(t::mobile_new_tab())
        .shortcut(crate::keymap::label("new-tab"))
        .on_press(|s: &mut App| s.new_start_tab(None))
        .build(k)
        .key("new-tab").preserve_focus_on_press(true);
    let words = TabWords { close: t::close_tab(), busy: t::tab_opening(), attention: t::tab_attention(), unread: t::tab_edited(), saved: t::image_saved(), failed: t::tab_failed() };
    let orientation = if vertical { TabOrientation::Vertical } else { TabOrientation::Horizontal };
    let strip = TabStrip::new(STRIP, orientation)
        .groups(crate::rail::headers(s, k, vertical, compact))
        .on_group_press(|s: &mut App, id, _| {
            if let Ok(id) = id.parse() { crate::groups::toggle_group(s, id); }
        })
        .on_group_reorder(|s: &mut App, r, _| {
            if let Ok(id) = r.id.parse() { crate::groups::move_group(s, id, r.to); }
        })
        .tabs(items)
        .active(active.as_deref())
        .viewport_width(strip_w)
        .fill(c.bg_deep)
        .label(t::tabs())
        .words(words)
        .trailing_action(new_tab)
        .drag_state(&s.tab_drag, |s: &mut App| &mut s.tab_drag)
        // A tab pulled down over the pages' left or right third opens in a split there.
        .tear_out(Some(rune_kit::shell::TearOutSpec::default()))
        .on_tear_move(|s: &mut App, m: rune_kit::shell::TabTearMove, _tx: &mut Tx| crate::split::tear_move(s, m.window_point, m.torn))
        .on_tear_out(|s: &mut App, t: rune_kit::shell::TabTearOut, _tx: &mut Tx| crate::split::tear_out(s, &t.id, t.window_point))
        .on_select(|s: &mut App, id, _| {
            if let Some(i) = s.tabs.iter().position(|t| t.id.to_string() == id) {
                // A tab picked from Settings: back to the documents, that one.
                crate::settings::close(s);
                s.activate(i);
            }
        })
        .on_close(|s: &mut App, id, _| {
            if let Ok(id) = id.parse() {
                s.close_tab_id(id);
            }
        })
        .on_reorder(|s: &mut App, r, _| s.move_tab(r.from, r.to));
    let strip = if vertical { strip.row_height(crate::rail::row_height()) } else { strip };
    strip.build(k)
}

/// The tab's speaker button over the 16 pt spacer `lead()` reserves in its leading slot: the
/// mark is 18 pt, centred on that box (6 pt in from the pill's edge, 5 pt left), so the layout
/// and the title's room are unchanged while the control stays in the accessibility tree.
fn tab_audio_button(mark: El, density: TabDensity, k: &Kit) -> El {
    match density {
        // The avatar is centred in the whole pill, so the mark is too.
        TabDensity::IconOnly => row().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).center().child(mark),
        // Horizontal pill: 6 pt padding + a 16 pt box, so an 18 pt mark centres at 5 pt.
        TabDensity::Compact | TabDensity::Full => {
            let top = (k.text_size(28.0) - 18.0) / 2.0;
            row().pin(Some(5.0), Some(top), None, None).child(mark)
        }
    }
}

/// The titlebar's ≡, the main menu: the app's, with or without a document (the toolbar's ⋯ is the
/// document's). It carries the update's one dot.
fn menu_button(s: &App, k: &Kit) -> El {
    let button = IconButton::new(&ic::MENU)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Large)
        .help(t::main_menu())
        .shortcut(crate::keymap::label("menu"))
        .expanded(crate::own_menu::open_under(s, "app-menu"))
        .on_press(|s: &mut App, tx: &mut Tx| open_menu(s, tx, false))
        .build(k)
        .key("app-menu")
        .preserve_focus_on_press(true);
    crate::updater::view::badge(s, k, button)
}

/// The ≡ menu under its button. From F10 or a tap of Alt (`keys`), the button takes focus first,
/// as a menu bar does on Windows: Esc gives it back there.
pub fn open_menu(s: &mut App, tx: &mut Tx, keys: bool) {
    if keys {
        tx.focus("app-menu", true);
    }
    let rows = crate::menu::popup(s);
    crate::own_menu::open(s, t::main_menu(), rows, crate::own_menu::At::Under("app-menu".into()), crate::menu::pick);
}

/// Open recent from the palette or a key: the ≡ menu, on its Open recent.
pub fn open_recent(s: &mut App, tx: &mut Tx) {
    open_menu(s, tx, true);
    crate::own_menu::show_sub(s, "open-recent");
}

/// Whether tab `id`'s menu offers Mute tab: its document has playable audio or video.
pub(crate) fn tab_can_mute(s: &App, id: u64) -> bool {
    crate::media::enabled() && s.tabs.iter().find(|t| t.id == id).and_then(|t| t.doc.as_ref()).is_some_and(|d| d.has_media())
}

fn tab_menu(s: &mut App, id: u64, p: PointerPress, _tx: &mut Tx) {
    use crate::own_menu::{Item, Rows};
    let Some(i) = s.tabs.iter().position(|t| t.id == id) else { return };
    let n = s.tabs.len();
    let reveal = crate::settings::reveal_words();
    // What the tab can do: closing others or those to its right only when there are some, the
    // split and comparing only against another tab while one with a document is active.
    let other = i != s.active && s.tab().is_some_and(|t| t.doc.is_some()) && !s.tabs[i].start;
    let can_mute = tab_can_mute(s, id);
    let muted = crate::media::tab_muted(s, id);
    // An untitled document lives only in the cache: nothing on disk to open again.
    let can_duplicate = s.tabs[i].doc.is_some() && !s.tabs[i].edit.untitled;
    let rows = Rows::new()
        .item(Item::new("close", t::close_tab()).icon(&ic::CLOSE).shortcut_of("close-tab"))
        .item_if(n > 1, Item::new("others", t::close_other_tabs()))
        .item_if(i + 1 < n, Item::new("right", t::close_tabs_right()))
        .group()
        .item_if(can_duplicate, Item::new("duplicate", t::duplicate_tab()))
        .item_if(
            can_mute,
            Item::new("mute-tab", if muted { t::unmute_tab() } else { t::mute_tab() })
                .icon(if muted { &crate::media::SPEAKER } else { &crate::media::MUTED }),
        )
        .item_if(other, Item::new("split", t::open_in_split_view()).icon(&ic::SPLIT))
        .item_if(other, Item::new("compare", t::compare_with_current_tab()).icon(&ic::OUTLINE_PAIR))
        // A file on disk to show; the browser's are held in the page.
        .item_if(cfg!(feature = "fs") && !s.tabs[i].start, Item::new("reveal", reveal).icon(&ic::FOLDER));
    let rows = crate::groups::tab_items(s, id, rows).group()
        .item(Item::new("orientation", crate::rail::orientation_label(s)).shortcut_of("toggle-vertical-tabs"))
        .done();
    crate::own_menu::open(s, t::close_tab(), rows, p, move |s, picked, tx| {
        if picked == "orientation" {
            crate::groups::toggle_vertical(s, tx);
            return;
        }
        if crate::groups::pick(s, id, picked, tx) { return; }
        let at = s.tabs.iter().position(|t| t.id == id);
        let close: Vec<u64> = match (picked, at) {
            ("close", Some(_)) => vec![id],
            ("others", Some(_)) => s.tabs.iter().map(|t| t.id).filter(|t| *t != id).collect(),
            ("right", Some(i)) => s.tabs[i + 1..].iter().map(|t| t.id).collect(),
            ("duplicate", Some(_)) => {
                crate::settings::close(s);
                s.duplicate_tab(id);
                Vec::new()
            }
            ("mute-tab", Some(_)) => {
                crate::media::toggle_tab_mute(s, id);
                Vec::new()
            }
            ("split", Some(_)) => {
                crate::split::open_with(s, id);
                Vec::new()
            }
            ("compare", Some(_)) => {
                crate::split::compare_tab(s, id);
                Vec::new()
            }
            ("reveal", Some(i)) => {
                let _ = tx.reveal_path(&s.tabs[i].path);
                Vec::new()
            }
            _ => Vec::new(),
        };
        for id in close {
            s.close_tab_id(id);
        }
    });
}

/// A toolbar button: OpenCode's ghost-muted 28 pt square, its shortcut in the tooltip.
///
/// Every button in the window's chrome is built with `preserve_focus_on_press(true)`: as on
/// macOS, a click doesn't move keyboard focus to it (so Space still pages and pans, and a find
/// field keeps its caret), while Tab still reaches it, on macOS whatever its Keyboard navigation
/// setting (`App::tab_visits_controls` in main.rs).
fn tool(glyph: &'static Icon, help: &str, keys: String) -> IconButton {
    IconButton::new(glyph).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Large).help(help.to_string()).shortcut(keys)
}

// A certificate ribbon indicates presence. A checkmark would imply successful verification.
#[cfg(feature = "fs")]
static SIGNATURES: Icon = Icon {
    name: "certificate",
    view: 16.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-linejoin="round"><path d="M7.5 11.5H1.5V2.5H14.5V7M3.5 5.5H9M3.5 8.5H6.5M9.5 11V14.5L11 13.5L12.5 14.5V11"/><circle cx="11" cy="9" r="2.5"/></g>"#,
};

/// A one-line field in the kit's look: the go-to-page box.
fn field(key: &'static str, edit: &rune::TextEdit, placeholder: &str, w: f32, k: &Kit) -> El {
    let c = &k.c;
    text_input(edit, k.ty.ui.features(TNUM))
        .key(key)
        .single_line()
        .placeholder(placeholder.to_string(), c.text_faint)
        .w(w)
        .h(28.0)
        // The kit's 20 pt line, centred in the toolbar's 28 pt controls.
        .px(8.0)
        .py(4.0)
        .radius(k.radius.md)
        .fill(c.bg_base)
        .border(1.0, c.border_base)
        .color(c.text_base)
        .caret(c.text_base, k.selection())
}

/// The go-to-page field, "[ 12 ] of 340": in the toolbar, or a split pane's header.
/// Focus leaving closes the field without committing; only Return commits (`commands::goto_typed`).
pub fn goto_field(s: &App, k: &Kit, return_to: impl Into<String>) -> El {
    let n = s.tab().map_or(0, |t| t.view.layout.len());
    row()
        .center_y()
        .child(
            field("goto", &s.goto_edit, &crate::i18n::range(1, n), 64.0, k)
                .label(t::go_to_page_help().to_string())
                .on_edit(|s: &mut App| &mut s.goto_edit)
                .on_focus_change(|s: &mut App, on, _| {
                    if !on {
                        s.goto_open = false;
                    }
                }),
        )
        .child(text(t::goto_of(n)).font(k.ty.ui.features(TNUM)).color(k.c.text_muted).ml(6.0))
        // Closed, focus goes back to the page number in its place (else on to Read).
        .focus_return(return_to)
}

/// A frame too narrow for the toolbar's zoom − and +, Reading mode's button and Notes (in ⋯ then):
/// with them, its leading end would clip Reading mode's button out of sight (`tools::wide_w`).
pub fn narrow_frame(s: &App) -> bool {
    s.canvas[0] > 0.0 && s.canvas[0] < crate::tools::wide_w(s, toolbar_kit(false, s.large_icons))
}

/// The toolbar starts with the sidebar toggle, page, Read, Undo and Redo. The tool group
/// sits in the middle (`tools.rs`), with layout, zoom, Find and ⋯ at the trailing end.
/// Empty space moves the window, and a right-click customises the group.
pub fn toolbar(s: &App, k: &Kit) -> El {
    let c = &k.c;
    let tk = toolbar_kit(k.dark, s.large_icons);
    // A narrow frame (a small window with the sidebar open) drops zoom − and + (the zoom's menu
    // and ⌘− ⌘+ stay) and Notes (in ⋯), and the page number gives way before Find and ⋯ do.
    let narrow = narrow_frame(s);
    // The ends share what the group leaves, so the group sits in the middle.
    // The leading end clips what doesn't fit; its padding keeps a focused control's ring inside.
    // The trailing end keeps its buttons' width (`tools::trail_w`): at `w(0)` its least width
    // is none, and its buttons would spill back over the group and the page.
    let mut lead = row().gap(2.0).center_y().w(0.0).grow(1.0).shrink().min_w(0.0).py(4.0).pl(4.0).clip_soft(0.0);
    let mut trail = row().gap(2.0).center_y().w(0.0).grow(1.0).justify_end();
    let mut group = None;
    if let Some(tab) = s.tab()
        && tab.doc.is_some()
    {
        lead = lead.child(
            tool(&ic::SIDEBAR, t::sidebar(), crate::keymap::label("toggle-sidebar"))
                .pressed(s.sidebar)
                .on_press(crate::edit::toggle_sidebar)
                .build(tk)
                .key("sidebar").preserve_focus_on_press(true),
        );
        let n = tab.view.layout.len();
        // Split, each pane's header has its page (split.rs).
        if crate::split::shown(s) {
            // Comparing: Previous and Next Change, and where among them.
            lead = lead.children(crate::compare::toolbar(s, tk));
        } else if s.goto_open {
            lead = lead.child(goto_field(s, k, "page"));
        } else {
            let label = format!("{} / {n}", crate::reading::current_page(s).unwrap_or(tab.view.vis.current) + 1);
            lead = lead.child(
                Button::new(label.clone())
                    .variant(ButtonVariant::GhostMuted)
                    .control_size(ControlSize::Large)
                    // "1 / 15" reads left to right in a right-to-left window too ("15 / 1" else).
                    .label_with(move |font, ink| text(label).font(font.features(TNUM)).color(ink).dir(rune::Direction::Ltr))
                    .help(t::go_to_page_help())
                    .shortcut(crate::keymap::label("go-to-page"))
                    .on_press(|s: &mut App, tx: &mut Tx| crate::commands::open_goto(s, tx))
                    .build(tk)
                    .key("page").preserve_focus_on_press(true),
            );
        }
        #[cfg(feature = "fs")]
        if tab.edit.signed {
            lead = lead.child(
                tool(&SIGNATURES, t::sig_panel_view(), crate::keymap::label("signatures"))
                    .label(t::sig_panel_view())
                    .pressed(crate::signatures::shown(s))
                    .on_press(crate::signatures::open)
                    .build(tk)
                    .key("signatures").preserve_focus_on_press(true),
            );
        }
        // Reading mode, beside where the pages are.
        if !narrow {
            lead = lead.child(crate::reading::view::toggle(s, tk, crate::tools::labels(s, tk)));
        }
        // Undo and Redo, each only while there's a step to take (no greyed-out buttons): with
        // only Redo left, Undo's place stays, so Redo never slides under the pointer that took
        // the last step back. Their room is kept either way (`tools::ends_as`).
        let reading = tab.reading.on;
        if !reading {
            use reader_view_core::icons;

            let can_redo = crate::edit::can_redo(s);
            if crate::edit::can_undo(s) {
                let help = crate::agents::undo_title_now().unwrap_or_else(|| t::undo().to_string());
                lead = lead.child(tool(&icons::UNDO, &help, crate::keymap::label("undo")).label(help).on_press(crate::edit::undo).build(tk).key("undo").preserve_focus_on_press(true));
            } else if can_redo {
                let side = crate::tools::icon_side(tk);
                lead = lead.child(el().size(side, side).key("undo-room"));
            }
            if can_redo {
                lead = lead.child(tool(&icons::REDO, t::redo(), crate::keymap::label("redo")).label(t::redo()).on_press(crate::edit::redo).build(tk).key("redo").preserve_focus_on_press(true));
            }
        }
        // "Saved 14:32" after a save, until the next edit (recovery.rs).
        lead = lead.children(crate::recovery::receipt(s, k));
        // Reading mode: no tools, no page layout or zoom: Aa, Find and ⋯.
        group = Some(if reading { (el(), Vec::new()) } else { crate::tools::group(s, tk) });
        let pct = t::zoom_percent(format_args!("{:.0}", tab.view.zoom() * 100.0));
        if reading {
            trail = trail.child(crate::reading::view::aa_button(s, tk));
        } else {
        trail = trail.min_w(crate::tools::trail_w(s, tk)).children(crate::edit::markup::width_button(s, tk)).child(crate::arrange::button(s, tk));
        if !narrow {
            trail = trail.child(tool(&ic::MINUS, t::zoom_out_help(), crate::keymap::label("zoom-out")).on_press(|s: &mut App| s.zoom_step(false)).build(tk).key("zoom-out").preserve_focus_on_press(true));
        }
        trail = trail
            .child(
                Button::new(pct.clone())
                    .variant(ButtonVariant::GhostMuted)
                    .control_size(ControlSize::Large)
                    .label_with(move |font, ink| text(pct).font(font.features(TNUM)).color(ink))
                    .help(t::zoom())
                    .expanded(crate::own_menu::open_under(s, "zoom"))
                    .on_press(|s: &mut App, tx: &mut Tx| zoom_menu(s, tx))
                    .build(tk)
                    .key("zoom").preserve_focus_on_press(true)
                    .min_w(56.0),
            )
            .children((!narrow).then(|| tool(&ic::PLUS, t::zoom_in_help(), crate::keymap::label("zoom-in")).on_press(|s: &mut App| s.zoom_step(true)).build(tk).key("zoom-in").preserve_focus_on_press(true)));
        }
        trail = trail
            .child(
                tool(&ic::MAGNIFYING_GLASS, t::find(), crate::keymap::label("find"))
                    .pressed(s.search_open)
                    .on_press(|s: &mut App, tx: &mut Tx| {
                        if s.search_open {
                            crate::commands::close_search(s);
                        } else {
                            crate::commands::open_search(s, tx);
                        }
                    })
                    .build(tk)
                    .key("find").preserve_focus_on_press(true),
            );
        // Notes, with how many there are; the list opens only when asked for.
        if !reading && !narrow {
            let n = crate::edit::notes::count(s);
            let keys = crate::keymap::label("notes");
            let notes = if n == 0 {
                tool(&ic::COMMENT, t::notes(), keys)
                    .pressed(s.edit.nt.open)
                    .on_press(crate::edit::notes::toggle)
                    .build(tk)
            } else {
                Button::new(n.to_string())
                    .variant(ButtonVariant::GhostMuted)
                    .control_size(ControlSize::Large)
                    .icon(&ic::COMMENT)
                    .pressed(s.edit.nt.open)
                    .help(t::notes())
                    .shortcut(keys)
                    .on_press(crate::edit::notes::toggle)
                    .build(tk)
            };
            trail = trail.child(notes.key("notes").preserve_focus_on_press(true));
        }
    }
    let (group, rest) = group.unzip();
    if let Some(rest) = &rest {
        trail = trail.child(crate::tools::more(s, tk, rest).build(tk, &mut Vec::new()));
    }
    col()
        .key("toolbar")
        // An F6 region, after the tab bar.
        .role("banner")
        .w_full()
        .h(toolbar_h(s.large_icons))
        .instant_changes()
        .child(
            row()
                .key("toolbar-row")
                .window_drag()
                .w_full()
                .grow(1.0)
                .pl(2.0)
                .pr(6.0)
                .gap(8.0)
                .center_y()
                .child(lead)
                .children(group)
                .child(trail)
                .on_secondary_press(|s: &mut App, p: PointerPress, tx: &mut Tx| {
                    if s.tab().is_some_and(|t| t.doc.is_some()) {
                        crate::tools::context(s, p, tx)
                    }
                }),
        )
        .child(el().key("toolbar-rule").w_full().h(1.0).fill(c.border_muted))
}

/// The zoom's menu: the fits, then a few set zooms, the one in use checked.
fn zoom_menu(s: &mut App, _tx: &mut Tx) {
    use crate::own_menu::{At, Item, Rows};
    let Some(tab) = s.tab() else { return };
    let z = (tab.view.zoom() * 100.0).round() as u32;
    let mut rows = Rows::new()
        .item(Item::new("width", t::fit_width()).checked(tab.view.fit == Fit::Width).shortcut_of("fit-width"))
        .item(Item::new("page", t::fit_page()).checked(tab.view.fit == Fit::Page).shortcut_of("fit-page"))
        .group();
    for p in [50, 75, 100, 125, 150, 200, 400] {
        rows = rows.item(Item::new(p.to_string(), t::zoom_percent(p)).checked(tab.view.fit == Fit::None && z == p));
    }
    crate::own_menu::open(s, t::zoom(), rows.done(), At::Under("zoom".into()), |s, picked, _| match picked {
        "width" => s.fit(Fit::Width),
        "page" => s.fit(Fit::Page),
        p => {
            if let Ok(p) = p.parse::<f32>() {
                s.set_zoom(p / 100.0, None);
            }
        }
    });
}

/// The selection's menu, in groups: what's done with the text, then each a registry command
/// (its words, icon and keys from there, left out when it can't run now). Desktop has no bar over
/// the selection; this is where its actions are, from a right-click or the keyboard.
const SELECTION: [&[&str]; 4] = [&["copy", "copy-as-markdown"], &["highlight", "underline", "strike-through", "note"], &["redact", "edit-text"], &["select-all"]];

/// The page's right-click menu: a link's Open in split view, then with text selected the
/// selection's commands (`SELECTION`, Highlight's colours beside it), else Edit text where it was
/// pressed (`local`, the view point), Select all and the fits.
pub fn page_menu_at(s: &mut App, local: (f32, f32), x: f32, y: f32, _tx: &mut Tx) {
    let on_page = s.tab().and_then(|tab| {
        let l = &tab.view.layout;
        let (page, pt) = l.to_page(reader_core::Point::new(tab.view.scroll[0] + local.0, tab.view.scroll[1] + local.1));
        let sz = l.sizes.get(page)?;
        (pt.x >= 0.0 && pt.y >= 0.0 && pt.x <= sz.w && pt.y <= sz.h).then_some((page, [pt.x as f64, pt.y as f64]))
    });
    open_page_menu(s, crate::own_menu::At::Point(x, y), on_page);
}

/// The selection's menu from the keyboard (the menu key, Shift+F10): under its last line,
/// scrolled into view.
pub fn selection_menu(s: &mut App, _tx: &mut Tx) {
    if let Some((x, y)) = crate::edit::markup::reveal_selection(s) {
        open_page_menu(s, crate::own_menu::At::Point(x, y), None);
    }
}

/// `edit_at`: the page and page point pressed, where Edit text opens what's there and where
/// embedded page images are hit-tested for Copy image / Save image….
fn open_page_menu(s: &mut App, at: crate::own_menu::At, edit_at: Option<(usize, [f64; 2])>) {
    use crate::own_menu::{Item, Rows};
    if !s.tab().is_some_and(|tab| tab.doc.is_some()) {
        return;
    }
    let selected = crate::export::has_selection(s);
    // Hit-test embedded page images when right-clicking without an active text selection.
    let image_hit = if !selected {
        edit_at.and_then(|(page, pt)| crate::reading::images::hit_at(s, page, [pt[0] as f32, pt[1] as f32]))
    } else {
        None
    };
    let Some(tab) = s.tab() else { return };
    // A link to a page under the pointer: it can open in the other pane.
    let link = match (&at, &tab.view.nav.over_link) {
        (crate::own_menu::At::Point(..), Some(reader_core::LinkTarget::Page { page, top })) => Some((*page, *top)),
        _ => None,
    };
    let fit = tab.view.fit;
    let plugin_actions = if selected { crate::plugins::actions(s, crate::plugins::Hook::Selection) } else { Vec::new() };
    let mut rows = Rows::new().item_if(link.is_some(), Item::new("split", t::open_in_split_view()).icon(&ic::SPLIT));
    if selected {
        let color = s.edit.mk.color;
        for group in SELECTION {
            rows = rows.group();
            for id in group {
                let Some(c) = crate::commands::by_id(id).filter(|c| c.is_enabled(s)) else { continue };
                let icon = match *id {
                    "copy" => Some(&ic::OUTLINE_COPY),
                    "copy-as-markdown" => Some(&ic::CODE),
                    _ => c.tool.map(|(_, i)| i),
                };
                let item = Item::new(*id, c.name()).shortcut_of(id);
                rows = rows.item(match icon {
                    Some(i) => item.icon(i),
                    None => item,
                });
                // Highlight's colour, picked and applied at once, as the toolbar's ▾ does.
                if *id == "highlight" {
                    let swatches = crate::edit::markup::COLORS.iter().enumerate().map(|(i, (name, _))| crate::own_menu::Row::Item(Item::new(format!("colour-{i}"), name.text()).swatch(crate::edit::markup::color(i, true)).checked(i == color))).collect();
                    rows = rows.item(Item::new("colours", t::colour()).swatch(crate::edit::markup::color(color, true)).submenu(swatches));
                }
            }
        }
        if !plugin_actions.is_empty() {
            rows = rows.group();
            for action in &plugin_actions {
                rows = rows.item(Item::new(action.key.clone(), action.label.clone()).icon(&ic::EXTENSIONS));
            }
        }
    } else {
        if image_hit.is_some() {
            rows = rows
                .group()
                .item(Item::new("copy-image", t::image_copy()).icon(&ic::COPY))
                .item(Item::new("save-image", t::image_save()).icon(&ic::DOWNLOAD));
        }
        // Changing the page's own text, from where people look for it: on the text itself.
        let editable = edit_at.is_some() && crate::commands::by_id("edit-text").is_some_and(|c| c.is_enabled(s));
        // An image copied here goes where the page was pressed (edit/picture.rs).
        let paste = edit_at.is_some() && s.edit.pi.clip.is_some();
        let has_synctex = edit_at.is_some() && crate::synctex::has_index(tab);
        rows = rows
            .group()
            .item_if(paste, Item::new("paste-image", t::paste()).icon(&ic::PHOTO))
            .item_if(has_synctex, Item::new("synctex-inverse", t::synctex_jump_to_source()).icon(&ic::CODE))
            .item_if(editable, Item::new("edit-text-here", t::markup_edit_text()).icon(&crate::edit::text_edit::ICON).shortcut_of("edit-text"))
            .item(Item::new("take-snapshot", t::take_snapshot()).icon(&crate::tools::SNAPSHOT).shortcut_of("take-snapshot"))
            .group()
            .item(Item::new("select-all", t::select_all()).shortcut_of("select-all"))
            .group()
            .item(Item::new("width", t::fit_width()).checked(fit == Fit::Width).shortcut_of("fit-width"))
            .item(Item::new("page", t::fit_page()).checked(fit == Fit::Page).shortcut_of("fit-page"));
    }
    crate::own_menu::open(s, t::copy(), rows.done(), at, move |s, picked, tx| {
        if let Some(action) = plugin_actions.iter().find(|a| a.key.as_str() == picked) {
            crate::plugins::invoke(s, action, tx);
            return;
        }
        match picked {
            "split" => {
                if let Some((page, top)) = link {
                    crate::split::open_link(s, page, top);
                }
            }
            "copy-image" => {
                if let Some(hit) = &image_hit {
                    crate::reading::images::copy_page_image(s, hit, tx);
                }
            }
            "save-image" => {
                if let Some(hit) = &image_hit {
                    crate::reading::images::save_page_image(s, hit, tx);
                }
            }
            "paste-image" => crate::edit::picture::paste_at(s, edit_at, tx),
            "take-snapshot" => crate::snapshot::open(s),
            "width" => s.fit(Fit::Width),
            "page" => s.fit(Fit::Page),
            "synctex-inverse" => {
                if let Some((page, pt)) = edit_at {
                    crate::synctex::inverse_click(s, page, pt[0] as f32, pt[1] as f32);
                }
            }
            "edit-text-here" => {
                if let Some((page, pt)) = edit_at {
                    crate::edit::markup::edit_text_at(s, page, pt);
                }
            }
            c if c.starts_with("colour-") => {
                if let Ok(i) = c["colour-".len()..].parse::<usize>() {
                    s.edit.mk.color = i;
                    crate::edit::markup::command(s, crate::edit::markup::Tool::Highlight);
                }
            }
            id => {
                if let Some(c) = crate::commands::by_id(id) {
                    c.run(s, tx);
                }
            }
        }
    });
}

/// OpenCode's find bar, pinned at the top right of the pages: it floats over them, so opening
/// it moves nothing. A capsule, its items concentric with it (DESIGN.md: bars and pills).
pub fn find_bar(s: &App, k: &Kit) -> Option<El> {
    if !s.search_open {
        return None;
    }
    let tab = s.tab()?;
    let c = &k.c;
    let found = &tab.search;
    let count = match (found.total(), found.position(), found.done) {
        _ if found.error.is_some() => t::find_invalid().to_string(),
        (0, _, true) if !found.query.trim().is_empty() => t::find_no_matches().to_string(),
        (0, _, _) => String::new(),
        // The match stepped to, and beside it its page (the approved mockup: a hit's page beside
        // it), in reading mode as on the pages.
        (n, Some(i), done) => {
            let page = found.current.map_or(String::new(), |(p, _)| format!(" · {}", t::find_hit_page(p + 1)));
            format!("{} / {n}{}{page}", i + 1, if done { "" } else { "+" })
        }
        (n, None, done) => format!("{n}{}", if done { "" } else { "+" }),
    };
    let hits = found.total() > 0;
    let ck = capsule_kit(k.dark);
    // No matches, and scans whose words aren't read yet (the browser build): reading them, the
    // hits showing as they're found.
    let recognise = (found.done && found.error.is_none() && !hits && !found.query.trim().is_empty() && crate::ocr::has_unread_scans(s) && crate::ocr::web_prompt(s).is_none()).then(|| {
        Button::new(t::ocr_web_find()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(crate::ocr::recognize_for_search).build(ck).key("find-recognise").preserve_focus_on_press(true)
    });
    let step = |glyph: &'static Icon, help: &str, keys: String, forward: bool| {
        IconButton::new(glyph)
            .variant(IconButtonVariant::GhostMuted)
            .help(help.to_string())
            .shortcut(keys)
            .on_press(move |s: &mut App| s.next_hit(forward))
            .build(ck)
    };
    let narrow = narrow_frame(s);
    let input = text_input(&s.search_edit, k.ty.ui)
        .key("search")
        .single_line()
        .label(t::find().to_string())
        .placeholder(t::find().to_string(), c.text_faint)
        .w(176.0)
        .shrink()
        .min_w(64.0)
        // The kit's 20 pt line centred in the box, so the text shares the card's centre line
        // with the icon, the count and the buttons.
        .h(24.0)
        .py(2.0)
        .color(c.text_base)
        .caret(c.text_base, k.selection())
        .on_edit(|s: &mut App| &mut s.search_edit)
        .on_input_change(|s: &mut App, _tx: &mut Tx| {
            let q = s.search_edit.text.clone();
            crate::edit::replace::dismiss(s);
            s.start_search(q);
        });
    // The replace row's chevron first, where the build has replace.
    let chevron = crate::edit::replace::chevron(s, ck);
    // Shown once there's a hit to step to (DESIGN.md: no greyed-out buttons); till then their room
    // stays, so the bar keeps its width and its field doesn't move as the hits come and go.
    let steps = if hits {
        vec![
            step(&CHEVRON_UP, t::previous_match(), crate::keymap::label("find-previous"), false).key("find-prev").preserve_focus_on_press(true),
            step(&ic::CHEVRON_DOWN, t::next_match(), crate::keymap::label("find-next"), true).key("find-next").preserve_focus_on_press(true),
        ]
    } else {
        let side = ck.metrics.icon_button.unwrap_or_else(|| rune_kit::IconButtonMetrics::kit(ck)).get(ControlSize::Regular).size;
        vec![el().w(side), el().w(side)]
    };
    let find = row()
        .h(32.0)
        .pl(if chevron.is_some() { 4.0 } else { 10.0 })
        .pr(4.0)
        .gap(6.0)
        .center_y()
        .children(chevron)
        .child(icon(&ic::MAGNIFYING_GLASS, 14.0).color(c.icon_muted))
        .child(input)
        // A pattern that can't be searched for is said in the danger colour after its sign, in
        // the field, until it's fixed (DESIGN.md: errors).
        .child({
            let room = if narrow { 0.0 } else { count_room(tab, k) };
            if found.error.is_some() {
                row().key("find-count").shrink().min_w(room).max_w(180.0).gap(4.0).center_y().justify_end().role("alert").child(icon(&ic::CIRCLE_EXCLAMATION, 14.0).color(c.danger.fg)).child(text(count).font(k.ty.small).color(c.danger.fg).truncate().shrink().min_w(0.0))
            } else {
                row().key("find-count").shrink().min_w(room).max_w(180.0).justify_end().child(text(count).font(k.ty.small.features(TNUM)).color(c.text_faint).truncate().shrink().min_w(0.0))
            }
        })
        .children(recognise)
        .children(steps)
        .child(
            IconButton::new(&ic::XMARK_SMALL)
                .variant(IconButtonVariant::GhostMuted)
                .help(t::close())
                .on_press(crate::commands::close_search)
                .build(ck)
                .key("find-close").preserve_focus_on_press(true),
        );
    let bar = col()
        .key("find-bar")
        .role("search")
        // Closed, focus goes back to Find (it fell to the window's last control).
        .focus_return("find")
        .shrink()
        .min_w(0.0)
        // Half the find row's 32: the replace row under it makes it taller, never rounder.
        .radius(16.0)
        .fill(c.bg_base)
        .border(1.0, c.border_base)
        .hit()
        .child(find)
        .children(crate::edit::replace::rows(s, ck, hits));
    Some(row().pin(Some(INSET), Some(INSET), Some(INSET), None).justify_end().child(k.elevate(bar, &k.elevation.floating)))
}

/// The find count's room: the widest count the tab's document shows (five-digit counts, still
/// searching, on its last page), in its tabular figures, so the bar keeps its width as the count
/// grows during a search and from one query to the next (DESIGN.md: nothing jumps). Sized to its
/// text, the bar widened, and its field moved, each time the count passed 80 pt.
fn count_room(tab: &Tab, k: &Kit) -> f32 {
    let pages = tab.doc.as_ref().map_or(1, |d| d.page_count());
    let widest = format!("88888 / 88888+ · {}", t::find_hit_page("8".repeat(pages.to_string().len())));
    rune::text::measure(&widest, &[], k.ty.small.features(TNUM), None).0.ceil().clamp(80.0, 180.0)
}

/// Quiet notes over the bottom of the pages, stacked: the first lowest, each later one above it
/// (none overlaps another), `foot` points off the bottom. They take no input and don't animate;
/// `below`, pills that do (actions that failed, `error_pill`; a scan's notice), go under them all.
pub fn pills(notes: &[String], below: Vec<El>, foot: f32, k: &Kit) -> Option<El> {
    if notes.is_empty() && below.is_empty() {
        return None;
    }
    let pill = |i: usize, words: &str| lifted(note(if i == 0 { "pill".to_string() } else { format!("pill-{i}") }, words, k), k);
    Some(col().key("pill-row").pin(Some(INSET), None, Some(INSET), Some(foot)).items_center().gap(6.0).children(notes.iter().enumerate().rev().map(|(i, w)| pill(i, w))).children(below))
}

/// A note's pill: its words, small and muted, on the base, a capsule at least 24 pt high.
pub fn note(key: String, words: &str, k: &Kit) -> El {
    let c = &k.c;
    row().key(key).min_h(24.0).py(4.0).px(10.0).radius(12.0).center().shrink().min_w(0.0).fill(c.bg_base).child(text(words.to_string()).font(k.ty.small_medium).color(c.text_muted).wrap().align(rune::Align::Center).shrink().min_w(0.0))
}

/// An error about a field or an object, under it (DESIGN.md: errors): the warning circle and the
/// words in the danger colour. It stays until it's fixed or what it's about closes.
pub fn inline_error(key: &str, words: String, k: &Kit) -> El {
    let c = &k.c;
    row()
        .key(key.to_string())
        .role("alert")
        .gap(6.0)
        // Center the 14 pt icon on the first 12 pt line, even when the message wraps.
        .items_start()
        .child(icon(&ic::CIRCLE_EXCLAMATION, 14.0).color(c.danger.fg))
        .child(text(words).font(k.ty.small).color(c.danger.fg).wrap().shrink().min_w(0.0).mt(1.0))
}

/// The last edit that failed atop a sidebar panel (Pages, Outline): the error's words and sign
/// and Close; it stays until the next edit works or it's closed.
pub fn panel_error(s: &App, k: &Kit) -> Option<El> {
    let e = s.edit.error.clone()?;
    Some(
        row()
            .key("edit-error")
            .w_full()
            .pl(12.0)
            .pr(4.0)
            .py(4.0)
            .gap(4.0)
            .items_start()
            .child(inline_error("edit-error-words", e, k).grow(1.0).py(2.0))
            .child(IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).control_size(ControlSize::Small).help(t::close()).on_press(|s: &mut App| s.edit.error = None).build(k).key("edit-error-close")),
    )
}

/// An action that failed (save, print, export, replace, a page operation), for `error_pill`.
pub struct Failed {
    pub key: &'static str,
    /// What couldn't be done ("Couldn't print …").
    pub title: String,
    /// What to do, when the fix's button doesn't say it.
    pub about: Option<String>,
    /// The fix, as its button (`fix`).
    pub fix: Option<El>,
    /// A code or the engine's error, under Details.
    pub details: Option<Details>,
    pub close: fn(&mut App),
}

/// An error pill's Details: the words, whether they show, and what its button does.
pub struct Details {
    pub why: String,
    pub shown: bool,
    pub toggle: fn(&mut App),
}

/// An action that failed (DESIGN.md: errors): a pill in the status pills' place, 16 from the
/// sides, on the base surface (never filled red), the warning circle in the danger colour, what
/// happened and what to do, the fix as its button, and Close. It stays until it's closed, its fix
/// works or what it's about goes, so it has no countdown line.
pub fn error_pill(f: Failed, k: &Kit) -> El {
    let c = &k.c;
    let mut words = col().shrink().min_w(0.0).py(5.0).gap(2.0).child(text(f.title).font(k.ty.small_medium).color(c.text_base).wrap());
    if let Some(about) = f.about {
        words = words.child(text(about).font(k.ty.small).color(c.text_muted).wrap());
    }
    let mut details = None;
    if let Some(Details { why, shown, toggle }) = f.details {
        if shown {
            words = words.child(text(why).font(k.ty.small).color(c.text_faint).wrap_anywhere().key(format!("{}-why", f.key)));
        }
        details = Some(
            Button::new(if shown { t::open_hide_details() } else { t::open_details() })
                .variant(ButtonVariant::GhostMuted)
                .control_size(ControlSize::Small)
                .expanded(shown)
                .on_press(toggle)
                .build(k)
                .key(format!("{}-details", f.key)),
        );
    }
    let p = row()
        .key(f.key)
        .role("alert")
        .min_h(28.0)
        .pl(10.0)
        .pr(4.0)
        .gap(6.0)
        .radius(14.0)
        .center_y()
        .shrink()
        .min_w(0.0)
        .fill(c.bg_base)
        .child(icon(&ic::CIRCLE_EXCLAMATION, 16.0).color(c.danger.fg))
        .child(words)
        .children(f.fix)
        .children(details)
        .child(IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).help(t::close()).on_press(f.close).build(k).key(format!("{}-close", f.key)));
    row().w_full().px(16.0).justify_center().child(k.elevate(p, &k.elevation.floating))
}

/// An error pill's fix: its button.
pub fn fix(key: &str, label: &str, then: fn(&mut App, &mut Tx), k: &Kit) -> El {
    Button::new(label).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(then).build(k).key(key.to_string())
}

/// Under the find bar, 8 below it: its 32 pt row, and the replace row's when that's open.
pub fn below_find(s: &App) -> f32 {
    INSET + if crate::edit::replace::row_open(s) { 64.0 } else { 32.0 } + 8.0
}

/// A notice about the document, not an error (repaired): under the top bar, over the pages'
/// top, centred and 16 from the sides, below the find bar while that's open; neutral.
pub fn top_notice(s: &App, p: El, k: &Kit) -> El {
    #[cfg(feature = "fs")]
    let p = if p.key_ref() == Some("signed-notice") {
        if crate::signatures::shown(s) {
            return el();
        }
        // Keep the notice's own dismissal action last.
        let mut p = p;
        let view = Button::new(t::sig_panel_view())
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(crate::signatures::open)
            .build(capsule_kit(k.dark))
            .key("signed-view");
        p.children.insert(p.children.len().saturating_sub(1), view);
        p
    } else {
        p
    };
    let top = if s.search_open { below_find(s) } else { INSET };
    row().key("top-notice").pin(Some(0.0), Some(top), Some(0.0), None).px(16.0).justify_center().child(k.elevate(p, &k.elevation.floating))
}

/// The document asked to open full screen (`/PageMode /FullScreen`): a neutral notice under the
/// top bar, as the repaired one, with the presentation it asked for and Close.
pub fn fullscreen_notice(s: &App, k: &Kit) -> Option<El> {
    if !crate::present::should_show_fullscreen_notice(s) {
        return None;
    }
    let c = &k.c;
    let p = row()
        .key("fullscreen-notice")
        .min_h(28.0)
        .py(2.0)
        .pl(12.0)
        .pr(4.0)
        .gap(6.0)
        .radius(14.0)
        .center()
        .shrink()
        .min_w(0.0)
        .fill(c.bg_base)
        .child(text(t::fullscreen_notice()).font(k.ty.small_medium).color(c.text_muted).wrap().shrink().min_w(0.0))
        .child(
            Button::new(t::fullscreen_notice_action())
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(|s: &mut App, tx: &mut Tx| {
                    crate::present::dismiss_fullscreen_notice(s);
                    crate::present::enter(s, tx);
                })
                .build(k)
                .key("fullscreen-notice-action"),
        )
        .child(IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).help(t::close()).on_press(crate::present::dismiss_fullscreen_notice).build(k).key("fullscreen-notice-close"));
    Some(top_notice(s, p, k))
}

/// A document link (`/GoToR`) that couldn't be followed: its error pill, until it's closed or a
/// link opens; a file that isn't where the link says has Choose file… as its fix.
pub fn gotor_pill(s: &App, k: &Kit) -> Option<El> {
    let title = crate::nav::gotor_notice(s)?.to_string();
    let fix = crate::nav::gotor_findable(s).then(|| fix("gotor-error-find", t::gotor_sandboxed_pick(), crate::nav::find_gotor, k));
    Some(error_pill(Failed { key: "gotor-error", title, about: None, fix, details: None, close: crate::nav::dismiss_gotor_notice }, k))
}

/// A document link's next step, asked in a dialog: open a file outside this document's folder,
/// its path under the question cut in the middle; or, where files have no folders (the browser),
/// choose the file it names.
pub fn gotor_dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    use crate::nav::PendingGoToR;
    use reader_core::gotor::Outside;
    let Some(pending) = &s.pending_gotor else { return };
    let c = &k.c;
    let (key, title, body, detail, go) = match pending {
        PendingGoToR::ConfirmOutside { display_name, resolved, reason, .. } => {
            let body = match reason {
                Outside::ParentEscape => t::gotor_confirm_body_parent(display_name),
                Outside::Absolute => t::gotor_confirm_body_absolute(display_name),
                Outside::Symlink => t::gotor_confirm_body_symlink(display_name),
            };
            let path = text(resolved.display().to_string()).font(k.ty.small).color(c.text_muted).truncate_middle().grow(1.0).shrink().min_w(0.0).key("gotor-path");
            let open = Button::new(t::gotor_confirm_open()).variant(ButtonVariant::Submit).shortcut("↩").on_press(crate::nav::confirm_gotor_outside).build(k).key("gotor-open").default_button();
            ("gotor-confirm", t::gotor_confirm_title(display_name), body, path, open)
        }
        PendingGoToR::PickSandboxed { file_name, relative_hint, .. } => {
            let name = if relative_hint.is_empty() { file_name } else { relative_hint };
            let hint = text(t::gotor_sandboxed_body_hint(name)).font(k.ty.small).color(c.text_muted).wrap().grow(1.0).shrink().min_w(0.0).key("gotor-hint");
            let pick = Button::new(t::gotor_sandboxed_pick()).variant(ButtonVariant::Submit).shortcut("↩").on_press(crate::nav::pick_gotor_sandboxed).build(k).key("gotor-pick").default_button();
            ("gotor-find", t::gotor_sandboxed_title(file_name), t::gotor_sandboxed_body().to_string(), hint, pick)
        }
    };
    let actions = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .child(el().grow(1.0))
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(crate::nav::cancel_gotor).build(k).key("gotor-cancel"))
        .child(go);
    rune_kit::Dialog::new(key, title)
        .close_button(false)
        .description(body)
        .width(440.0)
        .fit()
        .open(true)
        .on_close(crate::nav::cancel_gotor)
        .child(row().w_full().px(16.0).child(detail))
        .child(actions)
        .build(k, layer);
}

/// Where a popover for something on the page goes when it is asked for beside it: there, while
/// the pages' pane has room for its `wide` points on one side of the thing or the other (Rune
/// flips it to the side with room); else under it, where Rune moves it along to stay in the
/// window. Beside a thing with room on neither side (a note's bubble on a phone) Rune narrows the
/// surface to the room there is, and a body that can't narrow, a field of a set width, ran off
/// the window's edge. `anchor` is the thing's left and right edges in the window.
pub fn beside_or_under(s: &App, anchor: [f32; 2], wide: f32, beside: Placement) -> Placement {
    if fits_beside(anchor, wide, [s.canvas_at[0], s.canvas_at[0] + s.viewport[0]]) { beside } else { Placement::BottomStart }
}

/// Rune keeps an anchored surface this far inside the window (`Anchor::DEFAULT_MARGIN`), and
/// the kit's popovers stand this far off their anchors.
const POPOVER_MARGIN: f32 = 8.0;
const POPOVER_GAP: f32 = 4.0;

/// Whether `wide` points fit on one side of `anchor` (its left and right edges) within `room`
/// (a left and a right edge), margins and the gap between them counted.
fn fits_beside(anchor: [f32; 2], wide: f32, room: [f32; 2]) -> bool {
    let need = wide + POPOVER_GAP + POPOVER_MARGIN;
    room[1] - anchor[1] >= need || anchor[0] - room[0] >= need
}

/// A pill centred in the stack and lifted, as every note.
pub fn lifted(pill: El, k: &Kit) -> El {
    row().justify_center().child(k.elevate(pill, &k.elevation.floating))
}

/// The time of a pill or toast that leaves on its own (DESIGN.md: its time left as a thin line along
/// its foot, draining linearly; hover pauses it): running until `until`, or held while the pointer is
/// on it, the line draining with it. (Replace's toast.)
pub struct Countdown {
    pub until: Option<Instant>,
    life: Duration,
    left: Duration,
    line: Tween<[f32; 2]>,
}

impl Countdown {
    pub fn new(life: Duration, now: Instant) -> Self {
        Self::run(life, life, now)
    }

    fn run(life: Duration, left: Duration, now: Instant) -> Self {
        // The line's drawn span, from the share of the time left down to nothing, linearly
        // (DESIGN.md: progress moves linearly).
        let share = left.as_secs_f32() / life.as_secs_f32();
        Countdown { until: Some(now + left), life, left, line: Tween::linear([0.0, share], [0.0, 0.0], left) }
    }

    /// The pointer on it (held) or off it (running on from what was left, a wake when it's due).
    pub fn hover(&mut self, over: bool, tx: &mut Tx) {
        let now = Instant::now();
        if over {
            if let Some(until) = self.until.take() {
                self.left = until.saturating_duration_since(now);
                let share = self.left.as_secs_f32() / self.life.as_secs_f32();
                self.line = Tween::linear([0.0, share], [0.0, share], Duration::ZERO);
            }
        } else if self.until.is_none() {
            *self = Self::run(self.life, self.left, now);
            tx.wake_after(self.left);
        }
    }

    /// The time left along the foot of a pill or toast `w` wide with `radius` corners, 2 pt in the
    /// accent, draining from its end (the start's side keeps it, mirrored right to left), as the
    /// phones' pills: drawn only, its trim moving with no layout each frame, kept inside the corners.
    pub fn line(&self, key: &str, w: f32, radius: f32, k: &Kit) -> El {
        let ends = if crate::i18n::direction() == Direction::Rtl { [w, 0.0] } else { [0.0, w] };
        let shape = Shape::new().stroke_with(vec![[ends[0], 1.0], [ends[1], 1.0]], false, 2.0, LineCap::Butt, k.c.bg_accent);
        el().key(key).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).clip_rounded(radius).child(canvas(shape).size(w, 2.0).pin(Some(0.0), None, None, Some(0.0)).live_trim(&self.line))
    }
}

/// The sidebar beside the frame: the pages (the editor's), or the outline, rune-kit's sidebar
/// with the entry the reader is in selected.
/// Whether `sidebar` shows anything: the reader asked for it and the document is open.
pub fn sidebar_open(s: &App) -> bool {
    s.sidebar && s.tab().is_some_and(|t| t.doc.is_some())
}

pub fn sidebar(s: &App, k: &Kit, dark: bool) -> Option<El> {
    if !sidebar_open(s) {
        return None;
    }
    let tab = s.tab()?;
    // Reading mode: Contents.
    if tab.reading.on {
        return crate::reading::view::contents(s, k, dark);
    }
    // An enabled plugin's panel.
    if s.edit.panel == crate::edit::Panel::Plugins && crate::plugins::has_panels(s) {
        return Some(crate::edit::sidebar(s, k, dark, Some(crate::plugins::panel(s, k))));
    }
    // Comparing: the Changes list.
    if s.edit.panel == crate::edit::Panel::Changes && crate::compare::active(s) {
        return Some(crate::edit::sidebar(s, k, dark, Some(crate::compare::panel(s, k, dark))));
    }
    // The document's layers.
    if crate::layers::shows(s) {
        return Some(crate::edit::sidebar(s, k, dark, Some(crate::layers::panel(s, k, dark))));
    }
    if !crate::edit::shows_outline(s) {
        return Some(crate::edit::sidebar(s, k, dark, None));
    }
    use crate::edit::bookmarks;
    // A generated outline under review stands in for the document's until it's used or dropped;
    // otherwise the rows listed are the folding's or the filter's (`outline::View`).
    let preview = bookmarks::preview(s);
    let rows = |s: &App| -> usize { bookmarks::preview(s).map_or_else(|| s.tab().map_or(0, |t| t.ov.shown.len()), |p| p.shown().rows.len()) };
    let mut list = Sidebar::new().label(t::outline()).virtual_rows(
        rows(s),
        |_: &App, i| format!("o{i}").into(),
        move |s: &App, i| {
            let Some(tab) = s.tab() else { return el() };
            let k = kit(dark);
            if let Some(p) = bookmarks::preview(s) {
                let f = p.shown();
                let Some(item) = f.rows.get(i) else { return el() };
                let (page, top) = (item.page, item.top);
                // A suggestion, not the outline yet: each entry ticked to keep it, named by its title.
                let keep = Checkbox::new(!f.off[i]).label(item.title.clone()).hide_label().on_toggle(move |s: &mut App| bookmarks::toggle(s, i)).build(k);
                let mut r = SidebarRow::new(item.title.clone()).depth(item.depth.min(u8::MAX as usize) as u8).avatar(keep).on_select(move |s: &mut App, _tx: &mut Tx| {
                    if let Some(p) = page {
                        crate::nav::jump(s, |s| s.go_to_page(p, top));
                    }
                });
                if let Some(p) = page {
                    r = r.detail((p + 1).to_string());
                }
                return r.build(k).key(format!("o{i}"));
            }
            let Some(r) = tab.ov.shown.get(i).map(|&r| r as usize) else { return el() };
            let item = &tab.outline[r];
            let page = item.page;
            let go = move |s: &mut App, tx: &mut Tx| crate::outline::press(s, r, tx.mods());
            let menu = move |s: &mut App, p: PointerPress, _: &mut Tx| bookmarks::row_menu(s, r, p);
            // The picked entries, else the one picked or it's folded into.
            let picked = crate::outline::picked(s, r, bookmarks::target(s).and_then(|p| tab.ov.listed_at(p)) == Some(i));
            if tab.ov.filtering() {
                return filtered_row(tab, r, picked, k, dark).on_press(go).on_secondary_press(menu).key(format!("o{i}"));
            }
            let mut row_ = SidebarRow::new(item.title.clone()).depth(item.depth.min(u8::MAX as usize) as u8).selected(picked).on_select(go);
            if tab.ov.nested {
                row_ = row_.avatar(disclosure(tab, r, k));
            }
            if let Some(p) = page {
                row_ = row_.detail((p + 1).to_string());
            }
            let renaming = s.edit.ol.renaming == Some(r);
            if renaming {
                row_ = row_.renaming(&s.edit.ol.name, |s: &mut App| &mut s.edit.ol.name, |s: &mut App, _: &mut Tx| bookmarks::rename_commit(s), |s: &mut App, _: &mut Tx| bookmarks::rename_cancel(s));
            } else {
                row_ = row_
                    // A double-click with Ctrl (⌘) or Shift held picks twice; it renames nothing.
                    .on_double_click(move |s: &mut App, tx: &mut Tx| {
                        if !tx.mods().cmd && !tx.mods().shift {
                            bookmarks::rename(s, r);
                        }
                    })
                    .reorder(&s.edit.ol.reorder, i, tab.ov.shown.len(), |s: &mut App| &mut s.edit.ol.reorder, bookmarks::drop_row);
            }
            let el = row_.build(k).key(format!("o{i}"));
            if renaming {
                el.chain_on_focus_within_change(|s: &mut App, within, _| {
                    if !within {
                        bookmarks::rename_cancel(s);
                    }
                })
            } else {
                el.on_secondary_press(menu)
            }
        },
    );
    let c = &k.c;
    let note = |words: String| text(words).font(k.ty.small).color(c.text_muted).wrap().w_full();
    if let Some(p) = preview {
        // Under review: one line, in the kit's section header type and greys (`SidebarHeader`),
        // with what it is, its count and, when both sources found something, the source to make
        // it from; a caption under it with what using it replaces; a hairline; then the entries
        // to keep, and the actions under them.
        let f = p.shown();
        let (total, kept) = (f.rows.len(), p.kept());
        let said = if kept == total { t::suggested_outline_entries(total as u64) } else { t::suggested_outline_kept(kept as u64, total as u64) };
        let count = if kept == total { total.to_string() } else { format!("{kept}/{total}") };
        let title = row()
            .key("outline-suggested")
            .gap(4.0)
            .center_y()
            .shrink()
            .min_w(0.0)
            .role("heading")
            .label(format!("{}, {said}", t::suggested_outline()))
            .child(text(t::suggested_outline()).font(k.ty.text_xsmall_medium).color(c.text_muted).truncate().shrink().a11y_hidden())
            .child(text(count.clone()).font(k.ty.text_xsmall_medium).color(c.text_faint).a11y_hidden());
        let mut head = row().key("outline-head").w_full().h(28.0).gap(8.0).center_y().child(title).child(el().grow(1.0));
        // The source beside the title where it fits there, else on a line of its own under it
        // (a long title, in German), never cutting the title short.
        let mut below = None;
        if p.found.len() > 1 {
            let used = rune::text::measure(&format!("{} {count}", t::suggested_outline()), &[], k.ty.text_xsmall_medium, None).0;
            match source_pick(p.pick, SIDEBAR_W - 16.0 - used - 12.0, k) {
                Some(pick) => head = head.child(pick),
                None => below = Some(source_segments(p.pick, k)),
            }
        }
        let mut block = col().key("outline-review-head").w_full().pt(4.0).gap(4.0).child(head).children(below);
        if !tab.outline.is_empty() {
            block = block.child(text(t::outline_replaces(tab.outline.len() as u64)).font(k.ty.text_xsmall).color(c.text_faint).truncate().w_full().key("outline-replaces"));
        }
        list = list.header(block).header(rune::hairline(c.border_muted).w_full().mt(6.0));
        let cancel = Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(bookmarks::dismiss).build(k).key("outline-cancel").w_full();
        let actions = if kept > 0 {
            col().child(Button::new(t::use_outline()).variant(ButtonVariant::Submit).shortcut("↩").on_press(bookmarks::accept).build(k).key("outline-use").w_full().default_button())
        } else {
            col().gap(6.0).child(note(t::outline_none_kept().into()).key("outline-none-kept")).child(Button::new(t::keep_all_entries()).on_press(bookmarks::keep_all).build(k).key("outline-keep-all").w_full())
        };
        list = list.footer(col().key("outline-review").w_full().gap(6.0).child(actions).child(cancel));
    } else {
        let add = IconButton::new(&ic::PLUS)
            .variant(IconButtonVariant::GhostMuted)
            .help(t::add_bookmark())
            .shortcut(crate::keymap::label("bookmark"))
            .on_press(bookmarks::add)
            .build(k)
            .key("outline-add");
        let generate = if bookmarks::generating(s) {
            busy_icon(k, ControlSize::Regular, t::generate_outline()).key("outline-generate")
        } else {
            IconButton::new(&ic::OUTLINE_LIST_CHANGELOG).variant(IconButtonVariant::GhostMuted).help(t::generate_outline()).on_press(bookmarks::generate).build(k).key("outline-generate")
        };
        let find = IconButton::new(&ic::MAGNIFYING_GLASS)
            .variant(IconButtonVariant::GhostMuted)
            .help(t::filter())
            .shortcut(crate::keymap::label("find"))
            .on_press(|s: &mut App, tx: &mut Tx| {
                if crate::outline::filtering(s) {
                    crate::outline::filter_close(s, tx)
                } else {
                    crate::outline::filter_open(s, tx)
                }
            })
            .build(k)
            .key("outline-find");
        // Its tools at the end: the switch above already says Outline.
        list = list.header(row().key("outline-tools").w_full().center_y().justify_end().child(find).child(generate).child(add));
        // A generated outline just used: said so, with Undo, until the next edit.
        if let Some(replaced) = bookmarks::applied(s) {
            let said = if replaced { t::outline_replaced() } else { t::outline_added() };
            let undo = Button::new(t::undo()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(bookmarks::undo_applied).build(k).key("outline-undo");
            list = list.header(row().key("outline-applied").w_full().gap(6.0).center_y().child(note(said.into()).grow(1.0).shrink().min_w(0.0)).child(undo));
        }
        if crate::outline::filtering(s) {
            let field = text_input(&s.edit.ol.filter, k.ty.ui)
                .key("outline-filter")
                .single_line()
                .label(t::filter_outline_label())
                .placeholder(t::filter().to_string(), c.text_faint)
                .w_full()
                .h(24.0)
                .py(2.0)
                .px(8.0)
                .radius(k.radius.md)
                .fill(c.layer_03)
                .color(c.text_base)
                .caret(c.text_base, k.selection())
                .on_edit(|s: &mut App| &mut s.edit.ol.filter)
                .on_input_change(|s: &mut App, _tx: &mut Tx| crate::outline::filter_changed(s));
            list = list.header(field);
            if tab.ov.filtering() && tab.ov.shown.is_empty() {
                list = list.header(note(t::outline_no_matches().into()).key("outline-none"));
            }
        }
        if bookmarks::generating(s) {
            list = list.header(note(t::outline_looking().into()).key("outline-busy"));
        } else if tab.outline.is_empty() {
            list = list.header(note(t::outline_empty(crate::keymap::label("bookmark"))).key("outline-empty"));
        }
    }
    // The last edit that failed (an outline that can't be made), atop the panel until the next
    // works or it's closed (DESIGN.md: errors).
    let panel = col().key("outline").w_full().grow(1.0).min_h(0.0).children(panel_error(s, k));
    Some(crate::edit::sidebar(s, k, dark, Some(panel.child(list.build(k)))))
}

/// The preview's source as segments each as wide as its own label, Headings and Contents.
fn source_segments(pick: usize, k: &Kit) -> El {
    let labels = [t::outline_source_headings(), t::outline_source_contents()];
    SegmentedControl::new(&labels, Some(pick)).width(Some(segments_w(&labels, k))).label(t::outline_source()).on_pick(|s: &mut App, i, _tx: &mut Tx| crate::edit::bookmarks::pick_source(s, i)).build(k).key("outline-source")
}

/// How wide segments are that each just hold their label: the labels in the control's type,
/// each segment's 12 of padding a side, and the groove's 2 round them.
fn segments_w(labels: &[&str], k: &Kit) -> f32 {
    let font = TextStyle { line_height: 13.0, ..k.ty.ui };
    labels.iter().map(|l| rune::text::measure(l, &[], font, None).0.ceil() + 24.0).sum::<f32>() + 4.0
}

/// The preview's source beside the header, in `room`: its segments where they fit, else a quiet
/// menu button naming the one shown; none where neither does.
fn source_pick(pick: usize, room: f32, k: &Kit) -> Option<El> {
    use crate::edit::bookmarks;
    let labels = [t::outline_source_headings(), t::outline_source_contents()];
    if segments_w(&labels, k) <= room {
        return Some(source_segments(pick, k));
    }
    let shown = labels[pick.min(1)].to_string();
    // The menu button's label, its chevron and the button's own padding.
    if rune::text::measure(&shown, &[], k.ty.ui, None).0 + 12.0 + 20.0 > room {
        return None;
    }
    let button = Button::new(shown.clone())
        .variant(ButtonVariant::GhostMuted)
        .control_size(ControlSize::Small)
        .help(t::outline_source())
        .label_with(move |font, ink| row().gap(2.0).center_y().child(text(shown).font(font).color(ink)).child(icon(&ic::CHEVRON_DOWN, 12.0).color(ink)))
        .on_press(move |s: &mut App| {
            use crate::own_menu::{Item, Rows};
            let rows = Rows::new().item(Item::new("0", labels[0]).checked(pick == 0)).item(Item::new("1", labels[1]).checked(pick == 1)).done();
            crate::own_menu::open(s, t::outline_source(), rows, crate::own_menu::At::Under("outline-source".into()), |s, id, _| bookmarks::pick_source(s, id.parse().unwrap_or(0)));
        })
        .build(k)
        .key("outline-source");
    Some(button)
}

/// An outline row's disclosure arrow (room for one on entries without children): a click folds
/// or unfolds it, Option-click everything below it too.
fn disclosure(tab: &crate::tab::Tab, r: usize, k: &Kit) -> El {
    if !tab.ov.has_children(r) {
        return el().size(16.0, 16.0);
    }
    let open = tab.ov.open[r];
    // The file tree's chevrons, at the icons' size and ink (the filled triangles drew about
    // 4 pt, and faint): pointing along the reading direction when folded.
    let glyph = if open { &ic::CHEVRON_DOWN } else { &ic::CHEVRON_RIGHT };
    row()
        .key("disclosure")
        .size(16.0, 16.0)
        .center()
        .role("button")
        .label(if open { t::collapse() } else { t::expand() })
        .expanded(open)
        .focusable(false)
        .child(icon(glyph, 16.0).color(k.c.icon_muted).mirror_in_rtl())
        .on_press(move |s: &mut App, tx: &mut Tx| crate::outline::toggle(s, r, tx.mods().alt))
}

/// A row while the outline is filtered: matches with what matched marked, their ancestors
/// dimmed for context. Pressing goes there; the filter field keeps the focus.
fn filtered_row(tab: &crate::tab::Tab, r: usize, picked: bool, k: &Kit, dark: bool) -> El {
    let c = &k.c;
    let item = &tab.outline[r];
    let hit = tab.ov.hit[r] == 2;
    let mut title = text(item.title.clone()).key("label").font(k.ty.ui).color(if hit { c.text_base } else { c.text_faint }).truncate().grow(1.0).shrink().a11y_hidden();
    if let Some((a, b)) = tab.ov.matched(&tab.outline, r) {
        let mut span = rune::Span::new(a, b);
        span.bg = Some(rune_theme_opencode::scale("amber", dark, 9).alpha(0.40));
        span.bg_pad = 1.0;
        title = title.spans(vec![span]);
    }
    let mut e = row()
        .label(item.title.clone())
        .description(if hit { t::outline_row_matches() } else { "" }.to_string())
        .w_full()
        .h(28.0)
        .pl(8.0 + item.depth.min(16) as f32 * 16.0)
        .pr(8.0)
        .gap(6.0)
        .center_y()
        .radius(k.radius.md)
        .preserve_focus_on_press(true)
        .child(title);
    if let Some(p) = item.page {
        e = e.child(text((p + 1).to_string()).key("detail").font(k.ty.small).color(c.text_faint).a11y_hidden());
    }
    if picked {
        e = e.fill(c.pressed);
    }
    k.interactive(e)
}

/// The frame: the raised panel the toolbar and pages sit in, ringed in the accent while a PDF
/// is dragged over the window.
pub fn frame(s: &App, k: &Kit, sidebar: bool, notes: bool, content: El) -> El {
    let c = &k.c;
    // Its contents clip to its rounded corners, as OpenCode's `overflow: hidden` does: a
    // rectangular clip let the pages' square canvas paint over the corners and the ring around
    // them. On a box of its own, since `clip_rounded` on the frame would clip its shadows too.
    let inside = col()
        .key("frame-clip")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .clip_rounded(FRAME_RADIUS)
        // With no tab, or one that couldn't open (or is locked), there's nothing for the toolbar
        // to say.
        .children(s.tab().is_some_and(|t| t.error.is_none()).then(|| toolbar(s, k)))
        .children(crate::edit::crop::row_el(s, k))
        .children(crate::scan::row_el(s, k))
        // The pages: F6's `main` region, which the keyboard can land on (a click doesn't focus
        // it), the page's keys working with it focused (keymap.rs). Its ring is the frame's, over
        // the pages (an element's own ring is under its children, which the pages cover), and
        // only for the keyboard's focus, as `:focus-visible`: a click on Open… focuses the
        // button, and as the PDF opens Rune's focus rescue hands focus from it to the pages,
        // which keep the keys but show no ring. Taken as focus arrives, so the arrows and Page
        // Down that scroll the pages don't light it.
        .child(
            col()
                .key("document")
                .role("main")
                .label(s.tab().map_or_else(|| t::open_a_pdf().to_string(), |t| t.title.clone()))
                .focusable(true)
                .keyboard_focus_only()
                .no_focus_ring()
                .on_focus_change(|s: &mut App, on: bool, tx: &mut Tx| s.document_focused = on && tx.focus_visible())
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(content),
        );
    let f = col()
        .key("frame")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .ml(if sidebar { 0.0 } else { INSET })
        .mr(if notes { 0.0 } else { INSET })
        .radius(FRAME_RADIUS)
        .fill(c.bg_base)
        .child(inside)
        // Over the contents, which would paint over a border of the frame's own.
        .children((s.drop_hover || s.document_focused).then(|| el().key("drop-ring").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(FRAME_RADIUS).border(2.0, c.border_focus)));
    k.elevate(f, &k.elevation.raised)
}

/// The window's body under the band: the outline (when open) beside the frame. Everything in
/// it changes at once (Deadbolt's rule): a sidebar that slid open would resize the pages, and
/// lay them out again, on every frame of the slide.
pub fn body(s: &App, k: &Kit, dark: bool, window: (f32, f32), body_y: f32, content: El) -> El {
    let side = sidebar(s, k, dark);
    let shown = side.is_some();
    // Notes on the right (`edit::notes`), as the pages and outline are on the left.
    let notes = crate::edit::notes::sidebar(s, k);
    let width = if notes.is_some() { SIDEBAR_W } else { 0.0 };
    #[cfg(feature = "fs")]
    let (notes, width) = if let Some(panel) = crate::signatures::panel(s, k) {
        // A narrow frame cannot give up another column and still fit its toolbar.
        let available = viewport_in(window, shown, false, s.large_icons)[0];
        let w = 356.0_f32.min((window.0 - INSET * 2.0).max(0.0));
        if available - w < 460.0 {
            let sheet = col().pin(None, Some(INSET), Some(INSET), Some(INSET)).w(w).fill(k.c.layer_01).radius(FRAME_RADIUS).child(panel);
            (Some(k.elevate(sheet, &k.elevation.overlay)), 0.0)
        } else {
            (Some(panel.w(w)), w)
        }
    } else {
        (notes, width)
    };
    let right = width > 0.0;
    let resize = resize(s, window, shown, width);
    let edges = crate::viewer::edge_bars(s, window, body_y, right);
    let body = row().key("body").w_full().grow(1.0).min_h(0.0).pt(INSET).pb(INSET).instant_changes().children(side).child(frame(s, k, shown, right, content)).children(notes).children(edges).children(resize);
    // Under Settings: Tab doesn't walk into the toolbar and pages it covers.
    if s.settings.open { body.inert() } else { body }
}

/// Why a document couldn't be opened, as a person reads it: worked out once, when it failed
/// (`Failure::of`). The engine's error itself is behind Details, and in the log (boot.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Missing,
    Denied,
    Folder,
    Empty,
    NotPdf,
    Damaged,
    Truncated,
    Unreadable,
}

impl Failure {
    /// From a look at the file and the engine's error (`code: message`, `io` when reading it
    /// failed): gone, not this user's to read, a folder, empty, no PDF header in its first 1024
    /// bytes (where the format allows it), cut short before any of its pages (the engine's
    /// `truncated`), else damaged past what the engine repairs.
    pub fn of(path: &std::path::Path, error: &str) -> Failure {
        match crate::files::probe(path) {
            crate::files::Probe::Missing => Failure::Missing,
            crate::files::Probe::Denied => Failure::Denied,
            crate::files::Probe::Folder => Failure::Folder,
            crate::files::Probe::Empty => Failure::Empty,
            crate::files::Probe::NotPdf => Failure::NotPdf,
            crate::files::Probe::Unreadable => Failure::Unreadable,
            crate::files::Probe::Pdf if error.starts_with("io:") => Failure::Unreadable,
            crate::files::Probe::Pdf if error.starts_with("truncated:") => Failure::Truncated,
            crate::files::Probe::Pdf => Failure::Damaged,
        }
    }

    fn words(self) -> &'static str {
        match self {
            Failure::Missing => t::open_missing(),
            Failure::Denied => t::open_denied(),
            Failure::Folder => t::open_folder(),
            Failure::Empty => t::open_empty(),
            Failure::NotPdf => t::open_not_pdf(),
            Failure::Damaged => t::open_damaged(),
            Failure::Truncated => t::open_truncated(),
            Failure::Unreadable => t::open_unreadable(),
        }
    }
}

/// A document that couldn't be opened, where the pages would be: its name, why in words, and the
/// engine's error under Details.
pub fn failed(tab: &crate::tab::Tab, error: &str, k: &Kit) -> El {
    let c = &k.c;
    let id = tab.id;
    let why = tab.failure.unwrap_or(Failure::Unreadable).words();
    let details = Button::new(if tab.details { t::open_hide_details() } else { t::open_details() })
        .variant(ButtonVariant::GhostMuted)
        .expanded(tab.details)
        .on_press(move |s: &mut App| {
            if let Some(t) = s.tabs.iter_mut().find(|t| t.id == id) {
                t.details = !t.details;
            }
        })
        .build(k)
        .key("failed-details");
    col()
        .key("failed")
        .w_full()
        .h_full()
        .center()
        .px(24.0)
        .gap(6.0)
        .child(text(t::cant_open(&tab.title)).font(TITLE).color(c.text_base).wrap().align(rune::Align::Center).max_w(520.0))
        .child(text(why).font(k.ty.ui).color(c.text_muted).wrap().align(rune::Align::Center).max_w(420.0))
        .child(el().h(6.0))
        .child(details)
        .children(tab.details.then(|| text(error.to_string()).font(k.ty.small).color(c.text_faint).wrap_anywhere().align(rune::Align::Center).max_w(520.0).key("failed-why")))
}

/// The caption buttons' symbols (Windows, frameless Linux): whichever of white and black reads
/// better over the band, as OpenCode judges it.
pub fn caption(k: &Kit) -> Color {
    if k.c.bg_deep.luminance() < 0.179 { Color::WHITE } else { Color::BLACK }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A popover asked for beside something on the page stays beside it while one side of it has
    /// the room, and goes under it when neither has: a note's bubble on a phone, which ran off the
    /// window's right edge with its field and its Done button cut.
    #[test]
    fn a_popover_goes_under_what_has_no_room_beside_it() {
        // A 280-point bubble for a 20-point marker in a 1280-point pane: room on the right.
        assert!(fits_beside([420.0, 440.0], 280.0, [0.0, 1280.0]));
        // By the pane's right edge: room on the left, where Rune flips it.
        assert!(fits_beside([1240.0, 1260.0], 280.0, [0.0, 1280.0]));
        // The marker of the user's screenshot, in a 412-point phone: room on neither side.
        assert!(!fits_beside([188.0, 208.0], 280.0, [0.0, 412.0]));
        // Just enough is enough: the bubble, the gap to its anchor, the margin Rune keeps.
        assert!(fits_beside([100.0, 120.0], 280.0, [0.0, 412.0]));
        assert!(!fits_beside([100.0, 121.0], 280.0, [0.0, 412.0]));
    }

    fn three_page_pdf() -> Vec<u8> {
        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offsets = vec![0usize];
        let mut push_obj = |body: &[u8]| {
            offsets.push(pdf.len());
            pdf.extend_from_slice(body);
        };
        push_obj(b"1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n");
        push_obj(b"2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >> endobj\n");
        push_obj(b"3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] >> endobj\n");
        push_obj(b"4 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] >> endobj\n");
        push_obj(b"5 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] >> endobj\n");
        let xref = pdf.len();
        pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len()).as_bytes());
        for off in &offsets[1..] {
            pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(format!("trailer << /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len()).as_bytes());
        pdf
    }

    fn test_app_with_outline() -> App {
        let doc = reader_core::Document::from_bytes(three_page_pdf(), None).expect("open 3-page pdf");
        let sizes = std::sync::Arc::new(doc.page_sizes_quick(&[]).0);
        let mut app = crate::app::init();
        app.viewport = [960.0, 760.0];
        app.canvas = [1200.0, 800.0];
        app.scale = 1.0;
        app.sidebar = true;
        app.edit.panel = crate::edit::Panel::Outline;
        let mut tab = crate::tab::Tab::new(1, std::path::PathBuf::from("test.pdf"));
        tab.doc = Some(doc);
        tab.outline = vec![
            crate::tab::OutlineRow { depth: 0, title: "Intro".into(), page: Some(0), top: None, open: true, action: None },
            crate::tab::OutlineRow { depth: 0, title: "Chapter 2".into(), page: Some(1), top: None, open: true, action: None },
            crate::tab::OutlineRow { depth: 0, title: "Chapter 3".into(), page: Some(2), top: None, open: true, action: None },
        ];
        tab.ov.rebuild(&tab.outline, false);
        tab.view.layout = crate::layout::Layout::new(sizes, 1.0, app.viewport, app.scale);
        tab.view.placed = true;
        tab.view.viewport = app.viewport;
        tab.view.vis = crate::tiles::vis_key(&tab.view, app.viewport, app.scale);
        app.tabs = vec![tab];
        app.active = 0;
        app
    }

    fn click(rt: &mut rune::Runtime<App>, x: f32, y: f32) {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    fn press_key(rt: &mut rune::Runtime<App>, key: rune::Key) {
        rt.key(rune::KeyEvent { key, mods: rune::Mods::default() });
        rt.frame(1.0 / 60.0);
    }

    #[test]
    fn toolbar_undo_and_redo_buttons_reverse_and_reapply_edits() {
        use crate::edit::{apply, can_redo, can_undo};
        use reader_ops::edit::Op;

        fn view(s: &App, _: &mut rune::Cx<App>) -> El {
            col()
                .w_full()
                .h_full()
                .child(toolbar(s, kit(false)).w(s.canvas[0]))
        }
        fn press(rt: &mut rune::Runtime<App>, key: &str) {
            let (x, y) = rt.find(key).expect("history button");
            click(rt, x, y);
        }
        fn widths(s: &App) -> [f32; 2] {
            let sizes = &s.tab().unwrap().view.layout.sizes;
            [sizes[0].w, sizes[1].w]
        }

        let mut rt = rune::Runtime::new(
            test_app_with_outline(),
            view,
            (1200.0, 800.0),
            rune::Env::new(false, 1.0),
        );
        rt.frame(0.0);
        // Nothing to take back or do again: neither shows (no greyed-out buttons).
        assert!(rt.find("undo").is_none() && rt.find("redo").is_none());

        // Rotate different pages so the visible page sizes identify each step.
        for page in [0, 1] {
            rt.update(|s, _| {
                let op = Op::Rotate {
                    pages: vec![page],
                    degrees: 90,
                    absolute: false,
                };
                apply(s, op).expect("rotate page");
            });
        }
        rt.frame(1.0 / 60.0);
        assert_eq!(widths(&rt.state), [800.0, 800.0]);
        assert!(can_undo(&rt.state) && !can_redo(&rt.state));
        assert!(rt.find("undo").is_some() && rt.find("redo").is_none());
        press(&mut rt, "undo");
        assert_eq!(widths(&rt.state), [800.0, 600.0]);
        assert!(can_undo(&rt.state) && can_redo(&rt.state));
        let redo_at = rt.find("redo").expect("redo");
        press(&mut rt, "undo");
        assert_eq!(widths(&rt.state), [600.0, 600.0]);
        assert!(!can_undo(&rt.state) && can_redo(&rt.state));
        // Undo gone, its place kept: Redo hasn't moved under the pointer.
        assert!(rt.find("undo").is_none() && rt.find("undo-room").is_some());
        assert_eq!(rt.find("redo"), Some(redo_at));
        press(&mut rt, "redo");
        assert_eq!(widths(&rt.state), [800.0, 600.0]);
        assert!(can_undo(&rt.state) && can_redo(&rt.state));
        press(&mut rt, "redo");
        assert_eq!(widths(&rt.state), [800.0, 800.0]);
        assert!(can_undo(&rt.state) && !can_redo(&rt.state));

        rt.update(|s, _| s.tab_mut().unwrap().reading.on = true);
        rt.frame(1.0 / 60.0);
        assert!(rt.find("undo").is_none() && rt.find("redo").is_none());
        rt.update(|s, _| s.tab_mut().unwrap().reading.on = false);
        rt.frame(1.0 / 60.0);
        assert!(rt.find("undo").is_some() && rt.find("redo").is_none());
        press(&mut rt, "text-box-arrow");
        assert_eq!(rt.state.own_menu.take().unwrap().item_ids(), ["fonts", "sizes", "colours"]);
        rt.update(|s, _| s.canvas = [380.0, 800.0]);
        rt.frame(1.0 / 60.0);
        assert!(narrow_frame(&rt.state));
        assert!(rt.find("undo").is_some());
    }

    #[test]
    fn toolbar_large_icons_toggles_from_context_menu_and_scales_toolbar() {
        crate::config::with_test("", || {
            fn view(s: &App, cx: &mut rune::Cx<App>) -> El {
                let k = kit(false);
                let mut layer = Vec::new();
                let under = match s.own_menu.as_ref().map(|o| o.at.clone()) {
                    Some(crate::own_menu::At::Under(key)) => cx.window_layout_with(key.as_str(), |r| r),
                    _ => None,
                };
                crate::own_menu::layer(s, k, under, Some(s.canvas[0]), &mut layer);
                let base = col()
                    .w_full()
                    .h_full()
                    .child(toolbar(s, k).w(s.canvas[0]))
                    .children(crate::tools::grid_el(s, k));
                rune_kit::root(base, layer)
            }
            let rect = |rt: &rune::Runtime<App>, key: &str| rt.presented(key).expect(key).0;

            let mut rt = rune::Runtime::new(test_app_with_outline(), view, (1200.0, 800.0), rune::Env::new(false, 1.0));
            rt.frame(0.0);
            assert!(!rt.state.large_icons);
            assert_eq!(rect(&rt, "toolbar")[3], TOOLBAR_H);
            let default_btn = rect(&rt, "sidebar");
            assert_eq!((default_btn[2], default_btn[3]), (28.0, 28.0));

            // Right-click empty space in the toolbar: Large icons sits beside Customize toolbar… and Show tool labels.
            let row_r = rect(&rt, "toolbar-row");
            let (rx, ry) = (row_r[0] + row_r[2] * 0.5, row_r[1] + row_r[3] * 0.5);
            rt.secondary_down(rx, ry);
            rt.secondary_up(rx, ry);
            rt.frame(1.0 / 60.0);
            assert_eq!(rt.state.own_menu.as_ref().expect("toolbar menu").item_ids(), ["customize", "labels", "large-icons"]);

            // Pick Large icons: scales toolbar height, icons (2× glyph size), buttons and active toggles, and persists.
            let (mx, my) = rt.find("own-menu-large-icons").expect("large-icons menu item");
            click(&mut rt, mx, my);
            assert!(rt.state.large_icons);
            assert_eq!(crate::config::switch("toolbar.large-icons"), Some(true));
            assert!(crate::config::problems().is_empty());
            assert_eq!(rect(&rt, "toolbar")[3], TOOLBAR_H_LARGE);
            let large_btn = rect(&rt, "sidebar");
            assert_eq!((large_btn[2], large_btn[3]), (TOOLBAR_BTN_LARGE, TOOLBAR_BTN_LARGE));
            assert_eq!(toolbar_kit(false, true).metrics.icon_button.unwrap().large.icon, TOOLBAR_ICON_LARGE);
            assert_eq!(toolbar_on_kit(false, true).metrics.icon_button.unwrap().large.icon, TOOLBAR_ICON_LARGE);
            assert_eq!(viewport_in((1200.0, 800.0), false, false, false)[1] - viewport_in((1200.0, 800.0), false, false, true)[1], TOOLBAR_H_LARGE - TOOLBAR_H);

            // An active tool keeps the large button height too.
            rt.update(|s, _| crate::edit::markup::set_tool(s, crate::edit::markup::Tool::Highlight));
            rt.frame(1.0 / 60.0);
            assert_eq!(rect(&rt, "tool-highlight")[3], TOOLBAR_BTN_LARGE);

            // Reloading config picks up toolbar.large-icons = true on a fresh App.
            let mut reloaded = test_app_with_outline();
            crate::tools::load(&mut reloaded);
            assert!(reloaded.large_icons);

            // Customize toolbar… also offers Large icons and toggling off clears the setting back to default.
            rt.update(|s, _| crate::tools::customize(s));
            rt.frame(1.0 / 60.0);
            let (cx, cy) = rt.find("tools-large-icons").expect("customizer large-icons checkbox");
            click(&mut rt, cx, cy);
            assert!(!rt.state.large_icons);
            assert_eq!(crate::config::switch("toolbar.large-icons"), None);
            assert_eq!(rect(&rt, "toolbar")[3], TOOLBAR_H);
            let restored = rect(&rt, "sidebar");
            assert_eq!((restored[2], restored[3]), (28.0, 28.0));
        });
    }

    /// The toolbar page field and inline bookmark rename must close when focus leaves them,
    /// without committing or creating a page selection; the page field also closes on Escape,
    /// Enter (after jumping), outline navigation, and scrolling to another page.
    #[test]
    fn inline_fields_close_on_blur_escape_and_navigation() {
        fn view(s: &App, _: &mut rune::Cx<App>) -> El {
            let k = kit(false);
            col()
                .w_full()
                .h_full()
                .on_key_preview(crate::keymap::dispatch)
                .child(toolbar(s, k))
                .child(
                    row()
                        .w_full()
                        .grow(1.0)
                        .children(sidebar(s, k, false))
                        .child(el().key("empty-canvas").grow(1.0).h_full()),
                )
        }

        let mut rt = rune::Runtime::new(test_app_with_outline(), view, (1200.0, 800.0), rune::Env::new(false, 1.0));
        rt.on_key = Some(crate::keymap::after);
        rt.frame(0.0);

        // 1. Click "page" button -> opens goto field; clicking away blurs & closes without committing.
        let (px, py) = rt.find("page").expect("page button");
        click(&mut rt, px, py);
        assert!(rt.state.goto_open);
        assert!(rt.find("goto").is_some());
        rt.state.goto_edit = rune::TextEdit::new("3");
        let (cx, cy) = rt.find("empty-canvas").expect("canvas");
        click(&mut rt, cx, cy);
        assert!(!rt.state.goto_open, "clicking away must close the page field");
        assert!(rt.find("page").is_some(), "page indicator must return");
        assert_eq!(rt.state.tab().unwrap().view.vis.current, 0, "blur must not commit");
        assert!(rt.state.tab().unwrap().edit.selected.is_empty(), "blur must not create a page selection");

        // 2. Escape closes without committing.
        let (px, py) = rt.find("page").expect("page button");
        click(&mut rt, px, py);
        assert!(rt.state.goto_open);
        rt.state.goto_edit = rune::TextEdit::new("3");
        press_key(&mut rt, rune::Key::Escape);
        assert!(!rt.state.goto_open, "Escape must close the page field");
        assert_eq!(rt.state.tab().unwrap().view.vis.current, 0);
        assert!(rt.state.tab().unwrap().edit.selected.is_empty());

        // 3. Enter commits the typed page and closes.
        let (px, py) = rt.find("page").expect("page button");
        click(&mut rt, px, py);
        assert!(rt.state.goto_open);
        rt.state.goto_edit = rune::TextEdit::new("3");
        press_key(&mut rt, rune::Key::Enter);
        assert!(!rt.state.goto_open, "Enter must close the page field");
        assert_eq!(rt.state.tab().unwrap().view.vis.current, 2, "Enter must jump to page 3");
        assert!(rt.state.tab().unwrap().edit.selected.is_empty());

        // 4. Clicking an outline row closes the page field and jumps without creating a page selection.
        let (px, py) = rt.find("page").expect("page button");
        click(&mut rt, px, py);
        assert!(rt.state.goto_open);
        let (ox, oy) = rt.find("o1").expect("outline row for page 2");
        click(&mut rt, ox, oy);
        assert!(!rt.state.goto_open, "picking an outline entry must close the page field");
        assert_eq!(rt.state.tab().unwrap().view.vis.current, 1);
        assert!(rt.state.tab().unwrap().edit.selected.is_empty(), "outline pick must not select pages");

        // 5. Scrolling to another page while the page field is open closes it.
        let (px, py) = rt.find("page").expect("page button");
        click(&mut rt, px, py);
        assert!(rt.state.goto_open);
        rt.state.pan(0.0, 900.0);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.goto_open, "scrolling to another page must close the page field");
        assert_eq!(rt.state.tab().unwrap().view.vis.current, 2);

        // 6. Bookmark rename closes on blur without modifying the outline.
        let (o0x, o0y) = rt.find("o0").expect("first outline row");
        click(&mut rt, o0x, o0y);
        click(&mut rt, o0x, o0y);
        assert_eq!(rt.state.edit.ol.renaming, Some(0), "double-click must open bookmark rename");
        assert!(rt.find("rename").is_some(), "rename input must mount");
        let (cx, cy) = rt.find("empty-canvas").expect("canvas");
        click(&mut rt, cx, cy);
        assert_eq!(rt.state.edit.ol.renaming, None, "clicking away must close bookmark rename");
    }

    /// #448: outline entries picked together as file managers pick them, through the real rows:
    /// Ctrl (⌘) toggles one without going to it, Shift picks the run of rows listed (never one
    /// folded into a closed entry), Esc goes back to one, a right-click keeps the rows picked and
    /// offers to delete them all, Delete takes a parent picked with its child in one undoable
    /// edit, a drag moves every row picked, and another tab has picks of its own.
    #[test]
    fn outline_entries_picked_together_as_file_managers_pick() {
        use reader_ops::edit::outline::{Entry, Target, View as Dest};
        use rune::{Mods, PhysicalInput};
        fn view(s: &App, _: &mut rune::Cx<App>) -> El {
            let k = kit(false);
            row().w_full().h_full().on_key_preview(crate::keymap::dispatch).children(sidebar(s, k, false)).child(el().key("empty-canvas").grow(1.0).h_full())
        }
        let entry = |title: &str, page: usize, children: Vec<Entry>| Entry { title: title.into(), target: Target::Page(Dest { page, left: None, top: None, zoom: None }), open: true, children, ..Default::default() };
        let mut app = test_app_with_outline();
        // Rows 0 Intro, 1 Part, 2 and 3 its A and B, 4 End.
        let items = vec![entry("Intro", 0, vec![]), entry("Part", 1, vec![entry("A", 1, vec![]), entry("B", 2, vec![])]), entry("End", 2, vec![])];
        assert!(crate::edit::apply(&mut app, reader_ops::edit::Op::SetOutline { items }).is_some());
        let mut rt = rune::Runtime::new(app, view, (1200.0, 800.0), rune::Env::new(false, 1.0));
        rt.on_key = Some(crate::keymap::after);
        rt.frame(0.0);
        let titles = |rt: &rune::Runtime<App>| rt.state.tab().unwrap().outline.iter().map(|r| format!("{}{}", " ".repeat(r.depth), r.title)).collect::<Vec<_>>();
        let picks = |rt: &rune::Runtime<App>| crate::outline::picks(&rt.state).iter().copied().collect::<Vec<_>>();
        let page = |rt: &rune::Runtime<App>| rt.state.tab().unwrap().view.vis.current;
        let primary = if cfg!(target_os = "macos") { Mods { cmd: true, ..Mods::default() } } else { Mods { cmd: true, ctrl: true, ..Mods::default() } };
        let shift = Mods { shift: true, ..Mods::default() };
        let press = |rt: &mut rune::Runtime<App>, listed: usize, mods: Mods| {
            rt.physical_with_fallback(PhysicalInput::Modifiers(mods), None);
            let (x, y) = rt.find(&format!("o{listed}")).expect("outline row");
            click(rt, x, y);
            rt.physical_with_fallback(PhysicalInput::Modifiers(Mods::default()), None);
        };
        let right = |rt: &mut rune::Runtime<App>, listed: usize| {
            let (x, y) = rt.find(&format!("o{listed}")).expect("outline row");
            rt.secondary_down(x, y);
            rt.secondary_up(x, y);
            rt.frame(1.0 / 60.0);
            let ids = rt.state.own_menu.as_ref().map(|m| m.item_ids().into_iter().map(String::from).collect::<Vec<_>>()).unwrap_or_default();
            rt.state.own_menu = None;
            ids
        };
        let fold = |rt: &mut rune::Runtime<App>, r: usize, open: bool| {
            rt.update(|s, _| crate::outline::set(s, r, open, false));
            rt.frame(1.0 / 60.0);
        };

        // A plain click goes; Ctrl adds the next row without going, and takes one away.
        press(&mut rt, 0, Mods::default());
        assert_eq!((page(&rt), picks(&rt)), (0, Vec::<usize>::new()));
        press(&mut rt, 1, primary);
        assert_eq!((page(&rt), picks(&rt)), (0, vec![0, 1]), "Ctrl adds Part to Intro and stays on the page");
        press(&mut rt, 0, primary);
        assert_eq!(picks(&rt), vec![1], "Ctrl again takes Intro away, Part stays");
        // Shift: the run from the row last pressed (Intro), then only the rows listed.
        press(&mut rt, 4, shift);
        assert_eq!(picks(&rt), vec![0, 1, 2, 3, 4]);
        fold(&mut rt, 1, false);
        assert_eq!(picks(&rt), vec![0, 1, 4], "rows folded away are picked no more");
        press(&mut rt, 1, shift);
        assert_eq!(picks(&rt), vec![0, 1], "Shift replaces the run from the same anchor");
        press(&mut rt, 2, shift);
        assert_eq!(picks(&rt), vec![0, 1, 4], "a run over a closed entry leaves out what's folded in it");
        assert_eq!(page(&rt), 0, "picking never moved the view");
        // Esc: back to the one highlighted, the row pressed last.
        press_key(&mut rt, rune::Key::Escape);
        assert_eq!((picks(&rt), crate::edit::bookmarks::target(&rt.state)), (Vec::<usize>::new(), Some(4)));

        // A right-click on a picked row keeps them all and offers to delete them; on another row
        // it picks that one alone, without going to it.
        press(&mut rt, 0, primary);
        assert_eq!(picks(&rt), vec![0, 4]);
        assert_eq!(right(&mut rt, 0), ["delete"]);
        assert_eq!(picks(&rt), vec![0, 4], "a right-click on a picked row keeps the rows picked");
        assert_eq!(right(&mut rt, 1), ["rename", "retarget", "delete"]);
        assert_eq!((picks(&rt), crate::edit::bookmarks::target(&rt.state), page(&rt)), (Vec::<usize>::new(), Some(1), 0));

        // Another tab: picks of its own, none of this one's.
        press(&mut rt, 0, primary);
        assert_eq!(picks(&rt), vec![0, 1]);
        let mut other = test_app_with_outline().tabs.remove(0);
        other.id = 2;
        rt.state.tabs.push(other);
        rt.state.active = 1;
        rt.frame(1.0 / 60.0);
        assert_eq!(picks(&rt), Vec::<usize>::new(), "another tab's rows are other entries");
        rt.state.tabs.pop();
        rt.state.active = 0;
        rt.frame(1.0 / 60.0);
        assert_eq!(picks(&rt), vec![0, 1]);

        // Delete: Part picked with its child A, and End, as one edit; one undo brings all back.
        fold(&mut rt, 1, true);
        let all = titles(&rt);
        press(&mut rt, 1, Mods::default());
        press(&mut rt, 2, primary);
        press(&mut rt, 4, primary);
        assert_eq!(picks(&rt), vec![1, 2, 4]);
        press_key(&mut rt, rune::Key::Delete);
        assert_eq!(titles(&rt), ["Intro"]);
        rt.update(|s, _| crate::edit::undo(s));
        rt.frame(1.0 / 60.0);
        assert_eq!(titles(&rt), all, "one undo brings every row back");
        assert_eq!(picks(&rt), Vec::<usize>::new(), "after the undo the rows are other entries");

        // A drag of one row picked moves them all; a child picked with its parent goes inside it.
        press(&mut rt, 1, Mods::default());
        press(&mut rt, 2, primary);
        assert_eq!(picks(&rt), vec![1, 2]);
        rt.update(|s, _| crate::edit::bookmarks::drop_row(s, 2, 0));
        rt.frame(1.0 / 60.0);
        assert_eq!(titles(&rt), ["Part", " A", " B", "Intro", "End"]);
        assert_eq!(picks(&rt), vec![0, 1], "still picked where they landed");
        // Into a row being moved: refused, nothing changes.
        rt.update(|s, _| crate::edit::bookmarks::drop_row(s, 0, 1));
        assert_eq!(titles(&rt), ["Part", " A", " B", "Intro", "End"]);
        // Rows apart land together after the row dropped on, in their order.
        press(&mut rt, 0, Mods::default());
        press(&mut rt, 3, primary);
        assert_eq!(picks(&rt), vec![0, 3]);
        rt.update(|s, _| crate::edit::bookmarks::drop_row(s, 0, 4));
        rt.frame(1.0 / 60.0);
        assert_eq!(titles(&rt), ["End", "Part", " A", " B", "Intro"]);
        assert_eq!(picks(&rt), vec![1, 4]);
        rt.update(|s, _| crate::edit::undo(s));
        rt.update(|s, _| crate::edit::undo(s));
        rt.frame(1.0 / 60.0);
        assert_eq!(titles(&rt), all);
        // The keyboard: ↓ goes to the next row; ⇧↓ and ⇧↑ grow and shrink the run without going.
        press(&mut rt, 0, Mods::default());
        let key = |rt: &mut rune::Runtime<App>, k: rune::Key, mods: Mods| {
            rt.physical_with_fallback(PhysicalInput::Modifiers(mods), None);
            rt.key(rune::KeyEvent { key: k, mods });
            rt.frame(1.0 / 60.0);
            rt.physical_with_fallback(PhysicalInput::Modifiers(Mods::default()), None);
        };
        key(&mut rt, rune::Key::Down, Mods::default());
        assert_eq!((picks(&rt), page(&rt)), (Vec::<usize>::new(), 1));
        key(&mut rt, rune::Key::Down, shift);
        key(&mut rt, rune::Key::Down, shift);
        assert_eq!((picks(&rt), page(&rt)), (vec![1, 2, 3], 1));
        key(&mut rt, rune::Key::Up, shift);
        assert_eq!((picks(&rt), page(&rt)), (vec![1, 2], 1));
        key(&mut rt, rune::Key::Down, Mods::default());
        assert_eq!((picks(&rt), crate::edit::bookmarks::target(&rt.state)), (Vec::<usize>::new(), Some(3)), "↓ goes on from the run's end, one row again");
        // The entry highlighted folded into a closed one: Ctrl adds to the closed one, as listed.
        press(&mut rt, 2, Mods::default());
        fold(&mut rt, 1, false);
        press(&mut rt, 2, primary);
        assert_eq!(picks(&rt), vec![1, 4], "the closed entry shown highlighted, never A inside it");
        // A Shift run from an anchor folded away starts at the closed entry it's in.
        fold(&mut rt, 1, true);
        press(&mut rt, 2, Mods::default());
        fold(&mut rt, 1, false);
        press(&mut rt, 2, shift);
        assert_eq!(picks(&rt), vec![1, 4]);
        // Once the highlight follows the page, a run starts from there.
        press_key(&mut rt, rune::Key::Escape);
        rt.update(|s, _| s.go_to_page(0, None));
        rt.frame(1.0 / 60.0);
        press(&mut rt, 2, shift);
        assert_eq!(picks(&rt), vec![0, 1, 4], "from Intro, the page's entry, not A clicked before");
    }

    /// #476: a clicked outline entry used to stay highlighted wherever the reader went next.
    #[test]
    fn outline_highlight_follows_the_page_after_a_click() {
        use crate::edit::bookmarks::target;
        let mut app = test_app_with_outline();
        // A second entry on page 2, after Chapter 2.
        let t = app.tab_mut().unwrap();
        t.outline.insert(2, crate::tab::OutlineRow { depth: 0, title: "Aside".into(), page: Some(1), top: None, open: true, action: None });
        t.ov.rebuild(&t.outline, false);
        crate::outline::activate(&mut app, 1);
        assert_eq!(app.tab().unwrap().view.vis.current, 1);
        assert_eq!(target(&app), Some(1), "the clicked entry stays picked on its page");
        app.pan(0.0, 900.0);
        assert_eq!(app.tab().unwrap().view.vis.current, 2);
        assert_eq!(target(&app), Some(3), "scrolled to page 3, its entry is highlighted");
        app.go_to_page(1, None);
        assert_eq!(target(&app), Some(2), "back on page 2, the latest entry there");
    }

    /// #474: the sidebar's panel was forgotten across restarts and documents.
    #[test]
    fn sidebar_panel_kept_across_sessions_and_documents() {
        use crate::edit::{sync_panel, Panel};
        let mut app = test_app_with_outline();
        crate::edit::show_panel(&mut app, Panel::Outline);
        let json = serde_json::to_string(&app.session()).expect("session");
        let saved: crate::session::Session = serde_json::from_str(&json).expect("session read back");
        assert_eq!(saved.sidebar_panel, "outline");
        let old: crate::session::Session = serde_json::from_str(r#"{"version":1,"active":0,"sidebar":true,"tabs":[]}"#).expect("an older session");
        assert_eq!(old.sidebar_panel, "");

        let mut app = test_app_with_outline();
        crate::edit::restore_panel(&mut app, &saved.sidebar_panel);
        // A document without an outline: Pages for now, the preference kept.
        let outline = std::mem::take(&mut app.tab_mut().unwrap().outline);
        app.tab_mut().unwrap().outline_loaded = true;
        sync_panel(&mut app);
        assert_eq!((app.edit.panel, app.edit.preferred_panel), (Panel::Pages, Panel::Outline));
        // One with an outline again: Outline comes back.
        app.tab_mut().unwrap().outline = outline;
        sync_panel(&mut app);
        assert_eq!(app.edit.panel, Panel::Outline);
    }
}
