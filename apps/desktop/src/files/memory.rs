//! Files held in memory (without the `fs` feature: the browser). A file the person picks or drops
//! is read whole and kept under `/NAME`, a path that stands for it everywhere a path does; a save
//! replaces what's kept and goes out through the handle the browser's save picker gave, or as a
//! download.

use crate::app::App;
use reader_core::{Document, Error, ErrorKind, Result};
use reader_ops::Bytes;
use reader_ops::edit::compress::{Failed, Level, Reduced, Targeted};
use reader_ops::edit::{EditDoc, SaveOptions, SaveReport};
use rune::{El, FileDialogOptions, FileHandle, Tx};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
#[cfg(target_arch = "wasm32")]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Where a save goes: a handle from the browser's save picker.
pub type Target = FileHandle;

/// Web has no folder pickers; multi-file exports use a ZIP save instead.
pub const SUPPORTS_FOLDERS: bool = false;

#[derive(Default)]
struct Held {
    files: HashMap<PathBuf, Arc<Vec<u8>>>,
    /// Where each file's saves go (Save As); a download otherwise.
    targets: HashMap<PathBuf, FileHandle>,
    /// Temporary files beside a document (`temp_beside`), kept until replaced or removed.
    temps: HashSet<PathBuf>,
    /// Paths with an async browser write in flight (count per path), kept until `poll` drains it.
    in_flight: HashMap<PathBuf, usize>,
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Held) -> R) -> R {
    f(HELD.lock().unwrap().get_or_insert_with(Held::default))
}

type Then = Box<dyn FnOnce(&mut App, Vec<PathBuf>, &mut Tx)>;
/// Files read (names and bytes), and who asked for them.
type Arrived = (Vec<(String, Vec<u8>)>, Then);

type WriteCallback = Box<dyn FnOnce(&mut App, std::result::Result<(), String>)>;

struct WriteOutcome {
    path: Option<PathBuf>,
    name: String,
    result: std::result::Result<(), String>,
    on_done: Option<WriteCallback>,
}

thread_local! {
    /// Files read, waiting for `poll` to hand them to whoever asked (the UI thread's own).
    static ARRIVED: RefCell<Vec<Arrived>> = const { RefCell::new(Vec::new()) };
    /// Async browser writes that finished, waiting for `poll` to settle errors and reclaim memory.
    static WRITTEN: RefCell<Vec<WriteOutcome>> = const { RefCell::new(Vec::new()) };
}

fn not_held(path: &Path) -> Error {
    Error::new(ErrorKind::Io, format!("{}: not open in this page", path.display()))
}

fn get(path: &Path) -> Result<Arc<Vec<u8>>> {
    with(|h| h.files.get(path).cloned()).ok_or_else(|| not_held(path))
}

fn not_found(path: &Path) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::NotFound, format!("{}: not open in this page", path.display()))
}

pub fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    with(|h| h.files.get(path).map(|b| b.as_ref().clone())).ok_or_else(|| not_found(path))
}

pub fn read_text(path: &Path) -> std::io::Result<String> {
    String::from_utf8(read(path)?).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

/// Keep `bytes` as a file named `name`; the path that stands for it. A name already held (another
/// file of that name open) gets a folder of its own, `/2/NAME`, so neither replaces the other.
pub fn hold(name: &str, bytes: Vec<u8>) -> PathBuf {
    with(|h| {
        let path = (1..).map(|n| if n == 1 { PathBuf::from(format!("/{name}")) } else { PathBuf::from(format!("/{n}/{name}")) }).find(|p| !h.files.contains_key(p) && !h.targets.contains_key(p)).expect("a free name");
        h.files.insert(path.clone(), Arc::new(bytes));
        path
    })
}

pub fn bytes(path: &Path) -> Result<Bytes> {
    Ok(Bytes::Owned(get(path)?.as_ref().clone()))
}

pub(crate) use read as tab_bytes;

pub fn open_document(path: &Path, password: Option<&str>) -> Result<Document> {
    Document::from_bytes(get(path)?.as_ref().clone(), password)
}

/// Quick inspection of the held bytes at `path` to classify an open failure.
pub fn probe(path: &Path) -> super::Probe {
    let Some(bytes) = with(|h| h.files.get(path).cloned()) else {
        return super::Probe::Missing;
    };
    if bytes.is_empty() {
        super::Probe::Empty
    } else if !super::has_pdf_header(&bytes) {
        super::Probe::NotPdf
    } else {
        super::Probe::Pdf
    }
}

/// The document written whole into memory, read back (it parses, with the password it's saved
/// under) and kept under `path`, then handed out: to the handle saves of it go to, else as a
/// download.
pub fn save_doc(doc: &EditDoc, path: &Path, _in_place: bool, o: &SaveOptions) -> Result<SaveReport> {
    let mut out = Vec::new();
    let report = doc.save_to(&mut out, o)?;
    Document::from_bytes(out.clone(), o.encrypt.as_ref().map(|e| e.user_password.as_str()))?;
    deliver(path, &out);
    // Its size, as a save to disk reports the file's.
    let report = SaveReport { bytes: out.len() as u64, ..report };
    with(|h| h.files.insert(path.to_path_buf(), Arc::new(out)));
    Ok(report)
}

/// `compress::reduce` in memory: the copy reduced, checked, and kept under `to`.
pub fn reduce(doc: &EditDoc, level: Level, to: &Path, cancel: &reader_core::CancelToken) -> std::result::Result<Reduced, Failed> {
    let (out, r) = reader_ops::edit::compress::reduce_to_bytes(doc, level, cancel)?;
    with(|h| h.files.insert(to.to_path_buf(), Arc::new(out)));
    Ok(r)
}

/// `compress::reduce_to_target` in memory: the copy that fits, checked, and kept under `to`.
pub fn reduce_to_target(doc: &EditDoc, max_bytes: u64, to: &Path, cancel: &reader_core::CancelToken) -> std::result::Result<Targeted, Failed> {
    let (out, t) = reader_ops::edit::compress::reduce_to_target_bytes(doc, max_bytes, cancel)?;
    with(|h| h.files.insert(to.to_path_buf(), Arc::new(out)));
    Ok(t)
}

/// `compress::reduce_with_options` in memory: the copy reduced (optionally linearized), checked, and kept under `to`.
pub fn reduce_with_options(doc: &EditDoc, level: Level, linearize: bool, to: &Path, cancel: &reader_core::CancelToken) -> std::result::Result<Reduced, Failed> {
    let (out, r) = reader_ops::edit::compress::reduce_to_bytes_with_options(doc, level, linearize, cancel)?;
    with(|h| h.files.insert(to.to_path_buf(), Arc::new(out)));
    Ok(r)
}

/// `compress::reduce_to_target_with_options` in memory: the copy that fits (optionally linearized), checked, and kept under `to`.
pub fn reduce_to_target_with_options(doc: &EditDoc, max_bytes: u64, linearize: bool, to: &Path, cancel: &reader_core::CancelToken) -> std::result::Result<Targeted, Failed> {
    let (out, t) = reader_ops::edit::compress::reduce_to_target_bytes_with_options(doc, max_bytes, linearize, cancel)?;
    with(|h| h.files.insert(to.to_path_buf(), Arc::new(out)));
    Ok(t)
}

/// A name beside `path` for a save that's checked before it replaces it.
pub fn temp_beside(path: &Path, tag: &str) -> PathBuf {
    let p = PathBuf::from(format!("{}.{tag}", path.display()));
    with(|h| {
        h.temps.insert(p.clone());
    });
    p
}

/// A checked save (`temp_beside`) put in place: kept as `to` and handed out as a save of it.
pub fn replace(from: &Path, to: &Path) -> std::io::Result<()> {
    let b = with(|h| {
        h.temps.remove(from);
        h.files.remove(from)
    })
    .ok_or_else(|| not_found(from))?;
    deliver(to, &b);
    with(|h| h.files.insert(to.to_path_buf(), b));
    Ok(())
}

/// The file at `from` written to `target` and kept under the path that stands for it.
pub fn put(from: &Path, target: &Target) -> std::io::Result<PathBuf> {
    let b = with(|h| {
        h.temps.remove(from);
        h.files.remove(from)
    })
    .ok_or_else(|| not_found(from))?;
    let path = path_of(target);
    write_async(target.clone(), b.as_ref().clone(), Some(path.clone()), None);
    with(|h| h.files.insert(path.clone(), b));
    Ok(path)
}

/// `reader_ops::edit::repair::write` in memory: the copy written whole, read back and checked to
/// hold every page the repaired reading shows, then put in place.
pub fn write_repaired(doc: &EditDoc, path: &Path, in_place: bool) -> Result<SaveReport> {
    let tmp = temp_beside(path, "repair");
    let o = SaveOptions { mode: reader_ops::edit::SaveMode::Rewrite, new_file: !in_place, ..Default::default() };
    let res = (|| {
        let report = save_doc(doc, &tmp, false, &o)?;
        let copy = reader_ops::edit::open(Arc::new(bytes(&tmp)?), None, Some(&tmp))?;
        reader_ops::edit::repair::verify(doc, &copy).map_err(|why| Error::new(ErrorKind::Unsupported, format!("not repaired: the copy {why}")))?;
        replace(&tmp, path).map_err(|e| Error::new(ErrorKind::Io, format!("{}: {e}", path.display())))?;
        Ok(report)
    })();
    if res.is_err() {
        remove(&tmp);
    }
    res
}

pub fn remove(path: &Path) {
    with(|h| {
        h.temps.remove(path);
        h.files.remove(path);
    });
}

/// A file picked only to be read (an image, an imported file, pages inserted) let go of once read.
pub fn release(path: &Path) {
    remove(path);
}

/// Hands `bytes` out through the place saves of `path` go (`has_place`; Save asks for one
/// first when there's none). A checked save's file beside it (`temp_beside`) has none.
fn deliver(path: &Path, bytes: &[u8]) {
    #[cfg(target_arch = "wasm32")]
    if crate::drive::send(path, bytes) {
        return;
    }
    if let Some(t) = with(|h| h.targets.get(path).cloned()) {
        write_async(t, bytes.to_vec(), Some(path.to_path_buf()), None);
    }
}

/// Web has no filesystem folders to scan.
pub fn existing_in_folder(_dir: &Path, _names: &[String]) -> usize {
    0
}

/// Web cannot write into filesystem folders.
pub fn write_in_folder(_dir: &Path, _name: &str, _bytes: &[u8]) -> std::result::Result<(), String> {
    Err("folder writes are not supported on web".into())
}

/// Web has no system file manager to reveal a folder in.
pub fn open_folder_in_shell(_dir: &Path) {}

/// Whether saves of `path` have somewhere to go: a file the browser's save picker gave, or a
/// Google Drive file the person may change (src/drive). A file that was opened has none (the
/// browser lends it to read only), so its first Save asks where.
pub fn has_place(path: &Path) -> bool {
    #[cfg(target_arch = "wasm32")]
    if crate::drive::writable(path) {
        return true;
    }
    with(|h| h.targets.contains_key(path))
}

/// Whether an untitled document's first save goes somewhere without asking: Google Drive's New
/// made it, for a folder in Drive (src/drive).
pub fn new_place(_path: &Path) -> bool {
    #[cfg(target_arch = "wasm32")]
    if crate::drive::new_place(_path) {
        return true;
    }
    false
}

/// `bytes` written to `target` (in the background: the browser's writes are asynchronous).
pub fn write(target: &Target, bytes: &[u8]) -> std::result::Result<(), String> {
    write_async(target.clone(), bytes.to_vec(), None, None);
    Ok(())
}

/// `bytes` written to `target`, reporting the async browser write result on the UI thread (`poll`).
pub fn write_target(target: &Target, bytes: Vec<u8>, on_done: impl FnOnce(&mut App, std::result::Result<(), String>) + 'static) {
    write_async(target.clone(), bytes, None, Some(Box::new(on_done)));
}

/// `bytes` written to `target`, reporting the async browser write result on the UI thread (`poll`).
#[cfg(target_arch = "wasm32")]
pub fn write_then(target: &Target, bytes: &[u8], on_done: impl FnOnce(&mut App, std::result::Result<(), String>) + 'static) {
    write_async(target.clone(), bytes.to_vec(), None, Some(Box::new(on_done)));
}

/// Writes the browser hasn't finished (`write_async`).
#[cfg(target_arch = "wasm32")]
static WRITING: AtomicUsize = AtomicUsize::new(0);

/// Whether a save is still being written or its outcome hasn't been drained by `poll` yet:
/// reloading the page now would lose it or miss a write failure.
#[cfg(target_arch = "wasm32")]
pub fn writing() -> bool {
    WRITING.load(Ordering::Acquire) > 0 || WRITTEN.with(|w| !w.borrow().is_empty()) || crate::drive::sending()
}

/// The browser's writes are asynchronous: this one finishes on the page's microtask queue (a
/// download, where the browser has no save picker). Natively, where a build without `fs` is
/// only made to check it, at once.
fn write_async(target: FileHandle, bytes: Vec<u8>, path: Option<PathBuf>, on_done: Option<WriteCallback>) {
    if let Some(p) = &path {
        with(|h| {
            *h.in_flight.entry(p.clone()).or_insert(0) += 1;
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        WRITING.fetch_add(1, Ordering::AcqRel);
        wasm_bindgen_futures::spawn_local(async move {
            let name = target.name().to_string();
            let result = target.write(&bytes).await.map_err(|e| e.to_string());
            if let Err(e) = &result {
                tracing::warn!("can't write {name}: {e}");
            }
            if path.is_some() || result.is_err() || on_done.is_some() {
                WRITTEN.with(|w| w.borrow_mut().push(WriteOutcome { path, name, result, on_done }));
            }
            WRITING.fetch_sub(1, Ordering::AcqRel);
            crate::boot::wake();
            crate::ocr::wake();
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let name = target.name().to_string();
        let result = target.write_bytes(&bytes).map_err(|e| e.to_string());
        if let Err(e) = &result {
            tracing::warn!("can't write {name}: {e}");
        }
        if path.is_some() || result.is_err() || on_done.is_some() {
            WRITTEN.with(|w| w.borrow_mut().push(WriteOutcome { path, name, result, on_done }));
        }
    }
}

/// How the target is named in messages.
pub fn name(target: &Target) -> String {
    target.name().to_string()
}

pub fn file_name(target: &Target) -> String {
    target.name().to_string()
}

/// The path that stands for the file `target` names; its saves go to `target` from now on. A name
/// already held (the file opened under it, or another save's) gets a folder of its own, as in
/// `hold`: under the opened file's own path, Save As would find nothing changed and write nothing.
pub fn path_of(target: &Target) -> PathBuf {
    with(|h| {
        let name = target.name();
        let path = (1..).map(|n| if n == 1 { PathBuf::from(format!("/{name}")) } else { PathBuf::from(format!("/{n}/{name}")) }).find(|p| !h.files.contains_key(p) && !h.targets.contains_key(p)).expect("a free name");
        h.targets.insert(path.clone(), target.clone());
        path
    })
}

/// The browser's save picker (a download where it has none); `then` with the handle.
pub fn ask_save(tx: &mut Tx, options: FileDialogOptions, then: impl FnOnce(&mut App, Target, &mut Tx) + 'static) {
    tx.pick_save_file(options, move |s: &mut App, result, tx| {
        if let Ok(Some(h)) = result {
            then(s, h, tx);
        }
    });
}

/// Web doesn't use folder pickers (multi-file exports use `ask_save` with a .zip file).
pub fn ask_folder(_tx: &mut Tx, _options: FileDialogOptions, _then: impl FnOnce(&mut App, PathBuf, &mut Tx) + 'static) {}

/// The browser's file picker; `then` with the files once they're read (none when it was
/// cancelled). PDF open pickers omit `accept=".pdf"` via `web_open_options` so macOS `NSOpenPanel`
/// does not grey out extensionless PDF files; for PDF-only pickers, non-`.pdf` selections are
/// header-sniffed first so accidentally selecting a huge non-PDF never loads it into Wasm memory.
pub fn ask_open(tx: &mut Tx, options: FileDialogOptions, then: impl FnOnce(&mut App, Vec<PathBuf>, &mut Tx) + 'static) {
    let pdf_only = super::is_pdf_only_options(&options);
    tx.pick_files(super::web_open_options(options), move |s: &mut App, result, tx| match result {
        Ok(Some(handles)) if !handles.is_empty() => {
            if pdf_only {
                read_pdfs(handles, false, Box::new(then));
            } else {
                read_all(handles, Box::new(then));
            }
        }
        _ => then(s, Vec::new(), tx),
    });
}

/// PDFs dropped on the window: opened, as from the file picker. Accepts files ending in `.pdf`
/// (case-insensitive) or whose first 1024 bytes contain a `%PDF-` header, regardless of whether
/// the browser reports an empty MIME type for extensionless files.
pub fn drop_target(root: El) -> El {
    root.on_drop_file_handles(|s: &mut App, files: &[FileHandle], tx: &mut Tx| {
        s.drop_hover = false;
        // A file dropped on a split's chooser with ⌥ (Alt) held is compared (it's old).
        if tx.mods().alt
            && let Some(sp) = &mut s.split
            && sp.choosing()
        {
            sp.compare_pick = true;
        }
        read_pdfs(files.to_vec(), true, Box::new(|s: &mut App, paths: Vec<PathBuf>, _tx: &mut Tx| paths.into_iter().for_each(|p| s.open_path(p))));
    })
}

/// The files read, then handed over at the next `poll`. In a browser the reads are
/// asynchronous (the page's microtask queue); natively, at once.
fn read_all(handles: Vec<FileHandle>, then: Then) {
    if handles.is_empty() {
        return;
    }
    let arrived = |files: Vec<(String, Vec<u8>)>| {
        ARRIVED.with(|a| a.borrow_mut().push((files, then)));
        crate::ocr::wake();
    };
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        let mut files = Vec::new();
        for h in handles {
            match h.read().await {
                Ok(b) => files.push((h.name().to_string(), b)),
                Err(e) => tracing::warn!("can't read {}: {e}", h.name()),
            }
        }
        arrived(files);
    });
    #[cfg(not(target_arch = "wasm32"))]
    arrived(handles.iter().filter_map(|h| h.read_bytes().ok().map(|b| (h.name().to_string(), b))).collect());
}

/// Read PDF handles by sniffing the first 1024 bytes of any file without a `.pdf` extension before
/// loading its full bytes. When `skip_non_pdf_sidecars` is true (drag-and-drop), non-PDF files
/// dropped alongside valid PDFs are ignored, while a drop of only non-PDF files hands back the
/// first file's sniffed header so the viewer displays a clear "not a PDF" error without loading
/// large non-PDF payloads into Wasm memory. When false (explicit file picker), every chosen file
/// is forwarded (non-PDFs truncated to their sniffed header) so each selection gets a clear error.
fn read_pdfs(handles: Vec<FileHandle>, skip_non_pdf_sidecars: bool, then: Then) {
    if handles.is_empty() {
        return;
    }
    let deliver = move |accepted: Vec<(String, Vec<u8>)>, first_rejected: Option<(String, Vec<u8>)>| {
        let files = if !accepted.is_empty() || !skip_non_pdf_sidecars {
            accepted
        } else {
            first_rejected.into_iter().collect()
        };
        if !files.is_empty() {
            ARRIVED.with(|a| a.borrow_mut().push((files, then)));
            crate::ocr::wake();
        }
    };
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        let mut accepted = Vec::new();
        let mut first_rejected: Option<(String, Vec<u8>)> = None;
        for h in handles {
            let name = h.name().to_string();
            if super::has_pdf_extension(&name) {
                match h.read().await {
                    Ok(b) => accepted.push((name, b)),
                    Err(e) => tracing::warn!("can't read {name}: {e}"),
                }
                continue;
            }
            match h.read_range(0, super::PDF_HEADER_SNIFF_LEN).await {
                Ok(head) if super::has_pdf_header(&head) => match h.read().await {
                    Ok(b) => accepted.push((name, b)),
                    Err(e) => tracing::warn!("can't read {name}: {e}"),
                },
                Ok(head) => {
                    if !skip_non_pdf_sidecars {
                        accepted.push((name, head));
                    } else if first_rejected.is_none() {
                        first_rejected = Some((name, head));
                    }
                }
                Err(e) => tracing::warn!("can't sniff {name}: {e}"),
            }
        }
        deliver(accepted, first_rejected);
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut accepted = Vec::new();
        let mut first_rejected: Option<(String, Vec<u8>)> = None;
        for h in handles {
            let name = h.name().to_string();
            if super::has_pdf_extension(&name) {
                if let Ok(b) = h.read_bytes() {
                    accepted.push((name, b));
                }
                continue;
            }
            if let Ok(head) = h.read_range_bytes(0, super::PDF_HEADER_SNIFF_LEN) {
                if super::has_pdf_header(&head) {
                    if let Ok(b) = h.read_bytes() {
                        accepted.push((name, b));
                    }
                } else if !skip_non_pdf_sidecars {
                    accepted.push((name, head));
                } else if first_rejected.is_none() {
                    first_rejected = Some((name, head));
                }
            }
        }
        deliver(accepted, first_rejected);
    }
}

/// Mark every tab at `path` as unsaved again, opening an editor first if a redacted/reopened
/// save cleared it so `TabEdit::dirty()` reflects the failed write.
#[cfg(target_arch = "wasm32")]
fn mark_not_saved(s: &mut App, path: &Path) {
    let indices: Vec<usize> = s.tabs.iter().enumerate().filter(|(_, t)| t.path == path).map(|(i, _)| i).collect();
    for i in indices {
        if s.tabs[i].edit.editor.is_none() {
            crate::edit::editor_at(s, i);
        }
    }
    crate::edit::not_saved(s, path);
}

/// Release held PDF bytes, save handles, and Drive mappings that no open tab, deferred open,
/// recent entry, temporary file, in-flight write, or pending Drive/OCR save references.
fn reclaim(s: &App) {
    let empty = with(|h| h.files.is_empty() && h.targets.is_empty());
    #[cfg(target_arch = "wasm32")]
    let empty = empty && !crate::drive::has_places();
    if empty {
        return;
    }
    let mut live: HashSet<PathBuf> = HashSet::with_capacity(s.tabs.len() + s.deferred.len() + s.recent.len());
    for tab in &s.tabs {
        live.insert(tab.path.clone());
    }
    for (_, path) in &s.deferred {
        live.insert(path.clone());
    }
    for path in &s.recent {
        live.insert(path.clone());
    }
    #[cfg(target_arch = "wasm32")]
    for path in crate::drive::active_paths() {
        live.insert(path);
    }
    #[cfg(all(not(feature = "ocr-native"), target_arch = "wasm32"))]
    for path in s.ocr.referenced_paths() {
        live.insert(path);
    }
    with(|h| {
        h.files.retain(|p, _| live.contains(p) || h.temps.contains(p) || h.in_flight.contains_key(p));
        h.targets.retain(|p, _| live.contains(p) || h.in_flight.contains_key(p));
    });
    #[cfg(target_arch = "wasm32")]
    crate::drive::reclaim(&live);
}

/// Files read since the last frame, kept and handed to whoever asked, the PDFs an installed copy
/// was opened with (the browser's launch queue, `crate::pwa`), opened as dropped ones are,
/// completed browser writes, and Google Drive's (`crate::drive`). True when any came.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let written = WRITTEN.with(|w| std::mem::take(&mut *w.borrow_mut()));
    let mut any = false;
    for outcome in written {
        if let Some(p) = &outcome.path {
            with(|h| {
                if let Some(n) = h.in_flight.get_mut(p) {
                    *n = n.saturating_sub(1);
                    if *n == 0 {
                        h.in_flight.remove(p);
                    }
                }
            });
        }
        #[cfg(target_arch = "wasm32")]
        let failed = outcome.result.is_err();
        if let Some(cb) = outcome.on_done {
            cb(s, outcome.result);
            any = true;
        } else if let Err(e) = outcome.result {
            let why = reader_i18n::t::cant_save(&outcome.name, &e);
            if let Some(path) = outcome.path {
                #[cfg(target_arch = "wasm32")]
                mark_not_saved(s, &path);
                if let Some(i) = s.tabs.iter().position(|t| t.path == path) {
                    crate::recovery::save_failed(s, i, &why);
                }
            }
            s.edit.error = Some(why);
            any = true;
        }
        #[cfg(target_arch = "wasm32")]
        if failed {
            crate::updater::view::cancel_reload(s);
        }
    }
    let arrived = ARRIVED.with(|a| std::mem::take(&mut *a.borrow_mut()));
    if !arrived.is_empty() {
        any = true;
    }
    for (files, then) in arrived {
        let paths = files.into_iter().map(|(name, b)| hold(&name, b)).collect();
        then(s, paths, tx);
    }
    #[cfg(target_arch = "wasm32")]
    let any = open_launched(s) || any;
    #[cfg(target_arch = "wasm32")]
    let any = crate::drive::poll(s, tx) || any;
    reclaim(s);
    any
}

#[cfg(target_arch = "wasm32")]
fn open_launched(s: &mut App) -> bool {
    let files = super::filter_pdf_intake(crate::pwa::launched());
    let any = !files.is_empty();
    for (name, bytes) in files {
        s.open_path(hold(&name, bytes));
    }
    any
}
