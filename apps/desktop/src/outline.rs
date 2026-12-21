//! The outline sidebar's view of the tab's outline: which entries are open (folding), and the
//! filter. A view state only: folding starts from the file's open state, is kept per document in
//! the session, and changes nothing in the file. Rows listed are recomputed
//! when the folding or the filter changes, never while drawing; the buffers are reused, so a
//! keystroke on a long outline allocates nothing.

use crate::tab::OutlineRow;

#[derive(Default)]
pub struct View {
    /// Each row open (its children listed).
    pub open: Vec<bool>,
    /// Past each row's last descendant.
    end: Vec<u32>,
    /// The rows listed, in order (indices into the tab's outline).
    pub shown: Vec<u32>,
    /// While filtering: 2 for a row that matches, 1 for an ancestor of one, 0 for the rest.
    pub hit: Vec<u8>,
    /// The titles in search form end to end: row r's from `at[r]` to `at[r + 1]`; `from` maps
    /// each of its bytes back to the title's.
    folded: String,
    at: Vec<u32>,
    from: Vec<u32>,
    /// The filter in search form (empty: not filtering), and scratch space for it.
    needle: String,
    scratch: Vec<u32>,
    stack: Vec<u32>,
    /// Some entry has children (rows leave room for a disclosure arrow).
    pub nested: bool,
}

impl View {
    /// New rows: open as the file has them, unless `keep` (the same rows as before, a page edit's
    /// rebuild) keeps the reader's folding.
    pub fn rebuild(&mut self, rows: &[OutlineRow], keep: bool) {
        let n = rows.len();
        if !keep || self.open.len() != n {
            self.open.clear();
            self.open.extend(rows.iter().map(|r| r.open));
        }
        self.end.clear();
        self.end.resize(n, n as u32);
        self.stack.clear();
        for (i, r) in rows.iter().enumerate() {
            while let Some(&s) = self.stack.last() {
                if rows[s as usize].depth < r.depth {
                    break;
                }
                self.end[s as usize] = i as u32;
                self.stack.pop();
            }
            self.stack.push(i as u32);
        }
        self.folded.clear();
        self.from.clear();
        self.at.clear();
        for r in rows {
            self.at.push(self.folded.len() as u32);
            reader_core::search::fold_text(&r.title, &mut self.folded, &mut self.from);
        }
        self.at.push(self.folded.len() as u32);
        self.nested = rows.iter().any(|r| r.depth > 0);
        self.hit.clear();
        self.hit.resize(n, 0);
        self.refresh(rows);
    }

    pub fn filtering(&self) -> bool {
        !self.needle.is_empty()
    }

    /// Filter by `text` (case- and diacritic-insensitive; empty lists by the folding).
    pub fn set_filter(&mut self, rows: &[OutlineRow], text: &str) {
        self.needle.clear();
        self.scratch.clear();
        reader_core::search::fold_text(text, &mut self.needle, &mut self.scratch);
        self.refresh(rows);
    }

    /// The rows listed: by the folding, or the matches and their ancestors.
    pub fn refresh(&mut self, rows: &[OutlineRow]) {
        self.shown.clear();
        let n = rows.len().min(self.open.len()).min(self.end.len());
        if self.needle.is_empty() {
            let mut i = 0;
            while i < n {
                self.shown.push(i as u32);
                i = if self.open[i] { i + 1 } else { self.end[i] as usize };
            }
            return;
        }
        self.hit[..n].fill(0);
        self.stack.clear();
        for i in 0..n {
            while self.stack.last().is_some_and(|&s| rows[s as usize].depth >= rows[i].depth) {
                self.stack.pop();
            }
            if self.title(i).contains(self.needle.as_str()) {
                self.hit[i] = 2;
                for &s in self.stack.iter().rev() {
                    if self.hit[s as usize] > 0 {
                        break;
                    }
                    self.hit[s as usize] = 1;
                }
            }
            self.stack.push(i as u32);
        }
        self.shown.extend((0..n as u32).filter(|&i| self.hit[i as usize] > 0));
    }

    fn title(&self, r: usize) -> &str {
        &self.folded[self.at[r] as usize..self.at[r + 1] as usize]
    }

    /// Where the filter matches row `r`'s title: a byte range of the title.
    pub fn matched(&self, rows: &[OutlineRow], r: usize) -> Option<(usize, usize)> {
        if self.needle.is_empty() || self.hit.get(r) != Some(&2) {
            return None;
        }
        let i = self.title(r).find(self.needle.as_str())?;
        let a = self.at[r] as usize + i;
        let z = a + self.needle.len() - 1;
        let start = self.from[a] as usize;
        let last = self.from[z] as usize;
        let end = last + rows[r].title[last..].chars().next().map_or(0, char::len_utf8);
        Some((start, end))
    }

    /// The first row that matches the filter.
    pub fn first_match(&self) -> Option<usize> {
        self.shown.iter().map(|&r| r as usize).find(|&r| self.hit[r] == 2)
    }

    pub fn has_children(&self, r: usize) -> bool {
        self.end.get(r).is_some_and(|&e| e as usize > r + 1)
    }

    /// Fold or unfold row `r`; `all` does the same to every entry below it.
    pub fn toggle(&mut self, rows: &[OutlineRow], r: usize, all: bool) {
        if !self.has_children(r) {
            return;
        }
        let to = !self.open[r];
        self.set(rows, r, to, all);
    }

    pub fn set(&mut self, rows: &[OutlineRow], r: usize, open: bool, all: bool) {
        let z = if all { self.end[r] as usize } else { r + 1 };
        self.open[r..z].fill(open);
        self.refresh(rows);
    }

    /// Unfold or fold every entry.
    pub fn set_all(&mut self, rows: &[OutlineRow], open: bool) {
        self.open.fill(open);
        self.refresh(rows);
    }

    /// The listed row at or above row `r` (`r` itself, or the entry it's folded into).
    pub fn listed_at(&self, r: usize) -> Option<usize> {
        self.shown.partition_point(|&x| x as usize <= r).checked_sub(1)
    }

    /// Rows whose open state the reader changed from the file's (for the session).
    pub fn changed(&self, rows: &[OutlineRow]) -> Vec<u32> {
        (0..rows.len().min(self.open.len())).filter(|&r| self.has_children(r) && self.open[r] != rows[r].open).map(|r| r as u32).collect()
    }

    /// The session's changes, back on the same rows.
    pub fn apply_changed(&mut self, rows: &[OutlineRow], changed: &[u32]) {
        for &r in changed {
            if let Some(o) = self.open.get_mut(r as usize) {
                *o = !rows[r as usize].open;
            }
        }
        self.refresh(rows);
    }
}

/// The parent of row `r` (the nearest row above it, less deep).
pub fn parent(rows: &[OutlineRow], r: usize) -> Option<usize> {
    let d = rows.get(r)?.depth;
    (0..r).rev().find(|&i| rows[i].depth < d)
}

/// Whether two outlines list the same entries (a page edit's rebuild keeps the folding).
pub fn same(a: &[OutlineRow], b: &[OutlineRow]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.depth == y.depth && x.title == y.title)
}

// ---- What the sidebar, keys and menus do ----

use crate::app::App;
use reader_core::LinkTarget;

/// The active tab's outline and its view.
fn tab_view(s: &mut App) -> Option<(&[OutlineRow], &mut View)> {
    let t = s.tab_mut()?;
    Some((&t.outline, &mut t.ov))
}

/// Activate row `r`: its own action (a layer change), then its destination, if it names one.
pub fn activate(s: &mut App, r: usize) {
    let Some(tab) = s.tab() else { return };
    let Some(row) = tab.outline.get(r) else { return };
    let (page, top, action) = (row.page, row.top, row.action.clone());
    pick_one(s, r);
    if let Some(LinkTarget::SetOcgState(action)) = action
        && let Some(doc) = s.tab().and_then(|t| t.doc.clone())
    {
        let id = doc.id();
        let before = doc.layer_generation();
        doc.apply_set_ocg_state(&action);
        if doc.layer_generation() != before {
            crate::tiles::layers_changed(s, id);
        }
    }
    if let Some(p) = page {
        crate::nav::jump(s, |s| s.go_to_page(p, top));
    }
    // Pin after jumping so the pin records the landed (tab, page) and survives while on that page
    // (preserving clicks among multiple bookmarks on the same page), then yields to current-page
    // tracking as soon as the user navigates away.
    crate::edit::bookmarks::select(s, Some(r));
    s.mark_dirty();
}

/// A press on row `r`: alone, to its destination; Ctrl (⌘ on macOS) adds it to the rows picked
/// or takes it away, Shift picks the listed run from the anchor (with Ctrl, adding the run),
/// neither moving the view (as the page thumbnails pick). Only listed rows are picked: an entry
/// folded into a closed one or filtered out never is.
pub fn press(s: &mut App, r: usize, mods: rune::Mods) {
    if !mods.cmd && !mods.shift {
        return activate(s, r);
    }
    let Some(t) = s.tab() else { return };
    // From the entry highlighted now as the list shows it: the one clicked or the current page's,
    // or the closed entry it's folded into.
    let shown = |p: usize| t.ov.listed_at(p).map(|i| t.ov.shown[i] as usize);
    let from = crate::edit::bookmarks::target(s).and_then(shown);
    // The anchor as listed too: one folded away runs from the closed entry it's in.
    let anchor = anchor(s).and_then(shown).or(from).unwrap_or(r);
    let mut picks = picks(s).clone();
    if picks.is_empty() {
        picks.extend(from);
    }
    if mods.shift {
        let (lo, hi) = (anchor.min(r), anchor.max(r));
        let run = t.ov.shown.iter().map(|&x| x as usize).filter(|x| (lo..=hi).contains(x));
        if mods.cmd { picks.extend(run) } else { picks = run.collect() }
    } else if !picks.remove(&r) {
        picks.insert(r);
    }
    let row = if picks.contains(&r) { Some(r) } else { picks.last().copied() };
    let (id, anchor) = (t.id, if mods.shift { anchor } else { r });
    let ol = &mut s.edit.ol;
    (ol.picks, ol.anchor, ol.pick_tab) = (picks, Some(anchor), Some(id));
    crate::edit::bookmarks::select(s, row);
    s.mark_dirty();
}

/// ⇧↑ and ⇧↓ on the outline: the run from the anchor to the listed row above or below the one
/// pressed last, as a Shift-click there picks it, the keyboard with it.
pub fn extend(s: &mut App, tx: &mut rune::Tx, down: bool) {
    let Some(t) = s.tab() else { return };
    let Some(end) = crate::edit::bookmarks::target(s).and_then(|p| t.ov.listed_at(p)) else { return };
    let Some(to) = (if down { end.checked_add(1) } else { end.checked_sub(1) }) else { return };
    let Some(r) = t.ov.shown.get(to).map(|&r| r as usize) else { return };
    press(s, r, rune::Mods { shift: true, ..rune::Mods::default() });
    tx.focus_when_shown(format!("o{to}"), true);
}

/// The rows picked together on the active tab (none: only the highlighted one is). Picks are
/// kept per tab: another tab's rows are other entries.
pub fn picks(s: &App) -> &std::collections::BTreeSet<usize> {
    static NONE: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    match s.tab() {
        Some(t) if s.edit.ol.pick_tab == Some(t.id) => &s.edit.ol.picks,
        _ => &NONE,
    }
}

/// Where a Shift run starts on the active tab: the row last pressed, while it's still what's
/// highlighted (rows picked, or its pin on this page); once the highlight follows the page
/// instead, a run starts from there, as VS Code's explorer follows the file shown.
fn anchor(s: &App) -> Option<usize> {
    let t = s.tab()?;
    let live = !picks(s).is_empty() || s.edit.ol.selected_at == Some((t.id, t.view.vis.current));
    s.edit.ol.anchor.filter(|_| live && s.edit.ol.pick_tab == Some(t.id))
}

/// Row `r` alone: no other row picked, a Shift run starting from it.
pub fn pick_one(s: &mut App, r: usize) {
    let id = s.tab().map(|t| t.id);
    let ol = &mut s.edit.ol;
    ol.picks.clear();
    (ol.anchor, ol.pick_tab) = (Some(r), id);
}

/// Esc on the outline: from several rows picked back to the one highlighted. False when there
/// weren't several (one looks as it would alone), so Esc goes on.
pub fn unpick(s: &mut App) -> bool {
    let n = picks(s).len();
    if n > 0 {
        s.edit.ol.picks.clear();
        s.mark_dirty();
    }
    n > 1
}

/// Rows folded away or filtered out are picked no more: nothing unseen goes with a Delete. The
/// entry acted on moves to the last row still picked, as a Ctrl-click taking one away moves it.
fn keep_listed(s: &mut App) {
    let Some(t) = s.edit.ol.pick_tab.and_then(|id| s.tabs.iter().find(|t| t.id == id)) else { return };
    let here = s.tab().is_some_and(|a| a.id == t.id);
    s.edit.ol.picks.retain(|&r| t.ov.shown.binary_search(&(r as u32)).is_ok());
    let last = s.edit.ol.picks.last().copied();
    if here && last.is_some() && s.edit.ol.selected.is_none_or(|r| !s.edit.ol.picks.contains(&r)) {
        crate::edit::bookmarks::select(s, last);
    }
}

/// Whether row `r` shows as picked; `listed` is the row the selection falls on otherwise.
pub fn picked(s: &App, r: usize, listed: bool) -> bool {
    let p = picks(s);
    if p.is_empty() { listed } else { p.contains(&r) }
}

/// The session keeps what the reader folded, per document.
fn remember(s: &mut App) {
    let Some(t) = s.tab() else { return };
    let f = crate::session::Folds { path: t.path.clone(), rows: t.outline.len(), changed: t.ov.changed(&t.outline) };
    s.folds.retain(|o| o.path != f.path);
    if !f.changed.is_empty() {
        s.folds.insert(0, f);
        s.folds.truncate(64);
    }
}

/// Rows read for a tab (the file opened): open as the file has them, or as the reader left them.
pub fn loaded(s: &mut App, tab: u64) {
    let folds = std::mem::take(&mut s.folds);
    if let Some(t) = s.tabs.iter_mut().find(|t| t.id == tab) {
        t.ov.rebuild(&t.outline, false);
        if let Some(f) = folds.iter().find(|f| f.path == t.path && f.rows == t.outline.len()) {
            t.ov.apply_changed(&t.outline, &f.changed);
        }
    }
    s.folds = folds;
}

/// Change the active tab's folding with `f`, and keep it.
fn fold(s: &mut App, what: &str, f: impl FnOnce(&[OutlineRow], &mut View)) {
    let t0 = rune::time::now();
    let Some((rows, v)) = tab_view(s) else { return };
    f(rows, v);
    remember(s);
    keep_listed(s);
    if s.trace {
        let n = s.tab().map_or(0, |t| t.ov.shown.len());
        eprintln!("trace: {:>7.1} ms outline {what}: {n} rows listed in {:.3} ms", crate::app::process_ms(), t0.elapsed().as_secs_f64() * 1000.0);
    }
    s.mark_dirty();
}

/// Fold or unfold row `r` (with `all`, everything below it too).
pub fn toggle(s: &mut App, r: usize, all: bool) {
    fold(s, if all { "fold all below" } else { "fold" }, |rows, v| v.toggle(rows, r, all));
}

/// Fold or unfold row `r` (with `all`, everything below it too).
pub fn set(s: &mut App, r: usize, open: bool, all: bool) {
    let what = match (open, all) {
        (true, false) => "unfold",
        (false, false) => "fold",
        (true, true) => "unfold all below",
        (false, true) => "fold all below",
    };
    fold(s, what, |rows, v| v.set(rows, r, open, all));
}

pub fn set_all(s: &mut App, open: bool) {
    fold(s, if open { "expand all" } else { "collapse all" }, |rows, v| v.set_all(rows, open));
}

pub fn has_folds(s: &App) -> bool {
    s.tab().is_some_and(|t| t.ov.nested)
}

/// The filter field: shown (and focused) for the active tab; another tab's filter goes.
pub fn filter_open(s: &mut App, tx: &mut rune::Tx) {
    let Some(id) = s.tab().map(|t| t.id) else { return };
    if s.edit.ol.filter_tab != Some(id) {
        if let Some(old) = s.edit.ol.filter_tab.and_then(|o| s.tabs.iter_mut().find(|t| t.id == o)) {
            old.ov.set_filter(&old.outline, "");
        }
        keep_listed(s);
        s.edit.ol.filter = rune::TextEdit::default();
        s.edit.ol.filter_tab = Some(id);
    }
    crate::edit::show_panel(s, crate::edit::Panel::Outline);
    tx.focus("outline-filter", true);
    s.mark_dirty();
}

pub fn filtering(s: &App) -> bool {
    s.tab().is_some_and(|t| s.edit.ol.filter_tab == Some(t.id))
}

/// What's typed in the filter, applied.
pub fn filter_changed(s: &mut App) {
    let t0 = rune::time::now();
    let text = std::mem::take(&mut s.edit.ol.filter.text);
    if let Some((rows, v)) = tab_view(s) {
        v.set_filter(rows, &text);
    }
    keep_listed(s);
    s.edit.ol.filter.text = text;
    if s.trace {
        let n = s.tab().map_or(0, |t| t.ov.shown.len());
        eprintln!("trace: {:>7.1} ms outline filter {:?}: {n} rows in {:.3} ms", crate::app::process_ms(), s.edit.ol.filter.text, t0.elapsed().as_secs_f64() * 1000.0);
    }
    s.mark_dirty();
}

/// Return in the filter: to the first match.
pub fn filter_jump(s: &mut App) {
    let Some(t) = s.tab() else { return };
    let Some(r) = t.ov.first_match() else { return };
    activate(s, r);
}

/// Esc in the filter: cleared and gone, the list as the folding has it.
pub fn filter_close(s: &mut App, tx: &mut rune::Tx) {
    if let Some((rows, v)) = tab_view(s) {
        v.set_filter(rows, "");
    }
    keep_listed(s);
    s.edit.ol.filter = rune::TextEdit::default();
    s.edit.ol.filter_tab = None;
    if s.trace {
        eprintln!("trace: {:>7.1} ms outline filter cleared: {} rows", crate::app::process_ms(), s.tab().map_or(0, |t| t.ov.shown.len()));
    }
    tx.focus("sidebar-list", false);
    s.mark_dirty();
}
