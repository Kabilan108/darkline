//! Files on disk, by their paths (the `fs` feature).

use crate::app::App;
use reader_core::{Document, Result};
use reader_ops::Bytes;
use reader_ops::edit::compress::{Failed, Level, Reduced, Targeted};
use reader_ops::edit::{EditDoc, SaveOptions, SaveReport};
use rune::{El, FileDialogOptions, Tx};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// Where a save goes.
pub type Target = PathBuf;

/// Folders are real directories on disk (the web build exports a ZIP instead).
pub const SUPPORTS_FOLDERS: bool = true;

/// The file at `path`, whole.
pub fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    std::fs::read(path)
}

pub fn read_text(path: &Path) -> std::io::Result<String> {
    std::fs::read_to_string(path)
}

pub fn bytes(path: &Path) -> Result<Bytes> {
    Bytes::open(path)
}

pub fn open_document(path: &Path, password: Option<&str>) -> Result<Document> {
    Document::open_with_password(path, password)
}

/// A tab must outlive an in-place rewrite. Mapping the file would let a truncation change the
/// pages under the renderer or fault on a later read, even before the watcher hears about it.
pub(crate) fn tab_bytes(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::{ErrorKind, Read};
    let file = reader_ops::pdf::durable::open_nofollow(path)?;
    let len = file.metadata()?.len();
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(usize::try_from(len).map_err(|_| ErrorKind::FileTooLarge)?).map_err(|_| ErrorKind::OutOfMemory)?;
    file.take(len).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != len {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    Ok(bytes)
}

/// Quick inspection of `path`'s leading bytes to classify an open failure.
pub fn probe(path: &Path) -> super::Probe {
    use std::io::{ErrorKind, Read};
    match std::fs::metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return super::Probe::Missing,
        Err(e) if e.kind() == ErrorKind::PermissionDenied => return super::Probe::Denied,
        Ok(m) if m.is_dir() => return super::Probe::Folder,
        Ok(m) if m.len() == 0 => return super::Probe::Empty,
        _ => {}
    }
    let mut head = [0u8; super::PDF_HEADER_SNIFF_LEN];
    match std::fs::File::open(path).and_then(|mut f| f.read(&mut head)) {
        Err(e) if e.kind() == ErrorKind::PermissionDenied => super::Probe::Denied,
        Err(_) => super::Probe::Unreadable,
        Ok(0) => super::Probe::Empty,
        Ok(n) if !super::has_pdf_header(&head[..n]) => super::Probe::NotPdf,
        Ok(_) => super::Probe::Pdf,
    }
}

/// `EditDoc::save`: written beside `path`, read back, renamed over it.
pub fn save_doc(doc: &EditDoc, path: &Path, in_place: bool, o: &SaveOptions) -> Result<SaveReport> {
    doc.save(path, in_place, o)
}

/// `compress::reduce`: `doc` reduced at `level`, written to `to` and checked.
pub fn reduce(doc: &EditDoc, level: Level, to: &Path, cancel: &reader_core::CancelToken) -> std::result::Result<Reduced, Failed> {
    reader_ops::edit::compress::reduce(doc, level, to, cancel)
}

/// `compress::reduce_to_target`: `doc` reduced as finely as fits in `max_bytes`, written to `to` and checked.
pub fn reduce_to_target(doc: &EditDoc, max_bytes: u64, to: &Path, cancel: &reader_core::CancelToken) -> std::result::Result<Targeted, Failed> {
    reader_ops::edit::compress::reduce_to_target(doc, max_bytes, to, cancel)
}

/// `compress::reduce_with_options`: `doc` reduced at `level` (optionally linearized), written to `to` and checked.
pub fn reduce_with_options(doc: &EditDoc, level: Level, linearize: bool, to: &Path, cancel: &reader_core::CancelToken) -> std::result::Result<Reduced, Failed> {
    reader_ops::edit::compress::reduce_with_options(doc, level, linearize, to, cancel)
}

/// `compress::reduce_to_target_with_options`: `doc` reduced as finely as fits in `max_bytes` (optionally linearized), written to `to` and checked.
pub fn reduce_to_target_with_options(doc: &EditDoc, max_bytes: u64, linearize: bool, to: &Path, cancel: &reader_core::CancelToken) -> std::result::Result<Targeted, Failed> {
    reader_ops::edit::compress::reduce_to_target_with_options(doc, max_bytes, linearize, to, cancel)
}

pub fn temp_beside(path: &Path, tag: &str) -> PathBuf {
    reader_ops::pdf::durable::temp_beside(path, tag)
}

pub fn replace(from: &Path, to: &Path) -> std::io::Result<()> {
    reader_ops::pdf::durable::replace(from, to)
}

pub fn remove(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// A file picked only to be read, once read: the person's file, left as it is.
pub fn release(_path: &Path) {}

/// `bytes` as the file at `target`: a new file beside it (never through anything planted
/// there), renamed over it.
pub fn write(target: &Target, bytes: &[u8]) -> std::result::Result<(), String> {
    let (temp, mut f) = reader_ops::pdf::durable::create_beside(target, "export").map_err(|e| e.to_string())?;
    std::io::Write::write_all(&mut f, bytes)
        .and_then(|_| f.sync_all())
        .and_then(|_| {
            drop(f);
            reader_ops::pdf::durable::replace(&temp, target)
        })
        .map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            e.to_string()
        })
}

/// `bytes` written to `target`, reporting the result on the UI thread at the next `poll`.
pub fn write_target(target: &Target, bytes: Vec<u8>, on_done: impl FnOnce(&mut App, std::result::Result<(), String>) + 'static) {
    let result = write(target, &bytes);
    if let Err(e) = &result {
        tracing::warn!("can't write {}: {e}", name(target));
    }
    WRITTEN.with(|w| w.borrow_mut().push((result, Box::new(on_done))));
}

type WriteCallback = Box<dyn FnOnce(&mut App, std::result::Result<(), String>)>;

thread_local! {
    /// Completed writes waiting for `poll` to hand their outcome to the UI thread's callback.
    static WRITTEN: RefCell<Vec<(std::result::Result<(), String>, WriteCallback)>> = const { RefCell::new(Vec::new()) };
}

/// The file at `from` (one of `temp_beside`'s) moved to `target`: renamed; on another volume,
/// copied beside it first and renamed from there, so `target` is never half written. The path
/// that stands for it.
pub fn put(from: &Path, target: &Target) -> std::io::Result<PathBuf> {
    reader_ops::pdf::durable::replace(from, target).or_else(|_| {
        let (near, mut f) = reader_ops::pdf::durable::create_beside(target, "copy")?;
        let r = std::fs::File::open(from).and_then(|mut from| std::io::copy(&mut from, &mut f)).and_then(|_| f.sync_all()).and_then(|_| {
            drop(f);
            reader_ops::pdf::durable::replace(&near, target)
        });
        if r.is_err() {
            let _ = std::fs::remove_file(&near);
        }
        r
    })?;
    Ok(target.clone())
}

/// A repaired document's copy (`reader_ops::edit::repair::write`).
pub fn write_repaired(doc: &EditDoc, path: &Path, in_place: bool) -> Result<SaveReport> {
    reader_ops::edit::repair::write(doc, path, in_place)
}

/// How the target is named in messages.
pub fn name(target: &Target) -> String {
    target.display().to_string()
}

/// The target's file name alone.
pub fn file_name(target: &Target) -> String {
    target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A file on disk is always somewhere saves can go.
pub fn has_place(_path: &Path) -> bool {
    true
}

/// How many of `names` already exist in `dir`.
pub fn existing_in_folder(dir: &Path, names: &[String]) -> usize {
    names.iter().filter(|name| dir.join(name.as_str()).exists()).count()
}

/// `bytes` written durably to `name` inside `dir`. `name` must be a single normal file name.
pub fn write_in_folder(dir: &Path, name: &str, bytes: &[u8]) -> std::result::Result<(), String> {
    let mut parts = Path::new(name).components();
    let valid = !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && matches!(parts.next(), Some(std::path::Component::Normal(_)))
        && parts.next().is_none();
    if !valid {
        return Err(format!("invalid file name: {name}"));
    }
    write(&dir.join(name), bytes)
}

/// Reveal `dir` in the system's file manager, without blocking.
pub fn open_folder_in_shell(dir: &Path) {
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(windows)]
    let mut cmd = std::process::Command::new("explorer");
    #[cfg(not(any(target_os = "macos", windows)))]
    let mut cmd = std::process::Command::new("xdg-open");
    if let Err(e) = cmd.arg(dir).spawn() {
        tracing::warn!("can't open folder {}: {e}", dir.display());
    }
}

/// An untitled document's first save asks where (only the browser's Google Drive knows already).
pub fn new_place(_path: &Path) -> bool {
    false
}

/// The target's file, standing for the document saved there.
pub fn path_of(target: &Target) -> PathBuf {
    target.clone()
}

/// Windows' own recent files (Quick access, the jump list) learn of no file chosen here while
/// the app keeps none itself (recents.rs). Elsewhere the flag does nothing.
fn recents(mut options: FileDialogOptions) -> FileDialogOptions {
    options.add_to_recent &= crate::recents::enabled();
    options
}

/// The system's Save dialog; `then` when a place was chosen.
pub fn ask_save(tx: &mut Tx, options: FileDialogOptions, then: impl FnOnce(&mut App, Target, &mut Tx) + 'static) {
    tx.save_file(recents(options), move |s: &mut App, result, tx| {
        if let Ok(Some(path)) = result {
            then(s, path, tx);
        }
    });
}

/// The system's folder picker; `then` when a folder was chosen.
pub fn ask_folder(tx: &mut Tx, options: FileDialogOptions, then: impl FnOnce(&mut App, PathBuf, &mut Tx) + 'static) {
    tx.open_folder(recents(options), move |s: &mut App, result, tx| {
        if let Ok(Some(path)) = result {
            then(s, path, tx);
        }
    });
}

/// Whether `path` is a PDF candidate on disk: either it ends in `.pdf` (case-insensitive) or
/// its first 1024 bytes contain a `%PDF-` header.
pub fn is_pdf_file(path: &Path) -> bool {
    super::has_pdf_extension(&path.to_string_lossy()) || matches!(probe(path), super::Probe::Pdf)
}

/// The system's Open dialog; `then` with the files chosen (none when it was cancelled).
pub fn ask_open(tx: &mut Tx, options: FileDialogOptions, then: impl FnOnce(&mut App, Vec<PathBuf>, &mut Tx) + 'static) {
    tx.open_files(recents(super::native_open_options(options)), move |s: &mut App, result, tx| then(s, result.ok().flatten().unwrap_or_default(), tx));
}

/// Files dropped on the window come by path (`on_drop_files`, in main.rs).
pub fn drop_target(root: El) -> El {
    root
}

pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let written = WRITTEN.with(|w| std::mem::take(&mut *w.borrow_mut()));
    let any = !written.is_empty();
    for (result, on_done) in written {
        on_done(s, result);
    }
    any | super::watch::poll(s, tx)
}
