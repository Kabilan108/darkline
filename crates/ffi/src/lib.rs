//! One small C interface over reader-core for the mobile apps: open, page sizes, tiles rendered
//! into the caller's buffer, thumbnails, a page's text with its glyph boxes, search, outline,
//! links, a page's media listed and streamed by byte range, a 3D model decoded into GPU-ready
//! arenas, a selection across pages, memory budget and trim. Coarse calls (a whole page's text, all the hits in a range of pages), so the crossing
//! costs nothing next to the work; opaque handles, plain `#[repr(C)]` records, explicit frees,
//! a status code and a message per failure, and no panic across the boundary. The header
//! (`include/reader.h`, cbindgen) carries the thread and memory rules.
//!
//! Records hold no pointers: strings are offsets into one byte buffer per result, so Swift reads
//! them in place and Kotlin reads the same bytes from a direct `ByteBuffer` (`jni.rs`).

// Only the iOS and Android apps ship this interface: on Windows the crate is empty.
#![cfg(not(windows))]
#![allow(clippy::missing_safety_doc)]

mod edit;
#[cfg(feature = "jni")]
mod jni;
mod layers;
mod media;
mod memory;
mod model3d;
mod presentation;
mod scan;
mod tabs;
pub use edit::*;
pub use layers::*;
pub use media::*;
pub use model3d::*;
pub use presentation::*;
pub use scan::*;
pub use tabs::*;

use reader_core::{CancelToken, Document, ErrorKind, Granularity, OutlineItem, PageTheme, PixelRect, Point, Query, RenderRequest, SearchOptions, Selection, TextPos};
use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex};

/// The interface's version: bumped when a call or a record changes, so an app can check the
/// library it loaded is the one it was built against.
pub const READER_ABI_VERSION: u32 = 52;

/// Don't draw annotation appearances (form fields, stamps): a render flag.
pub const READER_RENDER_NO_ANNOTATIONS: u32 = 1;
/// Opaque RGBX instead of premultiplied RGBA: the same bytes over a page (every pixel's
/// alpha is 255), and paper, not transparent, past the page's edge. Android's
/// `ARGB_8888` `Bitmap` with `setHasAlpha(false)`. A render flag.
pub const READER_RENDER_RGBX: u32 = 2;
/// Opaque BGRX: blue, green, red, 255 in memory (32-bit little-endian, the alpha skipped: iOS's
/// `noneSkipFirst | byteOrder32Little`, Core Animation's native format), paper past the page's
/// edge. A render flag; not with READER_RENDER_RGBX.
pub const READER_RENDER_BGRX: u32 = 4;
/// The render stopped at its budget (a hostile or absurdly heavy page) and shows what was drawn
/// until then: a flag a render reports.
pub const READER_RENDERED_TRUNCATED: u32 = 1;
/// Leave notes off the page (sticky notes, drawn at one size at any zoom): the app draws them as
/// markers (`reader_document_note_markers`). A render flag.
pub const READER_RENDER_NO_NOTES: u32 = 8;
/// Draw light text on dark paper for reading. A view-only render flag.
pub const READER_RENDER_DARK_PAGES: u32 = 16;
/// Every pixel of the tile is the same (blank paper, a margin): its colour is the first pixel's,
/// so an app can show that colour and let go of the pixels. A flag a render reports.
pub const READER_RENDERED_SOLID: u32 = 2;

/// The file asks to be shown two pages side by side (`/PageLayout` `TwoPageLeft`, `TwoPageRight`,
/// `TwoColumnLeft` or `TwoColumnRight`): reader_page_hints.
pub const READER_HINT_TWO_PAGES: u32 = 1;
/// Side by side, the first page alone (a cover: `TwoPageRight`, `TwoColumnRight`), as the desktop
/// pairs spreads.
pub const READER_HINT_COVER_ALONE: u32 = 2;
/// Its pages are read right to left (`/ViewerPreferences /Direction /R2L`): a spread's first page
/// on the right.
pub const READER_HINT_RIGHT_TO_LEFT: u32 = 4;
/// The catalog asks to open in presentation mode (`/PageMode /FullScreen`).
pub const READER_HINT_FULL_SCREEN: u32 = 8;

/// reader_page_sizes: read every page's size (a long document: from a worker), not the quick
/// layout.
pub const READER_PAGE_SIZES_EXACT: u32 = 1;

/// Search flags.
pub const READER_SEARCH_CASE_SENSITIVE: u32 = 1;
pub const READER_SEARCH_WHOLE_WORD: u32 = 2;
/// "cafe" finds "café".
pub const READER_SEARCH_IGNORE_DIACRITICS: u32 = 4;
/// The query is a regular expression (Rust's `regex` syntax).
pub const READER_SEARCH_REGEX: u32 = 8;

/// What a call did.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReaderStatus {
    Ok = 0,
    /// A null pointer, a buffer too small for what was asked, a scale or size out of range, a bad
    /// regular expression.
    InvalidArgument = 1,
    /// Reading the file failed.
    Io = 2,
    /// Not a PDF the engine can read.
    InvalidPdf = 3,
    /// Encrypted in a way the engine can't decrypt (for a password to ask for, see
    /// PASSWORD_NEEDED and PASSWORD_WRONG).
    Encrypted = 4,
    PageOutOfRange = 5,
    Cancelled = 6,
    RenderFailed = 7,
    Unsupported = 8,
    /// A bug: a panic caught at the boundary (the message says where).
    Internal = 9,
    /// The document opens only with a password, and none was given: ask for one and open again.
    PasswordNeeded = 10,
    /// The password given doesn't open the document.
    PasswordWrong = 11,
    /// The file is a PDF cut short, and none of its pages are in the part that's there.
    Truncated = 12,
    /// A count or byte budget was exceeded (a 3D model past its limits; reader_last_error names it).
    Limit = 13,
    /// Not saved into the document's file: it changed since the edits were made on it (another
    /// app or a sync wrote it; READER_FIT_CHANGED). Nothing was written: offer Save as a Copy,
    /// Replace (reader_edit_save_over) or Discard.
    Changed = 14,
    /// Not saved into the document's file: it's gone (moved, renamed or deleted;
    /// READER_FIT_MISSING). Nothing was written: offer Save As.
    Gone = 15,
}

/// Selection granularities: a caret between characters, a word, a line.
pub const READER_SELECT_CHAR: u32 = 0;
pub const READER_SELECT_WORD: u32 = 1;
pub const READER_SELECT_LINE: u32 = 2;

/// The ends of a selection, for reader_selection_move: the start (a handle before the text) and
/// the end.
pub const READER_SELECTION_START: u32 = 0;
pub const READER_SELECTION_END: u32 = 1;

/// Trim levels (reader_trim). MODERATE: memory is getting low (Android's TRIM_MEMORY_RUNNING_LOW):
/// let go of what isn't for the pages drawn last. ALL: memory is short or the app is out of
/// sight (a memory warning on iOS; TRIM_MEMORY_RUNNING_CRITICAL, UI_HIDDEN and above): let go of
/// every cache, rebuilt as pages are drawn again.
pub const READER_TRIM_MODERATE: u32 = 1;
pub const READER_TRIM_ALL: u32 = 2;

/// An open document. Opaque.
pub struct ReaderDocument {
    doc: Document,
    /// Where it was read from, for an edit session to read it too (`edit.rs`).
    origin: Origin,
    /// The document's measures for reader_flow and reader_figures, from a sample of its pages:
    /// taken on the first call.
    pass: std::sync::OnceLock<reader_export::Pass>,
    /// reader_figure_image's reader of the file's images, over the engine's open file: made on
    /// the first call (None: the engine shares none).
    inspector: std::sync::OnceLock<Option<reader_ops::inspect::Inspector>>,
}

impl ReaderDocument {
    pub(crate) fn new(doc: Document, origin: Origin) -> ReaderDocument {
        // Native clients query this on their UI thread after opening or editing
        // on a worker. Keep the FFI's O(1) contract without populating all pages.
        let _ = doc.has_media();
        ReaderDocument { doc, origin, pass: Default::default(), inspector: Default::default() }
    }

    /// The document's measures (`pass`), sampled on the first call.
    fn pass(&self, cancel: &CancelToken) -> Result<&reader_export::Pass, Fail> {
        if let Some(p) = self.pass.get() {
            return Ok(p);
        }
        let p = reader_export::Pass::sample(&self.doc, cancel)?;
        let _ = self.pass.set(p);
        self.pass.get().ok_or_else(|| bad("no measures"))
    }
}

/// The folder for private copies of documents opened from a descriptor (`reader_set_temp_dir`).
static TEMP_DIR: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

/// What a document opened from a descriptor reads: never the descriptor's own file through a
/// mapping, since a save into the descriptor (`reader_edit_save`) may rewrite it in place, and a
/// mapping of a file changed underneath is undefined behaviour (shortened: SIGBUS). A small file
/// is read (as core reads files up to 4 MiB); a bigger one copied into an unlinked file of the
/// temp folder, which nothing else writes, and that copy mapped; without a temp folder, read.
pub(crate) enum Private {
    Bytes(Vec<u8>),
    File(std::fs::File),
}

pub(crate) fn private(file: &std::fs::File, name: &str) -> Result<Private, Fail> {
    use std::io::{Read, Seek, SeekFrom};
    let io = |e: std::io::Error| Fail(ReaderStatus::Io, format!("{name}: {e}"));
    let mut src = file.try_clone().map_err(io)?;
    src.seek(SeekFrom::Start(0)).map_err(io)?;
    let len = src.metadata().map(|m| m.len()).unwrap_or(u64::MAX);
    let dir = TEMP_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone();
    match dir {
        Some(dir) if len > reader_core::document::MAP_ABOVE => {
            static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = dir.join(format!(".reader-copy-{}-{n}", std::process::id()));
            let mut copy = std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&path).map_err(io)?;
            // Unlinked at once: the copy lives as long as what reads it, and nothing finds it.
            let _ = std::fs::remove_file(&path);
            std::io::copy(&mut src, &mut copy).map_err(io)?;
            Ok(Private::File(copy))
        }
        _ => {
            let mut v = Vec::with_capacity(len.min(reader_core::document::MAP_ABOVE) as usize);
            src.read_to_end(&mut v).map_err(io)?;
            Ok(Private::Bytes(v))
        }
    }
}

/// A document from its private copy.
pub(crate) fn private_document(p: Private, name: &str, password: Option<&str>) -> reader_core::Result<Document> {
    match p {
        Private::Bytes(v) => Document::from_bytes(v, password),
        Private::File(f) => Document::open_file(f, name, password),
    }
}

/// A folder of the app's own (Android's cache directory) for private copies of documents over
/// 4 MiB opened from a descriptor (reader_open_fd): copied there, unlinked, and mapped, so a save
/// into the descriptor never changes bytes a document maps. Without one they're read into memory.
/// Set it before opening (null clears it).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_set_temp_dir(dir: *const c_char) -> ReaderStatus {
    call(|| {
        let d = unsafe { text_arg(dir, "the folder") }?.map(std::path::PathBuf::from);
        if let Some(p) = &d
            && !p.is_dir()
        {
            return Err(bad(&format!("{} isn't a folder", p.display())));
        }
        *TEMP_DIR.lock().unwrap_or_else(|e| e.into_inner()) = d;
        Ok(())
    })
}

/// Where a document was read from.
pub(crate) enum Origin {
    Path(std::path::PathBuf),
    /// A duplicate of the caller's descriptor, kept open.
    File(std::fs::File),
    /// Bytes the caller passed, or an edit session's document: nothing to edit from.
    Memory,
}

/// A flag to stop renders and searches the caller no longer needs. Opaque.
pub struct ReaderCancel {
    token: CancelToken,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderSize {
    pub width: f32,
    pub height: f32,
}

/// `x0, y0` top-left, `x1, y1` bottom-right, page space.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderRect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

/// A character of a page's text and its glyph box: `quad` is four corners in page space, x then y
/// each, from the glyph's top-left clockwise (top-right, bottom-right, bottom-left), so a turned
/// or skewed glyph is boxed exactly. Characters are in reading order; selection works on their
/// indices.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderChar {
    /// A Unicode scalar value.
    pub codepoint: u32,
    /// The line it's on: the page's lines numbered from 0, in reading order.
    pub line: u32,
    pub quad: [f32; 8],
}

/// A run of characters (a word): `first` and `count` index the characters.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderSpan {
    pub first: u32,
    pub count: u32,
    pub bbox: ReaderRect,
    /// 0 (a word's direction isn't kept).
    pub rtl: u32,
}

/// A search hit: characters `start..end` of page `page`'s text, highlighted by `rect_count`
/// rectangles from `first_rect` (one per line).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderHit {
    pub page: u32,
    pub start: u32,
    pub end: u32,
    pub first_rect: u32,
    pub rect_count: u32,
}

/// An outline entry, depth first: `depth` 0 at the top. `page` is 0-based, -1 when it goes
/// nowhere in the document; `top` is the destination's top in page space, NaN when it names none.
/// An item whose own action is a `SetOCGState` carries the action as JSON into the items' strings
/// (`action_len` 0: none): tapping it switches the document's layers.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderOutlineItem {
    pub title_offset: u32,
    pub title_len: u32,
    pub page: i32,
    pub top: f32,
    pub depth: u32,
    /// 1 when the file shows it with its children open.
    pub open: u32,
    /// The item's `SetOCGState` action, UTF-8 into the items' strings.
    pub action_offset: u32,
    pub action_len: u32,
}

// The layout is part of the interface: Kotlin reads these bytes at these offsets.
const _: () = assert!(std::mem::size_of::<ReaderOutlineItem>() == 32);
const _: () = assert!(std::mem::align_of::<ReaderOutlineItem>() == 4);

/// What a link's target is (`ReaderLink.kind`).
///
/// A page in this document: `page` 0-based and `top` (NaN when it names none). A URI: `page` -1
/// and `uri_len` > 0. A `GoTo3DView` action: a 3D annotation and the view it selects. A
/// `SetOCGState` action: the action as JSON (`uri_offset`/`uri_len`, as reader_layers_apply_ocg_state
/// takes it), and, when the action chains to a page (`/Next` to a `GoTo`), that page in `page` and
/// `top` too: a tap switches the layers and turns to the page.
pub const READER_LINK_GOTO: u32 = 0;
pub const READER_LINK_URI: u32 = 1;
pub const READER_LINK_GOTO_3D: u32 = 2;
pub const READER_LINK_SET_OCG_STATE: u32 = 3;
/// A viewer command (`/S /Named`): `view_kind` is READER_NAMED_*, and its `/N` name is in the
/// links' strings (the name a CUSTOM command carries).
pub const READER_LINK_NAMED: u32 = 4;
/// A place in another file (`/S /GoToR`): the file's display name in `uri_offset`/`uri_len`, its
/// relative hint in `hint_offset`/`hint_len`, READER_GOTOR_FLAG_* in `flags`, and the destination in
/// `page`/`top` or (when it names one) in the links' strings for reader_resolve_remote_dest.
pub const READER_LINK_GOTOR: u32 = 5;
/// A `SubmitForm` action: its URL, fields, Table 237 flags, display host and refusal as JSON in
/// `uri_offset`/`uri_len` (as `READER_LINK_SET_OCG_STATE` carries its action). Never sent by the
/// core.
pub const READER_LINK_SUBMIT_FORM: u32 = 6;
/// A `Launch` action's file or command in `uri_offset`/`uri_len`: data, never run.
pub const READER_LINK_LAUNCH: u32 = 7;

/// A named action's command (a READER_LINK_NAMED link's `view_kind`).
pub const READER_NAMED_CUSTOM: u32 = 0;
pub const READER_NAMED_NEXT_PAGE: u32 = 1;
pub const READER_NAMED_PREV_PAGE: u32 = 2;
pub const READER_NAMED_FIRST_PAGE: u32 = 3;
pub const READER_NAMED_LAST_PAGE: u32 = 4;
pub const READER_NAMED_PRINT: u32 = 5;
pub const READER_NAMED_GO_BACK: u32 = 6;
pub const READER_NAMED_GO_FORWARD: u32 = 7;

/// What a `GoToR` link's `flags` says.
pub const READER_GOTOR_FLAG_BLOCKED: u32 = 1;
pub const READER_GOTOR_FLAG_NEW_WINDOW: u32 = 2;
pub const READER_GOTOR_FLAG_SAME_WINDOW: u32 = 4;
pub const READER_GOTOR_FLAG_HAS_DEST_NAME: u32 = 8;

/// A named action's READER_NAMED_* code; a name this build doesn't do is CUSTOM and stays in the
/// links' strings.
pub(crate) fn named_action_code(action: &reader_core::NamedAction) -> u32 {
    match action {
        reader_core::NamedAction::NextPage => READER_NAMED_NEXT_PAGE,
        reader_core::NamedAction::PrevPage => READER_NAMED_PREV_PAGE,
        reader_core::NamedAction::FirstPage => READER_NAMED_FIRST_PAGE,
        reader_core::NamedAction::LastPage => READER_NAMED_LAST_PAGE,
        reader_core::NamedAction::Print => READER_NAMED_PRINT,
        reader_core::NamedAction::GoBack => READER_NAMED_GO_BACK,
        reader_core::NamedAction::GoForward => READER_NAMED_GO_FORWARD,
        reader_core::NamedAction::Custom(_) => READER_NAMED_CUSTOM,
    }
}

/// The view a `GoTo3DView` link selects (`ReaderLink.view_kind`): the action's `/V`, as
/// `reader_3d_set_view`'s `kind`.
pub const READER_LINK_3D_VIEW_DEFAULT: u32 = 0;
pub const READER_LINK_3D_VIEW_FIRST: u32 = 1;
pub const READER_LINK_3D_VIEW_LAST: u32 = 2;
pub const READER_LINK_3D_VIEW_NEXT: u32 = 3;
pub const READER_LINK_3D_VIEW_PREV: u32 = 4;
pub const READER_LINK_3D_VIEW_INDEX: u32 = 5;
pub const READER_LINK_3D_VIEW_NAME: u32 = 6;

/// A link: its area and what it targets (`kind`, READER_LINK_*), as the file gives it; callers
/// decide what they open. A 3D link names the annotation's page and place in `/Annots` and the
/// view to apply; its view name, for READER_LINK_3D_VIEW_NAME, is UTF-8 into the links' strings.
/// A named link's command is in `view_kind` (READER_NAMED_*), its `/N` name in the strings; a
/// `GoToR` link's file is in `uri_offset`/`uri_len`, its relative hint in `hint_offset`/`hint_len`,
/// and its destination in `page`/`top` or, when it names one, in the strings.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderLink {
    pub rect: ReaderRect,
    pub page: i32,
    pub top: f32,
    pub uri_offset: u32,
    pub uri_len: u32,
    /// READER_LINK_GOTO, _URI, _GOTO_3D, _SET_OCG_STATE, _NAMED, _GOTOR, _SUBMIT_FORM or _LAUNCH.
    pub kind: u32,
    /// A 3D target's place in its page's `/Annots` (-1 when `/TA` didn't resolve).
    pub annot: i32,
    /// A 3D target's view: READER_LINK_3D_VIEW_*.
    pub view_kind: u32,
    /// A 3D target's `/VA` index, for READER_LINK_3D_VIEW_INDEX.
    pub view_index: u32,
    /// A 3D target's view name, a named action's `/N` name, a `GoToR` destination's name or (with
    /// `READER_LINK_NAMED`) the command's name as the file writes it: UTF-8 into the links' strings.
    pub view_offset: u32,
    pub view_len: u32,
    /// READER_GOTOR_FLAG_* (0 for every other kind).
    pub flags: u32,
    /// A `GoToR` file's relative hint, UTF-8 into the links' strings (0 when it has none).
    pub hint_offset: u32,
    pub hint_len: u32,
}

// The layout is part of the interface: Kotlin reads these bytes at these offsets.
const _: () = assert!(std::mem::size_of::<ReaderLink>() == 68);
const _: () = assert!(std::mem::align_of::<ReaderLink>() == 4);

/// A page's text. Opaque.
pub struct ReaderText {
    page: Arc<reader_core::TextPage>,
    chars: Vec<ReaderChar>,
    words: Vec<ReaderSpan>,
    utf8: Vec<u8>,
}

/// Search results. Opaque.
pub struct ReaderSearch {
    hits: Vec<ReaderHit>,
    rects: Vec<ReaderRect>,
}

/// A document's outline. Opaque.
pub struct ReaderOutline {
    items: Vec<ReaderOutlineItem>,
    strings: Vec<u8>,
}

/// A page's links. Opaque.
pub struct ReaderLinks {
    links: Vec<ReaderLink>,
    strings: Vec<u8>,
}

/// A selection of a document's text, from a caret on one page to one on another: core's model
/// (`reader_core::Selection`), as the desktop's. Opaque; calls on it may come from any thread
/// (one at a time is what a gesture makes; they're serialised anyway).
pub struct ReaderSelection {
    doc: Document,
    sel: Mutex<Option<Selection>>,
}

/// Where a selection runs: from character `start_index` of page `start_page` to before
/// `end_index` of `end_page` (carets, as the text's character indices). `start_rtl` and
/// `end_rtl` are 1 when the line its first or last character is on reads right to left: that
/// end's caret is then at the right of its line's piece of reader_selection_rects, the start's (at
/// the left left to right), and the end's at the left, so a handle goes there.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderSelectionRange {
    pub start_page: u32,
    pub start_index: u32,
    pub end_page: u32,
    pub end_index: u32,
    pub start_rtl: u32,
    pub end_rtl: u32,
}

/// A string a call made (a selection's text). Opaque.
pub struct ReaderString {
    utf8: Vec<u8>,
}

/// Bytes a call made (a figure's image file). Opaque.
pub struct ReaderBytes {
    data: Vec<u8>,
}

// A document is shared across render threads: what the header promises.
const _: fn() = || {
    fn shared<T: Send + Sync>() {}
    shared::<Document>();
    shared::<ReaderDocument>();
    shared::<ReaderText>();
    shared::<ReaderMediaStream>();
    // A scene's geometry is immutable; state and camera reads are serialised by its own mutex.
    shared::<Reader3DScene>();
};

thread_local! {
    static LAST_ERROR: RefCell<CString> = RefCell::new(CString::default());
}

struct Fail(ReaderStatus, String);

impl From<reader_core::Error> for Fail {
    fn from(e: reader_core::Error) -> Self {
        let s = match e.kind {
            ErrorKind::Io => ReaderStatus::Io,
            ErrorKind::InvalidPdf => ReaderStatus::InvalidPdf,
            ErrorKind::Truncated => ReaderStatus::Truncated,
            ErrorKind::Encrypted => ReaderStatus::Encrypted,
            ErrorKind::PageOutOfRange => ReaderStatus::PageOutOfRange,
            ErrorKind::InvalidArgument => ReaderStatus::InvalidArgument,
            ErrorKind::Cancelled => ReaderStatus::Cancelled,
            ErrorKind::Render | ErrorKind::IncompleteRender => ReaderStatus::RenderFailed,
            ErrorKind::Unsupported => ReaderStatus::Unsupported,
            // The decoder's message says which limit, so the app can tell a huge model from a
            // broken one.
            ErrorKind::Limit => ReaderStatus::Limit,
            ErrorKind::Changed => ReaderStatus::Changed,
        };
        Fail(s, e.message)
    }
}

fn bad(what: &str) -> Fail {
    Fail(ReaderStatus::InvalidArgument, what.to_string())
}

/// Run a call: its failure (or a panic) as a status, with the message kept for `reader_last_error`.
fn call(f: impl FnOnce() -> Result<(), Fail>) -> ReaderStatus {
    let r = match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(p) => {
            let why = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default();
            Err(Fail(ReaderStatus::Internal, format!("internal error: {why}")))
        }
    };
    match r {
        Ok(()) => ReaderStatus::Ok,
        Err(Fail(s, m)) => {
            LAST_ERROR.with(|l| *l.borrow_mut() = CString::new(m.replace('\0', " ")).unwrap_or_default());
            s
        }
    }
}

/// A getter that can't fail: its value, or `default` on a panic (none is expected).
fn get<T>(default: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(default)
}

unsafe fn doc<'a>(d: *const ReaderDocument) -> Result<&'a Document, Fail> {
    // SAFETY: the caller passes a document from reader_open_* not yet closed (the header's rule).
    unsafe { d.as_ref() }.map(|d| &d.doc).ok_or_else(|| bad("no document"))
}

unsafe fn text_arg<'a>(s: *const c_char, what: &str) -> Result<Option<&'a str>, Fail> {
    if s.is_null() {
        return Ok(None);
    }
    // SAFETY: the caller passes a NUL-terminated string.
    unsafe { CStr::from_ptr(s) }.to_str().map(Some).map_err(|_| bad(&format!("{what} isn't UTF-8")))
}

/// A password as `len` UTF-8 bytes at `p` (null: none), borrowed for the call: not copied, so
/// nothing of it is left behind here for the caller's own wiping to miss.
unsafe fn password_arg<'a>(p: *const u8, len: usize) -> Result<Option<&'a str>, Fail> {
    if p.is_null() {
        return Ok(None);
    }
    // SAFETY: `len` readable bytes at `p`, the caller's.
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(p, len) }).map(Some).map_err(|_| bad("the password isn't UTF-8"))
}

/// Why a document didn't open: one that wants a password says whether it was missing or wrong.
pub(crate) fn open_error(e: reader_core::Error, password: Option<&str>) -> Fail {
    // Core's message for a document that wants a password (`HayroBackend::open`): the desktop
    // asks for one on the same words (`needs_password`).
    if e.kind == ErrorKind::Encrypted && e.message.contains("password-protected") {
        let given = password.is_some_and(|p| !p.is_empty());
        Fail(if given { ReaderStatus::PasswordWrong } else { ReaderStatus::PasswordNeeded }, e.message)
    } else {
        Fail::from(e)
    }
}

/// An opened document as the caller's handle, or why not: a password-protected document says
/// whether a password was missing or wrong, so an app can ask and try again.
unsafe fn opened(r: reader_core::Result<Document>, password: Option<&str>, origin: Origin, document: *mut *mut ReaderDocument) -> Result<(), Fail> {
    let doc = r.map_err(|e| open_error(e, password))?;
    memory::opened(&doc);
    unsafe { out(document, Box::into_raw(Box::new(ReaderDocument::new(doc, origin)))) }
}

unsafe fn out<T>(o: *mut T, v: T) -> Result<(), Fail> {
    // SAFETY: a caller's out pointer, written once.
    unsafe { o.as_mut() }.map(|o| *o = v).ok_or_else(|| bad("no out pointer"))
}

unsafe fn slice_out<T>(items: &[T], count: *mut usize) -> *const T {
    if let Some(c) = unsafe { count.as_mut() } {
        *c = items.len();
    }
    items.as_ptr()
}

fn page_of(d: &Document, page: u32) -> Result<usize, Fail> {
    let p = page as usize;
    if p >= d.page_count() {
        return Err(Fail(ReaderStatus::PageOutOfRange, format!("page {p} is out of range (the document has {} pages)", d.page_count())));
    }
    Ok(p)
}

/// The interface's version ([`READER_ABI_VERSION`] the library was built with).
#[unsafe(no_mangle)]
pub extern "C" fn reader_abi_version() -> u32 {
    READER_ABI_VERSION
}

/// The message of this thread's last failed call (empty if none): English, for logs.
#[unsafe(no_mangle)]
pub extern "C" fn reader_last_error() -> *const c_char {
    LAST_ERROR.with(|l| l.borrow().as_ptr())
}

/// Open the PDF at `path` (UTF-8), with `password_len` bytes of UTF-8 `password` (null: none;
/// read during the call only, never copied, so the caller wipes its own). Files up to 4 MiB are
/// read, bigger ones mapped. A protected document fails with READER_STATUS_PASSWORD_NEEDED (no
/// password, or an empty one) or READER_STATUS_PASSWORD_WRONG: ask, and open again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_open_path(path: *const c_char, password: *const u8, password_len: usize, document: *mut *mut ReaderDocument) -> ReaderStatus {
    call(|| {
        let path = unsafe { text_arg(path, "the path") }?.ok_or_else(|| bad("no path"))?;
        let password = unsafe { password_arg(password, password_len) }?;
        unsafe { opened(Document::open_with_password(path, password), password, Origin::Path(path.into()), document) }
    })
}

/// Open the PDF an open file descriptor reads (Android's content:// documents, through
/// `ParcelFileDescriptor`), with a password as reader_open_path's, as it opens a path:
/// files up to 4 MiB are read, bigger ones mapped, so a large document isn't copied. The
/// descriptor is duplicated, so the caller may close its own once this returns; the file is read
/// from its start (the duplicate shares the descriptor's offset, which may move).
/// READER_STATUS_UNSUPPORTED where there are no file descriptors (Windows).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_open_fd(fd: c_int, password: *const u8, password_len: usize, document: *mut *mut ReaderDocument) -> ReaderStatus {
    call(|| {
        let password = unsafe { password_arg(password, password_len) }?;
        #[cfg(unix)]
        {
            use std::os::fd::BorrowedFd;
            if fd < 0 {
                return Err(bad("no file descriptor"));
            }
            // SAFETY: the caller's open descriptor, borrowed for this call only (duplicated here).
            let own = unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned().map_err(|e| Fail(ReaderStatus::Io, format!("file descriptor {fd}: {e}")))?;
            let file = std::fs::File::from(own);
            let name = format!("file descriptor {fd}");
            let copy = private(&file, &name)?;
            unsafe { opened(private_document(copy, &name, password), password, Origin::File(file), document) }
        }
        #[cfg(not(unix))]
        {
            let _ = (fd, password, document);
            Err(Fail(ReaderStatus::Unsupported, "no file descriptors here".into()))
        }
    })
}

/// Close a document (null does nothing), after every other call on it has returned.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_close(document: *mut ReaderDocument) {
    if !document.is_null() {
        // SAFETY: a document from reader_open_*, closed once.
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let d = unsafe { Box::from_raw(document) };
            memory::closed(&d.doc);
        }));
    }
}

/// Pages in the document (0 for null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_page_count(document: *const ReaderDocument) -> u32 {
    get(0, || unsafe { doc(document) }.map_or(0, |d| d.page_count() as u32))
}

/// What reading the file needed repairing: the kind (READER_REPAIR_*) and how much (objects found
/// by scanning, streams, object streams; 1 for a page tree found by searching the file, else 0).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderRepair {
    pub kind: u32,
    pub count: u32,
}

/// Repair kinds: the cross-reference table rebuilt by scanning the file; streams whose length was
/// wrong; the page tree's counts wrong; object streams that couldn't be read (their objects
/// missing); the file's end missing (later changes may be missing).
pub const READER_REPAIR_XREF_REBUILT: u32 = 0;
pub const READER_REPAIR_STREAM_LENGTH: u32 = 1;
pub const READER_REPAIR_PAGE_TREE: u32 = 2;
pub const READER_REPAIR_OBJECT_STREAM: u32 = 3;
pub const READER_REPAIR_TRUNCATED: u32 = 4;

/// What reading the document has needed repairing so far, in memory (none for a sound file; the
/// file on disk is untouched): any, and the desktop's "This file was damaged…" notice applies.
/// Returns how many there are and writes up to `capacity` of them into `repairs` (null with 0:
/// just the count). Cheap: nothing is read to answer; a page read later may add one.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_document_repairs(document: *const ReaderDocument, repairs: *mut ReaderRepair, capacity: usize) -> usize {
    get(0, || {
        let Ok(d) = (unsafe { doc(document) }) else { return 0 };
        use reader_core::backend::Repair as R;
        let list: Vec<ReaderRepair> = d
            .repairs()
            .iter()
            .map(|r| {
                let n = |v: usize| v.min(u32::MAX as usize) as u32;
                match *r {
                    R::XrefRebuilt { objects } => ReaderRepair { kind: READER_REPAIR_XREF_REBUILT, count: n(objects) },
                    R::StreamLength { count } => ReaderRepair { kind: READER_REPAIR_STREAM_LENGTH, count: n(count) },
                    R::PageTree { searched } => ReaderRepair { kind: READER_REPAIR_PAGE_TREE, count: searched as u32 },
                    R::ObjectStream { count } => ReaderRepair { kind: READER_REPAIR_OBJECT_STREAM, count: n(count) },
                    R::Truncated => ReaderRepair { kind: READER_REPAIR_TRUNCATED, count: 0 },
                }
            })
            .collect();
        unsafe { edit::copy_out(&list, repairs, capacity) };
        list.len()
    })
}

/// How the file asks to be laid out (READER_HINT_* flags; 0 for none, or a null document): the
/// desktop's defaults for spreads, which the reader may change.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_page_hints(document: *const ReaderDocument) -> u32 {
    get(0, || {
        let Ok(d) = (unsafe { doc(document) }) else { return 0 };
        let info = d.info();
        let two = matches!(info.page_layout.as_deref(), Some("TwoPageLeft" | "TwoPageRight" | "TwoColumnLeft" | "TwoColumnRight"));
        (if two { READER_HINT_TWO_PAGES } else { 0 })
            | if info.cover_alone() { READER_HINT_COVER_ALONE } else { 0 }
            | if info.right_to_left() { READER_HINT_RIGHT_TO_LEFT } else { 0 }
            | if info.page_mode == Some(reader_core::PageMode::FullScreen) { READER_HINT_FULL_SCREEN } else { 0 }
    })
}

/// The most pages one per-document sizes buffer fills: a forged page-tree `/Count` can claim
/// 16M pages (MAX_LAZY_PAGES) from a tiny file, and filling an n-sized buffer that big is what
/// turns the count into an out-of-memory kill. A document past this cap gets READER_STATUS_LIMIT
/// from `reader_page_sizes`; no real document is close.
pub(crate) const MAX_BULK_PAGE_SIZES: usize = 1 << 20;

/// Whether a page count is small enough for one per-document sizes buffer. The JNI shim
/// (`pageSizes`) checks this before its own n-sized allocations, and `reader_page_sizes` before
/// filling the caller's; see `MAX_BULK_PAGE_SIZES`.
pub fn bulk_page_sizes_fit(pages: usize) -> bool {
    pages <= MAX_BULK_PAGE_SIZES
}

/// Every page's size, in points as displayed, into `sizes` (room for `capacity`, at least the
/// page count) in one call. Quick by default: a long document (over 500 pages) whose sizes
/// aren't known yet gives every page the first page's size except `exact_pages` (`exact_count`
/// of them, may be null: the pages shown first), read one by one, in a millisecond, with
/// `exact` 0; lay out with them, then call again from a worker with READER_PAGE_SIZES_EXACT,
/// which reads every page (30-40 ms for 10,000) and gives `exact` 1. A document over 1,048,576
/// pages is READER_STATUS_LIMIT: that count came from a forged page tree, not a real document.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_page_sizes(
    document: *const ReaderDocument,
    flags: u32,
    exact_pages: *const u32,
    exact_count: usize,
    sizes: *mut ReaderSize,
    capacity: usize,
    exact: *mut u32,
) -> ReaderStatus {
    call(|| {
        let d = unsafe { doc(document) }?;
        let n = d.page_count();
        // Security: a forged /Count can claim MAX_LAZY_PAGES pages from a tiny file;
        // per-document buffer calls are capped so the count cannot buy a huge native
        // allocation on a phone.
        if !bulk_page_sizes_fit(n) {
            return Err(Fail(ReaderStatus::Limit, format!("{n} pages is past the bulk page-size cap")));
        }
        if sizes.is_null() || capacity < n {
            return Err(bad(&format!("room for {capacity} sizes, the document has {n} pages")));
        }
        let (all, known) = if flags & READER_PAGE_SIZES_EXACT != 0 {
            (d.page_sizes(), true)
        } else {
            // SAFETY: `exact_count` page numbers at `exact_pages`, the caller's.
            let first: Vec<usize> = if exact_pages.is_null() { Vec::new() } else { unsafe { std::slice::from_raw_parts(exact_pages, exact_count) }.iter().map(|&p| p as usize).collect() };
            d.page_sizes_quick(&first)
        };
        // SAFETY: room for `capacity` (≥ n) sizes at `sizes`, the caller's.
        let out_sizes = unsafe { std::slice::from_raw_parts_mut(sizes, n) };
        for (o, s) in out_sizes.iter_mut().zip(&all) {
            *o = ReaderSize { width: s.w, height: s.h };
        }
        if let Some(e) = unsafe { exact.as_mut() } {
            *e = known as u32;
        }
        Ok(())
    })
}

/// A new cancel flag (free it with reader_cancel_free).
#[unsafe(no_mangle)]
pub extern "C" fn reader_cancel_new() -> *mut ReaderCancel {
    Box::into_raw(Box::new(ReaderCancel { token: CancelToken::new() }))
}

/// Stop the renders and searches given this flag (they return READER_STATUS_CANCELLED). Cheap,
/// from any thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_cancel_cancel(cancel: *const ReaderCancel) {
    // SAFETY: a flag from reader_cancel_new, not yet freed.
    if let Some(c) = unsafe { cancel.as_ref() } {
        c.token.cancel();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_cancel_free(cancel: *mut ReaderCancel) {
    if !cancel.is_null() {
        // SAFETY: a flag from reader_cancel_new, freed once, no call using it still running.
        drop(unsafe { Box::from_raw(cancel) });
    }
}

fn token(cancel: *const ReaderCancel) -> CancelToken {
    // SAFETY: null, or a flag from reader_cancel_new not yet freed.
    unsafe { cancel.as_ref() }.map_or_else(CancelToken::new, |c| c.token.clone())
}

/// The pixel format a render writes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    /// Premultiplied RGBA, transparent past the page.
    Rgba,
    /// Opaque, paper past the page.
    Rgbx,
    Bgrx,
}

impl Format {
    fn past_edge(self, theme: PageTheme) -> [u8; 4] {
        let [r, g, b, a] = theme.paper();
        match self {
            Self::Rgba => [0; 4],
            Self::Rgbx => [r, g, b, a],
            Self::Bgrx => [b, g, r, a],
        }
    }
}

pub(crate) fn format(flags: u32) -> Result<Format, Fail> {
    match (flags & READER_RENDER_RGBX != 0, flags & READER_RENDER_BGRX != 0) {
        (false, false) => Ok(Format::Rgba),
        (true, false) => Ok(Format::Rgbx),
        (false, true) => Ok(Format::Bgrx),
        (true, true) => Err(bad("RGBX and BGRX both asked for")),
    }
}

/// Copy `bm` into the caller's buffer at its top-left in `format` (premultiplying any pixel not
/// opaque; swapping red and blue for BGRX), and fill what it doesn't cover of `w` × `h`:
/// transparent, or paper for the opaque formats.
fn blit(bm: &reader_core::Bitmap, w: u32, h: u32, px: &mut [u8], stride: usize, format: Format, theme: PageTheme) {
    let row = w as usize * 4;
    let past = format.past_edge(theme);
    for y in 0..h as usize {
        let dst = &mut px[y * stride..y * stride + row];
        if y >= bm.height as usize {
            dst.as_chunks_mut::<4>().0.fill(past);
            continue;
        }
        let n = (bm.width.min(w) as usize) * 4;
        dst[..n].copy_from_slice(&bm.data[y * bm.width as usize * 4..][..n]);
        dst[n..].as_chunks_mut::<4>().0.fill(past);
        for p in dst[..n].as_chunks_mut::<4>().0 {
            let a = p[3] as u32;
            if a != 255 {
                for c in &mut p[..3] {
                    *c = ((*c as u32 * a + 127) / 255) as u8;
                }
                if format != Format::Rgba {
                    p[3] = 255;
                }
            }
            if format == Format::Bgrx {
                p.swap(0, 2);
            }
        }
    }
}

/// Finish a tile core drew straight into the caller's buffer: what lies past the page's
/// edge in `format`, and red and blue swapped for BGRX.
fn finish_direct(bm: &reader_core::Bitmap, w: u32, h: u32, px: &mut [u8], stride: usize, format: Format, theme: PageTheme) {
    let past = format.past_edge(theme);
    for y in 0..h as usize {
        let row = &mut px[y * stride..y * stride + w as usize * 4];
        let n = if y < bm.height as usize { bm.width as usize * 4 } else { 0 };
        let (drawn, beyond) = row.split_at_mut(n);
        beyond.as_chunks_mut::<4>().0.fill(past);
        if format == Format::Bgrx {
            // One pass over 32-bit pixels: the compiler vectorises it.
            for p in drawn.as_chunks_mut::<4>().0 {
                let v = u32::from_le_bytes(*p);
                *p = ((v & 0xFF00_FF00) | ((v & 0xFF) << 16) | ((v >> 16) & 0xFF)).to_le_bytes();
            }
        }
    }
}

/// Whether the `w` × `h` pixels at `px` (rows `stride` bytes apart) are all the first one's.
fn solid(px: &[u8], w: u32, h: u32, stride: usize) -> bool {
    let first: [u8; 4] = [px[0], px[1], px[2], px[3]];
    (0..h as usize).all(|y| px[y * stride..][..w as usize * 4].as_chunks::<4>().0.iter().all(|p| *p == first))
}

/// The caller's buffer as a slice, checked to hold `h` rows of `w` pixels at `stride` bytes.
pub(crate) unsafe fn buffer<'a>(pixels: *mut u8, stride: usize, capacity: usize, w: u32, h: u32) -> Result<&'a mut [u8], Fail> {
    if pixels.is_null() || w == 0 || h == 0 {
        return Err(bad("no pixels to draw into"));
    }
    let row = w as usize * 4;
    let need = stride.checked_mul(h as usize - 1).and_then(|n| n.checked_add(row));
    if stride < row || need.is_none_or(|n| n > capacity) {
        return Err(bad(&format!("a {w} x {h} render needs a stride of at least {row} and {} bytes", need.map_or("too many".into(), |n| n.to_string()))));
    }
    // SAFETY: `capacity` writable bytes at `pixels`, the caller's, not used elsewhere meanwhile.
    Ok(unsafe { std::slice::from_raw_parts_mut(pixels, need.unwrap_or(0)) })
}

/// Render the `width` × `height` tile at `x, y` of page `page`'s pixel grid at `scale` (pixels
/// per point) into `pixels`: RGBA, 8 bits a channel, premultiplied alpha (or READER_RENDER_RGBX
/// or BGRX, opaque), rows `stride` bytes apart (any; a multiple of 64 suits the platforms'
/// graphics best), `capacity` bytes in all. The paper is opaque white unless READER_RENDER_DARK_PAGES
/// is set. Past the page's edge is transparent (paper for opaque formats). The padding at
/// the end of each row may be written. `cancel` may be null; `flags` are READER_RENDER_*;
/// `rendered` (may be null) gets READER_RENDERED_* flags (SOLID: show the first pixel's colour).
/// Tiles of one document render in parallel from several threads.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_render(
    document: *const ReaderDocument,
    page: u32,
    scale: f32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    pixels: *mut u8,
    stride: usize,
    capacity: usize,
    cancel: *const ReaderCancel,
    flags: u32,
    rendered: *mut u32,
) -> ReaderStatus {
    unsafe { render_tile(document, page, scale, [x, y, width, height], pixels, stride, capacity, cancel, flags, None, rendered) }
}

/// Render a tile as reader_render does, with the annotation at place `hidden` of the page's
/// `/Annots` (as reader_document_annots lists it) left out: the page under a text box being moved
/// or typed in, which the app draws itself (reader_text_box_draw).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_render_hiding(
    document: *const ReaderDocument,
    page: u32,
    scale: f32,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    pixels: *mut u8,
    stride: usize,
    capacity: usize,
    cancel: *const ReaderCancel,
    flags: u32,
    hidden: u32,
    rendered: *mut u32,
) -> ReaderStatus {
    unsafe { render_tile(document, page, scale, [x, y, width, height], pixels, stride, capacity, cancel, flags, Some(hidden as usize), rendered) }
}

#[allow(clippy::too_many_arguments)]
unsafe fn render_tile(
    document: *const ReaderDocument,
    page: u32,
    scale: f32,
    [x, y, width, height]: [u32; 4],
    pixels: *mut u8,
    stride: usize,
    capacity: usize,
    cancel: *const ReaderCancel,
    flags: u32,
    hidden: Option<usize>,
    rendered: *mut u32,
) -> ReaderStatus {
    call(|| {
        let d = unsafe { doc(document) }?;
        let p = page_of(d, page)?;
        if !(scale > 0.0 && scale.is_finite()) || !RenderRequest::fits(width, height) {
            return Err(bad("the scale or the tile's size is out of range"));
        }
        let fmt = format(flags)?;
        let px = unsafe { buffer(pixels, stride, capacity, width, height) }?;
        let req = RenderRequest {
            theme: PageTheme::from_dark(flags & READER_RENDER_DARK_PAGES != 0),
            region: Some(PixelRect::new(x, y, width, height)),
            annotations: flags & READER_RENDER_NO_ANNOTATIONS == 0,
            no_zoom: flags & READER_RENDER_NO_NOTES == 0,
            hidden_annot: hidden,
            ..RenderRequest::page(p, scale)
        };
        // Straight into the caller's pixels when its rows are whole pixels and its last row has
        // its padding too: no bitmap of the core's, no copy, no premultiplying (vello's own
        // pixels are). Otherwise a render and a copy.
        let whole = stride.checked_mul(height as usize);
        let direct = stride.is_multiple_of(4) && stride / 4 <= u16::MAX as usize && whole.is_some_and(|n| capacity >= n);
        let bm = if direct {
            // SAFETY: `capacity` writable bytes at `pixels` (`buffer` checked the rest).
            let all = unsafe { std::slice::from_raw_parts_mut(pixels, whole.unwrap_or(0)) };
            let bm = d.render_into(&req, all, (stride / 4) as u32, &token(cancel))?;
            finish_direct(&bm, width, height, all, stride, fmt, req.theme);
            bm
        } else {
            let bm = d.render(&req, &token(cancel))?;
            blit(&bm, width, height, px, stride, fmt, req.theme);
            bm
        };
        let px = unsafe { buffer(pixels, stride, capacity, width, height) }?;
        if let Some(r) = unsafe { rendered.as_mut() } {
            *r = if bm.truncated { READER_RENDERED_TRUNCATED } else { 0 } | if solid(px, width, height, stride) { READER_RENDERED_SOLID } else { 0 };
        }
        Ok(())
    })
}

/// Render page `page` whole, scaled to fit `max_width` × `max_height` pixels, into `pixels` (as
/// reader_render's), its size in `width` and `height`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_thumbnail(
    document: *const ReaderDocument,
    page: u32,
    max_width: u32,
    max_height: u32,
    pixels: *mut u8,
    stride: usize,
    capacity: usize,
    cancel: *const ReaderCancel,
    width: *mut u32,
    height: *mut u32,
) -> ReaderStatus {
    call(|| {
        let d = unsafe { doc(document) }?;
        let p = page_of(d, page)?;
        if max_width == 0 || max_height == 0 || !RenderRequest::fits(max_width, max_height) {
            return Err(bad("the thumbnail's size is out of range"));
        }
        let s = d.page_size(p)?;
        let scale = (max_width as f32 / s.w.max(1.0)).min(max_height as f32 / s.h.max(1.0));
        let (w, h) = (((s.w * scale).floor() as u32).clamp(1, max_width), ((s.h * scale).floor() as u32).clamp(1, max_height));
        let px = unsafe { buffer(pixels, stride, capacity, w, h) }?;
        let bm = d.render(&RenderRequest::page(p, scale).region(PixelRect::new(0, 0, w, h)), &token(cancel))?;
        blit(&bm, w, h, px, stride, Format::Rgba, PageTheme::Original);
        unsafe { out(width, w) }?;
        unsafe { out(height, h) }
    })
}

/// Page `page`'s text: its characters with glyph boxes and the line each is on, and its words
/// (free it with reader_text_free).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_open(document: *const ReaderDocument, page: u32, text: *mut *mut ReaderText) -> ReaderStatus {
    call(|| {
        let d = unsafe { doc(document) }?;
        let tp = d.text_page(page_of(d, page)?)?;
        let rect = |r: &reader_core::Rect| ReaderRect { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 };
        let mut line_of = vec![0u32; tp.chars.len()];
        for (i, l) in tp.lines.iter().enumerate() {
            for c in l.chars.clone() {
                if let Some(x) = line_of.get_mut(c) {
                    *x = i as u32;
                }
            }
        }
        let chars = tp.chars.iter().zip(&line_of).map(|(c, &line)| ReaderChar { codepoint: c.c as u32, line, quad: c.quad.points.map(|p| [p.x, p.y]).concat().try_into().unwrap_or_default() }).collect();
        let words = tp.words.iter().map(|w| ReaderSpan { first: w.chars.start as u32, count: w.chars.len() as u32, bbox: rect(&w.bbox), rtl: 0 }).collect();
        let utf8 = tp.text().into_bytes();
        unsafe { out(text, Box::into_raw(Box::new(ReaderText { page: tp, chars, words, utf8 }))) }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_chars(text: *const ReaderText, count: *mut usize) -> *const ReaderChar {
    // SAFETY: a text from reader_text_open, not yet freed.
    get(std::ptr::null(), || unsafe { text.as_ref() }.map_or(std::ptr::null(), |t| unsafe { slice_out(&t.chars, count) }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_words(text: *const ReaderText, count: *mut usize) -> *const ReaderSpan {
    get(std::ptr::null(), || unsafe { text.as_ref() }.map_or(std::ptr::null(), |t| unsafe { slice_out(&t.words, count) }))
}

/// The page's whole text, lines joined by newlines (it doesn't index like the characters: for a
/// selection's text use reader_text_range).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_utf8(text: *const ReaderText, len: *mut usize) -> *const u8 {
    get(std::ptr::null(), || unsafe { text.as_ref() }.map_or(std::ptr::null(), |t| unsafe { slice_out(&t.utf8, len) }))
}

/// The text of characters `start..end` (a selection), as copying it gives (lines joined, a word
/// split by a hyphen at a line's end joined up): written into `buf` up to `capacity` bytes; the
/// whole text's length in bytes is returned, so a caller can ask again with room enough.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_range(text: *const ReaderText, start: usize, end: usize, buf: *mut u8, capacity: usize) -> usize {
    get(0, || {
        let Some(t) = (unsafe { text.as_ref() }) else { return 0 };
        let end = end.min(t.chars.len());
        let s = t.page.text_range(start.min(end)..end);
        if !buf.is_null() {
            let n = s.len().min(capacity);
            // SAFETY: `capacity` writable bytes at `buf`, the caller's.
            unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), buf, n) };
        }
        s.len()
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_text_free(text: *mut ReaderText) {
    if !text.is_null() {
        // SAFETY: a text from reader_text_open, freed once.
        let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(text) })));
    }
}

/// Find `query` (UTF-8) on pages `first_page` to `first_page + page_count` (clamped to the
/// document), at most `max_hits` hits (0: no limit), with READER_SEARCH_* `flags`. Search a long
/// document a range at a time to show hits as they come; `cancel` (may be null) stops it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_search(
    document: *const ReaderDocument,
    query: *const c_char,
    flags: u32,
    first_page: u32,
    page_count: u32,
    max_hits: u32,
    cancel: *const ReaderCancel,
    search: *mut *mut ReaderSearch,
) -> ReaderStatus {
    call(|| {
        let d = unsafe { doc(document) }?;
        let q = unsafe { text_arg(query, "the query") }?.ok_or_else(|| bad("no query"))?;
        let opts = SearchOptions { case_sensitive: flags & READER_SEARCH_CASE_SENSITIVE != 0, whole_word: flags & READER_SEARCH_WHOLE_WORD != 0, ignore_diacritics: flags & READER_SEARCH_IGNORE_DIACRITICS != 0, regex: flags & READER_SEARCH_REGEX != 0 };
        Query::new(q, opts).map_err(|e| bad(&format!("the query: {e}")))?;
        let n = d.page_count();
        let (a, b) = ((first_page as usize).min(n), (first_page as usize).saturating_add(page_count as usize).min(n));
        let limit = if max_hits == 0 { usize::MAX } else { max_hits as usize };
        let (mut hits, mut rects) = (Vec::new(), Vec::new());
        d.search(q, opts, a..b, &token(cancel), |page, found| {
            for h in found {
                if hits.len() >= limit {
                    return false;
                }
                hits.push(ReaderHit { page: page as u32, start: h.start as u32, end: h.end as u32, first_rect: rects.len() as u32, rect_count: h.rects.len() as u32 });
                rects.extend(h.rects.iter().map(|r| ReaderRect { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 }));
            }
            hits.len() < limit
        })?;
        unsafe { out(search, Box::into_raw(Box::new(ReaderSearch { hits, rects }))) }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_search_hits(search: *const ReaderSearch, count: *mut usize) -> *const ReaderHit {
    get(std::ptr::null(), || unsafe { search.as_ref() }.map_or(std::ptr::null(), |s| unsafe { slice_out(&s.hits, count) }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_search_rects(search: *const ReaderSearch, count: *mut usize) -> *const ReaderRect {
    get(std::ptr::null(), || unsafe { search.as_ref() }.map_or(std::ptr::null(), |s| unsafe { slice_out(&s.rects, count) }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_search_free(search: *mut ReaderSearch) {
    if !search.is_null() {
        // SAFETY: from reader_search, freed once.
        drop(unsafe { Box::from_raw(search) });
    }
}

/// The document's outline (bookmarks), depth first (free it with reader_outline_free).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_outline_open(document: *const ReaderDocument, outline: *mut *mut ReaderOutline) -> ReaderStatus {
    call(|| {
        let d = unsafe { doc(document) }?;
        let tree = d.outline();
        let mut flat = Vec::new();
        OutlineItem::walk(&tree, &mut flat, 0);
        let mut strings = Vec::new();
        let items = flat
            .into_iter()
            .map(|(depth, it)| {
                let (title_offset, title_len) = (strings.len() as u32, it.title.len() as u32);
                strings.extend_from_slice(it.title.as_bytes());
                // An item's own SetOCGState action, for a bookmark that switches layers.
                let (action_offset, action_len) = match &it.action {
                    Some(reader_core::LinkTarget::SetOcgState(action)) => {
                        let json = layers::action_json(action);
                        let (offset, len) = (strings.len() as u32, json.len() as u32);
                        strings.extend_from_slice(json.as_bytes());
                        (offset, len)
                    }
                    _ => (strings.len() as u32, 0),
                };
                ReaderOutlineItem { title_offset, title_len, page: it.page.map_or(-1, |p| p as i32), top: it.top.unwrap_or(f32::NAN), depth: depth as u32, open: it.open as u32, action_offset, action_len }
            })
            .collect();
        unsafe { out(outline, Box::into_raw(Box::new(ReaderOutline { items, strings }))) }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_outline_items(outline: *const ReaderOutline, count: *mut usize) -> *const ReaderOutlineItem {
    get(std::ptr::null(), || unsafe { outline.as_ref() }.map_or(std::ptr::null(), |o| unsafe { slice_out(&o.items, count) }))
}

/// The bytes the items' titles are offsets into.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_outline_strings(outline: *const ReaderOutline, len: *mut usize) -> *const u8 {
    get(std::ptr::null(), || unsafe { outline.as_ref() }.map_or(std::ptr::null(), |o| unsafe { slice_out(&o.strings, len) }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_outline_free(outline: *mut ReaderOutline) {
    if !outline.is_null() {
        // SAFETY: from reader_outline_open, freed once.
        drop(unsafe { Box::from_raw(outline) });
    }
}

/// An annotation a tap could pick, or a reply to one: its place in the page's `/Annots`
/// (`reader_edit_annot_id` gives an edit session's id for it), what it is by its subtype (a
/// READER_MARKUP_ kind; what can be changed comes from `reader_edit_annots`), its rectangle, the
/// colour it was given (`/C`, when `has_color`), and the place of the annotation it replies to
/// (-1: none). Its words come from `reader_document_annot_text`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderPageAnnot {
    pub index: u32,
    pub kind: u32,
    pub rect: ReaderRect,
    pub has_color: bool,
    pub color: [f32; 3],
    pub reply_to: i32,
}

/// `reader_document_annot_text`'s fields: the text (`/Contents`), who wrote it (`/T`), when
/// it last changed (`/M`, ISO 8601), a reply's review state (`/State`: Accepted …), and the
/// words a highlight, underline or strike-through covers.
pub const READER_ANNOT_CONTENTS: u32 = 0;
pub const READER_ANNOT_AUTHOR: u32 = 1;
pub const READER_ANNOT_MODIFIED: u32 = 2;
pub const READER_ANNOT_STATE: u32 = 3;
pub const READER_ANNOT_QUOTE: u32 = 4;

/// A note's marker, where the app draws it so it never covers text (`reader_document_note_markers`):
/// its annotation's place in the page's `/Annots`, its top left in view points from the page's
/// top left (it may lie just outside the page), its side, and `comment` 1 for a markup's comment
/// (beside its text, not dragged) or 0 for a note (where it was put, dragged to move).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderNoteMarker {
    pub index: u32,
    pub x: f32,
    pub y: f32,
    pub side: f32,
    pub comment: u32,
}

fn page_annot(a: &reader_core::outline::PageAnnot) -> ReaderPageAnnot {
    use edit::*;
    let kind = match a.subtype.as_str() {
        "Highlight" => READER_MARKUP_HIGHLIGHT,
        "Underline" => READER_MARKUP_UNDERLINE,
        "StrikeOut" | "Squiggly" => READER_MARKUP_STRIKE,
        "Text" => READER_MARKUP_NOTE,
        "Ink" => READER_MARKUP_INK,
        "Square" | "Circle" | "Polygon" | "PolyLine" | "Caret" => READER_MARKUP_SQUARE,
        "Line" => READER_MARKUP_ARROW,
        "FreeText" => READER_MARKUP_TEXT_BOX,
        // Media subtypes (a 3D model among them) are listed by reader_page_media, so this is
        // what a 3D annotation's place classifies as if it ever reaches this list.
        "3D" => READER_MARKUP_3D,
        _ => READER_MARKUP_OTHER,
    };
    let [x0, y0, x1, y1] = a.rect;
    let place = |i: usize| i.min(i32::MAX as usize) as i32;
    ReaderPageAnnot {
        index: a.index.min(u32::MAX as usize) as u32,
        kind,
        rect: ReaderRect { x0, y0, x1, y1 },
        has_color: a.color.is_some(),
        color: a.color.unwrap_or_default(),
        reply_to: a.reply_to.map_or(-1, place),
    }
}

/// Page `page`'s annotations a tap could pick (not links, form fields or popups), bottom to top,
/// with no edit session: read from the page once and kept, a few microseconds after that.
/// Returns how many there are and writes up to `capacity` of them into `annots` (null with 0:
/// just the count).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_document_annots(document: *const ReaderDocument, page: u32, annots: *mut ReaderPageAnnot, capacity: usize) -> usize {
    get(0, || {
        let Ok(d) = (unsafe { doc(document) }) else { return 0 };
        let Ok(p) = page_of(d, page) else { return 0 };
        let list: Vec<ReaderPageAnnot> = d.annots(p).iter().map(page_annot).collect();
        unsafe { edit::copy_out(&list, annots, capacity) };
        list.len()
    })
}

/// A READER_ANNOT_ field of the annotation at place `index` of page `page` (as
/// `reader_document_annots` lists it), UTF-8: written into `buf` up to `capacity` bytes; the
/// whole length in bytes is returned (0: it has none), so a caller can ask again with room enough.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_document_annot_text(document: *const ReaderDocument, page: u32, index: u32, field: u32, buf: *mut u8, capacity: usize) -> usize {
    get(0, || {
        let Ok(d) = (unsafe { doc(document) }) else { return 0 };
        let Ok(p) = page_of(d, page) else { return 0 };
        let list = d.annots(p);
        let Some(a) = list.iter().find(|a| a.index == index as usize) else { return 0 };
        let quote;
        let s = match field {
            READER_ANNOT_CONTENTS => &a.contents,
            READER_ANNOT_AUTHOR => &a.author,
            READER_ANNOT_MODIFIED => &a.modified,
            READER_ANNOT_STATE => &a.state,
            READER_ANNOT_QUOTE => {
                quote = a.text_mark().then(|| d.text_page(p).ok().and_then(|tp| reader_core::notes::quote(&tp, a))).flatten();
                &quote
            }
            _ => return 0,
        };
        let s = s.as_deref().unwrap_or("");
        if !buf.is_null() {
            let n = s.len().min(capacity);
            // SAFETY: `capacity` writable bytes at `buf`, the caller's.
            unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), buf, n) };
        }
        s.len()
    })
}

/// Page `page`'s note markers (notes, and highlights, underlines and strike-throughs with a
/// comment) at `zoom` view points a page point, `room` view points free beside the page, a
/// note's marker `note_side` view points, a comment's `side`, and `badge` for a comment with no
/// room anywhere (over its last line's end): the desktop's rules, so a comment's marker never
/// covers text. In page order. Returns how many there are and writes up to `capacity` of them
/// into `markers` (null with 0: just the count).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_document_note_markers(document: *const ReaderDocument, page: u32, zoom: f32, room: f32, note_side: f32, side: f32, badge: f32, markers: *mut ReaderNoteMarker, capacity: usize) -> usize {
    get(0, || {
        let Ok(d) = (unsafe { doc(document) }) else { return 0 };
        let Ok(p) = page_of(d, page) else { return 0 };
        if ![zoom, room, note_side, side, badge].iter().all(|v| v.is_finite() && *v >= 0.0) || zoom <= 0.0 {
            return 0;
        }
        let sizes = reader_core::notes::Sizes { note: note_side, comment: side, badge };
        let list: Vec<ReaderNoteMarker> = reader_core::notes::markers(d, p, zoom, room, sizes)
            .into_iter()
            .map(|m| ReaderNoteMarker { index: m.index as u32, x: m.x, y: m.y, side: m.side, comment: m.comment as u32 })
            .collect();
        unsafe { edit::copy_out(&list, markers, capacity) };
        list.len()
    })
}

/// Page `page`'s links (free them with reader_links_free).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_links_open(document: *const ReaderDocument, page: u32, links: *mut *mut ReaderLinks) -> ReaderStatus {
    call(|| {
        let d = unsafe { doc(document) }?;
        let found = d.links(page_of(d, page)?);
        unsafe { out(links, Box::into_raw(Box::new(links_of(found)))) }
    })
}

/// Form widget `widget` (the annotation object) on page `page`'s non-script actions, as
/// [reader_links_open] carries them (free them with reader_links_free): a push button's
/// `SubmitForm` or `Launch` is data the app handles, never a script.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_widget_actions_open(document: *const ReaderDocument, page: u32, widget: u32, links: *mut *mut ReaderLinks) -> ReaderStatus {
    call(|| {
        let d = unsafe { doc(document) }?;
        let found: Vec<reader_core::PageLink> = d
            .widget_actions(page_of(d, page)?, widget)
            .into_iter()
            .map(|target| reader_core::PageLink { rect: [0.0; 4], target, next: Vec::new() })
            .collect();
        unsafe { out(links, Box::into_raw(Box::new(links_of(found)))) }
    })
}

/// A submit destination's refusal, as the phones read it (null: a public https host; "http": no
/// encryption; "private": a local or private host; "scheme": anything else).
fn submit_refusal(url: &str) -> serde_json::Value {
    match reader_core::url::check_submit_url(url) {
        Ok(_) => serde_json::Value::Null,
        Err(reader_core::url::SubmitUrlError::Unencrypted { .. }) => serde_json::json!("http"),
        Err(reader_core::url::SubmitUrlError::PrivateAddress { .. }) => serde_json::json!("private"),
        Err(reader_core::url::SubmitUrlError::UnsupportedScheme) => serde_json::json!("scheme"),
    }
}

fn links_of(found: Vec<reader_core::PageLink>) -> ReaderLinks {
    let mut strings = Vec::new();
    let items = found
        .iter()
        .filter_map(|l| {
            let [x0, y0, x1, y1] = l.rect;
            let rect = ReaderRect { x0, y0, x1, y1 };
            let mut link = ReaderLink {
                rect,
                page: -1,
                top: f32::NAN,
                uri_offset: 0,
                uri_len: 0,
                kind: READER_LINK_GOTO,
                annot: -1,
                view_kind: READER_LINK_3D_VIEW_DEFAULT,
                view_index: 0,
                view_offset: 0,
                view_len: 0,
                flags: 0,
                hint_offset: 0,
                hint_len: 0,
            };
            match &l.target {
                reader_core::LinkTarget::Page { page, top } => {
                    link.page = *page as i32;
                    link.top = top.unwrap_or(f32::NAN);
                }
                reader_core::LinkTarget::Uri(u) => {
                    link.kind = READER_LINK_URI;
                    link.uri_offset = strings.len() as u32;
                    link.uri_len = u.len() as u32;
                    strings.extend_from_slice(u.as_bytes());
                }
                reader_core::LinkTarget::View3D { page, annot, view } => {
                    use reader_core::reader_3d::GoTo3DViewTarget as V;
                    link.kind = READER_LINK_GOTO_3D;
                    link.page = page.map_or(-1, |p| p as i32);
                    link.annot = annot.map_or(-1, |a| a.min(i32::MAX as u32) as i32);
                    link.view_kind = match view {
                        V::Default => READER_LINK_3D_VIEW_DEFAULT,
                        V::First => READER_LINK_3D_VIEW_FIRST,
                        V::Last => READER_LINK_3D_VIEW_LAST,
                        V::Next => READER_LINK_3D_VIEW_NEXT,
                        V::Prev => READER_LINK_3D_VIEW_PREV,
                        V::Index(i) => {
                            link.view_index = (*i).min(u32::MAX as usize) as u32;
                            READER_LINK_3D_VIEW_INDEX
                        }
                        V::Name(name) => {
                            link.view_offset = strings.len() as u32;
                            link.view_len = name.len() as u32;
                            strings.extend_from_slice(name.as_bytes());
                            READER_LINK_3D_VIEW_NAME
                        }
                        // The action's own inline view dictionary: the annotation's default
                        // is the closest the mobile interface carries (see docs/plans.md).
                        V::Direct(_) => READER_LINK_3D_VIEW_DEFAULT,
                    };
                }
                reader_core::LinkTarget::SetOcgState(action) => {
                    // The action as JSON in the strings, and the page it chains to (a
                    // `/Next` `GoTo`) so a tap both switches the layers and turns there.
                    link.kind = READER_LINK_SET_OCG_STATE;
                    let json = layers::action_json(action);
                    link.uri_offset = strings.len() as u32;
                    link.uri_len = json.len() as u32;
                    strings.extend_from_slice(json.as_bytes());
                    if let Some(reader_core::LinkTarget::Page { page, top }) = l.next.iter().find(|t| matches!(t, reader_core::LinkTarget::Page { .. })) {
                        link.page = *page as i32;
                        link.top = top.unwrap_or(f32::NAN);
                    }
                }
                reader_core::LinkTarget::SubmitForm { url, fields, flags } => {
                    // The submit as JSON (its URL, fields, Table 237 flags, display host and
                    // refusal), so both phones show the same pill the desktop does.
                    link.kind = READER_LINK_SUBMIT_FORM;
                    let json = serde_json::json!({
                        "url": url,
                        "fields": fields,
                        "flags": flags,
                        "display_host": reader_core::url::display_host_of(url),
                        "refused": submit_refusal(url),
                    })
                    .to_string();
                    link.uri_offset = strings.len() as u32;
                    link.uri_len = json.len() as u32;
                    strings.extend_from_slice(json.as_bytes());
                }
                reader_core::LinkTarget::Launch { target } => {
                    link.kind = READER_LINK_LAUNCH;
                    link.uri_offset = strings.len() as u32;
                    link.uri_len = target.len() as u32;
                    strings.extend_from_slice(target.as_bytes());
                }
                reader_core::LinkTarget::Named(action) => {
                    // A viewer command: its READER_NAMED_* code in view_kind, its `/N` name in
                    // the strings (the name a CUSTOM command carries).
                    link.kind = READER_LINK_NAMED;
                    link.view_kind = named_action_code(action);
                    let name = action.as_pdf_name();
                    link.view_offset = strings.len() as u32;
                    link.view_len = name.len() as u32;
                    strings.extend_from_slice(name.as_bytes());
                }
                reader_core::LinkTarget::GoToR { file, dest, new_window } => {
                    // A file in another file: parsed here (never opened), so the app shows a
                    // pill for a name it may use and a blocked one's reason without trying.
                    link.kind = READER_LINK_GOTOR;
                    match reader_core::gotor::parse(file) {
                        Ok(rp) => {
                            link.uri_offset = strings.len() as u32;
                            link.uri_len = rp.display_name.len() as u32;
                            strings.extend_from_slice(rp.display_name.as_bytes());
                            link.hint_offset = strings.len() as u32;
                            link.hint_len = rp.hint.len() as u32;
                            strings.extend_from_slice(rp.hint.as_bytes());
                        }
                        Err(_) => {
                            link.flags |= READER_GOTOR_FLAG_BLOCKED;
                            let safe: String = file
                                .raw_display()
                                .chars()
                                .filter(|c| !c.is_control() && !matches!(*c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFEFF))
                                .take(128)
                                .collect();
                            link.uri_offset = strings.len() as u32;
                            link.uri_len = safe.len() as u32;
                            strings.extend_from_slice(safe.as_bytes());
                        }
                    }
                    if let Some(new_window) = new_window {
                        link.flags |= if *new_window { READER_GOTOR_FLAG_NEW_WINDOW } else { READER_GOTOR_FLAG_SAME_WINDOW };
                    }
                    match dest {
                        Some(reader_core::RemoteDest::Explicit { page, top }) => {
                            link.page = (*page).min(i32::MAX as usize) as i32;
                            link.top = top.unwrap_or(f32::NAN);
                        }
                        Some(reader_core::RemoteDest::Named(name)) => {
                            // A named destination resolves against the *target* document
                            // (reader_resolve_remote_dest), never the one the link is in.
                            link.flags |= READER_GOTOR_FLAG_HAS_DEST_NAME;
                            link.view_offset = strings.len() as u32;
                            link.view_len = name.len() as u32;
                            strings.extend_from_slice(name.as_bytes());
                        }
                        None => {
                            link.page = -1;
                            link.top = f32::NAN;
                        }
                    }
                }
                // Media targets reach the apps through reader_page_media, not this struct;
                // a link's script runs in the app's own session.
                reader_core::LinkTarget::Media(_) | reader_core::LinkTarget::JavaScript(_) => return None,
            }
            Some(link)
        })
        .collect();
    ReaderLinks { links: items, strings }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_links_items(links: *const ReaderLinks, count: *mut usize) -> *const ReaderLink {
    get(std::ptr::null(), || unsafe { links.as_ref() }.map_or(std::ptr::null(), |l| unsafe { slice_out(&l.links, count) }))
}

/// The bytes the links' URIs are offsets into.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_links_strings(links: *const ReaderLinks, len: *mut usize) -> *const u8 {
    get(std::ptr::null(), || unsafe { links.as_ref() }.map_or(std::ptr::null(), |l| unsafe { slice_out(&l.strings, len) }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_links_free(links: *mut ReaderLinks) {
    if !links.is_null() {
        // SAFETY: from reader_links_open, freed once.
        drop(unsafe { Box::from_raw(links) });
    }
}

/// Bound what the core keeps between calls to about `bytes`, for every document together:
/// recorded pages (display lists, replayed for each tile) up to half of it, each document's
/// search text up to a quarter (documents opened before included), and each rendering thread's
/// glyph bitmaps a sixteenth. Size it from what the system leaves the app
/// (`os_proc_available_memory()` on iOS, the memory class on Android): the desktop keeps 256 MB of
/// recorded pages, a reading view on a phone needs far less. Cheap, any thread.
#[unsafe(no_mangle)]
pub extern "C" fn reader_set_memory_budget(bytes: usize) {
    get((), || memory::set_budget(bytes))
}

/// Let go of cached memory (READER_TRIM_*): call it from Android's `onTrimMemory` and on iOS's
/// memory warning. What goes is made again as pages are drawn, at some cost to the next frames.
/// Any thread; it doesn't wait for renders running meanwhile (they let go of theirs as they end).
#[unsafe(no_mangle)]
pub extern "C" fn reader_trim(level: u32) {
    get((), || memory::trim(level))
}

/// An empty selection of `document`'s text (free it with reader_selection_free; it may outlive
/// the document's handle).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_selection_new(document: *const ReaderDocument, selection: *mut *mut ReaderSelection) -> ReaderStatus {
    call(|| {
        let d = unsafe { doc(document) }?;
        unsafe { out(selection, Box::into_raw(Box::new(ReaderSelection { doc: d.clone(), sel: Mutex::new(None) }))) }
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_selection_free(selection: *mut ReaderSelection) {
    if !selection.is_null() {
        // SAFETY: from reader_selection_new, freed once.
        let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(selection) })));
    }
}

/// Page `page`'s text and the caret nearest `x, y` on it.
fn caret(d: &Document, page: u32, x: f32, y: f32) -> Result<(Arc<reader_core::TextPage>, usize), Fail> {
    if !(x.is_finite() && y.is_finite()) {
        return Err(bad("the point isn't a number"));
    }
    let tp = d.text_page(page_of(d, page)?)?;
    let c = tp.caret_at(Point::new(x, y));
    Ok((tp, c))
}

fn hit_rect(r: &reader_core::Rect) -> ReaderRect {
    ReaderRect { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1 }
}

/// Run `f` on a selection's document and state.
unsafe fn with_selection(selection: *const ReaderSelection, f: impl FnOnce(&Document, &mut Option<Selection>) -> Result<(), Fail>) -> Result<(), Fail> {
    // SAFETY: a selection from reader_selection_new, not yet freed.
    let s = unsafe { selection.as_ref() }.ok_or_else(|| bad("no selection"))?;
    let mut sel = s.sel.lock().unwrap_or_else(|e| e.into_inner());
    f(&s.doc, &mut sel)
}

/// Start the selection at the point `x, y` (page space) of page `page`: with READER_SELECT_CHAR
/// an empty selection at the caret nearest it, which reader_selection_extend grows (a press and
/// drag); with WORD or LINE the word or line under it (a long press, a double or triple tap), or
/// nothing when no text is there.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_selection_start(selection: *mut ReaderSelection, page: u32, x: f32, y: f32, granularity: u32) -> ReaderStatus {
    call(|| unsafe {
        with_selection(selection, |d, s| {
            let g = match granularity {
                READER_SELECT_CHAR => Granularity::Char,
                READER_SELECT_WORD => Granularity::Word,
                READER_SELECT_LINE => Granularity::Line,
                _ => return Err(bad("no such granularity")),
            };
            let (tp, c) = caret(d, page, x, y)?;
            // As the desktop's press: a caret, or the character under the point for its word or line.
            let at = if g == Granularity::Char { Some(c) } else { tp.char_near(Point::new(x, y)) };
            *s = at.map(|i| Selection::start(&tp, i, g));
            Ok(())
        })
    })
}

/// Move the selection's moving end (where the gesture is now) to the caret nearest `x, y` of page
/// `page`, any page, snapped to words or lines as it started. No selection: nothing.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_selection_extend(selection: *mut ReaderSelection, page: u32, x: f32, y: f32) -> ReaderStatus {
    call(|| unsafe {
        with_selection(selection, |d, s| {
            if let Some(sel) = s {
                let (tp, c) = caret(d, page, x, y)?;
                sel.extend(&tp, c);
            }
            Ok(())
        })
    })
}

/// Move one end of the selection (READER_SELECTION_START or END: a handle dragged) to the caret
/// nearest `x, y` of page `page`, the other end staying; dragged past it, the ends swap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_selection_move(selection: *mut ReaderSelection, end: u32, page: u32, x: f32, y: f32) -> ReaderStatus {
    call(|| unsafe {
        with_selection(selection, |d, s| {
            let Some(sel) = s else { return Ok(()) };
            let (a, b) = sel.range();
            let fixed = match end {
                READER_SELECTION_START => b,
                READER_SELECTION_END => a,
                _ => return Err(bad("no such end")),
            };
            // Anchored at the end that stays, by characters: a handle moves caret by caret.
            let (tp, c) = caret(d, page, x, y)?;
            let mut moved = Selection { anchor_start: fixed, anchor_end: fixed, focus: fixed, granularity: Granularity::Char };
            moved.extend(&tp, c);
            *sel = moved;
            Ok(())
        })
    })
}

/// Select the whole document.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_selection_all(selection: *mut ReaderSelection) -> ReaderStatus {
    call(|| unsafe {
        with_selection(selection, |d, s| {
            // As the desktop's: to the last page's end, however long it turns out to be.
            let end = TextPos::new(d.page_count().saturating_sub(1), usize::MAX);
            *s = Some(Selection { anchor_start: TextPos::new(0, 0), anchor_end: end, focus: end, granularity: Granularity::Char });
            Ok(())
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_selection_clear(selection: *mut ReaderSelection) {
    let _ = call(|| {
        unsafe {
            with_selection(selection, |_, s| {
                *s = None;
                Ok(())
            })
        }
    });
}

/// Where the selection runs, in `range`: 1 when it covers any text, else 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_selection_range(selection: *const ReaderSelection, range: *mut ReaderSelectionRange) -> u32 {
    let mut found = ReaderSelectionRange::default();
    let mut some = 0;
    let _ = call(|| unsafe {
        with_selection(selection, |d, s| {
            let Some(sel) = s.filter(|s| !s.is_empty()) else { return Ok(()) };
            let (a, b) = sel.range();
            // A selection to a page's end (select all) says where that is.
            let end = if b.index == usize::MAX { d.text_page(b.page).map_or(u32::MAX, |t| t.chars.len() as u32) } else { b.index as u32 };
            // The base direction of the line a character is on (the pieces' are their lines').
            let rtl = |page: usize, index: usize| d.text_page(page).ok().and_then(|t| t.line_of(index).map(|l| t.lines[l].rtl as u32)).unwrap_or(0);
            found = ReaderSelectionRange {
                start_page: a.page as u32,
                start_index: a.index as u32,
                end_page: b.page as u32,
                end_index: end,
                start_rtl: rtl(a.page, a.index),
                end_rtl: rtl(b.page, (end as usize).saturating_sub(1)),
            };
            some = 1;
            Ok(())
        })
    });
    if let Some(r) = unsafe { range.as_mut() } {
        *r = found;
    }
    some
}

/// The selection's highlight on pages `first_page` to `first_page + page_count` (those in view),
/// read as search results: one hit per page with any of it, characters `start..end` there, and a
/// rectangle per line (free it with reader_search_free).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_selection_rects(selection: *const ReaderSelection, first_page: u32, page_count: u32, rects: *mut *mut ReaderSearch) -> ReaderStatus {
    call(|| unsafe {
        with_selection(selection, |d, s| {
            let (mut hits, mut out_rects) = (Vec::new(), Vec::new());
            if let Some(sel) = s {
                let (a, b) = sel.range();
                let n = d.page_count();
                let from = (first_page as usize).max(a.page);
                let to = (first_page as usize).saturating_add(page_count as usize).min(b.page + 1).min(n);
                for p in from..to {
                    // As the desktop draws it: the page's part of the range, a rectangle per line.
                    let tp = d.text_page(p)?;
                    if let Some(r) = sel.page_range(p, tp.chars.len()) {
                        let rs = tp.range_rects(r.clone());
                        hits.push(ReaderHit { page: p as u32, start: r.start as u32, end: r.end as u32, first_rect: out_rects.len() as u32, rect_count: rs.len() as u32 });
                        out_rects.extend(rs.iter().map(hit_rect));
                    }
                }
            }
            out(rects, Box::into_raw(Box::new(ReaderSearch { hits, rects: out_rects })))
        })
    })
}

/// The selected text as copying gives it (lines joined by newlines, a word split by a hyphen at a
/// line's end joined up, pages joined by a newline), in `text` (free it with reader_string_free).
/// A whole book's selection reads every page: off the main thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_selection_text(selection: *const ReaderSelection, text: *mut *mut ReaderString) -> ReaderStatus {
    call(|| unsafe {
        with_selection(selection, |d, s| {
            let t = match s {
                Some(sel) => d.selection_text(sel)?,
                None => String::new(),
            };
            out(text, Box::into_raw(Box::new(ReaderString { utf8: t.into_bytes() })))
        })
    })
}

/// Pages `first_page..first_page + page_count` (0-based) flowed for reading: their blocks in reading
/// order as JSON (`reader.flow/1`, what `darkline export --to json` writes), in `json` (free it
/// with reader_string_free). Running heads, feet and page numbers are left out, words broken at a
/// line's end joined. The document's own measures (body size, running heads, heading sizes) come
/// from a sample of its pages, taken on the first call and kept with the document, so any window of
/// pages converts on its own. Off the main thread; `cancel` may be null.
///
/// **The arguments are 0-based; every `page` in the JSON is 1-based** (one `reader.flow/1` for the
/// apps, the CLI and agents): convert where the JSON is parsed.
///
/// `{"schema": "reader.flow/1", "first_page": 1, "page_count": 3, "body_size": 10, "blocks": [...]}`
/// (`body_size`: the document's body text size in points, to draw a figure at its page's scale to
/// the text; left out when the document has no text). Each block has `kind` and `source`, where it is on the
/// pages: `[{"page", "chars": [start, end], "rects": [[x0, y0, x1, y1], ...]}]`, one entry per page
/// it covers (a paragraph continued on the next page has two), `chars` the span of its characters
/// in that page's text (reader_text_chars' indices), `rects` its lines, in points from the page's
/// top-left. By kind:
/// - `page` (`page`, `empty`, and `reflows`: false on a page that's mostly a form to fill in, best
///   read and filled as the page): before each page's first block;
/// - `title`, `heading` (`level` 1-6), `para`, `caption`: `spans`;
/// - `list`: `ordered`, `items`: `[{"depth", "number"?, "spans"}]`;
/// - `code`: `lines`;
/// - `footnote`: `n`, `mark`, `spans` (a span's `note` refers to `n`); `n` is the document's,
///   the same in every window (page p's k-th note, 0-based p, is (p + 1) * 1000 + k), so a mark's
///   note is looked up among all the loaded windows' blocks;
/// - `figure` (`alt`) and `table` (`rows`, `header_rows`, `method`: lattice, hybrid or
///   stream): `region`, `{"page", "rect"}`, to render at screen size; a stream (unruled) table
///   is best shown as its region. A table's `kept` (the source columns that hold something) and
///   `cells` (`[{"row", "rows", "at", "cols", "text"}]`: each cell where it starts, over `rows`
///   rows and `cols` kept columns from kept column `at`; the cells a merged cell covers aren't
///   cells) are its grid as a reading view sets it.
///
/// At the root, `runs` (left out when there are none): the figures a reading view sets together
/// as a gallery of tiles, `[{"figures": [[block, caption or null]], "shared", "rtl"}]`: each
/// figure's block and its own caption's (indices into `blocks`), a caption under them all, and
/// whether the tiles start at the right. reader_justify packs a run's tiles into rows.
///
/// A span is `{"text"}` with, when set, `bold`, `italic`, `code`, `sup`, `note`, and `link`:
/// `{"uri"}` or `{"page", "top"?}`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_flow(document: *const ReaderDocument, first_page: u32, page_count: u32, cancel: *const ReaderCancel, json: *mut *mut ReaderString) -> ReaderStatus {
    call(|| unsafe {
        let d = document.as_ref().ok_or_else(|| bad("no document"))?;
        let n = d.doc.page_count();
        let (first, count) = (first_page as usize, page_count as usize);
        if count == 0 || first >= n || first + count > n {
            return Err(Fail(ReaderStatus::PageOutOfRange, format!("pages {first}..{} of {n}", first + count)));
        }
        let cancel = token(cancel);
        let pages: Vec<usize> = (first..first + count).collect();
        let f = reader_export::flow(&d.doc, &pages, d.pass(&cancel)?, &cancel)?;
        let utf8 = serde_json::to_vec(&f.to_json()).map_err(|e| Fail(ReaderStatus::Internal, e.to_string()))?;
        out(json, Box::into_raw(Box::new(ReaderString { utf8 })))
    })
}

/// Rows of tiles for `count` pictures of shapes `aspects` (width over height), as reading mode packs
/// a flow's figure run: each row fills `width` (less `gap` between tiles) near `height`, all in
/// the same unit. `json` gets the rows (free it with reader_string_free),
/// `[[first, end, fills]]`: pictures `first..end`, and whether the row fills `width` (the last
/// row doesn't when that would take it past half again `height`).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_justify(aspects: *const f32, count: u32, width: f32, height: f32, gap: f32, json: *mut *mut ReaderString) -> ReaderStatus {
    call(|| unsafe {
        let aspects: &[f32] = if count == 0 { &[] } else { std::slice::from_raw_parts(aspects.as_ref().ok_or_else(|| bad("no aspects"))?, count as usize) };
        let rows: Vec<(usize, usize, bool)> = reader_export::justify(aspects, width, height, gap).into_iter().map(|(r, fills)| (r.start, r.end, fills)).collect();
        let utf8 = serde_json::to_vec(&rows).map_err(|e| Fail(ReaderStatus::Internal, e.to_string()))?;
        out(json, Box::into_raw(Box::new(ReaderString { utf8 })))
    })
}

/// A place in reading mode's text, for reader_flow_copy: in the flow of `page_count` pages from
/// `first_page` (0-based, as reader_flow was called for the window the place is in), block `block`
/// (its index in that flow's `blocks`), its piece `piece`, `offset` UTF-16 code units into the
/// piece's text. A block's pieces are the texts a reading view draws for it, in reading order:
/// - `title`, `heading`, `para`, `caption`: one, its spans' text;
/// - `footnote`: one, its spans' text (the mark drawn apart);
/// - `code`: one, its lines joined by "\n";
/// - `list`: one per item, its spans' text (the marker drawn apart), except a contents entry (spans
///   ending " … " and a page number linked to a page): two, its title and its number;
/// - `table`: one per cell that holds something, row by row, a merged cell where it starts, each
///   cell's text trimmed (whether the table is shown as text or as its region);
/// - `page` and `figure`: none.
///
/// `page_count` 0 is the document's start (as `from`) or its end (as `to`); `block`, `piece` or
/// `offset` past the end is clamped (`u32::MAX` is the end of the block, its piece, its text).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderFlowPlace {
    pub first_page: u32,
    pub page_count: u32,
    pub block: u32,
    pub piece: u32,
    pub offset: u32,
}

/// The text from `from` to `to` (see ReaderFlowPlace) as copying it gives, in `text` (free it with
/// reader_string_free), the same on every platform: a blank line between paragraphs, headings and
/// such; a list's items a line each, their marker ("- ", "1. ") put back when an item is copied from
/// its start; a footnote with its mark ("5 We used…"); a contents entry's title and number
/// tab-separated; a table's rows a line each with a tab between cells, as many as the columns
/// between them, so an empty cell or one a merged cell covers keeps its place when pasted into a
/// spreadsheet (a merged cell's text in its first row and column). Figures have no text. Part of one
/// list item alone comes without its marker.
///
/// `html`, unless null, gets the same as an HTML fragment (free it with reader_string_free), for the
/// clipboard's rich text beside the plain: headings `<h1>` to `<h6>`, paragraphs `<p>`, code
/// `<pre>`, lists `<ul>` and `<ol>`, tables `<table>` with `<th>` for their header rows and
/// `colspan` and `rowspan` for merged cells (part of a table keeps its grid, the cells not taken
/// empty), so Word, Excel or Pages paste the structure.
///
/// The windows of `from` and `to` are flowed as reader_flow flows them, the pages between six at a
/// time (their blocks whole). Everything: `from` and `to` with `page_count` 0. Off the main thread;
/// `cancel` may be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_flow_copy(document: *const ReaderDocument, from: ReaderFlowPlace, to: ReaderFlowPlace, cancel: *const ReaderCancel, text: *mut *mut ReaderString, html: *mut *mut ReaderString) -> ReaderStatus {
    call(|| unsafe {
        let d = document.as_ref().ok_or_else(|| bad("no document"))?;
        let n = d.doc.page_count();
        let cancel = token(cancel);
        let window = |p: &ReaderFlowPlace| {
            let (a, c) = (p.first_page as usize, p.page_count as usize);
            match c {
                0 => Ok(None),
                _ if a >= n || a + c > n => Err(Fail(ReaderStatus::PageOutOfRange, format!("pages {a}..{} of {n}", a + c))),
                _ => Ok(Some((a, a + c))),
            }
        };
        let (wa, wb) = (window(&from)?, window(&to)?);
        let pass = d.pass(&cancel)?;
        let flow = |(a, b): (usize, usize)| reader_export::flow(&d.doc, &(a..b).collect::<Vec<_>>(), pass, &cancel);
        let mut c = reader_export::Copy::default();
        match (wa, wb) {
            (Some(a), Some(b)) if a == b => copy_blocks(&mut c, &flow(a)?.blocks, Some(&from), Some(&to)),
            _ => {
                if let Some(a) = wa {
                    copy_blocks(&mut c, &flow(a)?.blocks, Some(&from), None);
                }
                let (start, end) = (wa.map_or(0, |a| a.1), wb.map_or(n, |b| b.0));
                if start < end {
                    reader_export::copy_pages(&d.doc, start..end, pass, &cancel, &mut c)?;
                }
                if let Some(b) = wb {
                    copy_blocks(&mut c, &flow(b)?.blocks, None, Some(&to));
                }
            }
        }
        let (t, h) = c.finish_with_html();
        if !html.is_null() {
            out(html, Box::into_raw(Box::new(ReaderString { utf8: h.into_bytes() })))?;
        }
        out(text, Box::into_raw(Box::new(ReaderString { utf8: t.into_bytes() })))
    })
}

/// `blocks` (one window's flow) into `c`, from `from` (their start when None) to `to` (their end).
fn copy_blocks(c: &mut reader_export::Copy, blocks: &[reader_export::FlowBlock], from: Option<&ReaderFlowPlace>, to: Option<&ReaderFlowPlace>) {
    // A place's piece and its offset in bytes, in block `b`.
    let at = |b: &reader_export::FlowBlock, p: &ReaderFlowPlace| {
        let piece = p.piece as usize;
        let units = p.offset as usize;
        let byte = reader_export::pieces(&b.block).get(piece).map_or(usize::MAX, |pc| {
            let mut u = 0;
            pc.text.char_indices().find(|&(_, ch)| {
                let past = u >= units;
                u += ch.len_utf16();
                past
            }).map_or(pc.text.len(), |(i, _)| i)
        });
        (piece, if p.offset == u32::MAX { usize::MAX } else { byte })
    };
    let first = from.map_or(0, |p| p.block as usize);
    let last = to.map_or(usize::MAX, |p| p.block as usize);
    for (i, b) in blocks.iter().enumerate().filter(|(i, _)| *i >= first && *i <= last) {
        let f = from.filter(|_| i == first).map(|p| at(b, p));
        let t = to.filter(|_| i == last).map(|p| at(b, p));
        c.block(&b.block, f, t);
    }
}

/// Every figure of the document in reading order, as reading mode shows them (an image viewer
/// steps through them all, by the same index on every platform), as JSON in `json` (free it with
/// reader_string_free): `{"schema": "reader.figures/1", "figures": [{"page", "rect", "alt",
/// "caption"?}]}`. `page` is 1-based and `rect` is `[x0, y0, x1, y1]` in points from the page's
/// top-left: exactly what reader_flow writes in a figure's `region`, so a tile finds its figure's
/// index by them. `alt` is its caption's start, else "Figure"; `caption` the caption under it (or
/// under the figures beside it, when they share one), left out when it has none. Flows the whole
/// document, six pages at a time, with reader_flow's measures (sampled on the first call of
/// either): off the main thread; `cancel` may be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_figures(document: *const ReaderDocument, cancel: *const ReaderCancel, json: *mut *mut ReaderString) -> ReaderStatus {
    call(|| unsafe {
        let d = document.as_ref().ok_or_else(|| bad("no document"))?;
        let cancel = token(cancel);
        let figures = reader_export::figures(&d.doc, d.pass(&cancel)?, &cancel)?;
        let utf8 = serde_json::to_vec(&reader_export::figures_json(&figures)).map_err(|e| Fail(ReaderStatus::Internal, e.to_string()))?;
        out(json, Box::into_raw(Box::new(ReaderString { utf8 })))
    })
}

/// reader_figure_image's formats: the image's own file as stored (JPEG, JPEG 2000), or a PNG of
/// its pixels (an image stored decoded).
pub const READER_IMAGE_JPEG: u32 = 1;
pub const READER_IMAGE_JP2: u32 = 2;
pub const READER_IMAGE_PNG: u32 = 3;

/// The most pixels reader_figure_image decodes (4096 x 4096): an image stored decoded that's bigger
/// comes back as none, so the app renders the region at screen scale. Decoding one and making it a
/// PNG peaked at about 12 bytes a pixel (noise; a smooth picture 3), and Android copies the file
/// once more: 200 MB at this size, 300 MB at 24 megapixels. A 300 dpi page (8.7 megapixels) and
/// every screen at twice its size fit; a JPEG or JPEG 2000 is returned as stored, whatever its size.
pub const READER_FIGURE_IMAGE_MAX_PIXELS: u64 = 16 << 20;

/// The image a figure is, when it's exactly one (to show it at its own resolution, save or share
/// it): the one image drawn over `rect` on page `page` (0-based), as a file in `bytes` (free it
/// with reader_bytes_free) and its kind in `format` (READER_IMAGE_*). `rect` is the figure's: its
/// flow `region`'s, or reader_figures' (points from the page's top-left, the page space every call
/// takes). A JPEG or JPEG 2000 comes back as stored; an image stored decoded, as a PNG. A figure
/// that's drawn, or two images, or part of a bigger one, and an image stored decoded with more
/// than READER_FIGURE_IMAGE_MAX_PIXELS: READER_STATUS_OK with `*bytes` null and `*format` 0
/// (render its region instead). Off the main thread; `cancel` may be null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_figure_image(document: *const ReaderDocument, page: u32, rect: ReaderRect, cancel: *const ReaderCancel, bytes: *mut *mut ReaderBytes, format: *mut u32) -> ReaderStatus {
    call(|| unsafe {
        let d = document.as_ref().ok_or_else(|| bad("no document"))?;
        let (b, f) = (bytes.as_mut().ok_or_else(|| bad("no out pointer"))?, format.as_mut().ok_or_else(|| bad("no out pointer"))?);
        (*b, *f) = (std::ptr::null_mut(), 0);
        let n = d.doc.page_count();
        let page = page as usize;
        if page >= n {
            return Err(reader_core::Error::page(page, n).into());
        }
        let r = [rect.x0, rect.y0, rect.x1, rect.y1];
        if !r.iter().all(|v| v.is_finite()) || rect.x1 <= rect.x0 || rect.y1 <= rect.y0 {
            return Err(bad("the rect is empty or not a number"));
        }
        let cancel = token(cancel);
        let stop = || if cancel.is_cancelled() { Err(Fail::from(reader_core::Error::cancelled())) } else { Ok(()) };
        stop()?;
        let insp = d
            .inspector
            .get_or_init(|| d.doc.engine_pdf().map(reader_ops::inspect::Inspector::from_engine))
            .as_ref()
            .ok_or_else(|| Fail(ReaderStatus::Unsupported, "the engine doesn't share the file".into()))?;
        let Some((_, px)) = insp.figure_image_within(page, r, Some(READER_FIGURE_IMAGE_MAX_PIXELS))? else { return Ok(()) };
        stop()?;
        let (data, kind) = match px {
            reader_ops::inspect::PixelData::Encoded { bytes, ext: "jp2" } => (bytes, READER_IMAGE_JP2),
            reader_ops::inspect::PixelData::Encoded { bytes, .. } => (bytes, READER_IMAGE_JPEG),
            reader_ops::inspect::PixelData::Raw { width, height, channels, data } => (png_file(width, height, channels, &data)?, READER_IMAGE_PNG),
        };
        (*b, *f) = (Box::into_raw(Box::new(ReaderBytes { data })), kind);
        Ok(())
    })
}

/// 8-bit samples (1 gray, 2 gray and alpha, 3 RGB, 4 RGBA) as a PNG file.
fn png_file(width: u32, height: u32, channels: u8, data: &[u8]) -> Result<Vec<u8>, Fail> {
    let fail = |e: png::EncodingError| Fail(ReaderStatus::Internal, format!("encoding the image as PNG: {e}"));
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, width, height);
    e.set_color(match channels {
        1 => png::ColorType::Grayscale,
        2 => png::ColorType::GrayscaleAlpha,
        3 => png::ColorType::Rgb,
        _ => png::ColorType::Rgba,
    });
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    e.write_header().and_then(|mut w| w.write_image_data(data)).map_err(fail)?;
    Ok(out)
}

/// reader_export's formats: Markdown (CommonMark with GFM tables and footnotes, figures left out),
/// plain text (a paragraph a line), Word (.docx: Word's own heading styles, lists, tables,
/// footnotes, links, figures drawn from the page), and Excel (.xlsx: a sheet per table, numbers as
/// numbers; with no tables, the paragraphs).
pub const READER_EXPORT_MARKDOWN: u32 = 0;
pub const READER_EXPORT_TEXT: u32 = 1;
pub const READER_EXPORT_DOCX: u32 = 2;
pub const READER_EXPORT_XLSX: u32 = 3;

/// What an export wrote: the pages exported, the tables found (none: an Excel file holds the
/// paragraphs, so say "No tables found"), blocks by kind, images written and characters written.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ReaderExportReport {
    pub pages: u32,
    pub tables: u32,
    pub headings: u32,
    pub paragraphs: u32,
    pub lists: u32,
    pub figures: u32,
    pub footnotes: u32,
    pub images: u32,
    pub chars: u64,
}

/// Write the whole document as `format` (READER_EXPORT_*) into `fd`, a descriptor open for writing
/// on a new, empty file (one to share; the caller closes its own), and what it wrote into `report`
/// (may be null). Word and Excel read the document as reader_flow does. Off the main thread: a
/// long document takes a second or so. READER_STATUS_UNSUPPORTED where there are no file
/// descriptors (Windows).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_export(document: *const ReaderDocument, format: u32, fd: c_int, cancel: *const ReaderCancel, report: *mut ReaderExportReport) -> ReaderStatus {
    call(|| unsafe {
        let d = document.as_ref().ok_or_else(|| bad("no document"))?;
        let format = match format {
            READER_EXPORT_MARKDOWN => reader_export::Format::Markdown,
            READER_EXPORT_TEXT => reader_export::Format::Text,
            READER_EXPORT_DOCX => reader_export::Format::Docx,
            READER_EXPORT_XLSX => reader_export::Format::Xlsx,
            _ => return Err(bad("format: READER_EXPORT_MARKDOWN, _TEXT, _DOCX or _XLSX")),
        };
        let mut f = edit::dup(fd)?;
        let pages: Vec<usize> = (0..d.doc.page_count()).collect();
        let mut out = Vec::new();
        let cancel = token(cancel);
        let r = reader_export::export(&d.doc, &pages, &reader_export::Options { format, ..Default::default() }, None, &cancel, &mut out)?;
        // Cancelled while the file was made: not written, and said so.
        if cancel.is_cancelled() {
            return Err(reader_core::Error::cancelled().into());
        }
        std::io::Write::write_all(&mut f, &out).map_err(|e| Fail(ReaderStatus::Io, format!("file descriptor {fd}: {e}")))?;
        if let Some(o) = report.as_mut() {
            let n = |v: usize| v.min(u32::MAX as usize) as u32;
            let b = &r.blocks;
            *o = ReaderExportReport { pages: n(r.pages.len()), tables: n(r.tables.len()), headings: n(b.headings), paragraphs: n(b.paragraphs), lists: n(b.lists), figures: n(b.figures), footnotes: n(b.footnotes), images: n(r.images.len()), chars: r.chars as u64 };
        }
        Ok(())
    })
}

/// A string's UTF-8 bytes (not NUL-terminated), valid until it's freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_string_utf8(string: *const ReaderString, len: *mut usize) -> *const u8 {
    get(std::ptr::null(), || unsafe { string.as_ref() }.map_or(std::ptr::null(), |s| unsafe { slice_out(&s.utf8, len) }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_string_free(string: *mut ReaderString) {
    if !string.is_null() {
        // SAFETY: from a call that made it, freed once.
        drop(unsafe { Box::from_raw(string) });
    }
}

/// The bytes, valid until they're freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_bytes_data(bytes: *const ReaderBytes, len: *mut usize) -> *const u8 {
    get(std::ptr::null(), || unsafe { bytes.as_ref() }.map_or(std::ptr::null(), |b| unsafe { slice_out(&b.data, len) }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn reader_bytes_free(bytes: *mut ReaderBytes) {
    if !bytes.is_null() {
        // SAFETY: from a call that made it, freed once.
        drop(unsafe { Box::from_raw(bytes) });
    }
}
