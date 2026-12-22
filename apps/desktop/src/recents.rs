//! The files closed last as the start screen shows them (start.rs): how many pages each has, and
//! its first page drawn small, made on a worker as its tab closes. The session keeps the page
//! counts and the thumbnails' names (`session::RecentMeta`); the thumbnails are PNGs in the
//! cache's `recent` folder, named for the file's path and, after a dash, its size and modification
//! time when it closed. Launch never opens or looks at the files themselves: the thumbnails load on
//! a worker beside the session's restore, and a card is plain paper until its own comes. Without
//! folders (the browser, which keeps no recent files across visits) they last as long as the page.
//! An encrypted document gets none: its first page would sit unencrypted in the cache.
//!
//! Settings ▸ General can turn the list off (`recent-files`, on by default): then no file closed
//! is added, and the list goes from the window, the session and the cache at once.

use crate::app::App;
use crate::background::Lane;
use crate::tab::Tab;
use reader_core::{CancelToken, Document, PixelRect, RenderRequest};
use rune::Pixels;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

/// A thumbnail's pixels: a 140 × 181 point card on a 2× screen (the shelf's smaller cards show
/// the same, scaled down). The page covers it, its top kept, as a page fills a card.
pub const THUMB: [u32; 2] = [280, 362];

const SETTING: &str = "recent-files";

/// Whether the files closed last are kept and shown.
pub fn enabled() -> bool {
    crate::config::switch(SETTING).unwrap_or(true)
}

/// The switch turned.
pub fn set_enabled(s: &mut App, on: bool) {
    save_enabled(on);
    reread(s);
}

/// The setting written, for the touch surface's own switch (src/mobile_web.rs) as for this one.
pub fn save_enabled(on: bool) {
    crate::config::set(SETTING, (!on).then_some(false));
}

/// The setting read again: off, whatever is kept of the list goes.
pub fn reread(s: &mut App) {
    if !enabled() {
        clear(s);
    }
}

/// Forget the files closed last: the list, what the start screen knows of them, and their
/// thumbnails in the cache (on the worker, after any it's still making). The session is saved
/// again without them.
fn clear(s: &mut App) {
    let had = !s.recent.is_empty() || !s.recents.meta.is_empty();
    s.recent.clear();
    s.recents.meta.clear();
    s.recents.shown.clear();
    let dir = folder(s);
    s.recents.send(dir, Job::Clear);
    if had {
        s.mark_dirty();
    }
}

/// What the start screen knows of a recent file without reading it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    pub pages: Option<u32>,
    /// Its thumbnail's name in the cache's `recent` folder (without `.png`).
    pub thumb: Option<String>,
}

pub struct Recents {
    pub meta: HashMap<PathBuf, Meta>,
    /// Thumbnails loaded or made, by name.
    shown: HashMap<String, Pixels>,
    lane: Option<Lane<Job>>,
    tx: Sender<Done>,
    rx: Receiver<Done>,
}

impl Default for Recents {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { meta: HashMap::new(), shown: HashMap::new(), lane: None, tx, rx }
    }
}

enum Job {
    /// Read these thumbnails (at launch).
    Load(Vec<String>),
    /// Draw `doc`'s first page for `path`, then remove every thumbnail but `keep`'s (the recent
    /// files' path keys).
    Make { path: PathBuf, doc: Document, keep: Vec<String> },
    /// Remove every thumbnail.
    Clear,
}

struct Done {
    path: Option<PathBuf>,
    name: String,
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

impl Recents {
    /// The thumbnail of `path`, once loaded or made.
    pub fn thumb(&self, path: &Path) -> Option<&Pixels> {
        self.shown.get(self.meta.get(path)?.thumb.as_ref()?)
    }

    /// `dir`: the thumbnails' folder (`folder`), for the worker's first job.
    fn send(&mut self, dir: Option<PathBuf>, job: Job) {
        if self.lane.is_none() {
            let tx = self.tx.clone();
            self.lane = Lane::new("recent-thumbs", move |job| {
                work(dir.as_deref(), job, &tx);
                true
            })
            .ok();
        }
        if let Some(lane) = &self.lane {
            lane.send(job);
        }
    }
}

/// The app's thumbnails folder: the cache's `recent`.
fn folder(s: &App) -> Option<PathBuf> {
    s.dirs.as_ref().map(|d| d.cache().join("recent"))
}

/// The session's recent files' page counts and thumbnails (`session::Session::recent_meta`): kept,
/// and their thumbnails loaded on a worker.
pub fn restore(s: &mut App, saved: &[crate::session::RecentMeta]) {
    // Off (perhaps in a settings file copied here): none of the list is left in the cache either.
    if !enabled() {
        clear(s);
        return;
    }
    let dir = folder(s);
    let r = &mut s.recents;
    r.meta = saved.iter().filter(|m| s.recent.contains(&m.path)).map(|m| (m.path.clone(), Meta { pages: m.pages, thumb: m.thumb.clone() })).collect();
    let names: Vec<String> = r.meta.values().filter_map(|m| m.thumb.clone()).collect();
    if !names.is_empty() {
        r.send(dir, Job::Load(names));
    }
}

/// What the session keeps, in `s.recent`'s order.
pub fn saved(s: &App) -> Vec<crate::session::RecentMeta> {
    s.recent
        .iter()
        .filter_map(|p| s.recents.meta.get(p).filter(|m| m.pages.is_some() || m.thumb.is_some()).map(|m| crate::session::RecentMeta { path: p.clone(), pages: m.pages, thumb: m.thumb.clone() }))
        .collect()
}

/// `tab` closed and went to the front of `s.recent`: its page count now, its thumbnail on a worker.
pub fn closed(s: &mut App, tab: &Tab) {
    let dir = folder(s);
    let recent = &s.recent;
    let r = &mut s.recents;
    r.meta.retain(|p, _| recent.contains(p));
    let Some(doc) = &tab.doc else { return };
    r.meta.entry(tab.path.clone()).or_default().pages = Some(doc.page_count() as u32);
    if doc.is_encrypted() || doc.page_count() == 0 {
        return;
    }
    let keep = recent.iter().map(|p| path_key(p)).collect();
    r.send(dir, Job::Make { path: tab.path.clone(), doc: doc.clone(), keep });
}

/// Thumbnails done on the worker: shown from this frame, and their names kept in the session.
pub fn poll(s: &mut App) -> bool {
    let mut changed = false;
    while let Ok(d) = s.recents.rx.try_recv() {
        let px = Pixels::new();
        px.set(d.w, d.h, d.rgba);
        if let Some(path) = d.path {
            let Some(m) = s.recents.meta.get_mut(&path) else { continue };
            m.thumb = Some(d.name.clone());
            s.mark_dirty();
        }
        s.recents.shown.insert(d.name, px);
        changed = true;
    }
    if changed {
        let r = &mut s.recents;
        let meta = &r.meta;
        r.shown.retain(|name, _| meta.values().any(|m| m.thumb.as_ref() == Some(name)));
    }
    changed
}

fn work(dir: Option<&Path>, job: Job, tx: &Sender<Done>) {
    match job {
        Job::Load(names) => {
            let Some(dir) = dir else { return };
            for name in names {
                if let Some((w, h, rgba)) = std::fs::read(dir.join(format!("{name}.png"))).ok().and_then(|b| decode(&b)) {
                    let _ = tx.send(Done { path: None, name, w, h, rgba });
                }
            }
        }
        Job::Make { path, doc, keep } => {
            let name = format!("{}-{}", path_key(&path), version_key(&path));
            let Some((w, h, rgba)) = render(&doc) else { return };
            drop(doc);
            if let Some(dir) = dir {
                let written = encode(w, h, &rgba).is_some_and(|png| reader_core::private::dir(dir).and_then(|_| reader_core::private::write(&dir.join(format!("{name}.png")), &png)).is_ok());
                if written {
                    sweep(dir, &keep, &name);
                }
            }
            let _ = tx.send(Done { path: Some(path), name, w, h, rgba });
        }
        Job::Clear => {
            if let Some(dir) = dir {
                let _ = std::fs::remove_dir_all(dir);
            }
            return;
        }
    }
    crate::boot::wake();
}

/// The first page, covering `THUMB` with its top kept, on white.
fn render(doc: &Document) -> Option<(u32, u32, Vec<u8>)> {
    let size = doc.page_size(0).ok().filter(|s| s.w > 0.0 && s.h > 0.0)?;
    let [tw, th] = THUMB;
    let scale = (tw as f32 / size.w).max(th as f32 / size.h);
    let full_w = (size.w * scale).round() as u32;
    let region = PixelRect { x: full_w.saturating_sub(tw) / 2, y: 0, w: tw, h: th };
    let req = RenderRequest { region: Some(region), display_list: false, ..RenderRequest::page(0, scale) };
    let bmp = doc.render(&req, &CancelToken::new()).ok()?;
    (bmp.width > 0 && bmp.height > 0).then_some((bmp.width, bmp.height, bmp.data))
}

fn encode(w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    let mut e = png::Encoder::new(&mut png, w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().ok()?.write_image_data(rgba).ok()?;
    Some(png)
}

fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut r = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let [tw, th] = THUMB;
    let ok = info.color_type == png::ColorType::Rgba && info.bit_depth == png::BitDepth::Eight && info.width <= tw && info.height <= th;
    buf.truncate(info.buffer_size());
    ok.then_some((info.width, info.height, buf))
}

/// Remove the thumbnails of files no longer recent, and `name`'s file's older ones.
fn sweep(dir: &Path, keep: &[String], name: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let own = name.split('-').next().unwrap_or_default();
    for e in entries.flatten() {
        let file = e.file_name();
        let Some(stem) = file.to_str().and_then(|f| f.strip_suffix(".png")) else { continue };
        let key = stem.split('-').next().unwrap_or_default();
        if stem != name && (key == own || !keep.iter().any(|k| k == key)) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// A file's thumbnail key: its path, hashed (FNV-1a, stable across builds).
fn path_key(path: &Path) -> String {
    format!("{:016x}", fnv(path.as_os_str().as_encoded_bytes()))
}

/// The file as it was when it closed: its size and modification time, hashed. 0 when they can't
/// be read (the browser's files, which have no place on disk).
fn version_key(path: &Path) -> String {
    let v = std::fs::metadata(path).ok().map_or(0, |m| {
        let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        fnv(&[m.len().to_le_bytes().as_slice(), &t.to_le_bytes()].concat())
    });
    format!("{v:016x}")
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use std::path::PathBuf;

    /// A tab on `path`, without its document (nothing to draw a thumbnail of).
    fn open(s: &mut App, path: &str) {
        s.tabs.push(crate::tab::Tab::new(s.next_id, PathBuf::from(path)));
        s.next_id += 1;
    }

    fn close(s: &mut App, path: &str) {
        let i = s.tabs.iter().position(|t| t.path == std::path::Path::new(path)).expect("open");
        s.close_tab(i);
    }

    /// #522: Keep recent files is on by default and lists each file closed; turned off, the list
    /// goes from the window and the session, and closing a file adds nothing until it's back on.
    /// #529: with Reopen documents on launch off, the session keeps no tabs to bring back.
    #[test]
    fn recent_files_and_reopen_switches() {
        let mut s = crate::app::init_headless();
        // No folders: no thumbnails folder for the worker, and no session written.
        s.dirs = None;
        s.tabs.clear();
        crate::config::with_test("version = 1\n", || {
            for p in ["/a.pdf", "/b.pdf", "/c.pdf"] {
                open(&mut s, p);
            }
            close(&mut s, "/a.pdf");
            close(&mut s, "/b.pdf");
            assert_eq!(s.recent, [PathBuf::from("/b.pdf"), PathBuf::from("/a.pdf")]);
            let saved = s.session();
            assert_eq!((saved.tabs.len(), saved.recent.len()), (1, 2));

            super::set_enabled(&mut s, false);
            crate::session::set_reopens(&mut s, false);
            assert_eq!((crate::config::switch("recent-files"), crate::config::switch("reopen-documents")), (Some(false), Some(false)));
            assert!(s.recent.is_empty() && s.recents.meta.is_empty());
            let saved = s.session();
            assert!(saved.recent.is_empty() && saved.tabs.is_empty() && saved.split.is_none());
            close(&mut s, "/c.pdf");
            assert!(s.recent.is_empty(), "a file closed while the list is off is kept");

            // Back on: the defaults again, nothing left in the file.
            super::set_enabled(&mut s, true);
            crate::session::set_reopens(&mut s, true);
            assert_eq!(crate::config::export(), "version = 1\n");
            open(&mut s, "/d.pdf");
            assert_eq!(s.session().tabs.len(), 1);
            close(&mut s, "/d.pdf");
            assert_eq!(s.recent, [PathBuf::from("/d.pdf")]);
        });
    }
}

