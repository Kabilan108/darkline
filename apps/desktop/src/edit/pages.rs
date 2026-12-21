//! The page sidebar: thumbnails, rendered small and lazily (only rows on screen and a few
//! around them, under the renderer's shared budget), with selection (by pointer, and by keyboard
//! on a focused thumbnail: the keymap's Thumbnails layer, `step`), drag to reorder, and PDFs
//! dropped in to insert their pages. The commands come from `page_commands`: selected pages get
//! a strip beside the sidebar (Rotate, Extract, Delete and ⋯ for the rest) and a right-click menu
//! with all of them; the gaps between thumbnails take inserts (a line and + under the pointer, or
//! a right-click on the gap).

use reader_i18n::t;
use crate::app::App;
use crate::edit::page_commands::{self, Scope};
use crate::tiles::Shown;
use reader_core::{Document, PageTheme, Size, TileJob, TileKey};
use rune::{Color, Drag, El, GrowthSpec, Phase, Pixels, PointerPress, ScrollSpec, Tx, col, el, text};
use rune_kit::{Kit, Menu, Placement, ScrollBar};

/// A thumbnail row's height, and the box a thumbnail fits in: room for a gap's edge (`EDGE`)
/// above and below the tallest page and its number.
pub const ROW_H: f32 = 212.0;
/// How far into a row from its top or bottom the gap before or after its page reaches.
const EDGE: f32 = 10.0;

/// Where files dragged over page `i`'s row at height `y` (row points) go: images between pages
/// (before page `i` above its middle, after it below), PDFs after the page, as they always have.
fn gap(i: usize, y: Option<f32>, paths: Option<&[std::path::PathBuf]>) -> usize {
    let images = paths.is_none_or(|p| p.iter().any(|f| super::image_pages::is_image(f)));
    if images && y.is_some_and(|y| y < ROW_H / 2.0) { i } else { i + 1 }
}

/// Files dropped in the sidebar: images as new pages at `images_at`, PDFs' pages at `pdfs_at`.
fn dropped(s: &mut App, files: &[std::path::PathBuf], images_at: usize, pdfs_at: usize) {
    s.edit.drop_at = None;
    s.edit.drop_row = None;
    let (images, pdfs): (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) = files.iter().cloned().partition(|f| super::image_pages::is_image(f));
    if !images.is_empty() {
        super::image_pages::insert(s, &images, images_at);
    }
    if !pdfs.is_empty() {
        let shift = if images_at <= pdfs_at { images.len() } else { 0 };
        super::insert_files(s, &pdfs, pdfs_at.saturating_add(shift));
    }
}

/// Following a drag: the line goes where the files would.
fn hover(s: &mut App, row: usize, at: Option<usize>) {
    match at {
        Some(at) => {
            s.edit.drop_at = Some(at);
            s.edit.drop_row = Some(row);
        }
        // Left by this row: only its own line goes (the next row may have drawn its own).
        None if s.edit.drop_row == Some(row) => {
            s.edit.drop_at = None;
            s.edit.drop_row = None;
        }
        None => {}
    }
}

fn takes(p: &std::path::Path) -> bool {
    super::image_pages::is_pdf(p) || super::image_pages::is_image(p) || p.extension().is_none()
}
/// No wider than 160 pt, so the render (about 320 px at 2x) stays sharp.
const BOX: (f32, f32) = (160.0, 160.0);
/// Rows rendered beyond those on screen, each way.
const MARGIN: usize = 4;

fn fit(sz: Size) -> f32 {
    (BOX.0 / sz.w.max(1.0)).min(BOX.1 / sz.h.max(1.0))
}

/// A thumbnail is its own small render (at most 320 pixels on its long side on a 2x display), not
/// the viewer's 640-pixel preview: a quarter of the pixels to render and keep.
fn thumb_key(doc: u64, layers: u64, theme: PageTheme, page: usize, sz: Size, scale: f32) -> TileKey {
    TileKey::preview(doc, page, fit(sz) * scale).with_layers(layers).with_theme(theme)
}

/// Whether the page sidebar is showing.
pub fn open(s: &App) -> bool {
    s.sidebar && s.tab().is_some_and(|t| t.doc.is_some()) && !super::shows_outline(s)
}

fn wanted(s: &App) -> std::ops::Range<usize> {
    let n = s.tab().map_or(0, |t| t.view.layout.len());
    s.edit.rows.start.saturating_sub(MARGIN).min(n)..(s.edit.rows.end + MARGIN).min(n)
}

/// Thumbnails to render (after the view's own work).
pub fn jobs(s: &App, doc: &Document, out: &mut Vec<TileJob>) {
    if !open(s) {
        return;
    }
    let Some(tab) = s.tab() else { return };
    let (rows, more) = (s.edit.rows.clone(), wanted(s));
    for i in rows.clone().chain(more.filter(|i| !rows.contains(i))) {
        if let Some(&sz) = tab.view.layout.sizes.get(i) {
            out.push(TileJob { doc: doc.clone(), key: thumb_key(doc.id(), doc.layer_generation(), tab.view.page_theme, i, sz, s.scale) });
        }
    }
}

/// Turn landed thumbnails into pixels; drop those scrolled far away or of other documents.
pub fn sync(s: &mut App, doc: &Document) -> bool {
    if !open(s) {
        let had = !s.edit.thumbs.is_empty();
        s.edit.thumbs.clear();
        return had;
    }
    let Some(tab) = s.tabs.get(s.active) else { return false };
    let id = doc.id();
    let range = wanted(s);
    let theme = tab.view.page_theme;
    let keys: Vec<TileKey> = range.clone().filter_map(|i| tab.view.layout.sizes.get(i).map(|&sz| thumb_key(id, doc.layer_generation(), theme, i, sz, s.scale))).collect();
    let key_set: std::collections::HashSet<TileKey> = keys.iter().copied().collect();
    // A page whose thumbnail for the layers now hasn't landed keeps the one it had, so a layer
    // toggle never flashes an empty box; it goes when the new one shows.
    let missing: std::collections::HashSet<u32> = keys.iter().filter(|k| !s.edit.thumbs.contains_key(k)).map(|k| k.page).collect();
    let before = s.edit.thumbs.len();
    s.edit.thumbs.retain(|k, _| k.doc == id && k.theme == theme && range.contains(&(k.page as usize)) && (key_set.contains(k) || missing.contains(&k.page)));
    let mut changed = s.edit.thumbs.len() != before;
    for k in keys {
        // Kept from before an edit changed the page: replaced once the new one lands.
        if s.edit.thumbs.get(&k).is_some_and(|t| !t.provisional) {
            continue;
        }
        let Some(t) = s.renderer.get(&k) else { continue };
        let solid = crate::tiles::solid_color(t.solid);
        let px = t.solid.is_none().then(|| {
            let px = Pixels::new();
            px.set(t.bitmap.width, t.bitmap.height, t.bitmap.data.clone());
            px
        });
        s.edit.thumbs.insert(k, Shown { px, solid, provisional: false, x: 0, y: 0, w: t.bitmap.width, h: t.bitmap.height, lent: None });
        changed = true;
    }
    changed
}

/// A page picked in the grid, as a press on its thumbnail picks it: alone, or ⌘ to add or take
/// away, ⇧ for the run from the last one. It becomes the grid's current page.
pub fn pick(s: &mut App, i: usize, mods: rune::Mods) {
    let Some(tab) = s.tab_mut() else { return };
    let sel = &mut tab.edit.selected;
    if mods.cmd {
        if !sel.remove(&i) {
            sel.insert(i);
        }
        tab.edit.anchor = Some(i);
    } else if mods.shift {
        let a = tab.edit.anchor.unwrap_or(i);
        *sel = (a.min(i)..=a.max(i)).collect();
    } else {
        *sel = [i].into();
        tab.edit.anchor = Some(i);
    }
    tab.view.current = Some(i);
    // The ring, the thumbnails' and the page field follow at once.
    tab.view.vis.current = i;
}

/// Click selects (and shows the page), ⌘-click and ⇧-click add; a drag moves the selected pages.
fn on_drag(s: &mut App, i: usize, d: &mut Drag, mods: rune::Mods) {
    // The keys held at the press decide, whatever is held at the release.
    let mods = if d.phase == Phase::Down {
        s.edit.press = mods;
        mods
    } else {
        s.edit.press
    };
    if d.phase == Phase::Up
        && let Some(to) = s.edit.drag.take()
    {
        super::move_to(s, to);
        return;
    }
    let Some(tab) = s.tab_mut() else { return };
    let n = tab.view.layout.len();
    let sel = &mut tab.edit.selected;
    match d.phase {
        Phase::Down => {
            if mods.cmd {
                if !sel.remove(&i) {
                    sel.insert(i);
                }
                tab.edit.anchor = Some(i);
            } else if mods.shift {
                let a = tab.edit.anchor.unwrap_or(i);
                *sel = (a.min(i)..=a.max(i)).collect();
            } else if !sel.contains(&i) {
                *sel = [i].into();
                tab.edit.anchor = Some(i);
            }
            s.edit.drag = None;
            s.edit.drop_at = None;
        }
        Phase::Move => {
            if d.dy.abs() > 6.0 && !mods.cmd && !mods.shift {
                // The pointer in the pressed row's points: the gap nearest it.
                let to = (i as f32 + d.y / ROW_H).round().clamp(0.0, n as f32) as usize;
                s.edit.drag = Some(to);
            }
        }
        Phase::Up => {
            if !mods.cmd && !mods.shift {
                tab.edit.selected = [i].into();
                tab.edit.anchor = Some(i);
                crate::nav::jump(s, |s| s.go_to_page(i, None));
            }
        }
    }
}

/// The thumbnail with the keyboard on it.
fn focused(tx: &Tx) -> Option<usize> {
    tx.focused()?.strip_prefix('p')?.parse().ok()
}

/// ↑ and ↓ on a thumbnail: the selection to the page before or after (`extend`, ⇧: from where it
/// started), the keyboard with it, kept in view.
pub fn step(s: &mut App, tx: &mut Tx, forward: bool, extend: bool) {
    let n = s.tab().map_or(0, |t| t.view.layout.len());
    let Some(i) = focused(tx).filter(|_| n > 0) else { return };
    let to = if forward { (i + 1).min(n - 1) } else { i.saturating_sub(1) };
    let Some(tab) = s.tab_mut() else { return };
    if extend {
        let a = tab.edit.anchor.unwrap_or(i);
        tab.edit.selected = (a.min(to)..=a.max(to)).collect();
        tab.edit.anchor = Some(a);
    } else {
        tab.edit.selected = [to].into();
        tab.edit.anchor = Some(to);
    }
    reveal(tx, to);
}

/// Return and Space on a thumbnail: its page.
pub fn go_focused(s: &mut App, tx: &mut Tx) {
    if let Some(i) = focused(tx) {
        crate::nav::jump(s, |s| s.go_to_page(i, None));
    }
}

/// ⌘A (Ctrl+A) while the thumbnails have the keyboard: every page.
pub fn select_all(s: &mut App) {
    let n = s.tab().map_or(0, |t| t.view.layout.len());
    if let Some(tab) = s.tab_mut() {
        tab.edit.selected = (0..n).collect();
    }
}

/// Delete pages (⌫ while pages are selected): the selected pages, or the thumbnail with the
/// keyboard on it, in one undo step; the keyboard stays on the pages, at the one selected after.
pub fn delete_selected(s: &mut App, tx: &mut Tx) {
    let at = focused(tx);
    if let (Some(i), Some(tab)) = (at, s.tab_mut())
        && tab.edit.selected.is_empty()
    {
        tab.edit.selected = [i].into();
    }
    super::delete(s);
    if at.is_some()
        && let Some(&next) = s.tab().and_then(|t| t.edit.selected.first())
    {
        reveal(tx, next);
    }
}

/// Thumbnail `i` scrolled into view, with the keyboard on it.
fn reveal(tx: &mut Tx, i: usize) {
    let key = format!("p{i}");
    tx.scroll_into_view(key.clone());
    tx.focus_when_shown(key, true);
}

/// A page menu while it's open: where it opened (a right-click's point in the window, or the Menu
/// key's at the thumbnail), or none under the strip's ⋯.
#[derive(Clone, Copy, Debug)]
pub struct PageMenu {
    pub at: Option<(f32, f32)>,
}

/// A right-click on thumbnail `i` (or the Menu key, Shift+F10 on it) acts on the selection: a
/// page not selected becomes the selection first, so the menu's pages are the marked ones.
fn page_menu(s: &mut App, i: usize, at: Option<(f32, f32)>) {
    let Some(tab) = s.tab_mut() else { return };
    if !tab.edit.selected.contains(&i) {
        tab.edit.selected = [i].into();
        tab.edit.anchor = Some(i);
    }
    s.edit.gap_menu = None;
    s.edit.page_menu = Some(PageMenu { at });
    s.mark_dirty();
}

fn close_page_menu(s: &mut App) {
    s.edit.page_menu = None;
}

/// The strip's ⋯: the selection's commands the strip doesn't show (open, or closed for the ⋯ to
/// anchor it), as the toolbar's ⋯ doesn't repeat the toolbar.
fn more_menu(s: &App, trigger: Option<El>) -> Menu {
    let open = s.edit.page_menu.is_some_and(|m| m.at.is_none());
    let mut m = Menu::new("pages-more").label(t::more()).open(open).placement(Placement::BottomStart).min_width(220.0).on_close(close_page_menu);
    if let Some(trigger) = trigger {
        m = m.trigger(trigger);
    }
    page_commands::add_to(m, s, |c| c.scope == Scope::Selection && !c.is_bar(), None, close_page_menu)
}

/// The thumbnails' right-click menu: every command for the selection, at the pointer, under how
/// many pages it acts on. No shortcuts (Apple's guidance: the menu bar shows them).
fn context_menu(s: &App) -> Menu {
    let at = s.edit.page_menu.and_then(|m| m.at);
    let n = page_commands::count(s);
    let first = page_commands::selected(s).and_then(|sel| sel.first().copied()).unwrap_or(0);
    let title = if n == 1 { t::page_n(first + 1) } else { t::pages_selected(n as u64) };
    let mut m = Menu::new("pages-menu").label(title.clone()).open(at.is_some()).min_width(220.0).on_close(close_page_menu);
    if let Some((x, y)) = at {
        m = m.at(x, y);
    }
    page_commands::add_to(m.group_label(title), s, |c| c.scope == Scope::Selection, None, close_page_menu)
}

/// A gap's menu while it's open: the gap (an insertion index), and where a right-click on it
/// opened it (none under its +).
#[derive(Clone, Copy, Debug)]
pub struct GapMenu {
    pub gap: usize,
    pub at: Option<(f32, f32)>,
}

fn close_gap_menu(s: &mut App) {
    s.edit.gap_menu = None;
}

/// A gap's menu: what goes into it, under where that is ("Insert between 4 and 5").
fn gap_menu(s: &App, trigger: Option<El>) -> Menu {
    let open = s.edit.gap_menu;
    let gap = open.map_or(0, |g| g.gap);
    let title = page_commands::gap_title(s, gap);
    let mut m = Menu::new("gap").label(title.clone()).open(open.is_some()).placement(Placement::BottomEnd).min_width(220.0).on_close(close_gap_menu);
    if let Some(trigger) = trigger {
        m = m.trigger(trigger);
    }
    if let Some((x, y)) = open.and_then(|g| g.at) {
        m = m.at(x, y);
    }
    page_commands::add_to(m.group_label(title), s, |c| c.scope == Scope::Gap, Some(gap), close_gap_menu)
}

/// The open page or gap menu, in the window's layer.
pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>) {
    match s.edit.page_menu {
        Some(PageMenu { at: Some(_) }) => {
            let _ = context_menu(s).build(k, layer);
        }
        Some(PageMenu { at: None }) => {
            let _ = more_menu(s, None).build(k, layer);
        }
        None => {}
    }
    if s.edit.gap_menu.is_some() {
        let _ = gap_menu(s, None).build(k, layer);
    }
}

/// The pages selected in the sidebar or the grid: their strip, at the top left of the pages
/// (beside the sidebar), with how many, the commands marked for it (Rotate, Extract, Delete) and
/// ⋯ for the rest.
pub fn strip(s: &App, k: &Kit) -> Option<El> {
    let n = page_commands::count(s);
    if n == 0 || s.custom.open {
        return None;
    }
    use crate::edit::markup::strip_button as b;
    let first = page_commands::selected(s).and_then(|sel| sel.first().copied()).unwrap_or(0);
    let mut items = vec![text(t::pages_selected(n as u64)).font(k.ty.small.features(crate::chrome::TNUM)).color(k.c.text_muted).px(8.0), crate::edit::markup::strip_rule(k)];
    for c in page_commands::ALL.iter().filter(|c| c.is_bar() && c.applies(s)) {
        let mut button = b(k, Some(c.icon()), c.bar_label(), c.danger()).on_press(move |s: &mut App, tx: &mut Tx| c.run(s, tx, None));
        // Rotate's word is short; its tooltip says which way, with its keys.
        if c.id == "rotate-right" {
            button = button.help(t::rotate_right()).shortcut(crate::keymap::label(c.id));
        }
        items.push(button.build(k).key(format!("pages-{}", c.id)).preserve_focus_on_press(true));
    }
    items.push(crate::edit::markup::strip_rule(k));
    // The menu's anchor: its open surface is built in the window's layer (`layers`).
    let more = rune_kit::IconButton::new(&rune_theme_opencode::icons::OUTLINE_DOTS)
        .variant(rune_kit::IconButtonVariant::GhostMuted)
        .control_size(rune_kit::ControlSize::Large)
        .help(t::more())
        .on_press(move |s: &mut App| if s.edit.page_menu.is_some() { s.edit.page_menu = None } else { page_menu(s, first, None) })
        .build(k)
        .key("pages-more")
        .preserve_focus_on_press(true);
    items.push(more_menu(s, Some(more)).build(k, &mut Vec::new()));
    Some(rune::row().key("pages-strip-at").pin(Some(crate::chrome::INSET), Some(crate::chrome::INSET), Some(crate::chrome::INSET), None).child(crate::edit::markup::strip("pages-strip", k, items)))
}

/// The pointer over gap `gap` at row `row`'s edge, or off it. The row says which, so the next
/// row's edge taking the same gap isn't undone by this one's leave.
fn hover_gap(s: &mut App, row: usize, gap: usize, inside: bool) {
    let was = s.edit.gap;
    if inside {
        s.edit.gap = Some((gap, row));
    } else if was == Some((gap, row)) {
        s.edit.gap = None;
    }
    if s.edit.gap != was {
        s.mark_dirty();
    }
}

/// Row `row`'s top or bottom edge: the gap before or after its page. Under the pointer its line
/// shows, with a + at the end that opens the gap's menu (drawn by the row above the gap, or the
/// first row's top); a right-click on it opens the menu there. Not a hit target for presses, so
/// a press at the edge still picks and drags the page.
fn gap_edge(s: &App, k: &Kit, row: usize, top: bool) -> El {
    let gap = if top { row } else { row + 1 };
    let busy = s.edit.drag.is_some() || s.edit.drop_at.is_some();
    let menu_here = s.edit.gap_menu.is_some_and(|m| m.gap == gap && m.at.is_none());
    let plus = !busy && top == (gap == 0) && (menu_here || s.edit.gap.is_some_and(|(g, _)| g == gap));
    let mut e = rune::row()
        .key(if top { "gap-before" } else { "gap-after" })
        .h(EDGE)
        .pin(Some(0.0), top.then_some(0.0), Some(4.0), (!top).then_some(0.0))
        .items_end()
        .on_hover_change(move |s: &mut App, inside: bool, _tx: &mut Tx| hover_gap(s, row, gap, inside))
        .on_secondary_press(move |s: &mut App, p: PointerPress, _tx: &mut Tx| {
            s.edit.page_menu = None;
            s.edit.gap_menu = Some(GapMenu { gap, at: Some((p.x, p.y)) });
            s.mark_dirty();
        });
    if plus {
        let title = page_commands::gap_title(s, gap);
        let button = rune_kit::IconButton::new(&rune_theme_opencode::icons::PLUS_SMALL)
            .variant(rune_kit::IconButtonVariant::GhostMuted)
            .control_size(rune_kit::ControlSize::Small)
            .help(title)
            .on_press(move |s: &mut App| {
                s.edit.page_menu = None;
                s.edit.gap_menu = if menu_here { None } else { Some(GapMenu { gap, at: None }) };
            })
            .build(k)
            .key("gap-plus")
            .preserve_focus_on_press(true);
        e = e.child(el().grow(1.0)).child(gap_menu(s, Some(button)).build(k, &mut Vec::new()));
    }
    e
}

/// The thumbnails, with why the last edit or save failed above them.
pub fn panel(s: &App, k: &Kit, dark: bool) -> El {
    let Some(tab) = s.tab() else { return el() };
    let n = tab.view.layout.len();
    let rows = col()
        .key("thumb-rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(n, ROW_H, |_: &App, i| format!("p{i}").into(), move |s: &App, i| thumb(s, i, dark))
        .on_visible_rows(|s: &mut App, r| {
            if r == s.edit.rows {
                return false;
            }
            s.edit.rows = r;
            crate::tiles::sync(s);
            true
        });
    let list = col()
        .key("thumbs")
        .role("list")
        .label(t::pages())
        // One Tab stop: the thumbnail selected (or the page in view); the keymap's Thumbnails
        // layer moves it.
        .focus_group()
        .on_focus_within_change(|s: &mut App, within: bool, _: &mut Tx| s.edit.pages_focused = within)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        // Thumbnails at an edge with more beyond it fade rather than cut, as rune-kit's sidebars
        // do (DESIGN.md: controls); one the keyboard moves to stops clear of the fade.
        .scroll_edge_fade(16.0)
        .scroll_margin(16.0)
        // Dropped below the last page: at the end.
        .on_drop_files(|s: &mut App, files: &[std::path::PathBuf], _tx: &mut Tx| dropped(s, files, usize::MAX, usize::MAX))
        .on_drop_hover(move |s: &mut App, over: bool, _tx: &mut Tx| hover(s, usize::MAX, over.then_some(n)))
        .accepts_files(takes)
        .child(rows)
        .scroll_bar(k);
    let panel = col().key("pages").w_full().grow(1.0).min_h(0.0);
    // The last edit that failed (a picture that can't be added), atop the panel until the next
    // works or it's closed (DESIGN.md: errors).
    panel.children(crate::chrome::panel_error(s, k)).child(list)
}

fn thumb(s: &App, i: usize, dark: bool) -> El {
    let k = crate::chrome::kit(dark);
    let c = &k.c;
    let Some(tab) = s.tab() else { return el() };
    let Some(&sz) = tab.view.layout.sizes.get(i) else { return el() };
    let f = fit(sz);
    let (w, h) = (sz.w * f, sz.h * f);
    let mut page = el().key("thumb").size(w, h).fill(crate::tiles::solid_color(Some(tab.view.page_theme.paper())));
    if let Some(doc) = &tab.doc {
        let now = thumb_key(doc.id(), doc.layer_generation(), tab.view.page_theme, i, sz, s.scale);
        // The thumbnail for the layers now, or the one the page had until it lands.
        let shown = s.edit.thumbs.get(&now).or_else(|| s.edit.thumbs.iter().filter(|(k, _)| k.doc == doc.id() && k.theme == now.theme && k.page as usize == i).max_by_key(|(k, _)| k.layers).map(|(_, sh)| sh));
        if let Some(sh) = shown {
            page = match &sh.px {
                Some(px) => page.pixels(px),
                None => page.fill(sh.solid),
            };
        }
    }
    // The current page ringed in the focus colour; the page sits on it, raised like the pages.
    let ring = if tab.view.vis.current == i { c.border_focus } else { Color { a: 0.0, ..c.border_focus } };
    // Stand the 2 pt current-page ring 2 pt off the thumbnail (matching the grid view) so it stays clear on pages of any colour.
    let page = el().padding(4.0).radius(6.0).border(2.0, ring).child(k.elevate(page, &k.elevation.raised));
    // Where pages would go: a drag, files dragged in, an insert waiting on its dialog or the scan
    // row, a gap's open menu, the gap under the pointer. In the text colour: blue is for the
    // selection and focus (DESIGN.md).
    let scan = crate::scan::gap(s, tab.id);
    let mark = s.edit.drag.or(s.edit.drop_at).or(s.edit.inserting).or(scan).or(s.edit.gap_menu.map(|m| m.gap)).or(s.edit.gap.map(|(g, _)| g));
    let line = |show: bool| el().w_full().h(2.0).fill(if show { c.text_base } else { Color { a: 0.0, ..c.text_base } });
    let stop = tab.edit.anchor.filter(|a| tab.edit.selected.contains(a)).unwrap_or(tab.view.vis.current) == i;
    let mut r = col()
        .key(format!("p{i}"))
        .role("listitem")
        .label(t::page_n(i + 1))
        .focusable(true)
        .focus_selected(stop)
        .focus_ring(2.0, -2.0, c.border_focus)
        .focus_ring_radius(6.0)
        .w_full()
        .h(ROW_H)
        .items_center()
        .child(line(mark == Some(i) && i == 0))
        .child(el().grow(1.0))
        .child(page)
        .child(el().h(4.0))
        .child(text((i + 1).to_string()).font(k.ty.small.features(crate::chrome::TNUM)).color(if tab.view.vis.current == i { c.text_base } else { c.text_muted }))
        .child(el().grow(1.0))
        .child(line(mark == Some(i + 1)))
        .child(gap_edge(s, k, i, true))
        .child(gap_edge(s, k, i, false))
        .on_drag(move |s: &mut App, d: &mut Drag, tx: &mut Tx| on_drag(s, i, d, tx.mods()))
        .on_secondary_press(move |s: &mut App, p: PointerPress, _tx: &mut Tx| page_menu(s, i, Some((p.x, p.y))))
        // A PDF dropped on a page goes after it; images go between pages, where they're dropped.
        .on_drop_files(move |s: &mut App, files: &[std::path::PathBuf], tx: &mut Tx| {
            let at = gap(i, tx.drop_point().map(|p| p.y), Some(files));
            dropped(s, files, at, i + 1);
        })
        .accepts_files(takes)
        .on_drop_hover(move |s: &mut App, over: bool, tx: &mut Tx| {
            let at = over.then(|| gap(i, tx.drop_point().map(|p| p.y), tx.drag_paths()));
            hover(s, i, at);
        })
        .on_drop_move(move |s: &mut App, p: rune::PointerEvent, tx: &mut Tx| hover(s, i, Some(gap(i, Some(p.y), tx.drag_paths()))));
    if tab.edit.selected.contains(&i) {
        r = r.fill(c.pressed);
    }
    r
}
