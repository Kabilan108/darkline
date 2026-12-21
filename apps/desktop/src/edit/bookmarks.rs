//! The outline in the sidebar, edited: add a bookmark for the view (⌘D, or the list's +),
//! rename one in place (double-click or Return), delete it (⌫), drag rows to reorder and nest
//! them, Tab and Shift-Tab to indent and outdent, point one at the view, and generate an
//! outline from the headings, shown for review before it replaces the document's. Each change
//! is one `Op::SetOutline` of the whole tree (reader-ops' outline, as the CLI's), so undo and
//! redo take it back like any edit.

use reader_i18n::t;
use crate::app::App;
use crate::tab::OutlineRow;
use reader_core::outline::{GenerateFrom, Generated, OutlineSource};
use reader_ops::edit::Op;
use reader_ops::edit::outline::{self, Entry, Target, View};
use rune::TextEdit;
use rune_kit::{Reorder, ReorderLanding};
use std::sync::mpsc::{Receiver, channel};

pub struct State {
    /// Rows being dragged.
    pub reorder: Reorder,
    /// The row picked, by its place in the list (the tab's outline rows).
    pub selected: Option<usize>,
    /// The `(tab_id, current_page)` where `selected` was pinned; once navigation moves to
    /// another tab or page, the pin expires and highlight tracking follows the current page.
    pub selected_at: Option<(u64, usize)>,
    /// The `(tab_id, outline_row)` last revealed in the outline sidebar (using the visible row's
    /// stable outline index so folding/unfolding other branches never yanks the scroll position).
    pub last_revealed: Option<(u64, u32)>,
    /// Rows picked together with Ctrl (⌘) or Shift, as file managers do (empty: just `selected`),
    /// where a Shift run starts, and the tab they were picked on (`crate::outline::picks`).
    pub picks: std::collections::BTreeSet<usize>,
    pub anchor: Option<usize>,
    pub pick_tab: Option<u64>,
    /// The row being renamed, and what is typed.
    pub renaming: Option<usize>,
    pub name: TextEdit,
    /// A generated outline waiting to be used or dropped.
    pub preview: Option<Preview>,
    /// Generating: the tab, and where the result arrives.
    job: Option<Job>,
    /// The other source, tried once the first found something, so the preview can offer it.
    alt: Option<Job>,
    /// A generated outline just used, on this tab: whether it replaced one (its note offers
    /// Undo until the next edit).
    pub applied: Option<(u64, bool)>,
    /// The outline's filter: what's typed, and the tab it's open for.
    pub filter: TextEdit,
    pub filter_tab: Option<u64>,
}

/// Generating: the tab, where the result arrives, and the source asked for.
type Job = (u64, Receiver<Result<Generated, String>>, GenerateFrom);

impl Default for State {
    fn default() -> Self {
        State {
            reorder: Reorder::new().landing(ReorderLanding::HalfRow),
            selected: None,
            selected_at: None,
            last_revealed: None,
            picks: Default::default(),
            anchor: None,
            pick_tab: None,
            renaming: None,
            name: TextEdit::default(),
            preview: None,
            job: None,
            alt: None,
            applied: None,
            filter: TextEdit::default(),
            filter_tab: None,
        }
    }
}

/// A generated outline under review: what each source found (the headings first, then the
/// contents pages), and the one shown.
pub struct Preview {
    pub tab: u64,
    pub found: Vec<Found>,
    pub pick: usize,
}

/// One source's outline: its entries, its rows as the sidebar lists them, and the rows left out.
pub struct Found {
    pub source: OutlineSource,
    pub items: Vec<Entry>,
    pub rows: Vec<OutlineRow>,
    pub off: Vec<bool>,
}

impl Preview {
    pub fn shown(&self) -> &Found {
        &self.found[self.pick.min(self.found.len() - 1)]
    }
    /// The entries kept: those not left out.
    pub fn kept(&self) -> usize {
        self.shown().off.iter().filter(|&&o| !o).count()
    }
}

/// The active tab's preview, when it has one.
pub fn preview(s: &App) -> Option<&Preview> {
    s.edit.ol.preview.as_ref().filter(|p| s.tab().is_some_and(|t| t.id == p.tab))
}

pub fn generating(s: &App) -> bool {
    s.edit.ol.job.as_ref().is_some_and(|(t, ..)| s.tab().is_some_and(|tab| tab.id == *t))
}

/// The outline as entries, row for row as the sidebar lists it. An edit writes the tree, so it
/// takes the sidebar's folding as each entry's open state; until then the file's own `/Count`
/// signs stay as they were (folding alone is a view state, never written).
fn entries(s: &mut App) -> Option<Vec<Entry>> {
    let open = s.tab()?.ov.open.clone();
    let rows = s.tab()?.outline.len();
    let ed = super::editor(s)?;
    let mut items = outline::read(&ed.doc);
    if outline::flatten(&items).len() != rows {
        s.edit.error = Some(t::outline_still_reading().into());
        return None;
    }
    fn fold(items: &mut [Entry], open: &[bool], r: &mut usize) {
        for e in items {
            if let Some(&o) = open.get(*r) {
                e.open = o;
            }
            *r += 1;
            fold(&mut e.children, open, r);
        }
    }
    fold(&mut items, &open, &mut 0);
    Some(items)
}

/// Pin `row` on the active tab and its current page, or clear the pin when `None`.
pub fn select(s: &mut App, row: Option<usize>) {
    s.edit.ol.selected = row;
    s.edit.ol.selected_at = row.and_then(|_| s.tab().map(|t| (t.id, t.view.vis.current)));
}

/// Clear any manual outline pin so the highlight tracks the current page.
pub fn clear_selection(s: &mut App) {
    // The other pane's moves (split::with_other) leave the focused pane's pick alone.
    if s.in_other.is_some() {
        return;
    }
    s.edit.ol.selected = None;
    s.edit.ol.selected_at = None;
}

/// Scroll the outline sidebar to keep the active entry visible when it changes, without fighting
/// manual scrolling of the sidebar while the active entry stays the same.
pub fn reveal_active(s: &mut App, tx: &mut rune::Tx) {
    // A pin whose tab or page is no longer in view has expired, whichever way the view moved
    // (a thumbnail picked, a pane closed): coming back to that page tracks it again.
    if s.edit.ol.selected_at.is_some() && s.edit.ol.selected_at != s.tab().map(|t| (t.id, t.view.vis.current)) {
        clear_selection(s);
    }
    if !s.sidebar || !super::shows_outline(s) || crate::reading::active(s) || preview(s).is_some() || crate::outline::filtering(s) || s.edit.ol.renaming.is_some() {
        s.edit.ol.last_revealed = None;
        return;
    }
    let active = s.tab().and_then(|t| {
        let r = target(s)?;
        let listed = t.ov.listed_at(r)?;
        let visible_row = *t.ov.shown.get(listed)?;
        Some((t.id, visible_row, listed))
    });
    let key = active.map(|(id, row, _)| (id, row));
    if key != s.edit.ol.last_revealed {
        s.edit.ol.last_revealed = key;
        if let Some((_, _, listed)) = active {
            tx.scroll_into_view_in("outline", format!("o{listed}"));
        }
    }
}

fn commit(s: &mut App, items: Vec<Entry>, row: Option<usize>) {
    s.edit.ol.renaming = None;
    if s.trace {
        let titles: Vec<&str> = outline::flatten(&items).iter().take(4).map(|(_, e)| e.title.as_str()).collect();
        eprintln!("trace: {:>7.1} ms outline set: {} entries, {titles:?}…", crate::app::process_ms(), outline::flatten(&items).len());
    }
    if super::apply(s, Op::SetOutline { items }).is_some() {
        select(s, row);
        // Keep the Outline panel open on this tab while editing its bookmarks (even if deleting
        // the last bookmark empties the outline).
        if s.edit.panel == super::Panel::Outline {
            s.edit.panel_override_tab = s.tab().map(|t| t.id);
        }
    }
}

/// The view's page and top (page space), as a bookmark takes it.
fn view(s: &App) -> Option<(usize, f32)> {
    let tab = s.tab()?;
    let l = &tab.view.layout;
    if l.is_empty() {
        return None;
    }
    // `Tab::go_to` puts a top 24 points under the window's top.
    let y = tab.view.scroll[1] + 24.0;
    let p = l.page_at(y);
    let top = ((y - l.tops[p]) / l.zoom).clamp(0.0, l.sizes[p].h);
    Some((p, (top * 100.0).round() / 100.0))
}

fn title_for(s: &App, page: usize, top: f32) -> String {
    let squash = |t: &str| {
        let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut cut: String = t.chars().take(120).collect();
        if cut.len() < t.len() {
            cut.push('…');
        }
        cut
    };
    let Some(tab) = s.tab() else { return t::page_n(page + 1) };
    let doc = tab.doc.as_ref();
    if let (Some(doc), Some(sel)) = (doc, tab.view.selection)
        && !sel.is_empty()
        && let Ok(t) = doc.selection_text(&sel)
        && !t.trim().is_empty()
    {
        return squash(&t);
    }
    let height = s.viewport[1] / tab.view.layout.zoom.max(0.01);
    doc.and_then(|d| reader_core::outline::heading_near(d, page, top, height)).map(|t| squash(&t)).unwrap_or_else(|| t::page_n(page + 1))
}

/// Add a bookmark for the view, among the others in page order, and rename it.
pub fn add(s: &mut App) {
    let Some((page, top)) = view(s) else { return };
    let title = title_for(s, page, top);
    let Some(mut items) = entries(s) else { return };
    let at = outline::flatten(&items).iter().rposition(|(_, e)| e.target.page().is_some_and(|p| (p, e.target.top().unwrap_or(0.0)) <= (page, top as f64))).map_or(0, |i| i + 1);
    let e = Entry { title: title.clone(), target: Target::Page(View { page, left: None, top: Some(top as f64), zoom: None }), ..Default::default() };
    outline::insert(&mut items, at, e);
    commit(s, items, Some(at));
    if s.edit.ol.selected == Some(at) {
        crate::edit::show_panel(s, crate::edit::Panel::Outline);
        rename(s, at);
    }
}

/// The picked row (while still on the tab and page it was picked on), or the outline entry for
/// the current page.
pub fn target(s: &App) -> Option<usize> {
    let tab = s.tab()?;
    let current = tab.view.vis.current;
    if s.edit.ol.selected_at == Some((tab.id, current))
        && let Some(i) = s.edit.ol.selected.filter(|&i| i < tab.outline.len())
    {
        return Some(i);
    }
    // Deepest/latest outline entry whose target page is at or before `current`, preferring the
    // nearest page so an out-of-order entry pointing back to an earlier page doesn't shadow the
    // current section.
    tab.outline
        .iter()
        .enumerate()
        .filter_map(|(i, o)| o.page.filter(|&p| p <= current).map(|p| (i, p)))
        .fold(None::<(usize, usize)>, |best, (i, p)| match best {
            Some((_, bp)) if p < bp => best,
            _ => Some((i, p)),
        })
        .map(|(i, _)| i)
}

pub fn rename(s: &mut App, i: usize) {
    let Some(title) = s.tab().and_then(|t| t.outline.get(i)).map(|r| r.title.clone()) else { return };
    let mut t = TextEdit::new(title.clone());
    t.set_selection(0, title.len());
    t.focused = true;
    s.edit.ol.name = t;
    s.edit.ol.renaming = Some(i);
    select(s, Some(i));
    s.mark_dirty();
}

pub fn rename_commit(s: &mut App) {
    let Some(i) = s.edit.ol.renaming.take() else { return };
    let name = s.edit.ol.name.text.split_whitespace().collect::<Vec<_>>().join(" ");
    let Some(mut items) = entries(s) else { return };
    let Some(e) = outline::path(&items, i).and_then(|p| outline::at_mut(&mut items, &p)) else { return };
    if name.is_empty() || name == e.title {
        s.mark_dirty();
        return;
    }
    e.title = name;
    commit(s, items, Some(i));
}

pub fn rename_cancel(s: &mut App) {
    s.edit.ol.renaming = None;
    s.mark_dirty();
}

/// Delete the picked rows (with their children), or the one row `target` names, as one edit:
/// one undo brings them all back.
pub fn delete(s: &mut App) {
    let picks: Vec<usize> = crate::outline::picks(s).iter().copied().collect();
    let rows = if picks.is_empty() { target(s).into_iter().collect() } else { picks };
    let Some(&i) = rows.first() else { return };
    let Some(mut items) = entries(s) else { return };
    // Last first, so the rows above keep their places; a child goes before its parent, so a
    // parent picked with its child takes out only what's left of it.
    let mut removed = false;
    for &r in rows.iter().rev() {
        removed |= outline::remove(&mut items, r).is_some();
    }
    if removed {
        let n = outline::flatten(&items).len();
        commit(s, items, (n > 0).then(|| i.min(n - 1)));
    }
}

pub fn indent(s: &mut App) {
    let Some(i) = target(s) else { return };
    let Some(mut items) = entries(s) else { return };
    if outline::indent(&mut items, i) {
        commit(s, items, Some(i));
    }
}

pub fn outdent(s: &mut App) {
    let Some(i) = target(s) else { return };
    let Some(mut items) = entries(s) else { return };
    if outline::outdent(&mut items, i) {
        commit(s, items, Some(i));
    }
}

/// A drag's drop, in listed rows (folded entries hide theirs): listed row `from` and its
/// children land where listed row `to` was, below it when moving down.
pub fn drop_row(s: &mut App, from: usize, to: usize) {
    let Some(t) = s.tab() else { return };
    let (shown, rows) = (&t.ov.shown, &t.outline);
    let at = |i: usize| shown.get(i).map(|&r| r as usize);
    let Some(f) = at(from) else { return };
    // A picked row takes the others picked with it, as file managers drag their selection.
    let picks = crate::outline::picks(s);
    if picks.len() > 1 && picks.contains(&f) {
        let moved: Vec<usize> = picks.iter().copied().collect();
        let (above, below) = if to > from { (at(to), at(to + 1)) } else { (to.checked_sub(1).and_then(at), at(to)) };
        let Some(mut items) = entries(s) else { return };
        if let Some(rows) = outline::move_rows_between(&mut items, &moved, above, below) {
            let landed = rows.iter().find(|(r, _)| *r == f).map(|&(_, to)| to);
            commit(s, items, landed);
            // Still picked where they landed.
            let id = s.tab().map(|t| t.id);
            let ol = &mut s.edit.ol;
            ol.picks = moved.iter().filter_map(|m| rows.iter().find(|(r, _)| r == m).map(|&(_, to)| to)).collect();
            (ol.anchor, ol.pick_tab) = (landed, id);
        }
        return;
    }
    let under = shown[from + 1..].iter().take_while(|&&r| rows[r as usize].depth > rows[f].depth).count();
    if to > from && to <= from + under {
        return;
    }
    let (above, below) = if to > from { (at(to), at(to + 1)) } else { (to.checked_sub(1).and_then(at), at(to)) };
    let Some(mut items) = entries(s) else { return };
    if let Some(r) = outline::move_between(&mut items, f, above, below) {
        commit(s, items, Some(r));
    }
}

/// Point the picked bookmark at the view.
pub fn retarget(s: &mut App) {
    if let Some(i) = target(s) {
        retarget_row(s, i);
    }
}

fn retarget_row(s: &mut App, i: usize) {
    let Some((page, top)) = view(s) else { return };
    let Some(mut items) = entries(s) else { return };
    let Some(e) = outline::path(&items, i).and_then(|p| outline::at_mut(&mut items, &p)) else { return };
    e.target = Target::Page(View { page, left: None, top: Some(top as f64), zoom: None });
    commit(s, items, Some(i));
}

/// A row's right-click menu (the Menu key's and Shift+F10's too). On one of several rows picked it
/// acts on them all; another row is picked first, alone, as Finder and Explorer pick it, without
/// going to it.
pub fn row_menu(s: &mut App, r: usize, p: rune::PointerPress) {
    use crate::own_menu::{Item, Rows};
    let picks = crate::outline::picks(s);
    let n = picks.len();
    let many = n > 1 && picks.contains(&r);
    if !many {
        crate::outline::pick_one(s, r);
        select(s, Some(r));
        s.mark_dirty();
    }
    let rows = if many {
        Rows::new().item(Item::new("delete", t::delete_bookmarks(n as u64)).shortcut_of("delete-bookmark").danger()).done()
    } else {
        Rows::new()
            .item(Item::new("rename", t::rename_bookmark()).shortcut_of("rename-bookmark"))
            .item(Item::new("retarget", t::set_bookmark_to_current_view()))
            .group()
            .item(Item::new("delete", t::delete_bookmark()).shortcut_of("delete-bookmark").danger())
            .done()
    };
    crate::own_menu::open(s, t::outline(), rows, p, move |s, picked, _| match picked {
        "rename" => rename(s, r),
        "retarget" => retarget_row(s, r),
        // The rows the menu was opened for, even if the view moved since (the pin expires).
        "delete" if many => delete(s),
        "delete" => {
            crate::outline::pick_one(s, r);
            select(s, Some(r));
            delete(s);
        }
        _ => {}
    });
}

/// Make an outline, from the contents pages' links when they're clearly there, else the
/// headings, off the main thread; it shows for review (`accept`).
pub fn generate(s: &mut App) {
    generate_from(s, GenerateFrom::Auto);
}

pub fn generate_from(s: &mut App, from: GenerateFrom) {
    let Some(job) = spawn(s, from) else { return };
    s.edit.ol.job = Some(job);
    s.edit.ol.alt = None;
    s.edit.ol.preview = None;
    s.edit.ol.applied = None;
    crate::edit::show_panel(s, crate::edit::Panel::Outline);
}

/// Generating from `from` off the main thread, for the active tab.
fn spawn(s: &App, from: GenerateFrom) -> Option<Job> {
    let tab = s.tab()?;
    let (doc, id) = (tab.doc.clone()?, tab.id);
    let (tx, rx) = channel();
    let waker = s.waker.clone();
    let _ = crate::background::spawn("bookmarks", move || {
        let r = doc.generate_outline(from, &reader_core::CancelToken::new()).map_err(|e| e.to_string());
        let _ = tx.send(r);
        if let Some(w) = waker {
            w();
        }
    });
    Some((id, rx, from))
}

/// What a source found, for the preview: every entry kept.
fn found(g: &Generated) -> Found {
    let rows = crate::app::outline_rows(&g.items);
    Found { source: g.source, items: outline::from_items(&g.items), off: vec![false; rows.len()], rows }
}

/// A generated outline arrived: true when the view changed. The first shows for review and
/// starts the other source; that one joins the preview when it finds something (otherwise the
/// preview offers no choice).
pub fn poll(s: &mut App) -> bool {
    let mut changed = false;
    if let Some((tab, rx, from)) = &s.edit.ol.job
        && let Ok(r) = rx.try_recv()
    {
        let (tab, from) = (*tab, *from);
        s.edit.ol.job = None;
        changed = true;
        match r {
            Ok(g) if g.items.is_empty() && from == GenerateFrom::Toc => s.edit.error = Some(t::outline_no_contents().into()),
            Ok(g) if g.items.is_empty() => s.edit.error = Some(t::outline_no_headings().into()),
            Ok(g) => {
                let other = if g.source == OutlineSource::Toc { GenerateFrom::Headings } else { GenerateFrom::Toc };
                s.edit.ol.preview = Some(Preview { tab, found: vec![found(&g)], pick: 0 });
                s.edit.error = None;
                s.edit.ol.alt = spawn(s, other).filter(|(id, ..)| *id == tab);
            }
            Err(e) => s.edit.error = Some(t::outline_cant_make(e)),
        }
    }
    if let Some((tab, rx, _)) = &s.edit.ol.alt
        && let Ok(r) = rx.try_recv()
    {
        let tab = *tab;
        s.edit.ol.alt = None;
        if let (Ok(g), Some(p)) = (r, s.edit.ol.preview.as_mut().filter(|p| p.tab == tab))
            && !g.items.is_empty()
        {
            // The headings before the contents pages, as the choice lists them.
            let f = found(&g);
            if f.source == OutlineSource::Toc {
                p.found.push(f);
            } else {
                p.found.insert(0, f);
                p.pick += 1;
            }
            changed = true;
        }
    }
    changed
}

/// Show what source `i` found (the headings, 0, or the contents pages, 1).
pub fn pick_source(s: &mut App, i: usize) {
    if let Some(p) = s.edit.ol.preview.as_mut() {
        p.pick = i.min(p.found.len().saturating_sub(1));
    }
    s.mark_dirty();
}

/// Keep or leave out row `i` of the preview, and everything under it.
pub fn toggle(s: &mut App, i: usize) {
    let Some(p) = s.edit.ol.preview.as_mut() else { return };
    let pick = p.pick.min(p.found.len() - 1);
    let f = &mut p.found[pick];
    let Some(depth) = f.rows.get(i).map(|r| r.depth) else { return };
    let off = !f.off[i];
    let end = f.rows[i + 1..].iter().position(|r| r.depth <= depth).map_or(f.rows.len(), |n| i + 1 + n);
    f.off[i..end].fill(off);
    s.mark_dirty();
}

/// Keep every entry of the preview.
pub fn keep_all(s: &mut App) {
    if let Some(p) = s.edit.ol.preview.as_mut() {
        for f in &mut p.found {
            f.off.fill(false);
        }
    }
    s.mark_dirty();
}

/// `items` without the entries left out (`off`, one flag per entry in reading order); a left-out
/// entry's kept children take its place.
fn kept(items: Vec<Entry>, off: &[bool]) -> Vec<Entry> {
    fn walk(items: Vec<Entry>, off: &[bool], at: &mut usize, out: &mut Vec<Entry>) {
        for mut e in items {
            let skip = off.get(*at).copied().unwrap_or(false);
            *at += 1;
            let children = std::mem::take(&mut e.children);
            if skip {
                walk(children, off, at, out);
            } else {
                walk(children, off, at, &mut e.children);
                out.push(e);
            }
        }
    }
    let mut out = Vec::new();
    walk(items, off, &mut 0, &mut out);
    out
}

/// Use the generated outline's kept entries in place of the document's; a note offers Undo.
pub fn accept(s: &mut App) {
    let Some(mut p) = s.edit.ol.preview.take() else { return };
    s.edit.ol.alt = None;
    let Some(tab) = s.tab().filter(|t| t.id == p.tab) else { return };
    let replaced = !tab.outline.is_empty();
    let f = p.found.swap_remove(p.pick.min(p.found.len() - 1));
    commit(s, kept(f.items, &f.off), None);
    s.edit.ol.applied = Some((p.tab, replaced));
}

pub fn dismiss(s: &mut App) {
    s.edit.ol.preview = None;
    s.edit.ol.alt = None;
    s.mark_dirty();
}

/// The note after using a generated outline, on the active tab: whether it replaced one.
pub fn applied(s: &App) -> Option<bool> {
    s.edit.ol.applied.filter(|(t, _)| s.tab().is_some_and(|tab| tab.id == *t)).map(|(_, r)| r)
}

/// The note's Undo: the outline as it was.
pub fn undo_applied(s: &mut App) {
    s.edit.ol.applied = None;
    super::undo(s);
}

/// ← and → while the outline has the keyboard (`open`: →): fold an open entry, else up to its
/// parent; unfold, else down to its first child. `all` (⌥): everything below the entry, as
/// Option-click on its arrow. Not while it's filtered (flat, nothing to fold).
pub fn fold(s: &mut App, open: bool, all: bool) {
    if crate::outline::filtering(s) {
        return;
    }
    let Some(t) = s.tab() else { return };
    let Some(r) = target(s).and_then(|r| t.ov.listed_at(r)).map(|i| t.ov.shown[i] as usize) else { return };
    let (unfolded, kids) = (t.ov.open[r], t.ov.has_children(r));
    if all {
        if kids {
            crate::outline::set(s, r, open, true);
        }
        return;
    }
    let parent = crate::outline::parent(&t.outline, r);
    match (open, unfolded && kids) {
        (false, true) => crate::outline::set(s, r, false, false),
        (false, false) => select(s, parent.or(Some(r))),
        (true, false) if kids => crate::outline::set(s, r, true, false),
        (true, true) => select(s, Some(r + 1)),
        (true, false) => select(s, Some(r)),
    }
    s.mark_dirty();
}

/// A bookmark to act on: one picked, or the one the reader is in.
pub fn has_bookmark(s: &App) -> bool {
    s.tab().is_some_and(|t| t.doc.is_some()) && (target(s).is_some() || !crate::outline::picks(s).is_empty()) && preview(s).is_none()
}
