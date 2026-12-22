//! One recent list for embedded and browser hosts. Keep the page-space point under the
//! reader's eye rather than a scroll offset that stops making sense after rotation.
//! Settings' Keep recent files (the desktop's `recent-files`, on by default) turns it off: the
//! list and every kept copy go at once, and nothing opened is added until it's on again.
use super::*;
use reader_core::par::{SystemTime, UNIX_EPOCH};
use reader_ops::edit::journal::Identity;
use std::collections::{HashMap, VecDeque};

const LIMIT: usize = 8;
const BUDGET: usize = 64 << 20;
const PER_FILE: usize = 32 << 20;

#[derive(Clone)]
pub struct RecentFile {
    pub id: String,
    pub name: String,
    pub page: usize,
    pub point: [f32; 2],
    pub zoom: f32,
    pub timestamp: u64,
    pub size: usize,
}

pub enum RecentChange {
    Put(RecentFile, Vec<u8>),
    Position(RecentFile),
    Remove(String),
    Clear,
    Open(String),
}

#[derive(Default)]
pub(super) struct Recents {
    list: Vec<RecentFile>,
    // The local copy also lets the embedded view work with browser storage disabled.
    cache: HashMap<String, Document>,
    pub(super) active: Option<String>,
    changes: VecDeque<RecentChange>,
    last_write: u64,
    cleared: bool,
    /// Keep recent files is off.
    off: bool,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

impl Recents {
    fn prune(&mut self) {
        let mut total = 0;
        self.list.retain(|item| {
            total += item.size;
            total <= BUDGET
        });
        self.list.truncate(LIMIT);
        self.cache.retain(|id, _| self.list.iter().any(|e| &e.id == id));
    }
}

impl MobileView {
    pub fn recent_files(&self) -> &[RecentFile] {
        &self.recents.list
    }

    /// What Home lists: frozen while it stays up over an opening document.
    pub(super) fn home_recents(&self) -> &[RecentFile] {
        match &self.opening {
            Some(shown) if self.doc.is_some() => shown,
            _ => &self.recents.list,
        }
    }

    /// Settings' Keep recent files.
    pub fn keep_recents(&self) -> bool {
        !self.recents.off
    }

    /// Off, the list and the host's kept copies go (`RecentChange::Clear`, also for copies an
    /// earlier visit left), and no document opened is added; on, those opened from then on are.
    pub fn set_keep_recents(&mut self, keep: bool) {
        if !keep {
            self.clear_recents();
            for slot in &mut self.pages {
                if let Some(st) = &mut slot.state {
                    st.recent = None;
                }
            }
        }
        self.recents.off = !keep;
    }

    pub fn take_recent_change(&mut self) -> Option<RecentChange> {
        self.recents.changes.pop_front()
    }

    pub fn hydrate_recents(&mut self, entries: Vec<RecentFile>) {
        let r = &mut self.recents;
        if r.cleared || r.off {
            return;
        }
        for entry in entries {
            if entry.size <= PER_FILE
                && entry.zoom.is_finite()
                && entry.point.iter().all(|v| v.is_finite())
                && !r.list.iter().any(|f| f.id == entry.id)
            {
                r.list.push(entry);
            }
        }
        r.list.sort_by_key(|f| std::cmp::Reverse(f.timestamp));
        r.prune();
    }

    pub fn remove_recent(&mut self, id: &str) {
        let r = &mut self.recents;
        r.list.retain(|f| f.id != id);
        r.cache.remove(id);
        if r.active.as_deref() == Some(id) {
            r.active = None;
        }
        r.changes.push_back(RecentChange::Remove(id.into()));
    }

    pub fn clear_recents(&mut self) {
        self.recents = Recents { cleared: true, ..Default::default() };
        self.recents.changes.push_back(RecentChange::Clear);
    }

    pub(super) fn choose_recent(&mut self, id: &str) {
        if let Some(doc) = self.recents.cache.get(id).cloned() {
            if let Err(e) = self.resume_recent(id, doc) {
                self.report(e);
            }
        } else {
            self.recents.changes.push_back(RecentChange::Open(id.into()));
        }
    }

    pub fn reopen_recent(&mut self, id: &str, bytes: Vec<u8>) -> Result<(), String> {
        if self.doc.is_some() || bytes.len() > PER_FILE {
            return Ok(());
        }
        self.resume_recent(id, Document::from_bytes(bytes, None).map_err(|e| e.to_string())?)
    }

    fn resume_recent(&mut self, id: &str, doc: Document) -> Result<(), String> {
        let Some(i) = self.recents.list.iter().position(|f| f.id == id) else { return Ok(()) };
        let mut entry = self.recents.list[i].clone();
        self.load_document(entry.name.clone(), doc.clone())?;
        // A pinch is transient: reopening on the zoomed-in corner of a form can look
        // like a blank page. Keep the reading line and return to the new screen's fit width.
        self.restore((entry.page, Point::new(entry.point[0], entry.point[1])), self.reading_anchor());
        (entry.page, entry.point, entry.zoom) = self.reading_position();
        entry.timestamp = now();
        let r = &mut self.recents;
        r.active = Some(entry.id.clone());
        r.cache.insert(entry.id.clone(), doc);
        r.list.remove(i);
        r.list.insert(0, entry.clone());
        r.changes.push_back(RecentChange::Position(entry));
        Ok(())
    }

    fn reading_anchor(&self) -> Point {
        Point::new(self.viewport[0] * 0.5, self.viewport[1] * 0.35)
    }

    fn reading_position(&self) -> (usize, [f32; 2], f32) {
        let (page, p) = self.anchor(self.reading_anchor());
        (page, [p.x, p.y], self.zoom() / self.fit)
    }

    pub(super) fn remember(&mut self, doc: Document) {
        if self.recents.off {
            return;
        }
        let Some(pdf) = doc.engine_file() else { return };
        let bytes = pdf.data().as_ref();
        if bytes.len() > PER_FILE || doc.is_encrypted() {
            return;
        }
        let id = Identity::from_bytes(std::path::Path::new(&self.name), bytes, 0).hash;
        let (page, point, zoom) = self.reading_position();
        let item = RecentFile { id: id.clone(), name: self.name.clone(), page, point, zoom, size: bytes.len(), timestamp: now() };
        let r = &mut self.recents;
        r.list.retain(|f| f.id != id);
        r.list.insert(0, item.clone());
        r.cache.insert(id.clone(), doc);
        r.active = Some(id);
        r.prune();
        if cfg!(target_arch = "wasm32") {
            r.changes.push_back(RecentChange::Put(item, bytes.to_vec()));
        }
    }

    pub(super) fn remember_position(&mut self, force: bool) {
        if self.recents.active.is_none() || self.layout.is_empty() || self.dirty() {
            return;
        }
        let (page, point, zoom) = self.reading_position();
        let r = &mut self.recents;
        let Some(entry) = r.list.iter_mut().find(|f| Some(&f.id) == r.active.as_ref()) else { return };
        if (entry.page, entry.point, entry.zoom) == (page, point, zoom) {
            return;
        }
        let timestamp = now();
        if !force && timestamp.saturating_sub(r.last_write) < 250 {
            return;
        }
        r.last_write = timestamp;
        entry.page = page;
        entry.point = point;
        entry.zoom = zoom;
        entry.timestamp = timestamp;
        if cfg!(target_arch = "wasm32") {
            r.changes.push_back(RecentChange::Position(entry.clone()));
        }
    }

    pub(super) fn finish_recent(&mut self) {
        self.remember_position(true);
        self.recents.active = None;
    }

    pub(super) fn remember_saved(&mut self) {
        if let Some(id) = self.recents.active.take() {
            self.remove_recent(&id);
            if let Some(doc) = self.saved_document() {
                self.remember(doc);
            }
        }
    }
}
