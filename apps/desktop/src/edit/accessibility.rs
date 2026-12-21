//! Standards and accessibility inspector: conformance findings and guided repair.
//!
//! The check runs off the UI thread and is cached by the active tab and its edit state, so
//! opening the dialog (or reading the Standards row in Properties ▸ Info) is instant once a
//! report exists. Repairs use one undoable Op; after applying, the check runs again at once so
//! the Findings pane shows which rows flipped.

use crate::app::App;
use crate::chrome;
use reader_core::{CancelToken, Document, PixelRect, RenderRequest};
use reader_i18n::t;
use reader_ops::edit::accessibility::{
    AccessibilityRepairSpec, FigureAltFix, FigureFix, is_weak_alt, validate_bcp47,
};
use reader_ops::edit::{Op, OpResult, PageGeom};
use reader_ops::inspect::{
    CheckSection, CheckStatus, FigureMissingAlt, Inspector, StandardCheck, StandardsReport,
};
use rune::time::Instant;
use rune::{
    Align, Color, El, Icon, IntersectionSpec, Pixels, ScrollSpec, SurfaceFit, TextEdit, Tx, col,
    el, icon, row, text,
};
use rune_kit::{
    Button, ButtonVariant, Checkbox, ControlSize, Dialog, Kit, SegmentedControl, TextInput,
};
use rune_theme_opencode::icons as ic;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// How long the post-action hint pill stays on screen.
const PILL_LIFE: Duration = Duration::from_secs(6);
/// Fixed height of a pane's head strip.
const HEAD_H: f32 = 44.0;
/// Height of a findings row.
const CHECK_ROW_H: f32 = 44.0;
/// Height of a guided figure row.
const FIGURE_ROW_H: f32 = 104.0;
/// The figure preview tile's side.
const FIGURE_TILE: f32 = 72.0;
/// Instances shown before "Show all".
const INSTANCE_PREVIEW: usize = 5;
/// Rendered crop long side in pixels (2× the 72 pt tile, for sharp displays).
const CROP_PX: f32 = 144.0;
/// How far beyond the Repair pane's scroll view, above and below, a figure's crop is rendered
/// ahead: one dialog body (at most 440 pt, about four rows), so scrolling a screenful lands on
/// finished previews.
const CROP_LOOKAHEAD: f32 = 440.0;
/// Bytes of crops kept for figures that have left the view, so scrolling back shows them at
/// once; the one that left longest ago goes first. Crops near the view are kept whatever this
/// says, so every figure shows its preview however long the list. A crop is at most 144×144 RGBA
/// (81 KiB): 4 MiB keeps about fifty.
const CROP_KEEP_BYTES: usize = 4 << 20;

/// A warning triangle with an exclamation mark; not in the theme's icon set at 16 pt.
pub static TRIANGLE_EXCLAMATION: Icon = Icon {
    name: "triangle-exclamation",
    view: 16.0,
    body: r#"<path d="M7.1 2.6a1.04 1.04 0 0 1 1.8 0l5.5 9.9A1 1 0 0 1 13.5 14h-11a1 1 0 0 1-.9-1.5L7.1 2.6Z" fill="none" stroke="currentColor" stroke-linejoin="round"/><path d="M8 6.1v3.2M8 11.3v.1" fill="none" stroke="currentColor" stroke-linecap="round"/>"#,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Findings,
    Repair,
}

struct CropData {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// Where a figure's preview comes from: its place in the report, its 0-based page and its box in
/// displayed page space (none: the whole page).
#[derive(Clone)]
struct CropPlan {
    order: usize,
    page: usize,
    rect: Option<[f32; 4]>,
}

struct Checked {
    report: StandardsReport,
    plans: HashMap<String, CropPlan>,
}

struct CropMsg {
    seq: u64,
    key: String,
    crop: Option<CropData>,
}

struct Held {
    px: Pixels,
    w: f32,
    h: f32,
    bytes: usize,
    /// When the figure was last near the view (or rendered).
    used: u64,
}

/// Figure previews, rendered one at a time as their tiles near the Repair pane's view (those on
/// screen first) and dropped, the one that left the view longest ago first, once those away from
/// it pass `CROP_KEEP_BYTES`.
#[derive(Default)]
struct Crops {
    held: HashMap<String, Held>,
    /// Figures whose tile is on screen.
    shown: HashSet<String>,
    /// Figures whose tile is within `CROP_LOOKAHEAD` of the view.
    near: HashSet<String>,
    /// Figures whose crop couldn't be rendered, not tried again for this report.
    failed: HashSet<String>,
    tick: u64,
}

impl Crops {
    fn get(&self, key: &str) -> Option<(&Pixels, f32, f32)> {
        self.held.get(key).map(|h| (&h.px, h.w, h.h))
    }

    fn touch(&mut self, key: &str) {
        self.tick += 1;
        if let Some(h) = self.held.get_mut(key) {
            h.used = self.tick;
        }
    }

    fn set_shown(&mut self, key: &str, on: bool) {
        if on {
            self.shown.insert(key.to_string());
        } else {
            self.shown.remove(key);
            if !self.in_view(key) {
                self.touch(key);
                self.evict();
            }
        }
    }

    fn set_near(&mut self, key: &str, on: bool) {
        if on {
            self.near.insert(key.to_string());
        } else {
            self.near.remove(key);
            self.shown.remove(key);
        }
        self.touch(key);
        if !on {
            self.evict();
        }
    }

    /// Every tile left the view (the pane or the dialog closed).
    fn leave_all(&mut self) {
        let left: Vec<String> = self.near.drain().chain(self.shown.drain()).collect();
        for key in left {
            self.touch(&key);
        }
        self.evict();
    }

    /// The figure to render next: one on screen, else one near it, earliest in the report.
    fn next(&self, plans: &HashMap<String, CropPlan>) -> Option<String> {
        let wanted = |set: &HashSet<String>| {
            set.iter()
                .filter(|k| !self.held.contains_key(*k) && !self.failed.contains(*k))
                .filter_map(|k| plans.get(k).map(|p| (p.order, k)))
                .min()
                .map(|(_, k)| k.clone())
        };
        wanted(&self.shown).or_else(|| wanted(&self.near))
    }

    fn insert(&mut self, key: String, c: CropData) {
        self.tick += 1;
        let bytes = c.rgba.len();
        let (w, h) = (c.width as f32, c.height as f32);
        let px = Pixels::from_rgba(c.width, c.height, c.rgba);
        let used = self.tick;
        self.held.insert(key, Held { px, w, h, bytes, used });
        self.evict();
    }

    /// Whether figure `key`'s tile is on screen or near it.
    fn in_view(&self, key: &str) -> bool {
        self.near.contains(key) || self.shown.contains(key)
    }

    /// Bytes held for figures away from the view.
    fn away_bytes(&self) -> usize {
        self.held
            .iter()
            .filter(|(k, _)| !self.in_view(k))
            .map(|(_, h)| h.bytes)
            .sum()
    }

    fn evict(&mut self) {
        let mut away = self.away_bytes();
        while away > CROP_KEEP_BYTES {
            let Some(oldest) = self
                .held
                .iter()
                .filter(|(k, _)| !self.in_view(k))
                .min_by_key(|(_, h)| h.used)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some(h) = self.held.remove(&oldest) {
                away -= h.bytes;
            }
        }
    }

    fn retain(&mut self, keys: &HashSet<String>) {
        self.held.retain(|k, _| keys.contains(k));
        self.failed.retain(|k| keys.contains(k));
        // A figure that left the report took its tile with it.
        self.shown.retain(|k| keys.contains(k));
        self.near.retain(|k| keys.contains(k));
    }

    fn clear(&mut self) {
        self.held.clear();
        self.failed.clear();
    }
}

struct CheckMsg {
    job: u64,
    key: (u64, u64),
    result: Result<Checked, String>,
}

struct PendingRepair {
    key: (u64, u64),
    before_fails: usize,
    before_fail_ids: HashSet<String>,
    figure_fixes: usize,
}

pub struct State {
    pub open: bool,
    pub pane: Pane,
    /// The report and the `(tab id, EditDoc::state_mark)` it was made for.
    pub cached: Option<(u64, u64, StandardsReport)>,
    rx: Option<Receiver<CheckMsg>>,
    job: u64,
    cancel: Option<CancelToken>,
    job_key: Option<(u64, u64)>,
    /// Check ids whose instances are expanded.
    pub expanded: HashSet<String>,
    show_all: HashSet<String>,
    /// After a repair: the `(tab id, state_mark)` it produced, how many checks failed before it,
    /// which rows flipped, and whether Undo ran.
    pub repaired_key: Option<(u64, u64)>,
    pub before_fails: Option<usize>,
    pub fixed_ids: HashSet<String>,
    pub undone_banner: bool,
    pending_repair: Option<PendingRepair>,
    /// Repair draft, kept for the active tab while its dialog is closed and reopened.
    pub auto_fix: bool,
    pub what_changes_open: bool,
    pub title: TextEdit,
    pub lang: TextEdit,
    pub figure_alts: HashMap<String, TextEdit>,
    pub figure_decorative: HashSet<String>,
    /// White-paper previews by figure key, and where each comes from for the report `plans_key`.
    crops: Crops,
    plans: HashMap<String, CropPlan>,
    plans_key: Option<(u64, u64)>,
    /// The crop being rendered: its sequence number, figure key and cancel token.
    crop_job: Option<(u64, String, CancelToken)>,
    crop_rx: Option<Receiver<CropMsg>>,
    crop_seq: u64,
    pub error: Option<String>,
    pub done_pill: Option<(String, Instant)>,
    pub jump_pill: Option<(String, Instant)>,
    draft_tab: Option<u64>,
    check_failed: bool,
    checking_pages: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            pane: Pane::default(),
            cached: None,
            rx: None,
            job: 0,
            cancel: None,
            job_key: None,
            expanded: HashSet::new(),
            show_all: HashSet::new(),
            repaired_key: None,
            before_fails: None,
            fixed_ids: HashSet::new(),
            undone_banner: false,
            pending_repair: None,
            auto_fix: true,
            what_changes_open: false,
            title: TextEdit::default(),
            lang: TextEdit::default(),
            figure_alts: HashMap::new(),
            figure_decorative: HashSet::new(),
            crops: Crops::default(),
            plans: HashMap::new(),
            plans_key: None,
            crop_job: None,
            crop_rx: None,
            crop_seq: 0,
            error: None,
            done_pill: None,
            jump_pill: None,
            draft_tab: None,
            check_failed: false,
            checking_pages: 0,
        }
    }
}

/// The active tab's check key: its id and current edit state mark.
fn current_key(s: &App) -> Option<(u64, u64)> {
    let tab = s.tab()?;
    tab.doc.as_ref()?;
    let mark = tab.edit.editor.as_ref().map_or(0, |e| e.doc.state_mark());
    Some((tab.id, mark))
}

/// `(tab id, mark)` of the cached report, when it is for the active tab's current state.
fn cached_for(s: &App) -> Option<(u64, u64, &StandardsReport)> {
    let key = current_key(s)?;
    let st = &s.edit.a11y;
    let (id, mark, report) = st.cached.as_ref()?;
    (*id == key.0 && *mark == key.1).then_some((*id, *mark, report))
}

pub fn open(s: &mut App, pane: Pane, tx: &mut Tx) {
    if s.tab().is_none_or(|t| t.doc.is_none()) {
        return;
    }
    s.popup = None;
    {
        let st = &mut s.edit.a11y;
        st.open = true;
        st.pane = pane;
        st.error = None;
    }
    ensure_cached(s);
    if cached_for(s).is_some() {
        sync_draft(s);
    }
    tx.focus_when_shown("a11y-pane", false);
}

pub fn close(s: &mut App) {
    let st = &mut s.edit.a11y;
    st.open = false;
    st.crops.leave_all();
    cancel_crop(st);
}

/// Start a background check when no report is cached for the active tab's current state.
pub fn ensure_cached(s: &mut App) {
    let Some(key) = current_key(s) else { return };
    if cached_for(s).is_some() {
        sync_draft(s);
        return;
    }
    if s.edit.a11y.rx.is_some() && s.edit.a11y.job_key == Some(key) {
        return;
    }
    let Some(tab) = s.tab() else { return };
    let Some(doc) = tab.doc.clone() else { return };
    let path = tab.path.clone();
    let pw = super::document::password(&path);
    let cancel = CancelToken::new();
    let (send, rx) = channel();
    let job = {
        let st = &mut s.edit.a11y;
        st.job = st.job.wrapping_add(1);
        if let Some(old) = st.cancel.replace(cancel.clone()) {
            old.cancel();
        }
        st.rx = Some(rx);
        st.job_key = Some(key);
        st.check_failed = false;
        st.checking_pages = doc.page_count();
        st.job
    };
    crate::background::spawn("accessibility-check", move || {
        reader_core::memtag::set(reader_core::memtag::Tag::Index);
        let result = run_check(&doc, &path, pw.as_deref(), &cancel);
        let _ = send.send(CheckMsg { job, key, result });
        crate::boot::wake();
    })
    .expect("spawn accessibility check");
}

/// The cached report for the active tab's current state, if any.
pub fn cached_report(s: &App) -> Option<&StandardsReport> {
    cached_for(s).map(|(_, _, r)| r)
}

fn inspector_for(doc: &Document, path: &Path, pw: Option<&str>) -> Result<Inspector, String> {
    if let Some(insp) = Inspector::from_document(doc) {
        return Ok(insp);
    }
    let bytes = crate::files::bytes(path).map_err(|e| e.to_string())?;
    Inspector::open(Arc::new(bytes), pw).map_err(|e| e.to_string())
}

fn run_check(
    doc: &Document,
    path: &Path,
    pw: Option<&str>,
    cancel: &CancelToken,
) -> Result<Checked, String> {
    let insp = inspector_for(doc, path, pw)?;
    let report = insp
        .standards(cancel)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "cancelled".to_string())?;
    if cancel.is_cancelled() {
        return Err("cancelled".to_string());
    }
    let plans = report
        .figures_missing_alt
        .iter()
        .enumerate()
        .map(|(order, f)| {
            let page = f.page.saturating_sub(1);
            let rect = f.bbox.and_then(|b| bbox_to_page(&insp, page, b));
            (figure_key(f), CropPlan { order, page, rect })
        })
        .collect();
    Ok(Checked { report, plans })
}

fn figure_key(f: &FigureMissingAlt) -> String {
    format!("{}:{}", f.page, f.index)
}

/// Transform a PDF user-space BBox into displayed page space via `PageGeom::to_page`,
/// handling `/Rotate` and non-zero `CropBox` / `MediaBox` origins.
fn bbox_to_page(insp: &Inspector, page: usize, bbox: [f32; 4]) -> Option<[f32; 4]> {
    let [bx0, by0, bx1, by1] = bbox;
    if !bx0.is_finite() || !by0.is_finite() || !bx1.is_finite() || !by1.is_finite() {
        return None;
    }
    let facts = insp.page_facts(page).ok()?;
    let geom = PageGeom {
        media: facts.media_box.map(f64::from),
        crop: facts.crop_box.map(f64::from),
        rotate: facts.rotation.rem_euclid(360) / 90 * 90,
    };
    let to_page = geom.to_page();
    let corners = [
        (f64::from(bx0), f64::from(by0)),
        (f64::from(bx1), f64::from(by0)),
        (f64::from(bx1), f64::from(by1)),
        (f64::from(bx0), f64::from(by1)),
    ];
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for (cx, cy) in corners {
        let p = to_page * kurbo::Point::new(cx, cy);
        if !p.x.is_finite() || !p.y.is_finite() {
            return None;
        }
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    Some([x0 as f32, y0 as f32, x1 as f32, y1 as f32])
}

/// Render a missing figure's page crop (or its whole page without a usable box) on white paper,
/// long side at most 144 px.
fn render_crop(doc: &Document, plan: &CropPlan, cancel: &CancelToken) -> Option<CropData> {
    let page = plan.page;
    if page >= doc.page_count() || cancel.is_cancelled() {
        return None;
    }
    let size = doc
        .page_size(page)
        .ok()
        .filter(|sz| sz.w.is_finite() && sz.h.is_finite() && sz.w >= 2.0 && sz.h >= 2.0);
    let mut rendered = None;
    if let (Some([mut x0, mut y0, mut x1, mut y1]), Some(sz)) = (plan.rect, size) {
        let max_x0 = (sz.w - 1.0).max(0.0);
        let max_y0 = (sz.h - 1.0).max(0.0);
        x0 = x0.clamp(0.0, max_x0);
        x1 = x1.clamp((x0 + 1.0).min(sz.w), sz.w);
        y0 = y0.clamp(0.0, max_y0);
        y1 = y1.clamp((y0 + 1.0).min(sz.h), sz.h);
        let (rw, rh) = ((x1 - x0).max(4.0), (y1 - y0).max(4.0));
        let scale = (CROP_PX / rw.max(rh)).clamp(0.05, 8.0);
        let px = |v: f32| (v * scale).round().max(0.0) as u32;
        let mut req = RenderRequest::page(page, scale).region(PixelRect::new(
            px(x0),
            px(y0),
            px(rw).max(1),
            px(rh).max(1),
        ));
        req.background = [255, 255, 255, 255];
        if let Ok(bmp) = doc.render(&req, cancel) {
            rendered = Some(CropData { width: bmp.width, height: bmp.height, rgba: bmp.data });
        }
    }
    if rendered.is_none()
        && let Some(sz) = size
    {
        let scale = (CROP_PX / sz.w.max(sz.h).max(1.0)).clamp(0.02, 4.0);
        let mut req = RenderRequest::page(page, scale);
        req.background = [255, 255, 255, 255];
        if let Ok(bmp) = doc.render(&req, cancel) {
            rendered = Some(CropData { width: bmp.width, height: bmp.height, rgba: bmp.data });
        }
    }
    rendered
}

fn cancel_crop(st: &mut State) {
    if let Some((_, _, cancel)) = st.crop_job.take() {
        cancel.cancel();
    }
    st.crop_rx = None;
}

/// A figure tile came on or left the screen (`shown`), or came within or left
/// `CROP_LOOKAHEAD` of it (`near`): render what is now wanted, and stop a crop no longer near.
fn figure_seen(s: &mut App, key: &str, shown: Option<bool>, near: Option<bool>) {
    let st = &mut s.edit.a11y;
    if let Some(on) = near {
        st.crops.set_near(key, on);
    }
    if let Some(on) = shown {
        st.crops.set_shown(key, on);
    }
    if st.crop_job.as_ref().is_some_and(|(_, k, _)| !st.crops.in_view(k)) {
        cancel_crop(st);
    }
    pump_crops(s);
}

/// Start rendering the next wanted crop, one at a time, when none is running.
fn pump_crops(s: &mut App) {
    if s.edit.a11y.crop_job.is_some() {
        return;
    }
    let Some(key) = current_key(s) else { return };
    let Some(doc) = s.tab().and_then(|t| t.doc.clone()) else { return };
    let st = &mut s.edit.a11y;
    if !st.open || st.pane != Pane::Repair || st.plans_key != Some(key) {
        return;
    }
    let Some(figure) = st.crops.next(&st.plans) else { return };
    let Some(plan) = st.plans.get(&figure).cloned() else { return };
    let cancel = CancelToken::new();
    let (send, rx) = channel();
    st.crop_seq = st.crop_seq.wrapping_add(1);
    let seq = st.crop_seq;
    let job_key = figure.clone();
    let job_cancel = cancel.clone();
    let spawned = crate::background::spawn("accessibility-crop", move || {
        reader_core::memtag::set(reader_core::memtag::Tag::Render);
        let crop = render_crop(&doc, &plan, &job_cancel);
        let crop = if job_cancel.is_cancelled() { None } else { crop };
        let _ = send.send(CropMsg { seq, key: job_key, crop });
        crate::boot::wake();
    });
    match spawned {
        Ok(()) => {
            st.crop_job = Some((seq, figure, cancel));
            st.crop_rx = Some(rx);
        }
        Err(e) => tracing::warn!("accessibility crop: {e}"),
    }
}

/// Take a finished crop. True when one landed.
fn poll_crops(s: &mut App) -> bool {
    let Some(msg) = s.edit.a11y.crop_rx.as_ref().and_then(|rx| rx.try_recv().ok()) else {
        return false;
    };
    let key = current_key(s);
    let st = &mut s.edit.a11y;
    if st.crop_job.as_ref().map(|(seq, _, _)| *seq) != Some(msg.seq) {
        return false;
    }
    let Some((_, _, cancel)) = st.crop_job.take() else { return false };
    st.crop_rx = None;
    let landed = match msg.crop {
        Some(c) if st.plans_key.is_some() && st.plans_key == key => {
            st.crops.insert(msg.key, c);
            true
        }
        None if !cancel.is_cancelled() => {
            st.crops.failed.insert(msg.key);
            false
        }
        _ => false,
    };
    pump_crops(s);
    landed
}

/// Whether figure `key`'s preview is rendered and held.
pub fn has_figure_preview(s: &App, key: &str) -> bool {
    s.edit.a11y.crops.get(key).is_some()
}

/// Clear post-repair UI markers as soon as the active tab or its edit state mark moves away from
/// the repaired state (for example via global Cmd+Z / Ctrl+Z or another edit).
fn clear_stale_repair(s: &mut App) -> bool {
    let key = current_key(s);
    let st = &mut s.edit.a11y;
    if st.repaired_key.is_some() && key != st.repaired_key {
        st.repaired_key = None;
        st.before_fails = None;
        st.fixed_ids.clear();
        st.done_pill = None;
        return true;
    }
    false
}

/// Keep the repair draft for the active tab and align it with the current report's figures.
fn sync_draft(s: &mut App) {
    clear_stale_repair(s);
    let Some(key) = current_key(s) else { return };
    let Some((id, mark, report)) = s.edit.a11y.cached.clone() else { return };
    if (id, mark) != key {
        return;
    }
    let st = &mut s.edit.a11y;
    if st.draft_tab != Some(id) {
        st.draft_tab = Some(id);
        st.auto_fix = true;
        st.what_changes_open = false;
        st.title = TextEdit::new(report.doc_title.clone().unwrap_or_default());
        let valid_lang = report
            .catalog_lang
            .as_deref()
            .filter(|l| validate_bcp47(l.trim()))
            .unwrap_or_default();
        st.lang = TextEdit::new(valid_lang);
        st.figure_alts.clear();
        st.figure_decorative.clear();
        st.crops.leave_all();
        st.crops.clear();
        cancel_crop(st);
        st.error = None;
        st.expanded.clear();
        st.show_all.clear();
        st.repaired_key = None;
        st.before_fails = None;
        st.fixed_ids.clear();
        st.undone_banner = false;
        st.pending_repair = None;
    } else {
        if st.title.text.is_empty()
            && let Some(title) = &report.doc_title
        {
            st.title = TextEdit::new(title.clone());
        }
        if st.lang.text.is_empty()
            && let Some(lang) = report
                .catalog_lang
                .as_deref()
                .filter(|l| validate_bcp47(l.trim()))
        {
            st.lang = TextEdit::new(lang);
        }
    }
    let keys: HashSet<String> = report.figures_missing_alt.iter().map(figure_key).collect();
    st.figure_alts.retain(|k, _| keys.contains(k));
    for k in &keys {
        st.figure_alts.entry(k.clone()).or_insert_with(|| TextEdit::new(""));
    }
    st.figure_decorative.retain(|k| keys.contains(k));
    st.crops.retain(&keys);
}

/// Poll the background check, its result and expiring hint pills. True when the view changed.
pub fn poll(s: &mut App) -> bool {
    let mut changed = clear_stale_repair(s);
    let mut msgs = Vec::new();
    if let Some(rx) = &s.edit.a11y.rx {
        while let Ok(msg) = rx.try_recv() {
            msgs.push(msg);
        }
    }
    for msg in msgs {
        if msg.job != s.edit.a11y.job {
            continue;
        }
        {
            let st = &mut s.edit.a11y;
            st.rx = None;
            st.job_key = None;
            st.cancel = None;
            st.checking_pages = 0;
        }
        changed = true;
        match msg.result {
            Ok(checked) => {
                if current_key(s) == Some(msg.key) {
                    let keys: HashSet<String> =
                        checked.report.figures_missing_alt.iter().map(figure_key).collect();
                    let pending = s
                        .edit
                        .a11y
                        .pending_repair
                        .take()
                        .filter(|p| p.key == msg.key);
                    if let Some(p) = pending {
                        let fixed_ids: HashSet<String> = p
                            .before_fail_ids
                            .into_iter()
                            .filter(|id| {
                                checked
                                    .report
                                    .checks
                                    .iter()
                                    .find(|c| &c.id == id)
                                    .is_some_and(|c| c.status == CheckStatus::Pass)
                            })
                            .collect();
                        let remaining = checked.report.fail_count;
                        let fixed = fixed_ids
                            .len()
                            .max(p.before_fails.saturating_sub(remaining));
                        let pill_count = if fixed == 0 && p.figure_fixes > 0 {
                            p.figure_fixes
                        } else {
                            fixed
                        };
                        let st = &mut s.edit.a11y;
                        st.repaired_key = Some(msg.key);
                        // Avoid "Fixed 0 of 1 failing checks. 1 still fail." on partial figure
                        // fixes (e.g. 1 of 2 figures given alt text while figures-alt stays Fail).
                        st.before_fails = if !fixed_ids.is_empty() || remaining < p.before_fails {
                            Some(p.before_fails)
                        } else {
                            None
                        };
                        st.fixed_ids = fixed_ids;
                        st.undone_banner = false;
                        st.done_pill = Some((t::a11y_repaired(pill_count as u64), Instant::now()));
                    }
                    {
                        let st = &mut s.edit.a11y;
                        st.check_failed = false;
                        st.cached = Some((msg.key.0, msg.key.1, checked.report));
                        // The edit behind a new report may have moved, turned or replaced what a
                        // figure key shows (a page deleted before it), so its crops go with the
                        // last report's plans, and any crop under way.
                        if st.plans_key != Some(msg.key) {
                            st.crops.clear();
                        }
                        st.plans = checked.plans;
                        st.plans_key = Some(msg.key);
                        cancel_crop(st);
                    }
                    sync_draft(s);
                    let st = &mut s.edit.a11y;
                    st.crops.retain(&keys);
                    pump_crops(s);
                }
            }
            Err(e) => {
                tracing::warn!("accessibility check failed: {e}");
                if current_key(s) == Some(msg.key) {
                    let st = &mut s.edit.a11y;
                    st.pending_repair = None;
                    st.check_failed = true;
                }
            }
        }
    }
    if !(s.edit.a11y.open && s.edit.a11y.pane == Pane::Repair)
        && (s.edit.a11y.crop_job.is_some()
            || !s.edit.a11y.crops.near.is_empty()
            || !s.edit.a11y.crops.shown.is_empty())
    {
        // The Repair pane's tiles are gone, so none is in view.
        let st = &mut s.edit.a11y;
        st.crops.leave_all();
        cancel_crop(st);
    }
    changed |= poll_crops(s);
    let now = Instant::now();
    let st = &mut s.edit.a11y;
    if st.done_pill.as_ref().is_some_and(|(_, at)| now >= *at + PILL_LIFE) {
        st.done_pill = None;
        changed = true;
    }
    if st.jump_pill.as_ref().is_some_and(|(_, at)| now >= *at + PILL_LIFE) {
        st.jump_pill = None;
        changed = true;
    }
    if s.edit.a11y.open
        && s.edit.a11y.rx.is_none()
        && !s.edit.a11y.check_failed
        && cached_for(s).is_none()
    {
        ensure_cached(s);
    }
    changed
}

// ---- Report helpers ----

fn status_of(report: &StandardsReport, id: &str) -> Option<CheckStatus> {
    report.checks.iter().find(|c| c.id == id).map(|c| c.status)
}

fn pass_color(k: &Kit) -> Color {
    if k.dark {
        Color::srgb(0x34d399)
    } else {
        Color::srgb(0x047857)
    }
}

fn warn_color(k: &Kit) -> Color {
    if k.dark {
        k.c.warning.fg
    } else {
        Color::srgb(0x92400e)
    }
}

fn fail_color(k: &Kit) -> Color {
    k.c.danger.fg
}

fn status_glyph(status: CheckStatus, k: &Kit) -> El {
    match status {
        CheckStatus::Pass => icon(&ic::CHECK_SMALL, 16.0).color(pass_color(k)),
        CheckStatus::Fail => icon(&ic::CIRCLE_EXCLAMATION, 16.0).color(fail_color(k)),
        CheckStatus::Warn => icon(&TRIANGLE_EXCLAMATION, 16.0).color(warn_color(k)),
        CheckStatus::Review => icon(&ic::OUTLINE_EYE, 16.0).color(k.c.icon_muted),
        CheckStatus::Info | CheckStatus::NotApplicable => icon(&ic::MINUS, 16.0).color(k.c.text_base),
    }
}

fn section_title(section: CheckSection) -> &'static str {
    match section {
        CheckSection::Claims => t::a11y_sec_claims(),
        CheckSection::DocumentMetadata => t::a11y_sec_doc(),
        CheckSection::FontsText => t::a11y_sec_fonts(),
        CheckSection::Structure => t::a11y_sec_structure(),
        CheckSection::NeedsPerson => t::a11y_sec_person(),
    }
}

/// Claim text and scoped failure count for the Findings banner. PDF/A-*B and PDF/A-*U files do
/// not require PDF/UA tagging, so only PDF/A-relevant check failures are attributed to them.
fn claim_banner_fails(report: &StandardsReport) -> Option<(usize, String)> {
    if let Some(ua) = report.claims.pdfua.as_deref() {
        return Some((report.fail_count, ua.to_string()));
    }
    let a = report.claims.pdfa.as_deref()?;
    let label = if a.starts_with("PDF/A") {
        a.to_string()
    } else {
        format!("PDF/A-{a}")
    };
    if a.ends_with('A') || a.ends_with('a') {
        return Some((report.fail_count, label));
    }
    let check_unicode = a.ends_with('U') || a.ends_with('u');
    let xmp_required_for_pdfa = !report.claims.xmp_present || report.doc_title.is_some();
    let pdfa_fails = report
        .checks
        .iter()
        .filter(|c| {
            c.status == CheckStatus::Fail
                && (matches!(
                    c.id.as_str(),
                    "output-intent"
                        | "fonts-embedded"
                        | "pdfa-no-encryption"
                        | "pdfa-no-javascript"
                ) || (xmp_required_for_pdfa && c.id == "xmp-metadata")
                    || (check_unicode && c.id == "fonts-tounicode"))
        })
        .count();
    (pdfa_fails > 0).then_some((pdfa_fails, label))
}

fn title_needed(report: &StandardsReport) -> bool {
    matches!(status_of(report, "document-title"), Some(CheckStatus::Fail))
}

fn lang_needed(report: &StandardsReport) -> bool {
    matches!(
        status_of(report, "document-language"),
        Some(CheckStatus::Fail | CheckStatus::Warn)
    )
}

/// Whether the report has a document title that auto-repair can also write into XMP.
fn has_doc_title(report: &StandardsReport) -> bool {
    !report
        .doc_title
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
}

fn auto_check_count(report: &StandardsReport, enabled: bool) -> usize {
    if !enabled {
        return 0;
    }
    let title = has_doc_title(report);
    report
        .checks
        .iter()
        .filter(|c| {
            c.auto_fixable
                && c.status == CheckStatus::Fail
                && (title || c.id != "xmp-metadata")
        })
        .count()
}

fn guided_issue_count(report: &StandardsReport) -> usize {
    usize::from(title_needed(report))
        + usize::from(lang_needed(report))
        + report.figures_missing_alt.len()
}

fn auto_changes(report: &StandardsReport) -> Vec<String> {
    let mut out = Vec::new();
    if !report.tagged_marked {
        out.push(t::a11y_chg_mark_tagged().to_string());
    }
    if !report.display_doc_title {
        out.push(t::a11y_chg_display_title().to_string());
    }
    if !report.pages_bad_tabs.is_empty() {
        out.push(t::a11y_chg_tabs(report.pages_bad_tabs.len() as u64));
    }
    if has_doc_title(report)
        && (!report.claims.xmp_present
            || !matches!(status_of(report, "xmp-metadata"), Some(CheckStatus::Pass)))
    {
        out.push(t::a11y_chg_xmp().to_string());
    }
    if !report.has_struct_tree {
        out.push(t::a11y_chg_build_tree().to_string());
    } else if report.orphan_mcid_count > 0
        || matches!(status_of(report, "parent-tree"), Some(CheckStatus::Fail))
        || report.untagged_text_runs > 0
        || report.untagged_artifact_ops > 0
        || report.skipped_heading_count > 0
        || report.links_unlinked > 0
        || report.forms_unlinked > 0
    {
        out.push(t::a11y_chg_repair_tree().to_string());
    }
    if report.untagged_text_runs > 0 {
        out.push(t::a11y_chg_tag_text(report.untagged_text_runs as u64));
    }
    if report.untagged_artifact_ops > 0 {
        out.push(t::a11y_chg_artifacts(report.untagged_artifact_ops as u64));
    }
    if report.links_unlinked > 0 || report.forms_unlinked > 0 {
        out.push(t::a11y_chg_link_annots(
            report.links_unlinked as u64,
            report.forms_unlinked as u64,
        ));
    }
    if report.skipped_heading_count > 0 {
        out.push(t::a11y_chg_headings(report.skipped_heading_count as u64));
    }
    out
}

fn has_anything_to_repair(report: &StandardsReport) -> bool {
    !auto_changes(report).is_empty()
        || title_needed(report)
        || lang_needed(report)
        || !report.figures_missing_alt.is_empty()
}

fn heading_one(report: &StandardsReport) -> Option<String> {
    report
        .headings
        .iter()
        .find(|h| h.level == 1 && !h.text.trim().is_empty())
        .map(|h| h.text.trim().to_string())
}

fn is_common_lang(tag: &str) -> bool {
    let primary = tag.split('-').next().unwrap_or(tag);
    reader_i18n::Language::all().any(|l| {
        l.tag()
            .split('-')
            .next()
            .is_some_and(|p| p.eq_ignore_ascii_case(primary))
    })
}

fn alt_for(s: &App, key: &str) -> String {
    s.edit
        .a11y
        .figure_alts
        .get(key)
        .map(|e| e.text.trim().to_string())
        .unwrap_or_default()
}

/// How many fixes the current draft would apply.
fn fix_count(st: &State, report: &StandardsReport) -> usize {
    let mut n = auto_check_count(report, st.auto_fix);
    let title = !st.title.text.trim().is_empty();
    if title_needed(report) && title {
        n += 1;
    }
    // Guided title input also writes the XMP title, flipping xmp-metadata when the PDF had none.
    if title
        && !has_doc_title(report)
        && matches!(status_of(report, "xmp-metadata"), Some(CheckStatus::Fail))
    {
        n += 1;
    }
    if lang_needed(report) {
        let tag = st.lang.text.trim();
        if !tag.is_empty() && validate_bcp47(tag) {
            n += 1;
        }
    }
    for f in &report.figures_missing_alt {
        let key = figure_key(f);
        let alt = st
            .figure_alts
            .get(&key)
            .is_some_and(|e| !e.text.trim().is_empty());
        if st.figure_decorative.contains(&key) || alt {
            n += 1;
        }
    }
    n
}

// ---- Actions ----

fn dismiss_error(s: &mut App) {
    s.edit.a11y.error = None;
}

fn clear_error(s: &mut App, _tx: &mut Tx) {
    s.edit.a11y.error = None;
}

fn jump_to(s: &mut App, page: usize, item: String) {
    let total = s
        .tab()
        .and_then(|t| t.doc.as_ref().map(|d| d.page_count()))
        .unwrap_or(0);
    if total == 0 {
        return;
    }
    let page = page.min(total.saturating_sub(1));
    close(s);
    crate::nav::jump(s, |s| s.go_to_page(page, None));
    let st = &mut s.edit.a11y;
    st.done_pill = None;
    st.jump_pill = Some((
        t::a11y_jump_pill((page + 1) as u64, item),
        Instant::now(),
    ));
}

fn lang_input_invalid(st: &State, report: &StandardsReport) -> bool {
    if !lang_needed(report) {
        return false;
    }
    let tag = st.lang.text.trim();
    !tag.is_empty() && !validate_bcp47(tag)
}

fn undo_repair(s: &mut App) {
    if clear_stale_repair(s) || !super::can_undo(s) {
        return;
    }
    super::undo(s);
    {
        let st = &mut s.edit.a11y;
        if let Some(old) = st.cancel.take() {
            old.cancel();
        }
        st.rx = None;
        st.job_key = None;
        st.pending_repair = None;
        st.repaired_key = None;
        st.before_fails = None;
        st.fixed_ids.clear();
        st.undone_banner = true;
        st.done_pill = None;
        st.jump_pill = None;
        st.error = None;
    }
    ensure_cached(s);
}

fn apply(s: &mut App) {
    let Some(report) = cached_report(s).cloned() else { return };
    if !report.modify_permitted || lang_input_invalid(&s.edit.a11y, &report) {
        return;
    }
    let (auto_fix, title_text, lang_text) = {
        let st = &s.edit.a11y;
        (
            st.auto_fix,
            st.title.text.trim().to_string(),
            st.lang.text.trim().to_string(),
        )
    };
    let mut spec_title = None;
    let mut spec_lang = None;
    if title_needed(&report) && !title_text.is_empty() {
        spec_title = Some(title_text);
    }
    if lang_needed(&report) && !lang_text.is_empty() {
        spec_lang = Some(lang_text);
    }
    let mut figures = Vec::new();
    for f in &report.figures_missing_alt {
        let key = figure_key(f);
        let page = f.page.saturating_sub(1);
        if s.edit.a11y.figure_decorative.contains(&key) {
            figures.push(FigureFix {
                page,
                index: f.index,
                elem_ref: f.elem_ref.clone(),
                fix: FigureAltFix::Decorative,
            });
        } else {
            let alt = alt_for(s, &key);
            if !alt.is_empty() {
                figures.push(FigureFix {
                    page,
                    index: f.index,
                    elem_ref: f.elem_ref.clone(),
                    fix: FigureAltFix::Text(alt),
                });
            }
        }
    }
    if !auto_fix && spec_title.is_none() && spec_lang.is_none() && figures.is_empty() {
        return;
    }
    let mut before_fail_ids: HashSet<String> = report
        .checks
        .iter()
        .filter(|c| c.status == CheckStatus::Fail)
        .map(|c| c.id.clone())
        .collect();
    // If the user explicitly filled guided Language while document-language was Warn (partial
    // element coverage), include it so its Warn -> Pass flip counts cleanly.
    let lang_warn_guided = spec_lang.is_some()
        && matches!(status_of(&report, "document-language"), Some(CheckStatus::Warn));
    if lang_warn_guided {
        before_fail_ids.insert("document-language".to_string());
    }
    let before_fails = report.fail_count + usize::from(lang_warn_guided);
    let figure_fixes = figures.len();
    let spec = AccessibilityRepairSpec {
        auto_fix,
        title: spec_title,
        lang: spec_lang,
        figures,
    };
    match super::apply(s, Op::RepairAccessibility { spec }) {
        Some(OpResult::Count(_)) | Some(_) => {
            let new_key = current_key(s);
            {
                let st = &mut s.edit.a11y;
                if let Some(old) = st.cancel.take() {
                    old.cancel();
                }
                st.rx = None;
                st.job_key = None;
                st.repaired_key = None;
                st.before_fails = None;
                st.fixed_ids.clear();
                st.undone_banner = false;
                st.pane = Pane::Findings;
                st.error = None;
                st.jump_pill = None;
                st.done_pill = None;
                st.pending_repair = new_key.map(|key| PendingRepair {
                    key,
                    before_fails,
                    before_fail_ids,
                    figure_fixes,
                });
            }
            ensure_cached(s);
        }
        None => {
            let st = &mut s.edit.a11y;
            st.error = Some(t::a11y_repair_failed().to_string());
        }
    }
}

// ---- UI ----

fn win_size(s: &App) -> [f32; 2] {
    let w = if s.viewport[0] > 0.0 { s.viewport[0] } else { crate::WINDOW.0 };
    let h = if s.viewport[1] > 0.0 { s.viewport[1] } else { crate::WINDOW.1 };
    [w, h]
}

fn actions(_k: &Kit) -> El {
    row().w_full().padding(16.0).gap(8.0).justify_end()
}

fn close_button(k: &Kit) -> El {
    Button::new(t::close())
        .variant(ButtonVariant::Submit)
        .on_press(close)
        .build(k)
        .key("a11y-close")
}

fn tag(words: String, ink: Color, k: &Kit) -> El {
    el()
        .px(6.0)
        .py(2.0)
        .radius(k.radius.sm)
        .fill(k.c.layer_02)
        .child(text(words).font(k.ty.small_medium).color(ink))
}

fn section_header(
    section: CheckSection,
    report: &StandardsReport,
    k: &Kit,
    show_summary: bool,
) -> El {
    let checks: Vec<&StandardCheck> = report
        .checks
        .iter()
        .filter(|c| c.section == section)
        .collect();
    let total = checks.len();
    let fail = checks
        .iter()
        .filter(|c| c.status == CheckStatus::Fail)
        .count();
    let mut header = row()
        .w_full()
        .pt(if section == CheckSection::Claims { 0.0 } else { 8.0 })
        .pb(2.0)
        .gap(8.0)
        .items_center()
        .child(
            text(section_title(section))
                .font(k.ty.small_medium)
                .color(k.c.text_muted)
                .grow(1.0)
                .min_w(0.0),
        );
    if show_summary && total > 0 {
        let summary = if fail > 0 {
            t::a11y_sec_fails(fail as u64, total as u64)
        } else {
            t::a11y_sec_all_pass(total as u64)
        };
        header = header.child(
            text(summary)
                .font(k.ty.small.features(chrome::TNUM))
                .color(k.c.text_muted)
                .shrink(),
        );
    }
    header
}

fn claim_value(check: &StandardCheck) -> Option<String> {
    match check.id.as_str() {
        "pdfa-claim" | "pdfua-claim" => {
            if check.status == CheckStatus::Info {
                Some(t::a11y_claimed(&check.value))
            } else {
                Some(t::a11y_not_claimed().to_string())
            }
        }
        _ => None,
    }
}

fn check_row(
    s: &App,
    k: &Kit,
    check: &StandardCheck,
    expanded: bool,
    show_all: bool,
) -> El {
    let c = &k.c;
    let repaired_here =
        s.edit.a11y.repaired_key.is_some() && s.edit.a11y.repaired_key == current_key(s);
    let fixed = repaired_here
        && check.status == CheckStatus::Pass
        && s.edit.a11y.fixed_ids.contains(&check.id);
    let has_instances = !check.instances.is_empty();
    let id = check.id.clone();
    let mut line = row()
        .key(format!("a11y-check-{}", check.id))
        .w_full()
        .min_h(CHECK_ROW_H)
        .gap(10.0)
        .items_center()
        .children(Some(if check.section == CheckSection::Claims {
            // Keep the same 16 pt leading slot as status rows so Claim titles align.
            el().w(16.0).h(16.0)
        } else {
            status_glyph(check.status, k)
        }))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(check.title.clone())
                        .font(k.ty.ui)
                        .color(c.text_base)
                        .wrap()
                        .key(format!("a11y-check-title-{}", check.id)),
                )
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .children((!check.rule.is_empty()).then(|| {
                            text(check.rule.as_str())
                                .font(k.ty.small.features(chrome::TNUM))
                                .color(c.text_muted)
                                .shrink()
                        }))
                        .children(claim_value(check).map(|v| {
                            text(v)
                                .font(k.ty.small.features(chrome::TNUM))
                                .color(c.text_muted)
                                .truncate()
                                .min_w(0.0)
                        })),
                ),
        )
        .children(fixed.then(|| tag(t::a11y_fixed_now().to_string(), pass_color(k), k)))
        .children(
            (check.status == CheckStatus::Review)
                .then(|| tag(t::a11y_needs_person().to_string(), c.text_muted, k)),
        )
        .children(has_instances.then(|| {
            icon(
                if expanded {
                    &ic::OUTLINE_CHEVRON_DOWN
                } else {
                    &ic::OUTLINE_CHEVRON_RIGHT
                },
                14.0,
            )
            .color(c.icon_muted)
        }));
    if has_instances {
        let id2 = id.clone();
        line = line
            .role("button")
            .label(check.title.clone())
            .cursor(rune::Cursor::Pointer)
            .on_press(move |s: &mut App, _tx: &mut Tx| {
                let st = &mut s.edit.a11y;
                if !st.expanded.remove(&id2) {
                    st.expanded.insert(id2.clone());
                } else {
                    st.show_all.remove(&id2);
                }
            });
    }
    let mut out = col().w_full().gap(0.0).child(line);
    if expanded && has_instances {
        let limit = if show_all {
            check.instances.len()
        } else {
            check.instances.len().min(INSTANCE_PREVIEW)
        };
        let mut list = col().w_full().pl(26.0).pb(6.0).gap(4.0);
        for (idx, inst) in check.instances.iter().take(limit).enumerate() {
            let page = inst.page;
            let item = check.title.clone();
            let mut row_el = row()
                .key(format!("a11y-instance-{}-{idx}", check.id))
                .w_full()
                .min_h(28.0)
                .gap(8.0)
                .center_y()
                .child(
                    text(inst.label.clone())
                        .font(k.ty.small)
                        .color(c.text_base)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                );
            if let Some(detail) = inst.detail.as_deref().filter(|d| !d.trim().is_empty()) {
                row_el = row_el.child(
                    text(detail.to_string())
                        .font(k.ty.small.features(chrome::TNUM))
                        .color(c.text_muted)
                        .truncate()
                        .shrink(),
                );
            }
            if page > 0 {
                let go_page = page;
                row_el = row_el.child(
                    Button::new(t::a11y_go_to_page(page as u64))
                        .variant(ButtonVariant::Ghost)
                        .control_size(ControlSize::Small)
                        .on_press(move |s: &mut App, _tx: &mut Tx| {
                            jump_to(s, go_page.saturating_sub(1), item.clone())
                        })
                        .build(k)
                        .key(format!("a11y-goto-{}-{idx}", check.id)),
                );
            }
            list = list.child(row_el);
        }
        if !show_all && check.instances.len() > INSTANCE_PREVIEW {
            let id3 = id.clone();
            list = list.child(
                Button::new(t::a11y_show_all(check.instances.len() as u64))
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Small)
                    .on_press(move |s: &mut App, _tx: &mut Tx| {
                        s.edit.a11y.show_all.insert(id3.clone());
                    })
                    .build(k)
                    .key(format!("a11y-show-all-{}", check.id)),
            );
        }
        out = out.child(list);
    }
    out
}

fn filled_checking(s: &App, k: &Kit) -> El {
    let pages = s
        .tab()
        .and_then(|t| t.doc.as_ref().map(|d| d.page_count()))
        .unwrap_or(0);
    col()
        .w_full()
        .pt(24.0)
        .gap(8.0)
        .items_center()
        .child(
            text(t::a11y_checking_pages(pages as u64))
                .font(k.ty.ui)
                .color(k.c.text_muted)
                .align(Align::Center),
        )
}

fn check_failed_state(k: &Kit) -> El {
    let c = &k.c;
    col()
        .w_full()
        .pt(20.0)
        .gap(8.0)
        .items_center()
        .child(
            el()
                .size(44.0, 44.0)
                .radius(12.0)
                .fill(c.layer_02)
                .center()
                .child(icon(&ic::CIRCLE_EXCLAMATION, 22.0).color(c.icon_base)),
        )
        .child(
            text(t::a11y_check_failed_title())
                .font(k.ty.ui_medium)
                .color(c.text_base)
                .align(Align::Center),
        )
        .child(
            text(t::a11y_check_failed_about())
                .font(k.ty.small)
                .color(c.text_muted)
                .wrap()
                .align(Align::Center)
                .max_w(360.0),
        )
        .child(el().pt(8.0).child(
            Button::new(t::a11y_check_again())
                .variant(ButtonVariant::Outline)
                .on_press(|s: &mut App, _tx: &mut Tx| {
                    s.edit.a11y.check_failed = false;
                    ensure_cached(s);
                })
                .build(k)
                .key("a11y-check-again"),
        ))
}

fn pane_head(s: &App, k: &Kit, report: Option<&StandardsReport>) -> El {
    let c = &k.c;
    let st = &s.edit.a11y;
    let mut head = row()
        .key("a11y-head")
        .w_full()
        .h(HEAD_H)
        .gap(8.0)
        .items_center()
        .min_w(0.0);
    match st.pane {
        Pane::Findings => {
            if let Some(rep) = report {
                let repaired_here =
                    st.repaired_key.is_some() && st.repaired_key == current_key(s);
                if let Some(before) = st.before_fails
                    && repaired_here
                    && !st.undone_banner
                {
                    let fixed = st.fixed_ids.len();
                    let effective_before = before.max(fixed + rep.fail_count);
                    let words = if rep.fail_count == 0 {
                        t::a11y_head_repaired_all(fixed as u64)
                    } else {
                        t::a11y_head_repaired(
                            fixed as u64,
                            effective_before as u64,
                            rep.fail_count as u64,
                        )
                    };
                    head = head
                        .child(
                            text(words)
                                .font(k.ty.small_medium)
                                .color(c.text_base)
                                .wrap()
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            Button::new(t::undo())
                                .variant(ButtonVariant::Ghost)
                                .control_size(ControlSize::Small)
                                .on_press(|s: &mut App, _tx: &mut Tx| undo_repair(s))
                                .build(k)
                                .key("a11y-head-undo"),
                        );
                } else if st.undone_banner {
                    head = head.child(
                        text(t::a11y_head_undone())
                            .font(k.ty.small_medium)
                            .color(c.text_muted)
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0),
                    );
                } else if rep.fail_count > 0 {
                    let words = match claim_banner_fails(rep) {
                        Some((claim_fails, claim)) => {
                            t::a11y_head_claim_fails(claim_fails as u64, claim)
                        }
                        None => t::a11y_head_fails(
                            rep.fail_count as u64,
                            rep.review_count as u64,
                        ),
                    };
                    head = head.child(
                        text(words)
                            .font(k.ty.small_medium)
                            .color(c.text_base)
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0),
                    );
                } else {
                    head = head.child(
                        text(t::a11y_head_all_pass(
                            rep.pass_count as u64,
                            rep.review_count as u64,
                        ))
                        .font(k.ty.small_medium)
                        .color(c.text_base)
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                    );
                }
            } else if st.check_failed {
                head = head.child(
                    text(t::a11y_check_failed_title())
                        .font(k.ty.small_medium)
                        .color(c.text_base)
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                );
            } else {
                let pages = s
                    .tab()
                    .and_then(|t| t.doc.as_ref().map(|d| d.page_count()))
                    .unwrap_or(st.checking_pages);
                head = head.child(
                    text(t::a11y_checking_pages(pages as u64))
                        .font(k.ty.small_medium)
                        .color(c.text_muted)
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                );
            }
        }
        Pane::Repair => {
            if let Some(rep) = report {
                let auto = auto_check_count(rep, st.auto_fix);
                let guided = guided_issue_count(rep);
                head = head.child(
                    text(t::a11y_repair_head(auto as u64, guided as u64))
                        .font(k.ty.small_medium)
                        .color(c.text_base)
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                );
            } else if st.check_failed {
                head = head.child(
                    text(t::a11y_check_failed_title())
                        .font(k.ty.small_medium)
                        .color(c.text_base)
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                );
            } else {
                head = head.child(
                    text(t::a11y_checking())
                        .font(k.ty.small_medium)
                        .color(c.text_muted)
                        .wrap()
                        .grow(1.0)
                        .min_w(0.0),
                );
            }
        }
    }
    head
}

fn findings_body(s: &App, k: &Kit, report: Option<&StandardsReport>, body_h: f32) -> El {
    let c = &k.c;
    let inner = match report {
        None if s.edit.a11y.check_failed => check_failed_state(k),
        None => filled_checking(s, k),
        Some(rep) => {
            let st = &s.edit.a11y;
            let mut list = col().w_full().gap(2.0);
            for section in [
                CheckSection::Claims,
                CheckSection::DocumentMetadata,
                CheckSection::FontsText,
                CheckSection::Structure,
                CheckSection::NeedsPerson,
            ] {
                let checks: Vec<&StandardCheck> = rep
                    .checks
                    .iter()
                    .filter(|ch| ch.section == section)
                    .collect();
                if checks.is_empty() {
                    continue;
                }
                let show_summary = !matches!(
                    section,
                    CheckSection::Claims | CheckSection::NeedsPerson
                );
                list = list.child(section_header(section, rep, k, show_summary));
                if section == CheckSection::Claims {
                    list = list.child(
                        text(t::a11y_claims_note())
                            .font(k.ty.small)
                            .color(c.text_muted)
                            .wrap()
                            .w_full()
                            .pb(4.0)
                            .key("a11y-claims-note"),
                    );
                }
                for ch in checks {
                    let expanded = st.expanded.contains(&ch.id);
                    let show_all = st.show_all.contains(&ch.id);
                    list = list.child(check_row(s, k, ch, expanded, show_all));
                }
            }
            list
        }
    };
    col()
        .key("a11y-findings-body")
        .w_full()
        .h((body_h - HEAD_H).max(0.0))
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(inner)
}

fn repair_empty_state(k: &Kit) -> El {
    let c = &k.c;
    col()
        .w_full()
        .h_full()
        .gap(12.0)
        .items_center()
        .justify_center()
        .child(
            el()
                .size(44.0, 44.0)
                .radius(12.0)
                .fill(c.layer_02)
                .center()
                .child(icon(&crate::tools::ACCESSIBILITY, 22.0).color(c.icon_base)),
        )
        .child(
            text(t::a11y_nothing_title())
                .font(k.ty.ui_medium)
                .color(c.text_base)
                .align(Align::Center),
        )
        .child(
            text(t::a11y_nothing_about())
                .font(k.ty.small)
                .color(c.text_muted)
                .wrap()
                .align(Align::Center)
                .max_w(360.0),
        )
        .child(el().pt(8.0).child(
            Button::new(t::a11y_show_findings())
                .variant(ButtonVariant::Outline)
                .on_press(|s: &mut App, _tx: &mut Tx| {
                    s.edit.a11y.pane = Pane::Findings;
                })
                .build(k)
                .key("a11y-show-findings"),
        ))
}

fn figure_row(s: &App, k: &Kit, f: &FigureMissingAlt, key: &str, alt_edit: &TextEdit) -> El {
    let c = &k.c;
    let st = &s.edit.a11y;
    let label = t::a11y_figure_label(f.page as u64, f.display_index.max(1) as u64);
    let decorative = st.figure_decorative.contains(key);
    let alt_text = alt_edit.text.trim().to_string();
    // The tile asks for its crop as it nears the pane's view and lets it go as it leaves, so a
    // list of any length renders only the previews around what's on screen.
    let (shown_key, near_key) = (key.to_string(), key.to_string());
    // Keyed by tab too: another tab's figure of the same key mounts a tile of its own, which
    // reports where it is afresh.
    let tab = st.draft_tab.unwrap_or_default();
    let mut tile = el()
        .key(format!("a11y-tile-{tab}-{key}"))
        .size(FIGURE_TILE, FIGURE_TILE)
        .radius(6.0)
        .fill(Color::WHITE)
        .border(1.0, c.border_base)
        .clip_soft(0.0)
        .center()
        .on_visible(move |s: &mut App, on: bool, tx: &mut Tx| {
            figure_seen(s, &shown_key, Some(on), None);
            tx.live_only();
        })
        .on_intersection(
            IntersectionSpec::new()
                .root("a11y-repair-body")
                .root_margin([CROP_LOOKAHEAD, 0.0, CROP_LOOKAHEAD, 0.0]),
            move |s: &mut App, e, tx: &mut Tx| {
                figure_seen(s, &near_key, None, Some(e.is_intersecting));
                tx.live_only();
            },
        );
    if let Some((px, w, h)) = st.crops.get(key) {
        let side = FIGURE_TILE;
        let scale = (side / w.max(1.0)).min(side / h.max(1.0));
        tile = tile.child(
            el()
                .size((w * scale).max(1.0), (h * scale).max(1.0))
                .pixels_fit(px, SurfaceFit::Fit),
        );
    } else {
        tile = tile.child(icon(&ic::PHOTO, 18.0).color(c.icon_faint));
    }

    let item = label.clone();
    let go_page = f.page;
    let head = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(
            text(label.clone())
                .font(k.ty.small_medium)
                .color(c.text_base)
                .truncate()
                .grow(1.0)
                .min_w(0.0),
        )
        .child(
            Button::new(t::a11y_go_to_page(f.page as u64))
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .on_press(move |s: &mut App, _tx: &mut Tx| {
                    jump_to(s, go_page.saturating_sub(1), item.clone())
                })
                .build(k)
                .key(format!("a11y-figure-goto-{key}")),
        );

    let field: El = if decorative {
        el()
            .h(48.0)
            .grow(1.0)
            .min_w(0.0)
            .center_y()
            .child(
                text(t::a11y_decorative_note())
                    .font(k.ty.small)
                    .color(c.text_muted)
                    .wrap(),
            )
    } else {
        let kk = key.to_string();
        TextInput::new(alt_edit)
            .label(label.clone())
            .placeholder(t::a11y_figure_placeholder())
            .width(None)
            .height(48.0)
            .on_edit(move |s: &mut App| {
                s.edit
                    .a11y
                    .figure_alts
                    .entry(kk.clone())
                    .or_insert_with(|| TextEdit::new(""))
            })
            .on_change(clear_error)
            .on_submit(|s: &mut App, _tx: &mut Tx| apply(s))
            .build(k)
            .key(format!("a11y-alt-{key}"))
            .grow(1.0)
            .min_w(0.0)
    };
    let dec_key = key.to_string();
    let dec = Checkbox::new(decorative)
        .label(t::a11y_decorative())
        .on_toggle(move |s: &mut App| {
            let st = &mut s.edit.a11y;
            if !st.figure_decorative.remove(&dec_key) {
                st.figure_decorative.insert(dec_key.clone());
            }
            st.error = None;
        })
        .build(k)
        .key(format!("a11y-decorative-{key}"));
    let field_row = row()
        .w_full()
        .gap(8.0)
        .center_y()
        .child(field)
        .child(dec);

    let filename = s
        .tab()
        .and_then(|t| t.path.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let weak = !decorative && !alt_text.is_empty() && is_weak_alt(&alt_text, filename);
    let warning_row = row()
        .key(format!("a11y-weak-{key}"))
        .w_full()
        .h(16.0)
        .items_center()
        .children(weak.then(|| {
            text(t::a11y_alt_weak())
                .font(k.ty.small)
                .color(warn_color(k))
                .truncate()
                .min_w(0.0)
        }));

    row()
        .key(format!("a11y-figure-{key}"))
        .w_full()
        .min_h(FIGURE_ROW_H)
        .gap(12.0)
        .items_center()
        .child(tile)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(head)
                .child(field_row)
                .child(warning_row),
        )
}

fn repair_body(s: &App, k: &Kit, report: Option<&StandardsReport>, body_h: f32) -> El {
    let c = &k.c;
    let st = &s.edit.a11y;
    let inner = match report {
        None if st.check_failed => check_failed_state(k),
        None => col()
            .w_full()
            .pt(24.0)
            .gap(8.0)
            .items_center()
            .child(
                text(t::a11y_checking())
                    .font(k.ty.ui)
                    .color(c.text_muted)
                    .align(Align::Center),
            ),
        Some(rep) if !has_anything_to_repair(rep) => repair_empty_state(k),
        Some(rep) => {
            let changes = auto_changes(rep);
            let mut body = col().w_full().gap(14.0);
            if let Some(err) = &st.error {
                body = body.child(
                    chrome::inline_error("a11y-repair-error", err.clone(), k).w_full(),
                );
            }
            if !rep.modify_permitted {
                body = body.child(
                    chrome::inline_error(
                        "a11y-perms-blocked",
                        t::a11y_perms_blocked().to_string(),
                        k,
                    )
                    .w_full(),
                );
            }
            let signed = rep.signed
                || s.tab().and_then(|t| t.edit.editor.as_ref()).is_some_and(|e| {
                    reader_ops::edit::forms::certification(&e.doc).is_some()
                        || e.doc.signatures() > 0
                });
            if signed {
                body = body.child(
                    text(t::a11y_repair_signed_warn())
                        .font(k.ty.small)
                        .color(warn_color(k))
                        .wrap()
                        .w_full()
                        .key("a11y-signed-warn"),
                );
            }

            if !changes.is_empty() {
                let mut auto = col().w_full().gap(4.0).key("a11y-auto-section");
                auto = auto.child(
                    Checkbox::new(st.auto_fix)
                        .label(t::a11y_auto())
                        .on_toggle(|s: &mut App| {
                            let st = &mut s.edit.a11y;
                            st.auto_fix = !st.auto_fix;
                            st.error = None;
                        })
                        .build(k)
                        .key("a11y-auto"),
                );
                auto = auto.child(
                    text(t::a11y_auto_note())
                        .font(k.ty.small)
                        .color(c.text_muted)
                        .wrap()
                        .w_full()
                        .pl(24.0),
                );
                // ControlSize::Small buttons pad 10 pt inside; pull the row in so the
                // chevron lines up with the 24 pt description indent.
                auto = auto.child(
                    row().w_full().pl(14.0).child(
                        Button::new(t::a11y_what_changes(changes.len() as u64))
                            .variant(ButtonVariant::Ghost)
                            .control_size(ControlSize::Small)
                            .icon(if st.what_changes_open {
                                &ic::OUTLINE_CHEVRON_DOWN
                            } else {
                                &ic::OUTLINE_CHEVRON_RIGHT
                            })
                            .expanded(st.what_changes_open)
                            .on_press(|s: &mut App, _tx: &mut Tx| {
                                s.edit.a11y.what_changes_open = !s.edit.a11y.what_changes_open;
                            })
                            .build(k)
                            .key("a11y-what-changes"),
                    ),
                );
                if st.what_changes_open && st.auto_fix {
                    let mut list = col().w_full().gap(3.0).pl(24.0).key("a11y-changes-list");
                    for (i, change) in changes.iter().enumerate() {
                        list = list.child(
                            row()
                                .key(format!("a11y-change-{i}"))
                                .w_full()
                                .min_h(20.0)
                                .gap(6.0)
                                .items_center()
                                .child(icon(&ic::MINUS, 12.0).color(c.icon_muted))
                                .child(
                                    text(change.clone())
                                        .font(k.ty.small)
                                        .color(c.text_muted)
                                        .wrap()
                                        .grow(1.0)
                                        .min_w(0.0),
                                ),
                        );
                    }
                    auto = auto.child(list);
                }
                body = body.child(auto);
            }

            if title_needed(rep) {
                let h1 = heading_one(rep);
                let mut line = row()
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .child(
                        text(t::a11y_guided_title())
                            .font(k.ty.small)
                            .color(c.text_muted)
                            .w(148.0),
                    )
                    .child(
                        TextInput::new(&st.title)
                            .label(t::a11y_guided_title())
                            .placeholder(t::a11y_title_placeholder())
                            .width(None)
                            .on_edit(|s: &mut App| &mut s.edit.a11y.title)
                            .on_change(clear_error)
                            .on_submit(|s: &mut App, _tx: &mut Tx| apply(s))
                            .build(k)
                            .key("a11y-title")
                            .grow(1.0)
                            .min_w(0.0),
                    );
                if st.title.text.trim().is_empty()
                    && let Some(heading) = h1
                {
                    let fill = heading.clone();
                    line = line.child(
                        Button::new(t::a11y_use_heading(heading))
                            .variant(ButtonVariant::Ghost)
                            .control_size(ControlSize::Small)
                            .on_press(move |s: &mut App, _tx: &mut Tx| {
                                s.edit.a11y.title = TextEdit::new(fill.clone());
                                s.edit.a11y.error = None;
                            })
                            .build(k)
                            .key("a11y-use-heading"),
                    );
                }
                body = body.child(line.key("a11y-title-row"));
            }

            if lang_needed(rep) {
                let tag = st.lang.text.trim().to_string();
                let invalid = !tag.is_empty() && !validate_bcp47(&tag);
                let note: Option<El> = if tag.is_empty() {
                    None
                } else if invalid {
                    Some(
                        chrome::inline_error("a11y-lang-err", t::a11y_lang_invalid(&tag), k)
                            .w_full()
                            .key("a11y-lang-err-row"),
                    )
                } else if !is_common_lang(&tag) {
                    Some(
                        text(t::a11y_lang_unknown())
                            .font(k.ty.small)
                            .color(c.text_muted)
                            .truncate()
                            .w_full()
                            .key("a11y-lang-note"),
                    )
                } else {
                    None
                };
                let line = row()
                    .w_full()
                    .gap(8.0)
                    .items_center()
                    .child(
                        text(t::a11y_guided_lang())
                            .font(k.ty.small)
                            .color(c.text_muted)
                            .w(148.0),
                    )
                    .child(
                        TextInput::new(&st.lang)
                            .label(t::a11y_guided_lang())
                            .placeholder(t::a11y_lang_placeholder())
                            .width(None)
                            .invalid(invalid)
                            .on_edit(|s: &mut App| &mut s.edit.a11y.lang)
                            .on_change(clear_error)
                            .on_submit(|s: &mut App, _tx: &mut Tx| apply(s))
                            .build(k)
                            .key("a11y-lang")
                            .grow(1.0)
                            .min_w(0.0),
                    );
                let reserved = row()
                    .key("a11y-lang-line")
                    .w_full()
                    .h(18.0)
                    .pl(156.0)
                    .items_center()
                    .children(note);
                body = body.child(col().w_full().gap(4.0).child(line).child(reserved));
            }

            if !rep.figures_missing_alt.is_empty() {
                let mut figures = col().w_full().gap(8.0).child(
                    text(t::a11y_figures_heading(
                        rep.figures_missing_alt.len() as u64,
                    ))
                    .font(k.ty.small_medium)
                    .color(c.text_base)
                    .pt(4.0)
                    .key("a11y-figures-heading"),
                );
                let empty = TextEdit::default();
                for f in &rep.figures_missing_alt {
                    let key = figure_key(f);
                    let edit = st.figure_alts.get(&key).unwrap_or(&empty);
                    figures = figures.child(figure_row(s, k, f, &key, edit));
                }
                body = body.child(figures);
            }
            body
        }
    };
    col()
        .key("a11y-repair-body")
        .w_full()
        .h((body_h - HEAD_H).max(0.0))
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(inner)
}

fn apply_width(k: &Kit, count: usize) -> f32 {
    let mut w: f32 = 0.0;
    for n in [1usize, count.max(1), 10, 99] {
        let label = t::a11y_apply(n as u64);
        let measured = rune::text::measure(&label, &[], k.ty.ui_medium, None).0.ceil();
        w = w.max(measured);
    }
    (w + 32.0).max(96.0)
}

fn footer(s: &App, k: &Kit, report: Option<&StandardsReport>) -> El {
    let st = &s.edit.a11y;
    if st.pane == Pane::Findings {
        return actions(k).child(close_button(k));
    }
    match report {
        None => actions(k).child(close_button(k)),
        Some(rep) if !has_anything_to_repair(rep) => actions(k).child(close_button(k)),
        Some(rep) => {
            let count = fix_count(st, rep);
            if count == 0 {
                actions(k)
                    .child(
                        text(t::a11y_apply_step())
                            .font(k.ty.small)
                            .color(k.c.text_muted)
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(close_button(k))
            } else {
                let disabled = !rep.modify_permitted || lang_input_invalid(st, rep);
                let w = apply_width(k, count);
                actions(k)
                    .child(
                        Button::new(t::cancel())
                            .variant(ButtonVariant::Ghost)
                            .on_press(close)
                            .build(k)
                            .key("a11y-cancel"),
                    )
                    .child(
                        Button::new(t::a11y_apply(count as u64))
                            .variant(ButtonVariant::Submit)
                            .disabled(disabled)
                            .on_press(|s: &mut App, _tx: &mut Tx| apply(s))
                            .build(k)
                            .key("a11y-apply")
                            .w(w),
                    )
            }
        }
    }
}

pub fn layers(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let st = &s.edit.a11y;
    if !st.open {
        return;
    }
    let report = cached_report(s).cloned();
    let [win_w, win_h] = win_size(s);
    let width = (win_w - 32.0).min(640.0);
    let body_h = (win_h - 280.0).clamp(280.0, 440.0);
    let labels = [t::a11y_pane_findings(), t::a11y_pane_repair()];
    let picked = if st.pane == Pane::Repair { 1 } else { 0 };
    let pane_switch = SegmentedControl::new(&labels, Some(picked))
        .width(None)
        .label(t::a11y_title())
        .on_pick(|s: &mut App, i, _tx: &mut Tx| {
            let pane = if i == 1 { Pane::Repair } else { Pane::Findings };
            if s.edit.a11y.pane != pane {
                s.edit.a11y.pane = pane;
                s.edit.a11y.error = None;
            }
            ensure_cached(s);
        })
        .build(k)
        .key("a11y-pane");
    let head = pane_head(s, k, report.as_ref());
    let scroll_body = match st.pane {
        Pane::Findings => findings_body(s, k, report.as_ref(), body_h),
        Pane::Repair => repair_body(s, k, report.as_ref(), body_h),
    };
    let pane = col()
        .w_full()
        .h(body_h)
        .min_h(0.0)
        .gap(0.0)
        .child(head)
        .child(scroll_body);
    let body = col()
        .w_full()
        .px(16.0)
        .gap(10.0)
        .child(row().w_full().child(pane_switch))
        .child(pane);
    let d = Dialog::new("accessibility", t::a11y_title())
        .close_button(false)
        .width(width)
        .fit()
        .open(true)
        .on_close(close);
    d.child(body)
        .child(footer(s, k, report.as_ref()))
        .build(k, layer);
}

fn pill_row(
    s: &App,
    k: &Kit,
    key: &str,
    timer_key: &str,
    msg: &str,
    at: Instant,
    action: Option<(&str, El)>,
) -> El {
    let c = &k.c;
    let timer = chrome::Countdown::new(PILL_LIFE, at);
    let text_w = rune::text::measure(msg, &[], k.ty.small_medium, None).0.ceil();
    let action_w = action.as_ref().map_or(0.0, |(label, _)| {
        rune::text::measure(label, &[], k.ty.small_medium, None).0.ceil() + 18.0
    });
    let widest = text_w + action_w + 12.0 + 4.0 + 6.0 + 32.0;
    let avail = if s.canvas[0] > 0.0 {
        (s.canvas[0] - 32.0).max(0.0)
    } else {
        f32::INFINITY
    };
    let w = widest.min(avail.max(48.0));
    let mut p = row()
        .key(key.to_string())
        .role("status")
        .min_h(28.0)
        .w(w)
        .pl(12.0)
        .pr(4.0)
        .gap(6.0)
        .radius(14.0)
        .center_y()
        .shrink()
        .min_w(0.0)
        .fill(c.bg_base)
        .child(
            text(msg.to_string())
                .font(k.ty.small_medium)
                .color(c.text_base)
                .wrap()
                .shrink()
                .min_w(0.0),
        );
    if let Some((_, btn)) = action {
        p = p.child(btn);
    }
    p = p.child(timer.line(timer_key, w, 14.0, k));
    row()
        .w_full()
        .px(16.0)
        .justify_center()
        .child(k.elevate(p, &k.elevation.floating))
}

/// The last repair's confirmation pill (with inline Undo) or the last jump's pill (Back to check).
pub fn pill(s: &App, k: &Kit) -> Option<El> {
    if s.edit.a11y.open {
        return None;
    }
    let st = &s.edit.a11y;
    let now = Instant::now();
    let repaired_here = st.repaired_key.is_some() && st.repaired_key == current_key(s);
    if repaired_here
        && let Some((msg, at)) = &st.done_pill
        && now < *at + PILL_LIFE
    {
        let undo = Button::new(t::undo())
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(|s: &mut App, _tx: &mut Tx| undo_repair(s))
            .build(k)
            .key("a11y-pill-undo");
        return Some(pill_row(
            s,
            k,
            "a11y-repair-pill",
            "a11y-pill-time",
            msg,
            *at,
            Some((t::undo(), undo)),
        ));
    }
    if let Some((msg, at)) = &st.jump_pill
        && now < *at + PILL_LIFE
    {
        let back = Button::new(t::a11y_back_to_check())
            .variant(ButtonVariant::Ghost)
            .control_size(ControlSize::Small)
            .on_press(|s: &mut App, tx: &mut Tx| {
                s.edit.a11y.jump_pill = None;
                open(s, Pane::Findings, tx);
            })
            .build(k)
            .key("a11y-pill-back");
        return Some(pill_row(
            s,
            k,
            "a11y-jump-pill",
            "a11y-jump-time",
            msg,
            *at,
            Some((t::a11y_back_to_check(), back)),
        ));
    }
    None
}

pub fn error_pill(s: &App, k: &Kit) -> Option<El> {
    let title = s.edit.a11y.error.clone()?;
    Some(chrome::error_pill(
        chrome::Failed {
            key: "a11y-error",
            title,
            about: None,
            fix: None,
            details: None,
            close: dismiss_error,
        },
        k,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color) -> f32 {
        0.2126 * c.r.clamp(0.0, 1.0)
            + 0.7152 * c.g.clamp(0.0, 1.0)
            + 0.0722 * c.b.clamp(0.0, 1.0)
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn status_colors_meet_wcag_contrast_in_light_and_dark() {
        for dark in [false, true] {
            let k = rune_theme_opencode::kit(dark);
            let surfaces = [k.c.layer_01, k.c.layer_02];
            for (name, ink) in [
                ("pass text", pass_color(k)),
                ("fail text", fail_color(k)),
                ("warn text", warn_color(k)),
            ] {
                for bg in surfaces {
                    let ratio = contrast(ink, bg);
                    assert!(
                        ratio >= 4.5,
                        "{name} in {}: {ratio:.2}:1 on a panel",
                        if dark { "dark" } else { "light" }
                    );
                }
            }
            for (name, ink) in [
                ("pass glyph", pass_color(k)),
                ("fail glyph", fail_color(k)),
                ("warn glyph", warn_color(k)),
                ("neutral glyph", k.c.text_muted),
                ("review glyph", k.c.icon_muted),
            ] {
                for bg in surfaces {
                    let ratio = contrast(ink, bg);
                    assert!(
                        ratio >= 3.0,
                        "{name} in {}: {ratio:.2}:1 on a panel",
                        if dark { "dark" } else { "light" }
                    );
                }
            }
        }
    }

    fn failing_check(id: &str, auto_fixable: bool) -> StandardCheck {
        StandardCheck {
            id: id.to_string(),
            section: CheckSection::DocumentMetadata,
            title: id.to_string(),
            rule: String::new(),
            status: CheckStatus::Fail,
            value: String::new(),
            auto_fixable,
            guided_fixable: false,
            instances: Vec::new(),
        }
    }

    #[test]
    fn fix_counts_match_the_checks_that_flip_with_blank_and_filled_title() {
        let auto_ids = [
            "tagged",
            "structure-tree",
            "display-title",
            "page-tab-order",
            "content-tagged",
            "content-artifacts",
            "links-structure",
        ];
        let mut checks: Vec<StandardCheck> = auto_ids
            .iter()
            .map(|id| failing_check(id, true))
            .collect();
        checks.push(failing_check("xmp-metadata", true));
        checks.push(failing_check("document-title", false));
        checks.push(failing_check("document-language", false));
        checks.push(failing_check("fonts-embedded", false));
        let report = StandardsReport {
            checks,
            ..StandardsReport::default()
        };

        let mut st = State {
            auto_fix: true,
            ..State::default()
        };
        assert_eq!(auto_check_count(&report, true), auto_ids.len());
        assert_eq!(fix_count(&st, &report), auto_ids.len());
        assert!(!auto_changes(&report).contains(&t::a11y_chg_xmp().to_string()));

        st.title = TextEdit::new("Annual Report");
        assert_eq!(fix_count(&st, &report), auto_ids.len() + 2);
        st.auto_fix = false;
        assert_eq!(fix_count(&st, &report), 2);

        let titled = StandardsReport {
            doc_title: Some("Annual Report".into()),
            ..report
        };
        assert_eq!(auto_check_count(&titled, true), auto_ids.len() + 1);
        assert!(auto_changes(&titled).contains(&t::a11y_chg_xmp().to_string()));
    }

    /// A tagged PDF with `n` figures missing /Alt, ten to a page, each with a Layout /BBox over
    /// the grey square its marked content paints (a full 144×144 crop).
    fn figures_pdf(n: usize) -> Vec<u8> {
        const PER_PAGE: usize = 10;
        let pages = n.div_ceil(PER_PAGE).max(1);
        // 1 catalog, 2 page tree, then the pages, their contents, the tree root, <Document> and
        // the figures.
        let page_obj = |p: usize| 3 + p;
        let content_obj = |p: usize| 3 + pages + p;
        let root_obj = 3 + 2 * pages;
        let doc_obj = root_obj + 1;
        let fig_obj = |i: usize| doc_obj + 1 + i;
        let fig_box = |i: usize| {
            let y1 = 1660.0 - 165.0 * (i % PER_PAGE) as f32;
            [40.0, y1 - 150.0, 190.0, y1]
        };
        let refs = |objs: &mut dyn Iterator<Item = usize>| {
            objs.map(|o| format!("{o} 0 R")).collect::<Vec<_>>().join(" ")
        };
        let mut objs: Vec<Vec<u8>> = vec![
            format!(
                "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true >> /StructTreeRoot {root_obj} 0 R >>"
            )
            .into_bytes(),
            format!(
                "<< /Type /Pages /Kids [{}] /Count {pages} /MediaBox [0 0 300 1700] >>",
                refs(&mut (0..pages).map(page_obj))
            )
            .into_bytes(),
        ];
        for p in 0..pages {
            objs.push(
                format!("<< /Type /Page /Parent 2 0 R /Contents {} 0 R >>", content_obj(p))
                    .into_bytes(),
            );
        }
        for p in 0..pages {
            let mut body = String::new();
            for i in (p * PER_PAGE)..((p + 1) * PER_PAGE).min(n) {
                let [x0, y0, x1, y1] = fig_box(i);
                body.push_str(&format!(
                    "/Figure << /MCID {} >> BDC 0.5 g {x0} {y0} {} {} re f EMC\n",
                    i % PER_PAGE,
                    x1 - x0,
                    y1 - y0
                ));
            }
            let mut s = format!("<< /Length {} >>\nstream\n", body.len()).into_bytes();
            s.extend_from_slice(body.as_bytes());
            s.extend_from_slice(b"\nendstream");
            objs.push(s);
        }
        objs.push(format!("<< /Type /StructTreeRoot /K [{doc_obj} 0 R] >>").into_bytes());
        objs.push(
            format!(
                "<< /Type /StructElem /S /Document /P {root_obj} 0 R /K [{}] >>",
                refs(&mut (0..n).map(fig_obj))
            )
            .into_bytes(),
        );
        for i in 0..n {
            let [x0, y0, x1, y1] = fig_box(i);
            objs.push(
                format!(
                    "<< /Type /StructElem /S /Figure /P {doc_obj} 0 R /Pg {} 0 R /K {} /A << /O /Layout /BBox [{x0} {y0} {x1} {y1}] >> >>",
                    page_obj(i / PER_PAGE),
                    i % PER_PAGE
                )
                .into_bytes(),
            );
        }
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offs = Vec::with_capacity(objs.len());
        for (i, body) in objs.iter().enumerate() {
            offs.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let x = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f\r\n", objs.len() + 1).as_bytes(),
        );
        for o in offs {
            out.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n",
                objs.len() + 1
            )
            .as_bytes(),
        );
        out
    }

    /// Scroll the Repair pane so figures \`window\` are near the view, the middle one on screen, as
    /// their tiles report it; render what that asks for, as the crop jobs would, in that order.
    /// The figures rendered, in order.
    fn scroll_to(
        crops: &mut Crops,
        plans: &HashMap<String, CropPlan>,
        doc: &Document,
        keys: &[String],
        window: std::ops::Range<usize>,
    ) -> Vec<String> {
        for k in keys {
            if !window.contains(&plans[k].order) && crops.near.contains(k) {
                crops.set_near(k, false);
            }
        }
        for k in &keys[window.clone()] {
            crops.set_near(k, true);
        }
        let mid = &keys[window.start + window.len() / 2];
        crops.set_shown(mid, true);
        let mut rendered = Vec::new();
        while let Some(k) = crops.next(plans) {
            let crop = render_crop(doc, &plans[&k], &CancelToken::new()).expect("crop renders");
            assert!(crop.width > 0 && crop.height > 0 && crop.width.max(crop.height) <= 144);
            assert_eq!(crop.rgba.len(), (crop.width * crop.height * 4) as usize);
            crops.insert(k.clone(), crop);
            rendered.push(k);
        }
        crops.set_shown(mid, false);
        rendered
    }

    fn checked_figures(n: usize) -> (Document, Vec<String>, HashMap<String, CropPlan>) {
        let doc = Document::from_bytes(figures_pdf(n), None).expect("open");
        let checked =
            run_check(&doc, Path::new("figures.pdf"), None, &CancelToken::new()).expect("check");
        let keys: Vec<String> = checked.report.figures_missing_alt.iter().map(figure_key).collect();
        assert_eq!(keys.len(), n);
        assert_eq!(checked.plans.len(), n, "every figure has a crop plan");
        (doc, keys, checked.plans)
    }

    /// Figure previews stopped at the 64th figure: a longer document showed placeholders for
    /// the rest however far the list was scrolled.
    #[test]
    fn figures_past_the_64th_get_previews_as_they_near_the_view() {
        let (doc, keys, plans) = checked_figures(90);
        let mut crops = Crops::default();
        for start in (0..90).step_by(6) {
            let window = start..(start + 8).min(90);
            let rendered = scroll_to(&mut crops, &plans, &doc, &keys, window.clone());
            // The tile on screen comes first, then the rest near it.
            if let Some(first) = rendered.first() {
                assert_eq!(first, &keys[window.start + window.len() / 2]);
            }
            for k in &keys[window] {
                assert!(crops.get(k).is_some(), "figure {k} has no preview near the view");
            }
        }
        for k in &keys[64..] {
            assert!(crops.held.contains_key(k), "figure {k} past the 64th never rendered");
        }
    }

    #[test]
    fn previews_away_from_the_view_stay_within_budget_and_come_back() {
        let (doc, keys, plans) = checked_figures(90);
        let mut crops = Crops::default();
        let mut most = 0;
        for start in (0..90).step_by(6) {
            scroll_to(&mut crops, &plans, &doc, &keys, start..(start + 8).min(90));
            assert!(crops.away_bytes() <= CROP_KEEP_BYTES);
            most = most.max(crops.held.values().map(|h| h.bytes).sum::<usize>());
        }
        let near_bytes = 8 * 144 * 144 * 4;
        assert!(most <= CROP_KEEP_BYTES + near_bytes, "held {most} bytes");
        // The top of the list left the view first, so it went first.
        assert!(crops.get(&keys[0]).is_none(), "the first figure's preview was kept");
        let rendered = scroll_to(&mut crops, &plans, &doc, &keys, 0..8);
        assert_eq!(rendered.len(), 8, "the top's previews render again: {rendered:?}");
        for k in &keys[0..8] {
            assert!(crops.get(k).is_some());
        }
        assert!(crops.away_bytes() <= CROP_KEEP_BYTES);
    }
}
