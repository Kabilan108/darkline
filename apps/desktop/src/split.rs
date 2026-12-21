//! Split View: two panes in the window, each showing a tab, or one document twice through two
//! views of it. The focused pane's tab is the active tab and its camera is `tab.view`, so the
//! toolbar, sidebar, find and tools act on it as they always have; the other pane's camera is
//! that tab's `second` (one document split against itself) or the other tab's own `view`.
//! Scrolling can be locked between the panes in page units (`pos`, `follow`); holding ⌥ (Alt)
//! moves one pane alone, and letting go locks the new offset. The unfocused pane isn't dimmed:
//! Compare reads colours across the two.

use crate::app::App;
use crate::layout::{GAP, Layout};
use crate::tab::View;
use reader_i18n::t;
use rune::{Cursor, Drag, El, Icon, Phase, PointerPress, Tx, col, el, icon, row, text};
use rune_kit::shell::SidebarRow;
use rune_kit::{Button, ButtonVariant, ControlSize, IconButton, IconButtonVariant, Kit};
use rune_theme_opencode::icons as ic;

/// A pane's header, the divider's line and the grip over it, and the sync button on it, in
/// points.
pub const HEADER: f32 = 28.0;
const LINE: f32 = 1.0;
const GRIP: f32 = 8.0;
/// The sync button's hit area, and the small icon button drawn at its middle.
const BUTTON: f32 = 28.0;
const BUTTON_FACE: f32 = 20.0;
/// The narrowest pane side by side and the shortest stacked; a window without room for two
/// shows the focused pane alone.
const MIN_W: f32 = 280.0;
const MIN_H: f32 = 200.0;

static LINKED: Icon = Icon {
    name: "split-linked",
    view: 16.0,
    body: r#"<path d="M6.5 9.5L9.5 6.5M7 4.5L8.75 2.75a2.47 2.47 0 0 1 3.5 3.5L10.5 8M5.5 8L3.75 9.75a2.47 2.47 0 0 0 3.5 3.5L9 11.5" fill="none" stroke="currentColor" stroke-linecap="round"/>"#,
};
static UNLINKED: Icon = Icon {
    name: "split-unlinked",
    view: 16.0,
    body: r#"<path d="M7 4.5L8.75 2.75a2.47 2.47 0 0 1 3.5 3.5L10.5 8M5.5 8L3.75 9.75a2.47 2.47 0 0 0 3.5 3.5L9 11.5M2 5.5H4M5.5 2V4M14 10.5H12M10.5 14V12" fill="none" stroke="currentColor" stroke-linecap="round"/>"#,
};

pub struct Split {
    /// The left (top) and right (bottom) panes' tabs, by id: the same twice for one document
    /// split against itself; none on the right while the chooser is up.
    pub sides: [Option<u64>; 2],
    /// The focused pane: its tab is the active one.
    pub focus: usize,
    pub stacked: bool,
    /// The left (top) pane's share of the room.
    pub ratio: f32,
    pub sync: Option<Lock>,
    /// ⌥ is down while synced: input moves one pane alone; `adjusted` once it did.
    pub adjusting: bool,
    pub adjusted: bool,
    /// The chooser's highlighted row (`choices`).
    pub pick: usize,
    /// The pane header under the pointer (its × shows).
    pub hover: Option<usize>,
    /// The ratio when the divider's drag started.
    drag_from: f32,
    /// The split is a comparison (compare.rs): left old, right new. And the chooser was opened by
    /// Compare With…: what it picks is old, so it goes left.
    pub compare: bool,
    pub compare_pick: bool,
}

impl Split {
    fn new(left: u64, right: Option<u64>) -> Self {
        Self { sides: [Some(left), right], focus: 0, stacked: false, ratio: 0.5, sync: None, adjusting: false, adjusted: false, pick: 0, hover: None, drag_from: 0.5, compare: false, compare_pick: false }
    }

    pub fn choosing(&self) -> bool {
        self.sides[1].is_none()
    }

    /// One document in both panes.
    pub fn same(&self) -> bool {
        self.sides[0] == self.sides[1]
    }
}

/// The locked offset, right (bottom) less left (top): `d` in pages, `dx` in page widths.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lock {
    pub d: f32,
    pub dx: f32,
}

/// Where a pane is: the content point at its centre, as a page index plus how far down its row
/// it is (`at`: 3.25 is a quarter of the way down page 4, its gap below counted in), and how far
/// across its page (`fx`). Pages count one each whatever their size or zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pos {
    pub at: f32,
    pub fx: f32,
}

/// The position of a view with this layout and scroll.
pub fn pos(l: &Layout, scroll: [f32; 2], viewport: [f32; 2]) -> Option<Pos> {
    if l.is_empty() {
        return None;
    }
    let (x, y) = (scroll[0] + viewport[0] * 0.5, scroll[1] + viewport[1] * 0.5);
    // The row there, or in a gap the one above it.
    let i = l.row_tops.partition_point(|t| *t <= y).saturating_sub(1);
    let row = l.row_of(i);
    let f = (y - l.row_tops[i]) / (l.row_bottoms[i] - l.row_tops[i] + GAP);
    let p = l.page_at_point(reader_core::Point::new(x, y));
    let fx = (x - l.lefts[p]) / (l.sizes[p].w * l.zoom).max(1.0);
    Some(Pos { at: row.start as f32 + f * row.len() as f32, fx })
}

/// The scroll that puts `to` at a view's centre, clamped to its pages (the view's own edges
/// and centring apply after, in `View::apply_scroll`).
pub fn scroll_for(l: &Layout, to: Pos, viewport: [f32; 2]) -> [f32; 2] {
    let n = l.len();
    let at = to.at.clamp(0.0, n as f32);
    let p = (at.floor() as usize).min(n - 1);
    let row = l.row_of(p);
    let f = (at - row.start as f32) / row.len() as f32;
    let y = l.row_tops[p] + f * (l.row_bottoms[p] - l.row_tops[p] + GAP);
    let x = l.lefts[p] + to.fx * l.sizes[p].w * l.zoom;
    [x - viewport[0] * 0.5, y - viewport[1] * 0.5]
}

/// The lock for two panes where they are now.
pub fn lock(left: Pos, right: Pos) -> Lock {
    Lock { d: right.at - left.at, dx: right.fx - left.fx }
}

/// Where the other pane goes when the pane on `side` is at `lead`.
pub fn follow(lead: Pos, lock: Lock, side: usize) -> Pos {
    let k = if side == 0 { 1.0 } else { -1.0 };
    Pos { at: lead.at + k * lock.d, fx: lead.fx + k * lock.dx }
}

/// The split is on screen: the active tab is one of its panes.
pub fn shown(s: &App) -> bool {
    s.split.as_ref().is_some_and(|sp| s.tab().is_some_and(|t| sp.sides[sp.focus] == Some(t.id)))
}

/// Too narrow (or, stacked, too short) for two panes: the focused one shows alone.
pub fn narrow(s: &App) -> bool {
    let Some(sp) = &s.split else { return false };
    if sp.stacked { s.canvas[1] < 2.0 * MIN_H + LINE } else { s.canvas[0] < 2.0 * MIN_W + LINE }
}

/// Both panes on screen.
pub fn two(s: &App) -> bool {
    shown(s) && !narrow(s)
}

/// The chooser is up in the right pane.
pub fn choosing(s: &App) -> bool {
    shown(s) && s.split.as_ref().is_some_and(Split::choosing)
}

/// The other pane: its tab's index, and whether it shows that tab's second view (one document
/// split against itself, the active tab).
pub fn other(s: &App) -> Option<(usize, bool)> {
    let sp = s.split.as_ref().filter(|_| shown(s))?;
    let id = sp.sides[1 - sp.focus]?;
    let i = s.tabs.iter().position(|t| t.id == id)?;
    let second = i == s.active;
    (!second || s.tabs[i].second.is_some()).then_some((i, second))
}

pub fn other_view(s: &App) -> Option<(&crate::tab::Tab, &View)> {
    let (i, second) = other(s)?;
    let t = &s.tabs[i];
    Some((t, if second { t.second.as_ref()? } else { &t.view }))
}

pub fn other_view_mut(s: &mut App) -> Option<&mut View> {
    let (i, second) = other(s)?;
    let t = &mut s.tabs[i];
    if second { t.second.as_mut() } else { Some(&mut t.view) }
}

/// The size of the pane showing tab `id`'s own view, when it's the other pane.
pub fn viewport_of(s: &App, id: u64) -> Option<[f32; 2]> {
    let (i, second) = other(s)?;
    (!second && s.tabs[i].id == id).then(|| s.tabs[i].view.viewport)
}

/// The two panes' view sizes in a canvas of `canvas`: the left (top) one `ratio` of the room,
/// neither under the minimum, each less its header.
pub(crate) fn pane_sizes(canvas: [f32; 2], sp: &Split) -> [[f32; 2]; 2] {
    let (along, across, min) = if sp.stacked { (canvas[1], canvas[0], MIN_H) } else { (canvas[0], canvas[1], MIN_W) };
    let room = (along - LINE).max(0.0);
    let a = (room * sp.ratio).round().clamp(min.min(room * 0.5), (room - min).max(room * 0.5));
    let b = room - a;
    if sp.stacked { [[across, a - HEADER], [across, b - HEADER]] } else { [[a, across - HEADER], [b, across - HEADER]] }
}

/// The focused pane's view size for a saved split in a canvas of `canvas` (before the first
/// layout, for the first page's renders).
pub fn guess(canvas: [f32; 2], saved: &crate::session::SavedSplit) -> [f32; 2] {
    let mut sp = Split::new(0, Some(1));
    (sp.stacked, sp.ratio) = (saved.stacked, saved.ratio);
    let narrow = if sp.stacked { canvas[1] < 2.0 * MIN_H + LINE } else { canvas[0] < 2.0 * MIN_W + LINE };
    if narrow { [canvas[0], canvas[1] - HEADER] } else { pane_sizes(canvas, &sp)[saved.focus.min(1)] }
}

/// A pane's view size while both show: the focused one's, or the other's.
pub fn pane_viewport(s: &App, focused: bool) -> Option<[f32; 2]> {
    let sp = s.split.as_ref().filter(|_| two(s))?;
    Some(pane_sizes(s.canvas, sp)[if focused { sp.focus } else { 1 - sp.focus }])
}

/// Give each view the size of its pane and fit it there: after the split starts, ends,
/// changes or the window resizes.
pub fn arrange(s: &mut App) {
    let canvas = s.canvas;
    if canvas[0] <= 0.0 {
        return;
    }
    let sizes = s.split.as_ref().map(|sp| (sp.focus, pane_sizes(canvas, sp)));
    let (two, shown) = (two(s), shown(s));
    s.viewport = match sizes {
        Some((focus, sizes)) if two => sizes[focus],
        _ if shown => [canvas[0], canvas[1] - HEADER],
        _ => canvas,
    };
    if let Some((focus, sizes)) = sizes.filter(|_| two)
        && let Some(v) = other_view_mut(s)
    {
        v.viewport = sizes[1 - focus];
    }
    s.refit_views();
    crate::tiles::sync(s);
}

/// Focus the other pane, and nothing else: its tab becomes the active one (or, for one
/// document, its two views change places). False when there's no other pane.
fn swap(s: &mut App) -> bool {
    let Some((i, second)) = other(s) else { return false };
    if second {
        let t = &mut s.tabs[i];
        if let Some(v) = t.second.as_mut() {
            std::mem::swap(&mut t.view, v);
        }
    } else {
        s.active = i;
    }
    if let Some(sp) = &mut s.split {
        sp.focus = 1 - sp.focus;
    }
    s.viewport = s.tabs[s.active].view.viewport;
    true
}

/// Run `f` on the other pane, as if it were focused (input the other pane takes without
/// being focused: a scroll, a pinch, the pointer over a link).
pub fn with_other<R>(s: &mut App, f: impl FnOnce(&mut App) -> R) -> Option<R> {
    if !swap(s) {
        return None;
    }
    // The session isn't saved with the panes swapped: after.
    s.in_other = Some(false);
    let r = f(s);
    swap(s);
    if s.in_other.take() == Some(true) {
        s.mark_dirty();
    }
    Some(r)
}

/// Input to the pane on `side` (`None`: the only one): the focused pane takes it as ever, the
/// other through `with_other`.
pub fn route<R: Default>(s: &mut App, side: Option<usize>, f: impl FnOnce(&mut App) -> R) -> R {
    match (side, &s.split) {
        (Some(side), Some(sp)) if sp.focus != side && other(s).is_some() => with_other(s, f).unwrap_or_default(),
        _ => f(s),
    }
}

/// A click in the pane on `side`: it takes the focus, and the click still acts. In the left
/// pane while the chooser is up, it cancels the split.
pub fn pressed(s: &mut App, side: Option<usize>) {
    // A press ends a wheel's glide where it is, in either pane.
    if let Some(t) = s.tab_mut() {
        t.view.stop_notch();
    }
    if let Some(v) = other_view_mut(s) {
        v.stop_notch();
    }
    let Some(side) = side else { return };
    if choosing(s) && side == 0 {
        separate(s);
        return;
    }
    focus(s, side);
}

/// Focus the pane on `side`: the toolbar, sidebar and find follow it.
pub fn focus(s: &mut App, side: usize) {
    let Some(sp) = &s.split else { return };
    if sp.focus == side || !shown(s) {
        return;
    }
    let same = sp.same();
    if !swap(s) {
        return;
    }
    s.reveal_tab = true;
    s.goto_open = false;
    crate::edit::bookmarks::clear_selection(s);
    crate::edit::sync_panel(s);
    // Find searches the focused document: one document keeps it open.
    if !same {
        s.search_open = false;
    }
    s.mark_dirty();
}

/// The tab strip (or ⌃Tab) picked tab `i`: one of the split's tabs brings the split back with
/// that pane focused. True when it did.
pub fn activated(s: &mut App, i: usize) -> bool {
    let Some(sp) = &s.split else { return false };
    let id = s.tabs[i].id;
    if shown(s) && sp.sides[1 - sp.focus] == Some(id) {
        focus(s, 1 - sp.focus);
        return true;
    }
    if let Some(side) = sp.sides.iter().position(|t| *t == Some(id))
        && !shown(s)
    {
        s.active = i;
        if let Some(sp) = &mut s.split
            && !sp.same()
        {
            sp.focus = side;
        }
        s.reveal_tab = true;
        s.search_open = false;
        s.goto_open = false;
        crate::edit::bookmarks::clear_selection(s);
        crate::edit::sync_panel(s);
        crate::tiles::let_go(s);
        arrange(s);
        s.mark_dirty();
        return true;
    }
    false
}

/// Another tab became active, outside the split: the split waits (hidden) and the tab gets
/// the whole canvas.
pub fn left(s: &mut App) {
    if s.split.is_some() && !shown(s) {
        arrange(s);
    }
}

/// ⌃Tab from the left pane of one document split against itself: the right pane. True when
/// it did.
pub fn step(s: &mut App, forward: bool) -> bool {
    match &s.split {
        Some(sp) if shown(s) && sp.same() && !sp.choosing() && (sp.focus == 0) == forward => {
            focus(s, 1 - sp.focus);
            true
        }
        _ => false,
    }
}

/// View ▸ Split View: split the active tab, the chooser in the new pane; while split, the
/// panes go back to being tabs.
pub fn toggle(s: &mut App) {
    if shown(s) {
        separate(s);
        return;
    }
    let Some(id) = s.tab().map(|t| t.id) else { return };
    end_hidden(s);
    s.split = Some(Split::new(id, None));
    arrange(s);
    s.mark_dirty();
}

/// View ▸ Compare With…: the chooser, whose pick is old (left) against the current tab (new).
/// Split with two documents already, the comparison starts.
pub fn compare_with(s: &mut App) {
    if shown(s) && s.split.as_ref().is_some_and(|sp| !sp.choosing() && !sp.same()) {
        crate::compare::begin(s);
        return;
    }
    if shown(s) {
        separate(s);
    }
    let Some(id) = s.tab().map(|t| t.id) else { return };
    end_hidden(s);
    let mut sp = Split::new(id, None);
    sp.compare_pick = true;
    s.split = Some(sp);
    arrange(s);
    s.mark_dirty();
}

/// A tab's right-click ▸ Compare with Current Tab: that tab old (left), the current one new.
pub fn compare_tab(s: &mut App, id: u64) {
    if s.tab().is_some_and(|t| t.id == id) {
        return;
    }
    open_with(s, id);
    swap_sides(s);
    crate::compare::begin(s);
}

/// A split another tab holds while it's hidden ends when a new one starts.
fn end_hidden(s: &mut App) {
    if s.split.is_some() && !shown(s) {
        drop_second(s);
        s.split = None;
    }
}

/// A tab's right-click ▸ Open in Split View: the active tab on the left, this one on the right.
pub fn open_with(s: &mut App, id: u64) {
    // A Start tab has no pages to show beside another's.
    let Some(active) = s.tab().filter(|t| !t.start).map(|t| t.id) else { return };
    if s.tabs.iter().any(|t| t.id == id && t.start) {
        return;
    }
    if active == id {
        toggle(s);
        return;
    }
    if shown(s) {
        separate(s);
    }
    end_hidden(s);
    s.split = Some(Split::new(active, None));
    if let Some(i) = s.tabs.iter().position(|t| t.id == id) {
        adopt(s, i, false);
    }
}

/// The chooser picked tab `i` (an open tab, or a file opened from it into a new tab): it fills
/// the right pane, next to the left one in the strip; `focused` moves the focus there.
pub fn adopt(s: &mut App, i: usize, focused: bool) {
    let Some(left) = s.split.as_ref().and_then(|sp| sp.sides[0]) else { return };
    let id = s.tabs[i].id;
    if id == left {
        pick_this(s);
        return;
    }
    if let Some(sp) = &mut s.split {
        sp.sides[1] = Some(id);
        sp.sync = None;
    }
    // Next to the left pane's tab.
    if let (Some(from), Some(at)) = (s.tabs.iter().position(|t| t.id == id), s.tabs.iter().position(|t| t.id == left)) {
        let to = if from > at { at + 1 } else { at };
        // Pairing views must not implicitly move a document into another course.
        if s.tabs[from].group == s.tabs[at].group {
            s.reorder_tab(from, to);
        }
    }
    if focused {
        swap(s);
    }
    arrange(s);
    // Two documents start as the last such split was left.
    if s.sync_two {
        relock(s);
    }
    // Compare With…: what was picked is old, so it goes left, and the comparison starts.
    if s.split.as_ref().is_some_and(|sp| sp.compare_pick) {
        if let Some(sp) = &mut s.split {
            sp.compare_pick = false;
        }
        swap_sides(s);
        crate::compare::begin(s);
    }
    s.mark_dirty();
}

/// The chooser's This Document: a second view of the left pane's document, at its page.
pub fn pick_this(s: &mut App) {
    let scale = s.scale;
    let Some(tab) = s.tab_mut() else { return };
    if tab.doc.is_none() {
        return;
    }
    let w = &tab.view;
    let mut v = crate::tab::new_view(w.page_theme);
    (v.layout, v.fit, v.scroll, v.cover, v.r2l, v.current, v.placed, v.viewport) = (w.layout.clone(), w.fit, w.scroll, w.cover, w.r2l, w.current, w.placed, w.viewport);
    v.apply_scroll(v.viewport, scale);
    tab.second = Some(v);
    let id = tab.id;
    if let Some(sp) = &mut s.split {
        sp.sides[1] = Some(id);
        sp.sync = None;
    }
    swap(s);
    arrange(s);
    s.mark_dirty();
}

/// A link's right-click ▸ Open in Split View: its target in the other pane, as a second view
/// of this document (splitting first).
pub fn open_link(s: &mut App, page: usize, top: Option<f32>) {
    let Some(id) = s.tab().map(|t| t.id) else { return };
    let same = s.split.as_ref().is_some_and(|sp| shown(s) && sp.same() && !sp.choosing());
    if !same {
        if shown(s) {
            separate(s);
        }
        end_hidden(s);
        s.split = Some(Split::new(id, None));
        pick_this(s);
        // Focus stays where the link was.
        swap(s);
    }
    // The other pane moves alone, and the panes lock again where they then are.
    let synced = s.split.as_ref().is_some_and(|sp| sp.sync.is_some());
    if let Some(sp) = &mut s.split {
        sp.adjusting = true;
    }
    with_other(s, |s| crate::nav::jump(s, |s| s.go_to_page(page, top)));
    if let Some(sp) = &mut s.split {
        sp.adjusting = false;
        sp.adjusted = false;
    }
    if synced {
        relock(s);
    }
}

/// A file opened while the chooser is up goes into its pane. True when it did.
pub fn into_chooser(s: &mut App, i: usize) -> bool {
    if !choosing(s) {
        return false;
    }
    adopt(s, i, true);
    true
}

/// The rows the chooser offers: the other open tabs, then This Document.
fn choices(s: &App) -> Vec<Option<u64>> {
    let left = s.tab().map(|t| t.id);
    let mut v: Vec<Option<u64>> = s.tabs.iter().filter(|t| Some(t.id) != left && !t.start).map(|t| Some(t.id)).collect();
    let comparing = s.split.as_ref().is_some_and(|sp| sp.compare_pick);
    if s.tab().is_some_and(|t| t.doc.is_some()) && !comparing {
        v.push(None);
    }
    v
}

fn choose(s: &mut App, c: Option<u64>) {
    match c {
        None => pick_this(s),
        Some(id) => {
            if let Some(i) = s.tabs.iter().position(|t| t.id == id) {
                adopt(s, i, true);
            }
        }
    }
}

/// ↑ and ↓ in the chooser: the highlight to the row before or after, round the ends.
pub fn chooser_step(s: &mut App, forward: bool) {
    let n = choices(s).len();
    if let Some(sp) = &mut s.split
        && n > 0
    {
        sp.pick = if forward { (sp.pick + 1) % n } else { (sp.pick + n - 1) % n };
    }
}

/// Return in the chooser: the highlighted row.
pub fn chooser_pick(s: &mut App) {
    let all = choices(s);
    if let Some(&c) = s.split.as_ref().and_then(|sp| all.get(sp.pick.min(all.len().saturating_sub(1)))) {
        choose(s, c);
    }
}

/// Drop the second view of a document split against itself (the focused one stays).
fn drop_second(s: &mut App) {
    if let Some(sp) = &s.split
        && sp.same()
        && let Some(id) = sp.sides[0]
        && let Some(t) = s.tabs.iter_mut().find(|t| t.id == id)
    {
        t.second = None;
    }
}

/// Separate Views: the split ends and its tabs stay open; the focused one fills the canvas.
pub fn separate(s: &mut App) {
    if s.split.is_none() {
        return;
    }
    drop_second(s);
    s.split = None;
    arrange(s);
    s.mark_dirty();
}

/// Close the pane on `side`: its tab closes (only the view, for one document split against
/// itself) and the other pane takes the canvas.
pub fn close_pane(s: &mut App, side: usize) {
    let Some(sp) = &s.split else { return };
    if sp.choosing() || sp.same() {
        if sp.focus == side {
            swap(s);
        }
        separate(s);
        return;
    }
    if let Some(id) = sp.sides[side] {
        s.close_tab_id(id);
    }
}

/// File ▸ Close Tab (⌘W): while split, the focused pane. True when it did.
pub fn close_focused(s: &mut App) -> bool {
    match &s.split {
        Some(sp) if shown(s) => {
            close_pane(s, sp.focus);
            true
        }
        _ => false,
    }
}

/// Tab `id` is closing: if it's in the split, the split ends; the tab of its other pane, which
/// stays active.
pub fn closing(s: &mut App, id: u64) -> Option<u64> {
    let sp = s.split.as_ref()?;
    let side = sp.sides.iter().position(|t| *t == Some(id))?;
    let keep = sp.sides[1 - side].filter(|k| *k != id);
    s.split = None;
    keep
}

pub fn swap_sides(s: &mut App) {
    let Some(sp) = &mut s.split else { return };
    if sp.choosing() {
        return;
    }
    sp.sides.swap(0, 1);
    sp.focus = 1 - sp.focus;
    sp.ratio = 1.0 - sp.ratio;
    if let Some(l) = &mut sp.sync {
        *l = Lock { d: -l.d, dx: -l.dx };
    }
    // Comparing: old and new swap with the sides, and the comparison runs again.
    s.compare = None;
    // The tabs in the strip in the panes' order.
    if let Some([Some(l), Some(r)]) = s.split.as_ref().map(|sp| sp.sides)
        && let (Some(li), Some(ri)) = (s.tabs.iter().position(|t| t.id == l), s.tabs.iter().position(|t| t.id == r))
        && ri < li
        && s.tabs[ri].group == s.tabs[li].group
    {
        s.reorder_tab(ri, li);
    }
    arrange(s);
    s.mark_dirty();
}

pub fn toggle_stacked(s: &mut App) {
    let Some(sp) = &mut s.split else { return };
    sp.stacked = !sp.stacked;
    arrange(s);
    s.mark_dirty();
}

pub fn synced(s: &App) -> bool {
    s.split.as_ref().is_some_and(|sp| sp.sync.is_some())
}

/// The panes' positions, left (top) then right (bottom).
fn positions(s: &App) -> Option<[Pos; 2]> {
    let sp = s.split.as_ref()?;
    let tab = s.tab()?;
    let mine = pos(&tab.view.layout, tab.view.scroll, s.viewport)?;
    let (_, v) = other_view(s)?;
    let theirs = pos(&v.layout, v.scroll, v.viewport)?;
    Some(if sp.focus == 0 { [mine, theirs] } else { [theirs, mine] })
}

/// Lock the panes where they are now.
fn relock(s: &mut App) {
    let p = positions(s);
    if let (Some(sp), Some([a, b])) = (&mut s.split, p) {
        sp.sync = Some(lock(a, b));
    }
}

/// The sync button, View ▸ Sync Scrolling: lock the panes as they are, or let them go.
pub fn toggle_sync(s: &mut App) {
    let Some(sp) = &mut s.split else { return };
    if sp.choosing() {
        return;
    }
    let same = sp.same();
    if sp.sync.take().is_none() {
        relock(s);
        crate::compare::realign(s);
    }
    if !same {
        s.sync_two = synced(s);
    }
    s.mark_dirty();
}

/// Match Pages: the other pane to the focused one's page and place, locked there.
pub fn match_pages(s: &mut App) {
    let Some(sp) = &mut s.split else { return };
    if sp.choosing() {
        return;
    }
    let same = sp.same();
    sp.sync = Some(Lock::default());
    sp.adjusting = false;
    if !same {
        s.sync_two = true;
    }
    moved(s);
    crate::tiles::sync(s);
    s.mark_dirty();
}

/// The focused pane moved (a scroll, keys, a jump, Back/Forward): while synced the other
/// follows by the locked offset, stopping at its ends with the offset kept and never
/// stretching. While ⌥ is down it stays. True when its pages in view changed (the view
/// rebuilds).
pub fn moved(s: &mut App) -> bool {
    let followed = follow_moved(s);
    // Comparing: the change map's viewport box follows the new pane.
    crate::compare::place_box(s);
    followed
}

fn follow_moved(s: &mut App) -> bool {
    let Some(sp) = &mut s.split else { return false };
    let Some(lock) = sp.sync else { return false };
    if sp.adjusting {
        sp.adjusted = true;
        return false;
    }
    // Comparing, once aligned: by matched content, not an offset.
    if let Some(followed) = crate::compare::follow(s) {
        return followed;
    }
    let Some(sp) = &s.split else { return false };
    let side = sp.focus;
    let Some(lead) = s.tab().and_then(|t| pos(&t.view.layout, t.view.scroll, s.viewport)) else { return false };
    let scale = s.scale;
    let Some(v) = other_view_mut(s) else { return false };
    if v.layout.is_empty() {
        return false;
    }
    let vp = v.viewport;
    let to = follow(lead, lock, side);
    v.scroll = scroll_for(&v.layout, to, vp);
    v.over = [0.0, 0.0];
    v.apply_scroll(vp, scale);
    v.show_bars();
    let changed = crate::tiles::vis_key(v, vp, scale) != v.vis;
    if s.trace
        && let Some((_, v)) = other_view(s)
        && let Some(now) = pos(&v.layout, v.scroll, v.viewport)
    {
        eprintln!("trace: split pane {side} at {:.3} leads, the other to {:.3}, at {:.3}", lead.at, to.at, now.at);
    }
    changed
}

/// The focused pane zoomed by `factor` (a zoom step, a set zoom, a pinch): while synced the
/// other scales by as much about its centre, then follows.
pub fn zoomed(s: &mut App, factor: f32) {
    if !synced(s) || s.split.as_ref().is_some_and(|sp| sp.adjusting) || (factor - 1.0).abs() < 1e-4 {
        return;
    }
    let scale = s.scale;
    if let Some(v) = other_view_mut(s)
        && !v.layout.is_empty()
    {
        let vp = v.viewport;
        v.fit = crate::tab::Fit::None;
        v.zoom_to(v.layout.zoom * factor, [vp[0] * 0.5, vp[1] * 0.5], vp, scale);
    }
    moved(s);
}

/// A change the other pane takes too while synced (a fit, pages per row, Cover Page Alone):
/// `f` on it, then it follows.
pub fn also(s: &mut App, f: impl FnOnce(&mut App)) {
    if !synced(s) || s.following || s.split.as_ref().is_some_and(|sp| sp.adjusting) {
        return;
    }
    s.following = true;
    with_other(s, f);
    s.following = false;
    moved(s);
}

/// ⌥ (Alt) went down or up: while synced it moves one pane alone, and letting go locks the
/// panes where they are. True when the sync button changes.
pub fn alt(s: &mut App, down: bool) -> bool {
    let Some(sp) = &mut s.split else { return false };
    let adjusting = down && sp.sync.is_some();
    if adjusting == sp.adjusting {
        return false;
    }
    sp.adjusting = adjusting;
    if !adjusting && std::mem::take(&mut sp.adjusted) {
        // Comparing: no offset is kept, the alignment is the truth; the other pane glides back.
        if crate::compare::active(s) {
            crate::compare::realign(s);
        } else {
            relock(s);
        }
    }
    true
}

/// The other pane's settling, as `app::poll` does the focused one's: a wheel zoom that paused,
/// pages that moved to a new layout.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    if !two(s) {
        return false;
    }
    with_other(s, |s| crate::app::settle(s, tx)).unwrap_or(false)
}

/// A tab dragged off the strip, over the canvas: its outer thirds offer to split.
pub fn tear_move(s: &mut App, at: [f32; 2], torn: bool) {
    let side = (torn && s.tab().is_some_and(|t| t.doc.is_some())).then(|| edge(s, at)).flatten();
    s.split_drop = side;
}

/// The tab dropped: on an edge, it opens in a split on that side, beside the tab shown before
/// it (the press selected the dragged tab).
pub fn tear_out(s: &mut App, id: &str, at: Option<[f32; 2]>) {
    let side = at.and_then(|at| edge(s, at)).filter(|_| s.split_drop.is_some());
    s.split_drop = None;
    let (Some(side), Ok(id)) = (side, id.parse::<u64>()) else { return };
    let beside = if s.tab().is_some_and(|t| t.id == id) { s.prev_tab } else { s.tab().map(|t| t.id) };
    let Some(i) = beside.filter(|b| *b != id).and_then(|b| s.tabs.iter().position(|t| t.id == b && !t.start)) else { return };
    s.activate(i);
    open_with(s, id);
    if side == 0 {
        swap_sides(s);
    }
}

/// Which outer third of the canvas window point `at` is over.
fn edge(s: &App, at: [f32; 2]) -> Option<usize> {
    let (x, y) = (at[0] - s.canvas_at[0], at[1] - s.canvas_at[1]);
    let [w, h] = s.canvas;
    if y < 0.0 || y > h || x < 0.0 || x > w {
        return None;
    }
    if x < w / 3.0 {
        Some(0)
    } else if x > w * 2.0 / 3.0 {
        Some(1)
    } else {
        None
    }
}

/// The half a dragged tab would open in, tinted.
pub fn drop_tint(s: &App, k: &Kit) -> Option<El> {
    let side = s.split_drop?;
    let [w, h] = s.canvas;
    let x = if side == 0 { 0.0 } else { w * 0.5 };
    Some(
        col()
            .key("split-drop")
            .absolute(x, 0.0)
            .size(w * 0.5, h)
            .fill(k.c.bg_accent.alpha(0.12))
            .center()
            .child(text(t::open_in_split_view()).font(k.ty.ui_medium).color(k.c.text_accent)),
    )
}

/// The split's menu: on a pane's header or the divider, by right-click.
pub fn menu(s: &mut App, p: PointerPress, _tx: &mut Tx) {
    use crate::own_menu::{Item, Rows};
    let Some(sp) = &s.split else { return };
    // While a pane is choosing its document, only what doesn't need two documents.
    let both = !sp.choosing();
    let (first, second) = if sp.stacked { (t::close_top_pane(), t::close_bottom_pane()) } else { (t::close_left_pane(), t::close_right_pane()) };
    let stack = if sp.stacked { Item::new("stack", t::side_by_side()).icon(&ic::SPLIT) } else { Item::new("stack", t::stack_top_and_bottom()).icon(&ic::LAYOUT_BOTTOM) };
    let rows = Rows::new()
        .item_if(both, Item::new("sync", t::sync_scrolling()).icon(&LINKED).checked(sp.sync.is_some()))
        .item_if(both, Item::new("match", t::match_pages()))
        .item_if(sp.compare, Item::new("stop-compare", t::stop_comparing()).icon(&ic::OUTLINE_PAIR))
        .item_if(!sp.compare && both && !sp.same(), Item::new("compare", t::compare()).icon(&ic::OUTLINE_PAIR))
        .group()
        .item_if(both, Item::new("swap", t::swap_sides()))
        .item(stack)
        .group()
        .item(Item::new("separate", t::separate_views()))
        .item(Item::new("close-0", first).icon(&ic::CLOSE))
        .item(Item::new("close-1", second).icon(&ic::CLOSE))
        .done();
    crate::own_menu::open(s, t::separate_views(), rows, p, |s, picked, _| match picked {
        "sync" => toggle_sync(s),
        "match" => match_pages(s),
        "compare" => crate::compare::begin(s),
        "stop-compare" => crate::compare::stop(s),
        "swap" => swap_sides(s),
        "stack" => toggle_stacked(s),
        "separate" => separate(s),
        "close-0" => close_pane(s, 0),
        "close-1" => close_pane(s, 1),
        _ => {}
    });
}

/// What the sync button's tooltip says: and how far apart the panes are, when they are.
fn sync_help(sp: &Split) -> String {
    if sp.compare && sp.sync.is_some() {
        return t::synced_by_content().to_string();
    }
    let Some(l) = sp.sync else { return t::sync_scrolling().to_string() };
    let n = l.d.round();
    if n == 0.0 {
        return t::sync_scrolling().to_string();
    }
    let count = n.abs() as u64;
    let ahead = match (sp.stacked, n > 0.0) {
        (false, true) => t::split_right_ahead(count),
        (false, false) => t::split_left_ahead(count),
        (true, true) => t::split_bottom_ahead(count),
        (true, false) => t::split_top_ahead(count),
    };
    format!("{}\n{ahead}", t::sync_scrolling())
}

/// The canvas while split: the two panes and the divider between them, with its grip and the
/// sync button; too narrow for two, the focused pane alone.
pub fn view(s: &App, k: &Kit, dark: bool) -> El {
    let canvas = col().key("canvas").grow(1.0).w_full().min_h(0.0).on_layout_tx(|s: &mut App, r: [f32; 4], tx: &mut Tx| {
        let moved = (r[0] - s.canvas_at[0]).abs() > 0.5 || (r[1] - s.canvas_at[1]).abs() > 0.5;
        s.canvas_at = [r[0], r[1]];
        if (r[2] - s.canvas[0]).abs() > 0.5 || (r[3] - s.canvas[1]).abs() > 0.5 {
            s.canvas = [r[2], r[3]];
            arrange(s);
        } else if !moved {
            tx.live_only();
        }
    });
    let Some(sp) = &s.split else { return canvas };
    if !two(s) {
        let side = if sp.choosing() { 1 } else { sp.focus };
        return canvas.child(pane(s, k, dark, side, true).w_full().grow(1.0));
    }
    let c = &k.c;
    let sizes = pane_sizes(s.canvas, sp);
    let on = sp.sync.is_some() && !sp.adjusting;
    let line = if on { c.bg_accent.alpha(0.4) } else { c.border_base };
    let (a, b) = (pane(s, k, dark, 0, false), pane(s, k, dark, 1, false).grow(1.0));
    let panes = if sp.stacked {
        col().key("panes").w_full().grow(1.0).min_h(0.0).child(a.w_full().h(sizes[0][1] + HEADER)).child(el().key("split-line").w_full().h(LINE).fill(line)).child(b.w_full().min_h(0.0))
    } else {
        row().key("panes").w_full().grow(1.0).min_h(0.0).child(a.h_full().w(sizes[0][0])).child(el().key("split-line").h_full().w(LINE).fill(line)).child(b.h_full().min_w(0.0))
    };
    // The grip over the line, and the sync button at its middle.
    let (gx, gy, gw, gh, bx, by) = if sp.stacked {
        let y = sizes[0][1] + HEADER + LINE * 0.5;
        (0.0, y - GRIP * 0.5, s.canvas[0], GRIP, s.canvas[0] * 0.5 - BUTTON * 0.5, y - BUTTON * 0.5)
    } else {
        let x = sizes[0][0] + LINE * 0.5;
        (x - GRIP * 0.5, 0.0, GRIP, s.canvas[1], x - BUTTON * 0.5, s.canvas[1] * 0.5 - BUTTON * 0.5)
    };
    let grip = el()
        .key("split-grip")
        .absolute(gx, gy)
        .size(gw, gh)
        .cursor(if sp.stacked { Cursor::ResizeRow } else { Cursor::ResizeColumn })
        .on_drag(|s: &mut App, d: &mut Drag, _tx: &mut Tx| divider_drag(s, d))
        .on_secondary_press(|s: &mut App, p: PointerPress, tx: &mut Tx| menu(s, p, tx));
    let mut canvas = canvas.child(panes).child(grip).children(drop_tint(s, k));
    if !sp.choosing() {
        let ink = if on { c.icon_accent } else { c.icon_faint };
        let face = row().size(BUTTON_FACE, BUTTON_FACE).radius(k.radius.sm).fill(c.bg_base).border(1.0, c.border_base).justify_center().center_y().child(icon(if on { &LINKED } else { &UNLINKED }, 12.0).color(ink));
        let button = row()
            .key("split-sync")
            .absolute(bx, by)
            .size(BUTTON, BUTTON)
            .justify_center()
            .center_y()
            .cursor(Cursor::Pointer)
            .role("button")
            .label(t::sync_scrolling())
            .help(sync_help(sp))
            .child(face)
            .on_press(|s: &mut App| toggle_sync(s))
            .on_secondary_press(|s: &mut App, p: PointerPress, tx: &mut Tx| menu(s, p, tx));
        canvas = canvas.child(button);
    }
    canvas
}

/// The divider dragged: the panes share the room as the pointer says; a double click halves it.
fn divider_drag(s: &mut App, d: &Drag) {
    let canvas = s.canvas;
    let Some(sp) = &mut s.split else { return };
    if d.phase == Phase::Down {
        if d.clicks == 2 {
            sp.ratio = 0.5;
        }
        sp.drag_from = sp.ratio;
        if d.clicks == 2 {
            arrange(s);
        }
        return;
    }
    let (room, delta) = if sp.stacked { (canvas[1] - LINE, d.dy) } else { (canvas[0] - LINE, d.dx) };
    if room <= 0.0 {
        return;
    }
    let ratio = sp.drag_from + delta / room;
    if (ratio - sp.ratio).abs() * room >= 0.5 {
        sp.ratio = ratio.clamp(0.0, 1.0);
        arrange(s);
    }
}

/// One pane: its header over its pages (or the chooser).
fn pane(s: &App, k: &Kit, dark: bool, side: usize, alone: bool) -> El {
    let Some(sp) = &s.split else { return el() };
    let body = if sp.sides[side].is_none() {
        chooser(s, k)
    } else if side == sp.focus {
        crate::viewer::pane(s, k, dark, Some(side))
    } else {
        crate::viewer::other_pane(s, k, dark, side)
    };
    col().key(format!("pane-{side}")).min_w(0.0).min_h(0.0).child(header(s, k, side, alone)).child(body)
}

/// A pane's header: its document's title, its page (a go-to-page field when clicked) and ×.
/// The focused one's is underlined; a click on either focuses it.
fn header(s: &App, k: &Kit, side: usize, alone: bool) -> El {
    let c = &k.c;
    let Some(sp) = &s.split else { return el() };
    // The chooser takes the keys while it's up.
    let focused = if sp.choosing() { side == 1 } else { side == sp.focus };
    let shown: Option<(&crate::tab::Tab, &View)> = match sp.sides[side] {
        None => None,
        Some(_) if side == sp.focus => s.tab().map(|t| (t, &t.view)),
        Some(_) => other_view(s),
    };
    let ink = if focused { c.text_base } else { c.text_muted };
    let title = shown.map_or_else(|| t::choose_a_document().to_string(), |(t, _)| t.title.clone());
    let mut e = row()
        .key(format!("pane-head-{side}"))
        .w_full()
        .h(HEADER)
        // The toolbar's insets: its row's 6 pt at the ends, the words where its first icon starts.
        .pl(12.0)
        .pr(6.0)
        .gap(6.0)
        .center_y()
        .fill(c.bg_base)
        .border_sides([0.0, 0.0, if focused { 2.0 } else { 1.0 }, 0.0], if focused { c.border_focus } else { c.border_base })
        .on_press(move |s: &mut App| pressed(s, Some(side)))
        .on_secondary_press(|s: &mut App, p: PointerPress, tx: &mut Tx| menu(s, p, tx))
        .on_hover_change(move |s: &mut App, over: bool, _tx: &mut Tx| {
            if let Some(sp) = &mut s.split {
                if over {
                    sp.hover = Some(side);
                } else if sp.hover == Some(side) {
                    sp.hover = None;
                }
            }
        })
        .children(sp.compare.then(|| text(if side == 0 { t::old_side() } else { t::new_side() }).font(k.ty.small).color(c.text_faint).single_line()))
        .child(text(title).font(k.ty.small_medium).color(ink).single_line().truncate().shrink().min_w(0.0))
        .child(el().grow(1.0));
    if alone && !sp.choosing() {
        let other = 1 - side;
        e = e.child(
            Button::new(t::split_pane_of(side as u64 + 1))
                .variant(ButtonVariant::GhostMuted)
                .control_size(ControlSize::Small)
                .help(t::split_other_pane())
                .on_press(move |s: &mut App| focus(s, other))
                .build(k)
                .key(format!("pane-switch-{side}"))
                .preserve_focus_on_press(true),
        );
    }
    if let Some((_, v)) = shown
        && !v.layout.is_empty()
    {
        if side == sp.focus && s.goto_open {
            e = e.child(crate::chrome::goto_field(s, k, format!("pane-page-{side}")));
        } else {
            let label = format!("{} / {}", v.vis.current + 1, v.layout.len());
            e = e.child(
                Button::new(label.clone())
                    .variant(ButtonVariant::GhostMuted)
                    .control_size(ControlSize::Small)
                    .label_with(move |font, ink| text(label).font(font.features(crate::chrome::TNUM)).color(ink))
                    .help(t::go_to_page_help())
                    .on_press(move |s: &mut App, tx: &mut Tx| {
                        focus(s, side);
                        crate::commands::open_goto(s, tx);
                    })
                    .build(k)
                    .key(format!("pane-page-{side}"))
                    .preserve_focus_on_press(true),
            );
        }
    }
    let close = IconButton::new(&ic::CLOSE_SMALL)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Small)
        .help(t::close())
        .on_press(move |s: &mut App| close_pane(s, side))
        .build(k)
        .key(format!("pane-close-{side}"))
        .preserve_focus_on_press(true);
    e.child(if sp.hover == Some(side) { close } else { close.opacity(0.0) })
}

/// The new pane's chooser: the other open tabs and This Document over the start screen's own
/// Open… and recent files.
fn chooser(s: &App, k: &Kit) -> El {
    let c = &k.c;
    let pick = s.split.as_ref().map_or(0, |sp| sp.pick);
    let rows = choices(s).into_iter().enumerate().map(|(i, choice)| {
        let name = match choice {
            None => t::this_document().to_string(),
            Some(id) => s.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()).unwrap_or_default(),
        };
        SidebarRow::new(name)
            .icon(if choice.is_none() { &ic::SPLIT } else { &ic::FILE_DOCUMENT })
            .selected(i == pick)
            .on_select(move |s: &mut App, _tx: &mut Tx| choose(s, choice))
            .build(k)
            .key(format!("choice-{i}"))
    });
    let list = col()
        .key("choices")
        .role("list")
        .label(t::open_in_split_view())
        .w_full()
        .max_w(360.0)
        .child(text(t::open_in_split_view()).font(k.ty.small_medium).color(c.text_faint).px(8.0).pb(4.0))
        .children(rows);
    el().key("chooser").w_full().grow(1.0).min_h(0.0).fill(c.bg_base).clip_soft(0.0).child(crate::start::view(s, k, Some(list)))
}

/// The panes as the session keeps them.
pub fn saved(s: &App, index: impl Fn(u64) -> Option<usize>) -> Option<crate::session::SavedSplit> {
    let sp = s.split.as_ref()?;
    let tabs = [index(sp.sides[0]?)?, index(sp.sides[1]?)?];
    Some(crate::session::SavedSplit { tabs, focus: sp.focus, stacked: sp.stacked, ratio: sp.ratio, sync: sp.sync.map(|l| [l.d, l.dx]), compare: sp.compare })
}

/// A saved split again, its tabs by id.
pub fn restore(s: &mut App, saved: &crate::session::SavedSplit, ids: [u64; 2]) {
    let mut sp = Split::new(ids[0], Some(ids[1]));
    (sp.focus, sp.stacked, sp.ratio, sp.sync) = (saved.focus.min(1), saved.stacked, saved.ratio.clamp(0.0, 1.0), saved.sync.map(|[d, dx]| Lock { d, dx }));
    sp.compare = saved.compare && !sp.same();
    if sp.same()
        && let Some(t) = s.tabs.iter_mut().find(|t| t.id == ids[0])
        && t.second.is_none()
    {
        t.second = Some(crate::tab::new_view(t.view.page_theme));
    }
    s.split = Some(sp);
    // The views take their panes' sizes now (at launch the canvas is the window's guess, and a
    // first layout of the same size wouldn't arrange them).
    arrange(s);
}
