//! One window's open documents on a tablet (iPad, Android at 600 dp and wider), as a pure
//! decision: [`step`] takes the state and one event and returns the effects the app performs.
//! No file, clock, thread or platform type is touched here, so the iPad, the Android tablet and
//! `tear` drive the same transitions. Each tab wraps the app's own document object; this model
//! only says which one shows, loads, asks, saves, releases, pauses or trims.
//!
//! The rules it keeps:
//!
//! * **The file is written only when the person saves.** [`Effect::Save`] comes out of exactly
//!   one place, the Save answer to a close prompt. Leaving, backgrounding, memory pressure or the
//!   system closing the window never save: the core's edit journal keeps unsaved edits
//!   ([`Effect::Release`] ends a session, which keeps it), and the tab stays marked edited.
//! * **No edit is lost but by Don't Save.** [`Effect::Discard`] comes only from that answer, and
//!   [`Event::Gone`] never drops an edited tab: its edits are in a journal, and the document
//!   opens from the journal's base instead.
//! * **Lazy restore.** A restored list loads nothing but the active tab ([`Event::Start`]); the
//!   others load when first shown, at their saved camera.
//! * **At most one tab plays in the app** ([`Event::Playing`] pauses every other here, and
//!   [`Step::started`] tells the other windows, which [`Event::Silence`] pauses), only a loaded
//!   one, and none after background, leave or close. Mute is the tab's: it survives edits and the
//!   document loading again in the same tab, is cleared on close and isn't saved.
//! * **One prompt at a time.** Close Others asks about each edited tab in strip order through
//!   the asking queue; Cancel clears it, a failed save clears it and keeps the tab.
//!
//! The saved form ([`Tabs`] as JSON, `version` 1) holds what a relaunch restores: the order,
//! titles, cameras, edited flags, the active tab, Recently Closed, the tab groups and the layout.
//! What's loaded, playing, muted or being asked about belongs to the running app and is never
//! saved.
//!
//! Tab groups are contiguous ranges of the strip: every operation leaves each group's tabs next
//! to one another, drops a group once its last tab leaves, and keeps the active tab where it was
//! unless that tab itself closes. Closing a group still asks about each edited tab in it.

use crate::media::TabAudio;
use std::collections::VecDeque;

/// A tab group's id.
pub type TabGroupId = u64;

/// The group colours in light appearance as RGB (0xRRGGBB), in the order their names are shown:
/// teal, blue, purple, pink, red, orange, yellow, green.
pub const GROUP_COLORS_LIGHT: [u32; 8] = [0x0D9488, 0x3B82F6, 0x8B5CF6, 0xEC4899, 0xEF4444, 0xF97316, 0xCA8A04, 0x16A34A];
/// The same group colours in dark appearance.
pub const GROUP_COLORS_DARK: [u32; 8] = [0x2DD4BF, 0x60A5FA, 0xA78BFA, 0xF472B6, 0xF87171, 0xFB923C, 0xFACC15, 0x4ADE80];

/// A named, coloured range of tabs in the strip.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TabGroup {
    pub id: u64,
    #[cfg_attr(feature = "serde", serde(default))]
    pub name: String,
    /// Index into [`GROUP_COLORS_LIGHT`] and [`GROUP_COLORS_DARK`], 0..7.
    #[cfg_attr(feature = "serde", serde(default))]
    pub color: u8,
    #[cfg_attr(feature = "serde", serde(default))]
    pub collapsed: bool,
}

/// The tab strip's orientation and, for a vertical rail, its width and whether it is pinned open.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TabLayout {
    #[cfg_attr(feature = "serde", serde(default))]
    pub vertical: bool,
    #[cfg_attr(feature = "serde", serde(default = "default_rail_width"))]
    pub width: f32,
    #[cfg_attr(feature = "serde", serde(default = "default_pinned"))]
    pub pinned: bool,
}

const RAIL_MIN: f32 = 180.0;
const RAIL_MAX: f32 = 420.0;

fn default_rail_width() -> f32 {
    240.0
}

fn default_pinned() -> bool {
    true
}

impl Default for TabLayout {
    fn default() -> Self {
        Self { vertical: false, width: default_rail_width(), pinned: default_pinned() }
    }
}

impl TabLayout {
    fn clamped(self) -> Self {
        let width = if self.width.is_finite() { self.width.clamp(RAIL_MIN, RAIL_MAX) } else { default_rail_width() };
        Self { vertical: self.vertical, width, pinned: self.pinned }
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for TabLayout {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        struct Raw {
            #[serde(default)]
            vertical: bool,
            #[serde(default = "default_rail_width")]
            width: f32,
            #[serde(default = "default_pinned")]
            pinned: bool,
        }
        let raw = <Raw as serde::Deserialize>::deserialize(d)?;
        Ok(TabLayout { vertical: raw.vertical, width: raw.width, pinned: raw.pinned }.clamped())
    }
}

/// The saved form's version.
pub const VERSION: u32 = 1;
/// Recently Closed keeps this many, oldest dropped first (Safari's menu).
const CLOSED: usize = 10;
/// `nth` from here on means the last tab: ⌘9 / Ctrl+9.
const LAST: u32 = 8;

/// Where a tab's reader stands: the page, how far down it (0..1) and the zoom (1 = fit).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Camera {
    pub page: u32,
    pub offset: f32,
    pub zoom: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self { page: 0, offset: 0.0, zoom: 1.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Tab {
    pub id: u64,
    /// The app's reference to the document: the iOS library entry's UUID, the Android URI.
    pub doc: String,
    pub title: String,
    pub camera: Camera,
    /// Unsaved edits (in the session, or in its journal while the tab isn't loaded): the dot,
    /// shown from a restore on, before the tab loads.
    pub edited: bool,
    /// The app holds an open document and edit session for it.
    #[cfg_attr(feature = "serde", serde(skip))]
    pub loaded: bool,
    #[cfg_attr(feature = "serde", serde(skip))]
    pub playing: bool,
    #[cfg_attr(feature = "serde", serde(skip))]
    pub muted: bool,
    /// The group it belongs to, if any.
    #[cfg_attr(feature = "serde", serde(default))]
    pub group: Option<u64>,
}

impl Tab {
    /// The tab's speaker: crossed out while muted (even idle), shown while playing.
    pub fn audio(&self) -> TabAudio {
        TabAudio::from_playback(self.playing, self.muted)
    }
}

/// A tab on Recently Closed, with the place it had in the strip to come back to.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Closed {
    pub tab: Tab,
    pub index: usize,
}

/// A window's tabs.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Tabs {
    version: u32,
    tabs: Vec<Tab>,
    active: Option<u64>,
    /// Newest last.
    closed: Vec<Closed>,
    next_id: u64,
    /// Edited tabs waiting for Save / Don't Save / Cancel, the head being asked now.
    #[cfg_attr(feature = "serde", serde(skip))]
    asking: VecDeque<u64>,
    /// Tab groups in the order they were made.
    #[cfg_attr(feature = "serde", serde(default))]
    groups: Vec<TabGroup>,
    /// The strip's layout.
    #[cfg_attr(feature = "serde", serde(default))]
    layout: TabLayout,
    /// The next group id to hand out.
    #[cfg_attr(feature = "serde", serde(default = "first_group_id"))]
    next_group: u64,
}

#[cfg(feature = "serde")]
fn first_group_id() -> u64 {
    1
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            version: VERSION,
            tabs: Vec::new(),
            active: None,
            closed: Vec::new(),
            next_id: 1,
            asking: VecDeque::new(),
            groups: Vec::new(),
            layout: TabLayout::default(),
            next_group: 1,
        }
    }
}

/// The person's answer to a close prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum Choice {
    Save,
    DontSave,
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
pub enum Event {
    /// The list was restored (or the reader came back from Home): show the active tab.
    Start,
    Open {
        doc: String,
        title: String,
        #[cfg_attr(feature = "serde", serde(default))]
        camera: Option<Camera>,
    },
    Select { id: u64 },
    /// Next (+1) or previous (-1), wrapping.
    Step { by: i32 },
    /// The tab at 0-based `n`; 8 and up: the last.
    Nth { n: u32 },
    Close { id: u64 },
    CloseOthers { id: u64 },
    /// For the tab at the head of the asking queue.
    Answer { choice: Choice },
    /// What became of an [`Effect::Save`] (or the app's own Save).
    Saved { id: u64, ok: bool },
    Move { id: u64, to: usize },
    /// Make a new group holding tab id, named and coloured (the app picks the colour).
    NewGroup { id: u64, name: String, color: u8 },
    /// Put tab id in an existing group, or take it out with null.
    SetGroup { id: u64, group: Option<u64> },
    EditGroup { group: u64, name: String, color: u8, collapsed: bool },
    /// Remove the group, leaving its tabs open and ungrouped.
    Ungroup { group: u64 },
    /// Close the group's tabs, asking about each edited one.
    CloseGroup { group: u64 },
    /// Move the group's range so its first tab is at index to.
    MoveGroup { group: u64, to: usize },
    Layout { vertical: bool, width: f32, pinned: bool },
    /// The tab, with its live document, session and clip, moves to another window, which opens
    /// it (`open` with its camera, then `edited`) and takes the session over from the app.
    Detach { id: u64 },
    /// The tab's document now lives at another reference: renamed, or saved as a copy the tab
    /// went on with (Save As).
    Renamed { id: u64, doc: String, title: String },
    Reopen,
    Camera { id: u64, camera: Camera },
    Edited { id: u64, edited: bool },
    Loaded { id: u64 },
    /// The document can't be opened (deleted, no access) and has no journal.
    Gone { id: u64 },
    /// From the native player.
    Playing { id: u64, playing: bool },
    Mute { id: u64, muted: bool },
    /// A tab in another window of the app started playing: every tab here pauses.
    Silence,
    Background,
    Memory,
    /// The reader goes to Home with tabs open, or the system closes the window.
    Leave,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
pub enum Effect {
    /// Open the document and its edit session at `camera`; recover its journal if it has one.
    Load { id: u64, doc: String, camera: Camera },
    Show { id: u64 },
    /// No longer on screen: its videos pause, its sounds keep playing.
    Hide { id: u64 },
    /// Show Save / Don't Save / Cancel for the tab, and answer with [`Event::Answer`].
    Ask { id: u64 },
    /// Write the tab's edits into its file, then send [`Event::Saved`].
    Save { id: u64 },
    /// Drop the tab's unsaved edits and its journal.
    Discard { id: u64 },
    /// End the edit session (its journal keeps unsaved edits) and close the document.
    Release { id: u64 },
    Pause { id: u64 },
    Mute { id: u64, muted: bool },
    /// Drop the tab's render caches (tiles, text, previews), never its edit session.
    Trim { id: u64 },
    /// Persist [`Tabs`] (`reader_tabs_saved`): the list a relaunch restores changed.
    Persist,
}

/// What a step asks of the app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub effects: Vec<Effect>,
    /// Whether anything the strip shows changed (tabs, titles, dots, speakers, the active tab,
    /// Recently Closed's count), so an app redraws it, and the C interface writes it, only then:
    /// a camera report, the most frequent event, changes none of it.
    pub view: bool,
    /// A tab here started playing: every other window of the app gets [`Event::Silence`], so at
    /// most one clip is heard in the app, not only in the window.
    pub started: bool,
}

#[derive(Default)]
struct Out {
    fx: Vec<Effect>,
    view: bool,
    persist: bool,
    started: bool,
}

impl Out {
    fn changed(&mut self) {
        self.view = true;
        self.persist = true;
    }
}

impl Tabs {
    pub fn new() -> Self {
        Self::default()
    }

    /// A restored list made whole: an active tab that's in the list (the first, else none), ids
    /// that never repeat, Recently Closed at its cap. A list saved by this model is already so.
    pub fn restored(mut self) -> Self {
        if self.active.is_none_or(|a| self.index(a).is_none()) {
            self.active = self.tabs.first().map(|t| t.id);
        }
        let top = self.tabs.iter().map(|t| t.id).chain(self.closed.iter().map(|c| c.tab.id)).max();
        self.next_id = self.next_id.max(top.map_or(1, |t| t + 1));
        let over = self.closed.len().saturating_sub(CLOSED);
        self.closed.drain(..over);
        self.version = VERSION;
        self.layout = self.layout.clamped();
        let mut seen = Vec::new();
        self.groups.retain_mut(|g| {
            g.color = g.color.min(7);
            let fresh = !seen.contains(&g.id);
            if fresh {
                seen.push(g.id);
            }
            fresh
        });
        let valid: Vec<u64> = self.groups.iter().map(|g| g.id).collect();
        let mut ended = Vec::new();
        let mut run: Option<u64> = None;
        for t in &mut self.tabs {
            let g = t.group.filter(|g| valid.contains(g));
            match g {
                Some(g) if run == Some(g) => {}
                Some(g) if !ended.contains(&g) => {
                    if let Some(prev) = run.replace(g) {
                        ended.push(prev);
                    }
                }
                _ => {
                    t.group = None;
                    if let Some(prev) = run.take() {
                        ended.push(prev);
                    }
                }
            }
        }
        let mut used = Vec::new();
        for t in &self.tabs {
            if let Some(g) = t.group
                && !used.contains(&g)
            {
                used.push(g);
            }
        }
        self.groups.retain(|g| used.contains(&g.id));
        for c in &mut self.closed {
            if let Some(g) = c.tab.group
                && !used.contains(&g)
            {
                c.tab.group = None;
            }
        }
        let top_group = self.groups.iter().map(|g| g.id).max();
        self.next_group = self.next_group.max(top_group.map_or(1, |g| g + 1));
        self
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn active(&self) -> Option<u64> {
        self.active
    }

    pub fn closed(&self) -> &[Closed] {
        &self.closed
    }

    /// The tab being asked about, then the ones waiting.
    pub fn asking(&self) -> &VecDeque<u64> {
        &self.asking
    }

    pub fn tab(&self, id: u64) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn groups(&self) -> &[TabGroup] {
        &self.groups
    }

    pub fn layout(&self) -> TabLayout {
        self.layout
    }

    fn index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    fn group_pos(&self, id: u64) -> Option<usize> {
        self.groups.iter().position(|g| g.id == id)
    }

    /// The group's contiguous range in the strip, [start, end).
    fn group_range(&self, id: u64) -> Option<(usize, usize)> {
        let start = self.tabs.iter().position(|t| t.group == Some(id))?;
        let end = start + self.tabs[start..].iter().take_while(|t| t.group == Some(id)).count();
        Some((start, end))
    }

    /// Drop groups that have no tabs left, and stale group ids on Recently Closed.
    fn prune_groups(&mut self) -> bool {
        if self.groups.is_empty() {
            return false;
        }
        let mut used = Vec::with_capacity(self.groups.len());
        for t in &self.tabs {
            if let Some(g) = t.group
                && !used.contains(&g)
            {
                used.push(g);
            }
        }
        let before = self.groups.len();
        self.groups.retain(|g| used.contains(&g.id));
        if self.groups.len() == before {
            return false;
        }
        let existing: Vec<u64> = self.groups.iter().map(|g| g.id).collect();
        for c in &mut self.closed {
            if let Some(g) = c.tab.group
                && !existing.contains(&g)
            {
                c.tab.group = None;
            }
        }
        true
    }

    /// Move a tab to final index to, keeping every group contiguous: a tab dropped inside a
    /// group joins it, and one dragged out of its group leaves it.
    fn move_tab(&mut self, id: u64, to: usize, o: &mut Out) {
        let Some(i) = self.index(id) else { return };
        let to = to.min(self.tabs.len() - 1);
        if to == i {
            return;
        }
        let mut tab = self.tabs.remove(i);
        let left = to.checked_sub(1).and_then(|j| self.tabs.get(j)).and_then(|t| t.group);
        let right = self.tabs.get(to).and_then(|t| t.group);
        if let Some(g) = left
            && right == Some(g)
        {
            tab.group = Some(g);
        } else if let Some(g) = tab.group
            && let Some((start, end)) = self.group_range(g)
            && to != start
            && to != end
        {
            tab.group = None;
        }
        self.tabs.insert(to, tab);
        self.prune_groups();
        o.changed();
    }

    /// Close every tab in a group, asking about edited ones in strip order.
    fn close_group(&mut self, group: u64, o: &mut Out) {
        let Some((start, end)) = self.group_range(group) else { return };
        let active_in = self.active.and_then(|a| self.index(a)).is_some_and(|i| i >= start && i < end);
        if active_in {
            let survivor = self.tabs.get(end).or_else(|| start.checked_sub(1).and_then(|i| self.tabs.get(i))).map(|t| t.id);
            if let Some(id) = survivor {
                self.show(id, o);
            }
        }
        let mut members: Vec<u64> = self.tabs[start..end].iter().map(|t| t.id).collect();
        if let Some(a) = self.active
            && let Some(pos) = members.iter().position(|&m| m == a)
        {
            let a = members.remove(pos);
            members.push(a);
        }
        for id in members {
            let Some(i) = self.index(id) else { continue };
            if self.tabs[i].edited {
                self.queue(id, o);
            } else {
                self.close_now(i, o);
            }
        }
    }

    /// Make `id` the active tab: hide the one before, load it if it isn't, show it. A muted tab
    /// that loads again is muted again: its mute outlives the document object.
    fn show(&mut self, id: u64, o: &mut Out) {
        let Some(i) = self.index(id) else { return };
        let before = self.active;
        if before != Some(id) {
            // Only a loaded tab is on screen to hide (after Leave none is).
            if let Some(b) = before.filter(|&b| self.tab(b).is_some_and(|t| t.loaded)) {
                o.fx.push(Effect::Hide { id: b });
            }
            self.active = Some(id);
            o.changed();
        }
        let tab = &mut self.tabs[i];
        let load = !tab.loaded;
        if load {
            tab.loaded = true;
            o.fx.push(Effect::Load { id, doc: tab.doc.clone(), camera: tab.camera });
            if tab.muted {
                o.fx.push(Effect::Mute { id, muted: true });
            }
        }
        if load || before != Some(id) {
            o.fx.push(Effect::Show { id });
        }
    }

    /// Take tab `i` out of the strip, closed: its clip stops, its session ends, its mute goes
    /// with it.
    fn remove(&mut self, i: usize, o: &mut Out) -> Tab {
        let tab = &self.tabs[i];
        if tab.playing {
            o.fx.push(Effect::Pause { id: tab.id });
        }
        if tab.loaded {
            o.fx.push(Effect::Release { id: tab.id });
        }
        let mut tab = self.take(i, o);
        (tab.loaded, tab.playing, tab.muted) = (false, false, false);
        tab
    }

    /// Take tab `i` out of the strip as it is (loaded, playing, muted): the active tab hands
    /// over to its right neighbour, else its left.
    fn take(&mut self, i: usize, o: &mut Out) -> Tab {
        let tab = self.tabs.remove(i);
        self.asking.retain(|&a| a != tab.id);
        self.prune_groups();
        o.changed();
        if self.active == Some(tab.id) {
            self.active = None;
            if let Some(next) = self.tabs.get(i).or_else(|| i.checked_sub(1).and_then(|l| self.tabs.get(l))) {
                self.show(next.id, o);
            }
        }
        tab
    }

    /// Close tab `i` now, onto Recently Closed. Only a clean tab gets here.
    fn close_now(&mut self, i: usize, o: &mut Out) {
        let mut tab = self.remove(i, o);
        if let Some(g) = tab.group
            && self.group_pos(g).is_none()
        {
            tab.group = None;
        }
        self.closed.push(Closed { tab, index: i });
        if self.closed.len() > CLOSED {
            self.closed.remove(0);
        }
    }

    /// Put the next edited tab in the queue in front of the person: show it and ask. One saved
    /// or cleaned meanwhile closes without asking; one gone is skipped.
    fn ask_next(&mut self, o: &mut Out) {
        while let Some(&id) = self.asking.front() {
            match self.index(id) {
                Some(i) if self.tabs[i].edited => {
                    self.show(id, o);
                    o.fx.push(Effect::Ask { id });
                    return;
                }
                Some(i) => self.close_now(i, o),
                None => {
                    self.asking.pop_front();
                }
            }
        }
    }

    /// Queue an ask for an edited tab; it's asked at once unless another prompt is up.
    fn queue(&mut self, id: u64, o: &mut Out) {
        if self.asking.contains(&id) {
            return;
        }
        let idle = self.asking.is_empty();
        self.asking.push_back(id);
        if idle {
            self.ask_next(o);
        }
    }

    fn pause_all(&mut self, o: &mut Out) {
        for t in self.tabs.iter_mut().filter(|t| t.playing) {
            t.playing = false;
            o.fx.push(Effect::Pause { id: t.id });
            o.view = true;
        }
    }
}

/// One event: the state changes and the effects to perform, in order.
pub fn step(t: &mut Tabs, event: Event) -> Step {
    let mut o = Out::default();
    match event {
        Event::Start => {
            // A restored app has no strip yet: it draws the one this gives.
            o.view = true;
            if let Some(id) = t.active.filter(|&a| t.index(a).is_some()).or_else(|| t.tabs.first().map(|f| f.id)) {
                t.show(id, &mut o);
                if !o.fx.iter().any(|e| matches!(e, Effect::Show { .. })) {
                    o.fx.push(Effect::Show { id });
                }
            }
        }
        Event::Open { doc, title, camera } => {
            // One document, one tab: two would be two editing sessions on one journal.
            if let Some(id) = t.tabs.iter().find(|x| x.doc == doc).map(|x| x.id) {
                t.show(id, &mut o);
            } else {
                let id = t.next_id;
                t.next_id += 1;
                let at = match t.active.and_then(|a| t.index(a)) {
                    Some(i) => match t.tabs[i].group {
                        Some(g) => t.group_range(g).map_or(i + 1, |(_, end)| end),
                        None => i + 1,
                    },
                    None => t.tabs.len(),
                };
                t.tabs.insert(at, Tab { id, doc, title, camera: camera.unwrap_or_default(), edited: false, loaded: false, playing: false, muted: false, group: None });
                o.changed();
                t.show(id, &mut o);
            }
        }
        Event::Select { id } => t.show(id, &mut o),
        Event::Step { by } => {
            let n = t.tabs.len() as i64;
            if n > 0 {
                let from = t.active.and_then(|a| t.index(a)).map_or(0, |i| i as i64);
                let id = t.tabs[(from + by as i64).rem_euclid(n) as usize].id;
                t.show(id, &mut o);
            }
        }
        Event::Nth { n } => {
            let i = if n >= LAST { t.tabs.len().checked_sub(1) } else { Some(n as usize) };
            if let Some(id) = i.and_then(|i| t.tabs.get(i)).map(|x| x.id) {
                t.show(id, &mut o);
            }
        }
        Event::Close { id } => {
            if let Some(i) = t.index(id) {
                if t.tabs[i].edited { t.queue(id, &mut o) } else { t.close_now(i, &mut o) }
            }
        }
        Event::CloseOthers { id } => {
            if t.index(id).is_some() {
                // The kept tab comes forward first, so closing the others never loads a
                // neighbour only to release it on the next one.
                t.show(id, &mut o);
                let others: Vec<u64> = t.tabs.iter().map(|x| x.id).filter(|&x| x != id).collect();
                for other in others {
                    if let Some(i) = t.index(other) {
                        if t.tabs[i].edited { t.queue(other, &mut o) } else { t.close_now(i, &mut o) }
                    }
                }
            }
        }
        Event::Answer { choice } => {
            if let Some(&id) = t.asking.front() {
                match choice {
                    // The one place the file is written: the tab closes when the save is told.
                    Choice::Save => o.fx.push(Effect::Save { id }),
                    Choice::DontSave => {
                        t.asking.pop_front();
                        if let Some(i) = t.index(id) {
                            t.tabs[i].edited = false;
                            o.fx.push(Effect::Discard { id });
                            t.close_now(i, &mut o);
                        }
                        t.ask_next(&mut o);
                    }
                    Choice::Cancel => t.asking.clear(),
                }
            }
        }
        Event::Saved { id, ok } => {
            let asked = t.asking.front() == Some(&id);
            if ok {
                if let Some(i) = t.index(id) {
                    if t.tabs[i].edited {
                        t.tabs[i].edited = false;
                        o.changed();
                    }
                    if asked {
                        t.asking.pop_front();
                        t.close_now(i, &mut o);
                        t.ask_next(&mut o);
                    }
                }
            } else if asked {
                // The tab stays, still edited, for the app's save-failure UI; nothing else is
                // closed behind it.
                t.asking.clear();
            }
        }
        Event::Move { id, to } => t.move_tab(id, to, &mut o),
        Event::NewGroup { id, name, color } => {
            if let Some(i) = t.index(id) {
                let gid = t.next_group;
                t.next_group += 1;
                t.groups.push(TabGroup { id: gid, name, color: color.min(7), collapsed: false });
                let old = t.tabs[i].group;
                if let Some(og) = old {
                    // Take the tab out of its old group and put the new one just after it, so
                    // the old group stays one contiguous range.
                    let mut tab = t.tabs.remove(i);
                    tab.group = Some(gid);
                    let at = t.group_range(og).map_or(i.min(t.tabs.len()), |(_, end)| end);
                    t.tabs.insert(at, tab);
                } else {
                    t.tabs[i].group = Some(gid);
                }
                t.prune_groups();
                o.changed();
            }
        }
        Event::SetGroup { id, group } => {
            if let Some(i) = t.index(id) {
                let old = t.tabs[i].group;
                match group {
                    Some(g) if old != Some(g) && t.group_pos(g).is_some() => {
                        let mut tab = t.tabs.remove(i);
                        let at = t.group_range(g).map_or(t.tabs.len(), |(_, end)| end);
                        tab.group = Some(g);
                        t.tabs.insert(at, tab);
                        t.prune_groups();
                        o.changed();
                    }
                    None if old.is_some() => {
                        // An ungrouped tab cannot interrupt the group's remaining run.
                        let mut tab = t.tabs.remove(i);
                        tab.group = None;
                        let at = old.and_then(|g| t.group_range(g)).map_or(i, |(_, end)| end);
                        t.tabs.insert(at, tab);
                        t.prune_groups();
                        o.changed();
                    }
                    _ => {}
                }
            }
        }
        Event::EditGroup { group, name, color, collapsed } => {
            if let Some(i) = t.group_pos(group) {
                let color = color.min(7);
                let g = &mut t.groups[i];
                if g.name != name || g.color != color || g.collapsed != collapsed {
                    g.name = name;
                    g.color = color;
                    g.collapsed = collapsed;
                    o.changed();
                }
            }
        }
        Event::Ungroup { group } => {
            if let Some(i) = t.group_pos(group) {
                t.groups.remove(i);
                for tab in &mut t.tabs {
                    if tab.group == Some(group) {
                        tab.group = None;
                    }
                }
                for c in &mut t.closed {
                    if c.tab.group == Some(group) {
                        c.tab.group = None;
                    }
                }
                o.changed();
            }
        }
        Event::CloseGroup { group } => t.close_group(group, &mut o),
        Event::MoveGroup { group, to } => {
            if let Some((start, end)) = t.group_range(group) {
                let moved: Vec<Tab> = t.tabs.drain(start..end).collect();
                let mut at = to.min(t.tabs.len());
                if at > 0 && at < t.tabs.len() {
                    let left = t.tabs[at - 1].group;
                    let right = t.tabs[at].group;
                    if let Some(g) = left
                        && right == Some(g)
                        && let Some((s, e)) = t.group_range(g)
                    {
                        at = if at - s <= e - at { s } else { e };
                    }
                }
                let changed = at != start;
                t.tabs.splice(at..at, moved);
                if changed {
                    o.changed();
                }
            }
        }
        Event::Layout { vertical, width, pinned } => {
            let layout = TabLayout { vertical, width, pinned }.clamped();
            if t.layout != layout {
                t.layout = layout;
                o.changed();
            }
        }
        Event::Detach { id } => {
            // Nothing is released, discarded or paused: the session and its clip go with the
            // tab, and so do its mute and playing, which this window just forgets. Not Recently
            // Closed: it isn't closed.
            if let Some(i) = t.index(id) {
                let asked = t.asking.front() == Some(&id);
                t.take(i, &mut o);
                if asked {
                    t.ask_next(&mut o);
                }
            }
        }
        Event::Renamed { id, doc, title } => {
            // One document, one tab. Another tab already on `doc` shows the file this one was
            // just saved over: a clean one closes (its document is stale); one with unsaved
            // edits refuses the rename, as closing it would orphan its journal. The app asks
            // before saving over a document that's open elsewhere, so this is a backstop.
            let other = t.tabs.iter().position(|x| x.doc == doc && x.id != id);
            if t.index(id).is_some() && other.is_none_or(|j| !t.tabs[j].edited) {
                if let Some(j) = other {
                    t.close_now(j, &mut o);
                }
                let i = t.index(id).unwrap_or_default();
                let old = std::mem::replace(&mut t.tabs[i].doc, doc);
                t.tabs[i].title = title;
                // Recently Closed follows too, so Reopen finds this tab, not a reference that's gone.
                let tab = &t.tabs[i];
                for c in t.closed.iter_mut().filter(|c| c.tab.doc == old) {
                    (c.tab.doc, c.tab.title) = (tab.doc.clone(), tab.title.clone());
                }
                o.changed();
            }
        }
        Event::Reopen => {
            if let Some(mut c) = t.closed.pop() {
                o.changed();
                if let Some(id) = t.tabs.iter().find(|x| x.doc == c.tab.doc).map(|x| x.id) {
                    t.show(id, &mut o);
                } else {
                    let id = c.tab.id;
                    let mut at = c.index.min(t.tabs.len());
                    if let Some(g) = c.tab.group {
                        if let Some((start, end)) = t.group_range(g) {
                            at = at.clamp(start, end);
                        } else {
                            c.tab.group = None;
                        }
                    }
                    if c.tab.group.is_none()
                        && at > 0
                        && at < t.tabs.len()
                    {
                        let left = t.tabs[at - 1].group;
                        let right = t.tabs[at].group;
                        if let Some(g) = left
                            && right == Some(g)
                            && let Some((start, end)) = t.group_range(g)
                        {
                            at = if at - start <= end - at { start } else { end };
                        }
                    }
                    t.tabs.insert(at, c.tab);
                    t.show(id, &mut o);
                }
            }
        }
        Event::Camera { id, camera } => {
            if let Some(i) = t.index(id)
                && t.tabs[i].camera != camera
            {
                t.tabs[i].camera = camera;
                o.persist = true;
            }
        }
        Event::Edited { id, edited } => {
            if let Some(i) = t.index(id)
                && t.tabs[i].edited != edited
            {
                t.tabs[i].edited = edited;
                o.changed();
            }
        }
        Event::Loaded { id } => {
            if let Some(i) = t.index(id) {
                t.tabs[i].loaded = true;
            }
        }
        Event::Gone { id } => {
            // An edited tab's edits are journaled: it opens from the journal's base, never
            // dropped. The app sends Gone only for a document without one; this holds either way.
            if let Some(i) = t.index(id)
                && !t.tabs[i].edited
            {
                t.remove(i, &mut o);
            }
        }
        Event::Playing { id, playing } => match t.index(id) {
            // A clip of a tab that isn't open (or no longer loaded) must not be heard.
            Some(i) if !playing || t.tabs[i].loaded => {
                if t.tabs[i].playing != playing {
                    t.tabs[i].playing = playing;
                    o.view = true;
                    o.started = playing;
                }
                if playing {
                    for x in t.tabs.iter_mut().filter(|x| x.playing && x.id != id) {
                        x.playing = false;
                        o.fx.push(Effect::Pause { id: x.id });
                    }
                }
            }
            _ if playing => o.fx.push(Effect::Pause { id }),
            _ => {}
        },
        Event::Mute { id, muted } => {
            if let Some(i) = t.index(id)
                && t.tabs[i].muted != muted
            {
                t.tabs[i].muted = muted;
                o.view = true;
                o.fx.push(Effect::Mute { id, muted });
            }
        }
        Event::Silence => t.pause_all(&mut o),
        Event::Background => {
            t.pause_all(&mut o);
            o.persist = true;
        }
        Event::Memory => {
            for x in t.tabs.iter().filter(|x| x.loaded && Some(x.id) != t.active) {
                o.fx.push(Effect::Trim { id: x.id });
            }
        }
        Event::Leave => {
            t.pause_all(&mut o);
            for x in t.tabs.iter_mut().filter(|x| x.loaded) {
                x.loaded = false;
                o.fx.push(Effect::Release { id: x.id });
            }
            // The system closes a window without asking: a prompt that was up goes, its tab
            // stays edited with its journal.
            t.asking.clear();
            o.persist = true;
        }
    }
    if o.persist {
        o.fx.push(Effect::Persist);
    }
    Step { effects: o.fx, view: o.view, started: o.started }
}

/// What the strip shows, written as the C interface's `view`: each tab's id, title, dot,
/// speaker (null, "playing" or "muted") and group (null or id), the groups, the active tab,
/// Recently Closed's count and the layout. Borrowed and written straight from the state, so a
/// reply allocates no copy of the list.
#[cfg(feature = "serde")]
pub struct View<'a>(pub &'a Tabs);

#[cfg(feature = "serde")]
impl serde::Serialize for View<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        struct Strip<'a>(&'a [Tab]);
        impl serde::Serialize for Strip<'_> {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_seq(self.0.iter().map(|t| Row { id: t.id, title: &t.title, edited: t.edited, audio: t.audio(), group: t.group }))
            }
        }
        #[derive(serde::Serialize)]
        struct Row<'a> {
            id: u64,
            title: &'a str,
            edited: bool,
            #[serde(serialize_with = "audio")]
            audio: TabAudio,
            group: Option<u64>,
        }
        let mut v = s.serialize_struct("View", 5)?;
        v.serialize_field("tabs", &Strip(&self.0.tabs))?;
        v.serialize_field("groups", &self.0.groups)?;
        v.serialize_field("active", &self.0.active)?;
        v.serialize_field("closed", &self.0.closed.len())?;
        v.serialize_field("layout", &self.0.layout)?;
        v.end()
    }
}

/// No speaker is null, not "none": the strip shows nothing.
#[cfg(feature = "serde")]
fn audio<S: serde::Serializer>(a: &TabAudio, s: S) -> Result<S::Ok, S::Error> {
    match a {
        TabAudio::None => s.serialize_none(),
        TabAudio::Playing => s.serialize_str("playing"),
        TabAudio::Muted => s.serialize_str("muted"),
    }
}