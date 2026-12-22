//! SyncTeX: where TeX put each line of source on the pages, read from the `.synctex(.gz)` file a
//! TeX run with `-synctex=1` writes beside the PDF. Forward search maps a source line to a page and
//! the boxes it set there; inverse search maps a point on a page back to a source file and line.
//!
//! The file travels with a PDF, so it is untrusted input. It is streamed once, line by line (a
//! gzip member inflated as it's read, its trailer's size never trusted for an allocation), into an
//! index that grows with the distinct records the file holds, not with how often it repeats them:
//! page, input and form numbers are hash keys, never offsets into a dense table; a page or form
//! defined again replaces its first definition; a box, span or placement written again in the
//! same page or form is kept once; vbox nesting is a count; every access to a line is checked.
//! A form (`<n` … `>`, placed with `fn:h,v`) is indexed once and referred to wherever it's placed,
//! so forms that place forms cost what they take to write, not what they'd take to expand: a
//! placement that would close a cycle is dropped, and inverse search inspects no more boxes and
//! placements than the file holds.
//!
//! Coordinates come out in reader-core page space: PDF points, origin top-left, `y` down.

use crate::error::{Error, ErrorKind, Result};
use crate::geom::{Point, Rect};
use flate2::bufread::GzDecoder;
use rustc_hash::{FxHashMap, FxHashSet};
use std::io::{BufRead, BufReader};
use std::path::{Component, Path, PathBuf, Prefix};

/// TeX scaled points per PDF point: 65536 sp to the TeX point, 72.27 TeX points to the inch.
const SP_PER_BP: f64 = 65536.0 * 72.27 / 72.0;
/// The longest line kept. A record is a few dozen bytes and the longest line is an `Input:` path:
/// no system's path is longer than Windows' 32,767 UTF-16 units, at most 3 bytes each in UTF-8.
/// A longer line can't be a record; it's skipped without being held.
const LONGEST_LINE: usize = 32_767 * 3 + 64;
/// A placement that leads nowhere: an undefined form, or one that would close a cycle.
const NO_FORM: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct InputFile {
    pub tag: u32,
    /// The name exactly as TeX wrote it.
    pub raw: String,
    /// The name resolved against the SyncTeX file's folder and normalised (no `.` or `..`).
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SyncTexInfo {
    pub version: u32,
    pub output: String,
    pub magnification: i32,
    pub unit: i32,
    pub x_offset: i32,
    pub y_offset: i32,
    pub page_count: usize,
    pub inputs: Vec<InputFile>,
}

impl Default for SyncTexInfo {
    fn default() -> Self {
        Self { version: 1, output: String::new(), magnification: 1000, unit: 1, x_offset: 0, y_offset: 0, page_count: 0, inputs: Vec::new() }
    }
}

/// Where a source line landed: the first page it's on, the spot to show, and its boxes there.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ForwardMatch {
    /// 0-based.
    pub page: usize,
    pub point: Point,
    pub rects: Vec<Rect>,
    /// The line matched: the one asked for, or the nearest line that has boxes (`exact` false).
    pub line: u32,
    pub exact: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct InverseMatch {
    pub file: PathBuf,
    pub raw_file: String,
    pub line: u32,
    pub column: Option<u32>,
    pub tag: u32,
}

fn pdf_stem(pdf_path: &Path) -> Option<(&Path, &str)> {
    let name = pdf_path.file_name()?.to_str()?;
    let stem = name.len().checked_sub(4).filter(|&n| name.is_char_boundary(n) && name[n..].eq_ignore_ascii_case(".pdf")).map_or(name, |n| &name[..n]);
    (!stem.is_empty()).then_some((pdf_path.parent().unwrap_or_else(|| Path::new("")), stem))
}

/// The SyncTeX file beside `pdf_path` (`.synctex.gz`, `.synctex`, or TeX's quoted spelling of a
/// name with spaces), or `pdf_path` itself when it names one. Only regular files count.
pub fn discover(pdf_path: &Path) -> Option<PathBuf> {
    let name = pdf_path.file_name()?.to_str()?;
    if name.ends_with("(busy)") {
        return None;
    }
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".synctex.gz") || lower.ends_with(".synctex") {
        return pdf_path.is_file().then(|| pdf_path.to_path_buf());
    }
    let (dir, stem) = pdf_stem(pdf_path)?;
    [format!("{stem}.synctex.gz"), format!("{stem}.synctex"), format!("\"{stem}\".synctex.gz"), format!("\"{stem}\".synctex")]
        .into_iter()
        .map(|c| if dir.as_os_str().is_empty() { PathBuf::from(c) } else { dir.join(c) })
        .find(|p| p.is_file())
}

/// Whether TeX is writing the SyncTeX file right now (it writes `<name>.synctex(busy)` first and
/// renames it when done).
pub fn is_busy(pdf_path: &Path) -> bool {
    pdf_stem(pdf_path).is_some_and(|(dir, stem)| [".synctex(busy)", ".synctex.gz(busy)"].iter().any(|s| dir.join(format!("{stem}{s}")).exists()))
}

/// Open `path` for reading only if it's a regular file. A FIFO or device left where the file
/// should be would block the open (or every read) for ever, so the open doesn't wait and anything
/// that isn't a regular file is refused before a byte is read.
fn open_regular(path: &Path) -> Result<std::fs::File> {
    let fail = |e: std::io::Error| Error::new(ErrorKind::Io, format!("can't read {}: {e}", path.display()));
    let not_regular = || Error::new(ErrorKind::Io, format!("{} isn't a regular file", path.display()));
    #[cfg(windows)]
    if !std::fs::metadata(path).map_err(fail)?.is_file() {
        return Err(not_regular());
    }
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut o, libc::O_NONBLOCK);
    let f = o.open(path).map_err(fail)?;
    if !f.metadata().map_err(fail)?.is_file() {
        return Err(not_regular());
    }
    Ok(f)
}

fn io_error(e: std::io::Error) -> Error {
    Error::new(ErrorKind::Io, format!("can't read the SyncTeX file: {e}"))
}

/// Lines of at most `LONGEST_LINE` bytes, without their `\n` or `\r\n`; a longer one comes back
/// empty, its bytes skipped as they stream past. A line inside the reader's buffer is lent
/// straight from it; only one that spans two reads is copied.
struct Lines<R> {
    r: R,
    buf: Vec<u8>,
    /// Bytes of the line last lent, consumed before the next.
    lent: usize,
}

impl<R: BufRead> Lines<R> {
    fn new(r: R) -> Self {
        Self { r, buf: Vec::new(), lent: 0 }
    }

    fn next(&mut self) -> Result<Option<&[u8]>> {
        self.r.consume(std::mem::take(&mut self.lent));
        let whole = {
            let chunk = self.r.fill_buf().map_err(io_error)?;
            if chunk.is_empty() {
                return Ok(None);
            }
            memchr::memchr(b'\n', chunk).filter(|&i| i <= LONGEST_LINE)
        };
        if let Some(i) = whole {
            self.lent = i + 1;
            // The buffer holds bytes, so this reads nothing.
            let line = self.r.fill_buf().map_err(io_error)?.get(..i).unwrap_or(&[]);
            return Ok(Some(line.strip_suffix(b"\r").unwrap_or(line)));
        }
        self.buf.clear();
        let mut long = false;
        loop {
            let chunk = self.r.fill_buf().map_err(io_error)?;
            if chunk.is_empty() {
                break;
            }
            let (take, end) = match memchr::memchr(b'\n', chunk) {
                Some(i) => (i, true),
                None => (chunk.len(), false),
            };
            if !long {
                if self.buf.len().saturating_add(take) > LONGEST_LINE {
                    long = true;
                    self.buf.clear();
                } else {
                    self.buf.extend_from_slice(&chunk[..take]);
                }
            }
            self.r.consume(take + usize::from(end));
            if end {
                break;
            }
        }
        let line = self.buf.as_slice();
        Ok(Some(line.strip_suffix(b"\r").unwrap_or(line)))
    }
}

#[derive(Clone, Copy)]
struct CoordScale {
    scale: f64,
    x_off: f64,
    y_off: f64,
}

impl CoordScale {
    fn from_info(i: &SyncTexInfo) -> Self {
        let u = if i.unit > 0 { i.unit as f64 } else { 1.0 };
        let m = if i.magnification > 0 { i.magnification as f64 } else { 1000.0 };
        Self { scale: u * (m / 1000.0) / SP_PER_BP, x_off: i.x_offset as f64, y_off: i.y_offset as f64 }
    }
    fn x(self, h: i32) -> f32 {
        ((h as f64 + self.x_off) * self.scale) as f32
    }
    fn y(self, v: i32) -> f32 {
        ((v as f64 + self.y_off) * self.scale) as f32
    }
    /// A distance: no offset.
    fn len(self, d: i32) -> f32 {
        (d as f64 * self.scale) as f32
    }
    fn rect(self, h: i32, v: i32, w: i32, ht: i32, dp: i32) -> Rect {
        let (h0, h1) = (h as f64, h as f64 + w as f64);
        let yt = ((v as f64 - ht as f64 + self.y_off) * self.scale) as f32;
        let yb = ((v as f64 + dp as f64 + self.y_off) * self.scale) as f32;
        Rect::new(((h0.min(h1) + self.x_off) * self.scale) as f32, yt.min(yb), ((h0.max(h1) + self.x_off) * self.scale) as f32, yt.max(yb))
    }
}

#[derive(Clone, Copy, Debug)]
struct CompactHBox {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    /// The largest `y1` of this box and every box before it in its sheet (sorted by `y0`).
    max_y1: f32,
    /// Its spans, in its sheet's.
    span_start: u32,
    span_len: u32,
    depth: u16,
    tag: u32,
    line: u32,
    col: i32,
    flags: u8,
}

impl CompactHBox {
    const HAS_CONTENT: u8 = 1;
    const MIXED: u8 = 2;
    fn has_content(self) -> bool {
        (self.flags & Self::HAS_CONTENT) != 0
    }
    fn area(self) -> f32 {
        (self.x1 - self.x0).max(0.0) * (self.y1 - self.y0).max(0.0)
    }
    fn has_extent(self) -> bool {
        self.x1 > self.x0 && self.y1 > self.y0
    }
    /// What makes two boxes the same box: written twice, it's kept once.
    fn key(self) -> BoxKey {
        (self.x0.to_bits(), self.y0.to_bits(), self.x1.to_bits(), self.y1.to_bits(), self.tag, self.line, self.col, self.depth)
    }
}

#[derive(Clone, Copy, Debug)]
struct LeafSpan {
    x0: f32,
    x1: f32,
    anchor_x: f32,
    anchor_y: f32,
    tag: u32,
    line: u32,
    col: i32,
    flags: u8,
}

impl LeafSpan {
    const BOUNDARY: u8 = 1;
    const SCAFFOLDING: u8 = 2;
    fn is_boundary(self) -> bool {
        (self.flags & Self::BOUNDARY) != 0
    }
    fn is_scaffolding(self) -> bool {
        (self.flags & Self::SCAFFOLDING) != 0
    }
}

/// One box a source line set: its page (0-based) once the forms are placed, and its depth in the
/// box tree (a box inside another of the same line is one deeper).
#[derive(Clone, Copy, Debug)]
struct ForwardEntry {
    tag: u32,
    line: u32,
    col: i32,
    page: u32,
    depth: u16,
    rect: Rect,
    point: Point,
    scaffolding: bool,
}

/// A form placed in a page or another form: the form's sheet once resolved (or `NO_FORM`), and
/// where, in points.
#[derive(Clone, Copy, Debug)]
struct FormRef {
    form: u32,
    dx: f32,
    dy: f32,
    depth: u16,
}

/// A page or a form: its boxes (sorted by `y0`) and their spans, the forms it places, its forward
/// entries until they're placed, and the bounds of everything it shows, placed forms included.
#[derive(Clone, Debug, Default)]
struct Sheet {
    boxes: Vec<CompactHBox>,
    spans: Vec<LeafSpan>,
    refs: Vec<FormRef>,
    forward: Vec<ForwardEntry>,
    bounds: Option<Rect>,
}

/// A parsed SyncTeX file, ready for any number of forward and inverse searches.
#[derive(Clone, Debug)]
pub struct SyncTexIndex {
    info: SyncTexInfo,
    base_dir: PathBuf,
    tag_to_input: FxHashMap<u32, usize>,
    forward: Vec<ForwardEntry>,
    /// 0-based page to its sheet.
    pages: FxHashMap<u32, u32>,
    sheets: Vec<Sheet>,
    /// What one inverse search may inspect: every box and placement in the file.
    records: usize,
}

impl SyncTexIndex {
    /// Read and index the SyncTeX file at `path` (plain or gzip). `Input:` names that are relative
    /// resolve from its folder.
    pub fn open(path: &Path) -> Result<Self> {
        let file = open_regular(path)?;
        Self::from_reader(BufReader::with_capacity(64 << 10, file), path.parent().map(Path::to_path_buf).unwrap_or_default())
    }

    pub fn from_bytes(raw: &[u8], base_dir: PathBuf) -> Result<Self> {
        Self::from_reader(raw, base_dir)
    }

    fn from_reader<R: BufRead>(mut r: R, base_dir: PathBuf) -> Result<Self> {
        if r.fill_buf().map_err(io_error)?.starts_with(&[0x1f, 0x8b]) {
            Parser::new(base_dir).run(BufReader::with_capacity(64 << 10, GzDecoder::new(r)))
        } else {
            Parser::new(base_dir).run(r)
        }
    }

    pub fn info(&self) -> SyncTexInfo {
        self.info.clone()
    }

    /// The first page `line` of `source` landed on, or the nearest line of it that has boxes.
    pub fn forward(&self, source: &Path, line: u32, column: Option<u32>) -> Option<ForwardMatch> {
        forward_from_sorted(&self.forward, &resolve_source_tags(&self.info.inputs, &self.base_dir, source), line, column)
    }

    /// The source line that set what's at (`x`, `y`) on `page` (0-based), or the nearest box's.
    pub fn inverse(&self, page: usize, x: f32, y: f32) -> Option<InverseMatch> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let &root = self.pages.get(&u32::try_from(page).ok()?)?;
        let (tag, line, col) = self.hit(root, x, y)?;
        let inp = self.info.inputs.get(*self.tag_to_input.get(&tag)?)?;
        Some(InverseMatch { file: inp.path.clone(), raw_file: inp.raw.clone(), line, column: u32::try_from(col).ok().filter(|&c| c > 0), tag })
    }

    /// Visits `root` and the forms it places, nested ones included, each placement once, and
    /// lets `want` decide which placed forms are worth entering. A file's forms can place each
    /// other in a pattern whose placements double with every level; the walk stops once it has
    /// inspected as many boxes and placements as the file holds, which no real document's forms
    /// come near at one point.
    fn walk(&self, root: u32, x: f32, y: f32, mut visit: impl FnMut(&Sheet, f32, f32, u16), want: impl Fn(Rect, f32, f32) -> bool) {
        let mut budget = self.records;
        let mut seen: FxHashSet<(u32, u32, u32)> = FxHashSet::default();
        let mut stack = vec![(root, 0.0f32, 0.0f32, 0u16)];
        while let Some((s, dx, dy, depth)) = stack.pop() {
            let Some(sheet) = self.sheets.get(s as usize) else { continue };
            let Some(left) = budget.checked_sub(sheet.boxes.len() + sheet.refs.len()) else { return };
            budget = left;
            visit(sheet, dx, dy, depth);
            for r in &sheet.refs {
                let Some(bounds) = self.sheets.get(r.form as usize).and_then(|f| f.bounds) else { continue };
                let (fx, fy) = (dx + r.dx, dy + r.dy);
                if want(bounds, x - fx, y - fy) && seen.insert((r.form, fx.to_bits(), fy.to_bits())) {
                    stack.push((r.form, fx, fy, depth.saturating_add(r.depth)));
                }
            }
        }
    }

    fn hit(&self, root: u32, x: f32, y: f32) -> Option<Found> {
        // A box under the point: one with content first, then the smallest, then the deepest.
        let mut best: Option<(bool, f32, u16, Found)> = None;
        self.walk(
            root,
            x,
            y,
            |sheet, dx, dy, base| {
                if let Some((b, c, a, d)) = enclosing(&sheet.boxes, x - dx, y - dy) {
                    let d = d.saturating_add(base);
                    if best.is_none_or(|(bc, ba, bd, _)| (c && !bc) || (c == bc && (a < ba - 0.5 || ((a - ba).abs() <= 0.5 && d > bd)))) {
                        best = Some((c, a, d, pick_span(b, &sheet.spans, x - dx)));
                    }
                }
            },
            |bounds, lx, ly| bounds.x0 <= lx && lx <= bounds.x1 && bounds.y0 <= ly && ly <= bounds.y1,
        );
        if let Some((.., found)) = best {
            return Some(found);
        }
        // None: the nearest box, one with content if there's any.
        for req_content in [true, false] {
            let near = std::cell::Cell::new(None::<(f32, f32, u16, Found)>);
            self.walk(
                root,
                x,
                y,
                |sheet, dx, dy, base| {
                    if let Some((b, d2, a, d)) = nearest(&sheet.boxes, x - dx, y - dy, req_content) {
                        let d = d.saturating_add(base);
                        if near.get().is_none_or(|(bd2, ba, bd, _)| d2 < bd2 - 1e-3 || ((d2 - bd2).abs() <= 1e-3 && (a < ba - 0.5 || ((a - ba).abs() <= 0.5 && d > bd)))) {
                            near.set(Some((d2, a, d, pick_span(b, &sheet.spans, x - dx))));
                        }
                    }
                },
                |bounds, lx, ly| near.get().is_none_or(|(bd2, ..)| distance2(bounds, lx, ly) <= bd2),
            );
            if let Some((.., found)) = near.get() {
                return Some(found);
            }
        }
        None
    }
}

/// What inverse search finds: an input tag, a line and a column (`-1`: none).
type Found = (u32, u32, i32);

fn distance2(r: Rect, px: f32, py: f32) -> f32 {
    let (dx, dy) = ((r.x0 - px).max(0.0).max(px - r.x1), (r.y0 - py).max(0.0).max(py - r.y1));
    dx * dx + dy * dy
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

fn parse_u32(b: &[u8], pos: &mut usize) -> Option<u32> {
    let mut i = *pos;
    let d0 = b.get(i)?.wrapping_sub(b'0');
    if d0 > 9 {
        return None;
    }
    let mut val = d0 as u32;
    i += 1;
    while let Some(&c) = b.get(i) {
        let d = c.wrapping_sub(b'0');
        if d > 9 {
            break;
        }
        val = val.saturating_mul(10).saturating_add(d as u32);
        i += 1;
    }
    *pos = i;
    Some(val)
}

fn parse_i32(b: &[u8], pos: &mut usize) -> Option<i32> {
    let mut i = *pos;
    let neg = match b.get(i)? {
        b'-' => {
            i += 1;
            true
        }
        b'+' => {
            i += 1;
            false
        }
        _ => false,
    };
    let mag = parse_u32(b, &mut i)? as i64;
    *pos = i;
    Some((if neg { -mag } else { mag }).clamp(i32::MIN as i64, i32::MAX as i64) as i32)
}

fn expect(b: &[u8], pos: &mut usize, ch: u8) -> Option<()> {
    (b.get(*pos) == Some(&ch)).then(|| *pos += 1)
}

/// A whole line that is `<prefix><number>`.
fn numbered(line: &[u8], prefix: u8) -> Option<u32> {
    let mut p = 1;
    (line.first() == Some(&prefix)).then_some(())?;
    parse_u32(line, &mut p).filter(|_| p == line.len())
}

fn parse_tag_line_col(b: &[u8], pos: &mut usize) -> Option<(u32, u32, i32)> {
    let tag = parse_u32(b, pos)?;
    expect(b, pos, b',')?;
    let line = parse_u32(b, pos)?;
    let col = if expect(b, pos, b',').is_some() { parse_i32(b, pos).unwrap_or(-1) } else { -1 };
    expect(b, pos, b':')?;
    Some((tag, line, col))
}

/// `h,v`, either written as `=` for "same as the last record's".
fn parse_hv(b: &[u8], pos: &mut usize, lh: &mut i32, lv: &mut i32) -> Option<(i32, i32)> {
    let coord = |p: &mut usize, prev| if expect(b, p, b'=').is_some() { Some(prev) } else { parse_i32(b, p) };
    let h = coord(pos, *lh)?;
    expect(b, pos, b',')?;
    let v = coord(pos, *lv)?;
    (*lh, *lv) = (h, v);
    Some((h, v))
}

fn parse_whd(b: &[u8], pos: &mut usize) -> Option<(i32, i32, i32)> {
    expect(b, pos, b':')?;
    let w = parse_i32(b, pos)?;
    expect(b, pos, b',')?;
    let ht = parse_i32(b, pos)?;
    expect(b, pos, b',')?;
    Some((w, ht, parse_i32(b, pos)?))
}

fn parse_input_line(line: &[u8], base_dir: &Path) -> Option<InputFile> {
    let rest = line.strip_prefix(b"Input:")?;
    let mut p = 0;
    let tag = parse_u32(rest, &mut p)?;
    expect(rest, &mut p, b':')?;
    let raw = String::from_utf8_lossy(rest.get(p..)?).into_owned();
    let path = normalize_synctex_path(&raw, base_dir);
    Some(InputFile { tag, raw, path })
}

/// An hbox being read. The vboxes (`[`) opened inside it are only counted: a `]` closes back to
/// the last one, and nothing else about them is kept.
#[derive(Clone, Copy)]
struct StackFrame {
    hbox_idx: usize,
    tag: u32,
    line: u32,
    last_span: Option<usize>,
    same_leaves: u32,
    other_leaves: u32,
    vboxes: u32,
    /// The same box opened again inside itself (only past the deepest depth a box records).
    repeats: u32,
}

type SpanKey = (usize, u32, u32, i32, u32, u32, u32, u32, u8);
/// A box's corners (as bits), tag, line, column and depth.
type BoxKey = (u32, u32, u32, u32, u32, u32, i32, u16);

/// The sheet (page or form) being read.
#[derive(Default)]
struct PageScratch {
    stack: Vec<StackFrame>,
    /// Vboxes open outside any hbox, and open anywhere.
    outer_vboxes: u32,
    open_vboxes: u64,
    hbox_depth: u16,
    temp_spans: Vec<(usize, LeafSpan)>,
    counts: Vec<usize>,
    offsets: Vec<usize>,
    raw_hboxes: Vec<CompactHBox>,
    seen_boxes: FxHashMap<BoxKey, usize>,
    seen_spans: FxHashSet<SpanKey>,
    seen_refs: FxHashSet<(u32, i32, i32, u16)>,
    refs: Vec<(u32, i32, i32, u16)>,
    /// `h,v` of the last record, for `=`.
    lh: i32,
    lv: i32,
}

impl PageScratch {
    fn clear(&mut self) {
        self.stack.clear();
        (self.outer_vboxes, self.open_vboxes, self.hbox_depth) = (0, 0, 0);
        self.temp_spans.clear();
        self.counts.clear();
        self.offsets.clear();
        self.raw_hboxes.clear();
        self.seen_boxes.clear();
        self.seen_spans.clear();
        self.seen_refs.clear();
        self.refs.clear();
        (self.lh, self.lv) = (0, 0);
    }

    /// A box, kept once however often it's written: its index.
    fn add_box(&mut self, b: CompactHBox) -> usize {
        let next = self.raw_hboxes.len();
        let idx = *self.seen_boxes.entry(b.key()).or_insert(next);
        if idx == next {
            self.raw_hboxes.push(b);
        }
        idx
    }

    fn push_hbox(&mut self, tag: u32, line: u32, col: i32, r: Rect) {
        let idx = self.add_box(CompactHBox { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1, max_y1: r.y1, span_start: 0, span_len: 0, depth: self.hbox_depth, tag, line, col, flags: 0 });
        if let Some(top) = self.stack.last_mut()
            && top.hbox_idx == idx
            && top.vboxes == 0
        {
            top.repeats = top.repeats.saturating_add(1);
            return;
        }
        self.hbox_depth = self.hbox_depth.saturating_add(1);
        self.stack.push(StackFrame { hbox_idx: idx, tag, line, last_span: None, same_leaves: 0, other_leaves: 0, vboxes: 0, repeats: 0 });
    }

    fn pop_frame(&mut self, f: StackFrame) {
        self.hbox_depth = self.hbox_depth.saturating_sub(1);
        self.open_vboxes = self.open_vboxes.saturating_sub(u64::from(f.vboxes));
        if f.other_leaves > f.same_leaves
            && let Some(hb) = self.raw_hboxes.get_mut(f.hbox_idx)
        {
            hb.flags |= CompactHBox::MIXED;
        }
    }

    fn open_vbox(&mut self) {
        match self.stack.last_mut() {
            Some(top) => top.vboxes = top.vboxes.saturating_add(1),
            None => self.outer_vboxes = self.outer_vboxes.saturating_add(1),
        }
        self.open_vboxes = self.open_vboxes.saturating_add(1);
    }

    /// `]`: back to the last vbox opened, the hboxes since closed with it.
    fn close_vbox(&mut self) {
        if self.open_vboxes == 0 {
            return;
        }
        while let Some(top) = self.stack.last_mut() {
            if top.vboxes > 0 {
                top.vboxes -= 1;
                self.open_vboxes -= 1;
                return;
            }
            if let Some(f) = self.stack.pop() {
                self.pop_frame(f);
            }
        }
        self.outer_vboxes = self.outer_vboxes.saturating_sub(1);
        self.open_vboxes = self.open_vboxes.saturating_sub(1);
    }

    /// `)`: the hbox read last closed, with what was left open inside it.
    fn close_hbox(&mut self) {
        if let Some(top) = self.stack.last_mut()
            && top.repeats > 0
            && top.vboxes == 0
        {
            top.repeats -= 1;
            return;
        }
        if let Some(f) = self.stack.pop() {
            self.pop_frame(f);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_leaf(&mut self, tag: u32, line: u32, col: i32, x0: f32, x1: f32, anchor_x: f32, anchor_y: f32, boundary: bool, own_rect: Option<Rect>) {
        let flags = u8::from(boundary) * LeafSpan::BOUNDARY;
        let span = LeafSpan { x0, x1, anchor_x, anchor_y, tag, line, col, flags };
        let key = |hidx: usize, s: &LeafSpan| (hidx, s.tag, s.line, s.col, s.x0.to_bits(), s.x1.to_bits(), s.anchor_x.to_bits(), s.anchor_y.to_bits(), s.flags);
        let Some(frame) = self.stack.last_mut() else {
            // Outside any hbox: kept only when it has a box of its own.
            if let Some(r) = own_rect.filter(|r| r.width() > 0.0 && r.height() > 0.0) {
                let idx = self.add_box(CompactHBox { x0: r.x0, y0: r.y0, x1: r.x1, y1: r.y1, max_y1: r.y1, span_start: 0, span_len: 0, depth: 0, tag, line, col, flags: CompactHBox::HAS_CONTENT });
                let span = LeafSpan { x0: r.x0, x1: r.x1, ..span };
                if self.seen_spans.insert(key(idx, &span)) {
                    self.temp_spans.push((idx, span));
                }
            }
            return;
        };
        let hidx = frame.hbox_idx;
        if tag != frame.tag || line != frame.line {
            frame.other_leaves = frame.other_leaves.saturating_add(1);
        } else {
            frame.same_leaves = frame.same_leaves.saturating_add(1);
        }
        // Consecutive leaves of one line and column in one box make one span.
        if let Some((_, prev)) = frame.last_span.and_then(|last| self.temp_spans.get_mut(last))
            && prev.tag == tag
            && prev.line == line
            && prev.col == col
            && prev.is_boundary() == boundary
        {
            (prev.x0, prev.x1) = (prev.x0.min(x0), prev.x1.max(x1));
            return;
        }
        if !self.seen_spans.insert(key(hidx, &span)) {
            frame.last_span = None;
            return;
        }
        frame.last_span = Some(self.temp_spans.len());
        self.temp_spans.push((hidx, span));
    }

    /// One record of the sheet being read; a form it places goes to `refs`, unexpanded.
    fn record(&mut self, line: &[u8], scale: CoordScale) {
        let Some(&b0) = line.first() else { return };
        let mut p = 1;
        match b0 {
            b'[' => {
                if parse_tag_line_col(line, &mut p).is_some() {
                    let _ = parse_hv(line, &mut p, &mut self.lh, &mut self.lv);
                }
                self.open_vbox();
            }
            b']' => self.close_vbox(),
            b')' => self.close_hbox(),
            b'(' | b'x' | b'g' | b'$' | b'k' | b'h' | b'v' | b'r' => {
                let Some((tag, ln, col)) = parse_tag_line_col(line, &mut p) else { return };
                let Some((h, v)) = parse_hv(line, &mut p, &mut self.lh, &mut self.lv) else { return };
                match b0 {
                    b'(' => {
                        if let Some((w, ht, dp)) = parse_whd(line, &mut p) {
                            self.push_hbox(tag, ln, col, scale.rect(h, v, w, ht, dp));
                        }
                    }
                    b'x' | b'g' | b'$' => {
                        let (x, y) = (scale.x(h), scale.y(v));
                        self.push_leaf(tag, ln, col, x, x, x, y, b0 != b'$', None);
                    }
                    b'k' => {
                        let w = if expect(line, &mut p, b':').is_some() { parse_i32(line, &mut p).unwrap_or(0) } else { 0 };
                        let (xa, xb) = (scale.x(h.saturating_sub(w)), scale.x(h));
                        self.push_leaf(tag, ln, col, xa.min(xb), xa.max(xb), xa, scale.y(v), true, None);
                    }
                    _ => {
                        let (w, ht, dp) = parse_whd(line, &mut p).unwrap_or((0, 0, 0));
                        let r = scale.rect(h, v, w, ht, dp);
                        self.push_leaf(tag, ln, col, r.x0, r.x1, r.x0, scale.y(v), b0 == b'h' && ht == 0 && dp == 0, Some(r));
                    }
                }
            }
            b'f' => {
                if let Some(form) = parse_u32(line, &mut p)
                    && expect(line, &mut p, b':').is_some()
                    && let Some((h, v)) = parse_hv(line, &mut p, &mut self.lh, &mut self.lv)
                    && self.seen_refs.insert((form, h, v, self.hbox_depth))
                {
                    self.refs.push((form, h, v, self.hbox_depth));
                }
            }
            _ => {}
        }
    }

    /// The sheet as the index keeps it: boxes sorted by `y0`, each box's spans together, its forward
    /// entries (marked with sheet `sheet` until placed). Its placements stay in `self.refs`.
    fn finish(&mut self, sheet: u32) -> Result<Sheet> {
        let too_big = || Error::new(ErrorKind::Limit, "SyncTeX page has more spans than an index can address");
        while let Some(f) = self.stack.pop() {
            self.pop_frame(f);
        }
        let mut out = Sheet::default();
        let n = self.raw_hboxes.len();
        if n == 0 {
            return Ok(out);
        }
        self.counts.clear();
        self.counts.resize(n, 0);
        for (hidx, sp) in &mut self.temp_spans {
            let Some(hb) = self.raw_hboxes.get_mut(*hidx) else { continue };
            if (hb.flags & CompactHBox::MIXED) != 0 && sp.is_boundary() && sp.tag == hb.tag && sp.line == hb.line {
                sp.flags |= LeafSpan::SCAFFOLDING;
            } else {
                hb.flags |= CompactHBox::HAS_CONTENT;
            }
            if let Some(c) = self.counts.get_mut(*hidx) {
                *c += 1;
            }
        }
        let mut total = 0usize;
        self.offsets.clear();
        for (hb, &c) in self.raw_hboxes.iter_mut().zip(&self.counts) {
            self.offsets.push(total);
            hb.span_start = u32::try_from(total).map_err(|_| too_big())?;
            hb.span_len = u32::try_from(c).map_err(|_| too_big())?;
            total += c;
        }
        out.spans = vec![LeafSpan { x0: 0.0, x1: 0.0, anchor_x: 0.0, anchor_y: 0.0, tag: 0, line: 0, col: -1, flags: 0 }; total];
        for &(hidx, sp) in &self.temp_spans {
            if let Some(slot) = self.offsets.get_mut(hidx) {
                if let Some(dst) = out.spans.get_mut(*slot) {
                    *dst = sp;
                }
                *slot += 1;
            }
        }
        for hb in &self.raw_hboxes {
            let rect = Rect::new(hb.x0, hb.y0, hb.x1, hb.y1);
            let s0 = hb.span_start as usize;
            let entry = |tag, line, col, point, scaffolding| ForwardEntry { tag, line, col, page: sheet, depth: hb.depth, rect, point, scaffolding };
            match out.spans.get(s0..s0 + hb.span_len as usize) {
                Some(slice) if !slice.is_empty() => {
                    for sp in slice {
                        out.forward.push(entry(sp.tag, sp.line, sp.col, Point::new(sp.anchor_x, sp.anchor_y), sp.is_scaffolding()));
                    }
                }
                _ => {
                    if hb.x1 > hb.x0 || hb.y1 > hb.y0 {
                        out.forward.push(entry(hb.tag, hb.line, hb.col, Point::new(hb.x0, hb.y1), !hb.has_extent()));
                    }
                }
            }
        }
        self.raw_hboxes.sort_unstable_by(|a, b| a.y0.total_cmp(&b.y0).then_with(|| a.x0.total_cmp(&b.x0)));
        let mut max_y1 = f32::NEG_INFINITY;
        for hb in &mut self.raw_hboxes {
            max_y1 = max_y1.max(hb.y1);
            hb.max_y1 = max_y1;
        }
        // Kept for the index's life: no room to grow.
        out.boxes = self.raw_hboxes.as_slice().into();
        out.forward.shrink_to_fit();
        Ok(out)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Page(u32),
    Form(u32),
}

struct Parser {
    info: SyncTexInfo,
    base_dir: PathBuf,
    tag_to_input: FxHashMap<u32, usize>,
    scale: CoordScale,
    /// Each page and form once: defined again, it replaces its first definition.
    sheets: Vec<Sheet>,
    kinds: Vec<Kind>,
    by_kind: FxHashMap<Kind, u32>,
    /// Placements as read, per sheet: form number, `h`, `v` (scaled points), box depth.
    raw_refs: Vec<Vec<(u32, i32, i32, u16)>>,
    open: Option<Kind>,
    scratch: PageScratch,
}

impl std::hash::Hash for Kind {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        match *self {
            Kind::Page(n) => (0u8, n).hash(h),
            Kind::Form(n) => (1u8, n).hash(h),
        }
    }
}
impl Eq for Kind {}

impl Parser {
    fn new(base_dir: PathBuf) -> Self {
        let info = SyncTexInfo::default();
        Self {
            scale: CoordScale::from_info(&info),
            info,
            base_dir,
            tag_to_input: FxHashMap::default(),
            sheets: Vec::new(),
            kinds: Vec::new(),
            by_kind: FxHashMap::default(),
            raw_refs: Vec::new(),
            open: None,
            scratch: PageScratch::default(),
        }
    }

    /// An `Input:` line; a tag given again names its new file.
    fn input(&mut self, line: &[u8]) {
        if let Some(inp) = parse_input_line(line, &self.base_dir) {
            match self.tag_to_input.get(&inp.tag).and_then(|&i| self.info.inputs.get_mut(i)) {
                Some(slot) => *slot = inp,
                None => {
                    self.tag_to_input.insert(inp.tag, self.info.inputs.len());
                    self.info.inputs.push(inp);
                }
            }
        }
    }

    fn begin(&mut self, kind: Kind) -> Result<()> {
        self.end()?;
        self.scratch.clear();
        self.open = Some(kind);
        Ok(())
    }

    fn end(&mut self) -> Result<()> {
        let Some(kind) = self.open.take() else { return Ok(()) };
        let id = match self.by_kind.get(&kind) {
            Some(&id) => id,
            None => u32::try_from(self.sheets.len()).ok().filter(|&id| id != NO_FORM).ok_or_else(|| Error::new(ErrorKind::Limit, "SyncTeX file has more pages and forms than an index can address"))?,
        };
        let sheet = self.scratch.finish(id)?;
        let refs = std::mem::take(&mut self.scratch.refs);
        if let Some(slot) = self.sheets.get_mut(id as usize) {
            *slot = sheet;
            self.raw_refs[id as usize] = refs;
        } else {
            self.sheets.push(sheet);
            self.raw_refs.push(refs);
            self.kinds.push(kind);
            self.by_kind.insert(kind, id);
        }
        Ok(())
    }

    fn run<R: BufRead>(mut self, r: R) -> Result<SyncTexIndex> {
        let mut lines = Lines::new(r);
        let mut saw_version = false;
        // The preamble, up to `Content:`.
        while let Some(line) = lines.next()? {
            if let Some(r) = line.strip_prefix(b"SyncTeX Version:") {
                self.info.version = parse_u32(r, &mut 0).unwrap_or(1);
                saw_version = true;
            } else if let Some(r) = line.strip_prefix(b"Output:") {
                self.info.output = String::from_utf8_lossy(r).into_owned();
            } else if let Some(r) = line.strip_prefix(b"Magnification:") {
                self.info.magnification = parse_i32(r, &mut 0).unwrap_or(self.info.magnification);
            } else if let Some(r) = line.strip_prefix(b"Unit:") {
                self.info.unit = parse_i32(r, &mut 0).unwrap_or(self.info.unit);
            } else if let Some(r) = line.strip_prefix(b"X Offset:") {
                self.info.x_offset = parse_i32(r, &mut 0).unwrap_or(self.info.x_offset);
            } else if let Some(r) = line.strip_prefix(b"Y Offset:") {
                self.info.y_offset = parse_i32(r, &mut 0).unwrap_or(self.info.y_offset);
            } else if line.starts_with(b"Input:") {
                self.input(line);
            } else if line == b"Content:" || line == b"Postamble:" {
                break;
            }
        }
        if !saw_version {
            return Err(Error::new(ErrorKind::InvalidPdf, "not a SyncTeX file (no SyncTeX Version line)"));
        }
        self.scale = CoordScale::from_info(&self.info);
        // The content: pages (`{n` … `}n`) and forms (`<n` … `>`), with inputs between them.
        while let Some(line) = lines.next()? {
            match line.first() {
                Some(b'{') => {
                    if let Some(n) = numbered(line, b'{').filter(|&n| n >= 1) {
                        self.begin(Kind::Page(n - 1))?;
                    }
                }
                Some(b'}') => {
                    if numbered(line, b'}').is_some() && matches!(self.open, Some(Kind::Page(_))) {
                        self.end()?;
                    }
                }
                Some(b'<') => {
                    if let Some(n) = numbered(line, b'<') {
                        self.begin(Kind::Form(n))?;
                    }
                }
                Some(b'>') if line.len() == 1 => {
                    if matches!(self.open, Some(Kind::Form(_))) {
                        self.end()?;
                    }
                }
                Some(b'I') if line.starts_with(b"Input:") => self.input(line),
                _ if line == b"Postamble:" => break,
                _ => {
                    if self.open.is_some() {
                        self.scratch.record(line, self.scale);
                    }
                }
            }
        }
        self.end()?;
        Ok(self.index())
    }

    /// Resolve placements to sheets, drop the ones that close a cycle, bound every sheet, and put
    /// each form's forward entries on the first page that shows it.
    fn index(self) -> SyncTexIndex {
        let Parser { mut info, base_dir, tag_to_input, scale, kinds, by_kind, mut sheets, raw_refs, .. } = self;
        let n = sheets.len();
        for (sheet, refs) in sheets.iter_mut().zip(raw_refs) {
            sheet.refs = refs.into_iter().map(|(form, h, v, depth)| FormRef { form: by_kind.get(&Kind::Form(form)).copied().unwrap_or(NO_FORM), dx: scale.len(h), dy: scale.len(v), depth }).collect();
            sheet.refs.shrink_to_fit();
        }

        // Depth-first over every sheet: a placement of a form still being walked closes a cycle
        // and is dropped; a sheet's bounds are taken once all it places are bounded.
        const NEW: u8 = 0;
        const ACTIVE: u8 = 1;
        const DONE: u8 = 2;
        let mut state = vec![NEW; n];
        let mut stack: Vec<(usize, usize)> = Vec::new();
        for root in 0..n {
            if state[root] != NEW {
                continue;
            }
            state[root] = ACTIVE;
            stack.push((root, 0));
            while let Some(&mut (s, ref mut next)) = stack.last_mut() {
                if let Some(r) = sheets[s].refs.get(*next).copied() {
                    *next += 1;
                    match state.get(r.form as usize) {
                        Some(&ACTIVE) => sheets[s].refs[*next - 1].form = NO_FORM,
                        Some(&NEW) => {
                            state[r.form as usize] = ACTIVE;
                            stack.push((r.form as usize, 0));
                        }
                        _ => {}
                    }
                    continue;
                }
                stack.pop();
                let own = sheets[s].boxes.iter().map(|b| Rect::new(b.x0, b.y0, b.x1, b.y1));
                let placed = sheets[s].refs.iter().filter_map(|r| {
                    let b = sheets.get(r.form as usize)?.bounds?;
                    Some(Rect::new(b.x0 + r.dx, b.y0 + r.dy, b.x1 + r.dx, b.y1 + r.dy))
                });
                let bounds = own.chain(placed).reduce(|a, b| a.union(&b));
                sheets[s].bounds = bounds;
                state[s] = DONE;
            }
        }

        // Where each form first shows: pages in order, then what each places, each form once.
        let mut placed: Vec<Option<(u32, f32, f32)>> = vec![None; n];
        let mut order: Vec<(u32, u32)> = kinds.iter().enumerate().filter_map(|(i, k)| if let Kind::Page(p) = *k { Some((p, i as u32)) } else { None }).collect();
        order.sort_unstable();
        let mut walk: Vec<(u32, f32, f32)> = Vec::new();
        for &(page, root) in &order {
            walk.push((root, 0.0, 0.0));
            while let Some((s, dx, dy)) = walk.pop() {
                let Some(sh) = sheets.get(s as usize) else { continue };
                for r in &sh.refs {
                    if let Some(slot @ None) = placed.get_mut(r.form as usize) {
                        *slot = Some((page, dx + r.dx, dy + r.dy));
                        walk.push((r.form, dx + r.dx, dy + r.dy));
                    }
                }
            }
        }
        let mut forward = Vec::with_capacity(sheets.iter().map(|s| s.forward.len()).sum());
        for (i, (sheet, kind)) in sheets.iter_mut().zip(&kinds).enumerate() {
            let entries = std::mem::take(&mut sheet.forward);
            match *kind {
                Kind::Page(p) => forward.extend(entries.into_iter().map(|e| ForwardEntry { page: p, ..e })),
                Kind::Form(_) => {
                    if let Some((page, dx, dy)) = placed.get(i).copied().flatten() {
                        forward.extend(entries.into_iter().map(|e| ForwardEntry {
                            page,
                            rect: Rect::new(e.rect.x0 + dx, e.rect.y0 + dy, e.rect.x1 + dx, e.rect.y1 + dy),
                            point: Point::new(e.point.x + dx, e.point.y + dy),
                            ..e
                        }));
                    }
                }
            }
        }
        sort_and_dedup_forward(&mut forward);
        let pages: FxHashMap<u32, u32> = order.into_iter().collect();
        info.page_count = pages.len();
        let records = sheets.iter().map(|s| s.boxes.len() + s.refs.len()).sum();
        SyncTexIndex { info, base_dir, tag_to_input, forward, pages, sheets, records }
    }
}

fn sort_and_dedup_forward(entries: &mut Vec<ForwardEntry>) {
    entries.sort_unstable_by(|a, b| {
        (a.tag, a.line, a.scaffolding, a.page)
            .cmp(&(b.tag, b.line, b.scaffolding, b.page))
            .then_with(|| a.rect.y0.total_cmp(&b.rect.y0))
            .then_with(|| a.rect.x0.total_cmp(&b.rect.x0))
    });
    entries.dedup_by(|a, b| {
        (a.tag, a.line, a.scaffolding, a.col, a.page) == (b.tag, b.line, b.scaffolding, b.col, b.page)
            && (a.rect.x0 - b.rect.x0).abs() < 0.01
            && (a.rect.y0 - b.rect.y0).abs() < 0.01
            && (a.rect.x1 - b.rect.x1).abs() < 0.01
            && (a.rect.y1 - b.rect.y1).abs() < 0.01
    });
}

// ---------------------------------------------------------------------------
// Queries
// ---------------------------------------------------------------------------

fn collect_line(entries: &[ForwardEntry], tags: &[u32], line: u32, skip_scaffolding: bool, out: &mut Vec<ForwardEntry>) {
    for &tag in tags {
        let from = entries.partition_point(|e| (e.tag, e.line) < (tag, line));
        for e in entries.get(from..).unwrap_or(&[]) {
            if e.tag != tag || e.line != line {
                break;
            }
            if !skip_scaffolding || !e.scaffolding {
                out.push(*e);
            }
        }
    }
}

fn forward_from_sorted(entries: &[ForwardEntry], tags: &[u32], line: u32, column: Option<u32>) -> Option<ForwardMatch> {
    if entries.is_empty() || tags.is_empty() {
        return None;
    }
    let mut hits = Vec::new();
    collect_line(entries, tags, line, true, &mut hits);
    if !hits.is_empty() {
        return group_forward_hits(&mut hits, line, true, column);
    }
    // No box of that line: the nearest line that has one, after it on a tie.
    let mut best: Option<(u32, u32, bool)> = None;
    for &tag in tags {
        let slice = entries.get(entries.partition_point(|e| e.tag < tag)..entries.partition_point(|e| e.tag <= tag)).unwrap_or(&[]);
        let pos = slice.partition_point(|e| e.line < line);
        if let Some(e) = slice.get(pos..).unwrap_or(&[]).iter().find(|e| !e.scaffolding) {
            let d = e.line.saturating_sub(line);
            if best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, e.line, true));
            }
        }
        if let Some(e) = slice.get(..pos).unwrap_or(&[]).iter().rev().find(|e| !e.scaffolding) {
            let d = line.saturating_sub(e.line);
            if best.is_none_or(|(bd, _, bf)| d < bd || (d == bd && !bf)) {
                best = Some((d, e.line, false));
            }
        }
    }
    if let Some((_, target, _)) = best {
        collect_line(entries, tags, target, true, &mut hits);
        if !hits.is_empty() {
            return group_forward_hits(&mut hits, target, false, column);
        }
    }
    collect_line(entries, tags, line, false, &mut hits);
    group_forward_hits(&mut hits, line, true, column)
}

fn group_forward_hits(hits: &mut Vec<ForwardEntry>, line: u32, exact: bool, column: Option<u32>) -> Option<ForwardMatch> {
    if let Some(want) = column.and_then(|c| i32::try_from(c).ok()).filter(|&c| c > 0)
        && let Some(min_d) = hits.iter().filter(|h| h.col > 0).map(|h| h.col.abs_diff(want)).min()
    {
        hits.retain(|h| h.col > 0 && h.col.abs_diff(want) == min_d);
    }
    // The first page the line is on; there, its outermost boxes: one inside another of the same
    // line (math in a line of text) is deeper in TeX's box tree and adds nothing to show.
    let page = hits.iter().map(|h| h.page).min()?;
    hits.retain(|h| h.page == page);
    // A box with no area (a rule, a strut) only where the line has nothing else.
    if hits.iter().any(|h| h.rect.area() > 0.0) {
        hits.retain(|h| h.rect.area() > 0.0);
    }
    let depth = hits.iter().map(|h| h.depth).min()?;
    hits.retain(|h| h.depth == depth);
    hits.sort_unstable_by(|a, b| a.rect.y0.total_cmp(&b.rect.y0).then_with(|| a.rect.x0.total_cmp(&b.rect.x0)));
    let point = hits.first()?.point;
    let near = |a: &Rect, b: &Rect| (a.x0 - b.x0).abs() < 0.25 && (a.y0 - b.y0).abs() < 0.25 && (a.x1 - b.x1).abs() < 0.25 && (a.y1 - b.y1).abs() < 0.25;
    let mut rects = Vec::<Rect>::with_capacity(hits.len());
    for h in hits.iter() {
        if !rects.last().is_some_and(|o| near(o, &h.rect)) {
            rects.push(h.rect);
        }
    }
    Some(ForwardMatch { page: page as usize, point, rects, line, exact })
}

/// The box under (`px`, `py`) among `hboxes` (sorted by `y0`): content first, then the smallest,
/// then the deepest. With its content flag, area and depth.
fn enclosing(hboxes: &[CompactHBox], px: f32, py: f32) -> Option<(CompactHBox, bool, f32, u16)> {
    let hi = hboxes.partition_point(|b| b.y0 <= py);
    let mut best: Option<(CompactHBox, bool, f32, u16)> = None;
    for b in hboxes.get(..hi).unwrap_or(&[]).iter().rev() {
        if b.max_y1 < py {
            break;
        }
        if py <= b.y1 && b.x0 <= px && px <= b.x1 && b.has_extent() {
            let (c, a) = (b.has_content(), b.area());
            if best.is_none_or(|(_, bc, ba, bd)| (c && !bc) || (c == bc && (a < ba - 0.5 || ((a - ba).abs() <= 0.5 && b.depth > bd)))) {
                best = Some((*b, c, a, b.depth));
            }
        }
    }
    best
}

/// The box nearest (`px`, `py`) among `hboxes` (sorted by `y0`), one with content when
/// `req_content`: with its squared distance, area and depth.
fn nearest(hboxes: &[CompactHBox], px: f32, py: f32, req_content: bool) -> Option<(CompactHBox, f32, f32, u16)> {
    let hi = hboxes.partition_point(|b| b.y0 <= py);
    let mut best: Option<(CompactHBox, f32, f32, u16)> = None;
    let consider = |b: &CompactHBox, best: &mut Option<(CompactHBox, f32, f32, u16)>| {
        if (req_content && (!b.has_content() || !b.has_extent())) || (!b.has_extent() && b.span_len == 0) {
            return;
        }
        let (d2, a) = (distance2(Rect::new(b.x0, b.y0, b.x1, b.y1), px, py), b.area());
        if best.is_none_or(|(_, bd2, ba, bd)| d2 < bd2 - 1e-3 || ((d2 - bd2).abs() <= 1e-3 && (a < ba - 0.5 || ((a - ba).abs() <= 0.5 && b.depth > bd)))) {
            *best = Some((*b, d2, a, b.depth));
        }
    };
    for b in hboxes.get(hi..).unwrap_or(&[]) {
        if best.is_some_and(|(_, bd2, _, _)| (b.y0 - py).powi(2) > bd2) {
            break;
        }
        consider(b, &mut best);
    }
    for b in hboxes.get(..hi).unwrap_or(&[]).iter().rev() {
        if best.is_some_and(|(_, bd2, _, _)| (py - b.max_y1).max(0.0).powi(2) > bd2) {
            break;
        }
        consider(b, &mut best);
    }
    best
}

/// The span of `hb` nearest `px`, content before scaffolding; the box's own line when it has none.
fn pick_span(hb: CompactHBox, spans: &[LeafSpan], px: f32) -> Found {
    let s0 = hb.span_start as usize;
    let slice = spans.get(s0..s0.saturating_add(hb.span_len as usize)).unwrap_or(&[]);
    let gap = |s: &LeafSpan| (s.x0 - px).max(0.0).max(px - s.x1);
    for req_content in [true, false] {
        if let Some(sp) = slice.iter().filter(|s| !req_content || !s.is_scaffolding()).min_by(|a, b| gap(a).total_cmp(&gap(b))) {
            return (sp.tag, sp.line, sp.col);
        }
    }
    (hb.tag, hb.line, hb.col)
}

// ---------------------------------------------------------------------------
// Source names
// ---------------------------------------------------------------------------

/// An `Input:` name as a path: relative ones from `base_dir`, `.` and `..` folded lexically.
pub fn normalize_synctex_path(raw: &str, base_dir: &Path) -> PathBuf {
    let p = Path::new(raw.strip_prefix(r"\\?\").unwrap_or(raw));
    lexical_normalize(&if p.is_absolute() || base_dir.as_os_str().is_empty() { p.to_path_buf() } else { base_dir.join(p) })
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
                out.pop();
            }
            Component::ParentDir if out.is_absolute() => {}
            other => out.push(other),
        }
    }
    if out.as_os_str().is_empty() { PathBuf::from(".") } else { out }
}

/// A path on this computer's own disks: not another computer's share or a device (`\\host\…`,
/// `\\.\…`), which only touching would reach over the network.
fn on_local_disk(p: &Path) -> bool {
    !matches!(p.components().next(), Some(Component::Prefix(pre)) if !matches!(pre.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}

fn fold_case(s: &str) -> String {
    if cfg!(any(target_os = "macos", windows)) { s.to_ascii_lowercase() } else { s.to_string() }
}

fn path_key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    fold_case(s.strip_prefix("//?/").unwrap_or(&s))
}

/// The input tags `source` names, each once: the same path (from the SyncTeX file's folder or the
/// working folder when relative), the same file through links, then the longest matching tail of
/// folders (a project moved or built elsewhere), preferring the project's files over TeX's own.
fn resolve_source_tags(inputs: &[InputFile], base_dir: &Path, source: &Path) -> Vec<u32> {
    let mut tags = source_tags(inputs, base_dir, source);
    tags.sort_unstable();
    tags.dedup();
    tags
}

fn source_tags(inputs: &[InputFile], base_dir: &Path, source: &Path) -> Vec<u32> {
    if inputs.is_empty() {
        return Vec::new();
    }
    let mut queries = vec![source.to_path_buf()];
    if source.extension().is_none() {
        let mut s = source.as_os_str().to_os_string();
        s.push(".tex");
        queries.push(PathBuf::from(s));
    }
    let cwd = std::env::current_dir().ok();
    for q in &queries {
        let mut keys = Vec::new();
        if q.is_absolute() {
            keys.push(path_key(&lexical_normalize(q)));
        } else {
            if !base_dir.as_os_str().is_empty() {
                keys.push(path_key(&lexical_normalize(&base_dir.join(q))));
            }
            if let Some(c) = &cwd {
                keys.push(path_key(&lexical_normalize(&c.join(q))));
            }
            keys.push(path_key(&lexical_normalize(q)));
        }
        let hits: Vec<u32> = inputs.iter().filter(|i| keys.contains(&path_key(&i.path))).map(|i| i.tag).collect();
        if !hits.is_empty() {
            return hits;
        }
    }
    // Through links: only names on this computer's own disks are looked up.
    for q in queries.iter().filter(|q| on_local_disk(q)) {
        let canon = std::fs::canonicalize(q).ok().or_else(|| (!q.is_absolute() && !base_dir.as_os_str().is_empty()).then(|| std::fs::canonicalize(base_dir.join(q)).ok()).flatten());
        if let Some(qk) = canon.map(|c| path_key(&c)) {
            let hits: Vec<u32> = inputs.iter().filter(|i| on_local_disk(&i.path) && std::fs::canonicalize(&i.path).ok().is_some_and(|ic| path_key(&ic) == qk)).map(|i| i.tag).collect();
            if !hits.is_empty() {
                return hits;
            }
        }
    }
    let parts = |p: &Path| -> Vec<String> {
        lexical_normalize(p)
            .components()
            .filter_map(|c| match c {
                Component::Normal(o) => Some(fold_case(&o.to_string_lossy())),
                _ => None,
            })
            .collect()
    };
    for q in &queries {
        let qp = parts(q);
        if qp.is_empty() {
            continue;
        }
        let (mut best_len, mut best) = (0usize, Vec::<(u32, bool)>::new());
        for inp in inputs {
            let m = qp.iter().rev().zip(parts(&inp.path).iter().rev()).take_while(|(a, b)| a == b).count();
            if m == 0 {
                continue;
            }
            if m > best_len {
                best_len = m;
                best.clear();
            }
            if m == best_len {
                best.push((inp.tag, inp.raw.contains("texmf")));
            }
        }
        if !best.is_empty() {
            let proj: Vec<u32> = best.iter().filter(|(_, tx)| !tx).map(|(t, _)| *t).collect();
            return if !proj.is_empty() { proj } else { best.into_iter().map(|(t, _)| t).collect() };
        }
    }
    Vec::new()
}