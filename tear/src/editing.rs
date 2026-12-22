//! The editing session (reader-ops' EditDoc): page edits, highlights, text boxes (some set to fit
//! the box they're given, their words smaller as needed), stamps and a stamp repeated on every
//! other page in one edit, undo and redo, saved copies read back, and a crash restored from the
//! recovery journal. The test keeps what a person expects the document to be (page by page: which
//! page, its rotation, its highlights, text boxes and the font each is set in, and stamps) and
//! checks the real document against it after every step, and every box set to fit against what
//! saving writes, in its own font. Text boxes are set in Helvetica, Times or Courier, and a box's
//! font changed again later.
//!
//! --plant-bug: Undo undoes two steps. By --bug-name, `text-box-font-dropped`: changing a box's
//! font sets it in the default font instead.

use reader_ops::edit::annots::{self, Markup, Shape};
use reader_ops::edit::stamps::{self, Design, Fill, Standard};
use reader_ops::edit::journal::{Fit, Journal};
use reader_ops::edit::{self, EditDoc, FontSpec, Op, Pick, SaveMode, SaveOptions, StandardFont};
use reader_ops::Bytes;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use tear_host::{expect_eq, Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World};
use crate::common;

/// Planted in this host, not in the core: Undo undoes two steps. Proves the checks can fail.
const BUG: &str = "double-undo";
/// Planted in this host: a box's new font is dropped (set in the default one).
const BUG_FONT: &str = "text-box-font-dropped";
/// The fonts a text box is set in here: Helvetica (the default, none named), Times, Courier.
const FONTS: [Option<StandardFont>; 3] = [None, Some(StandardFont::TimesRoman), Some(StandardFont::Courier)];
/// The fixture's pages, told apart by their widths.
const WIDTHS: [u32; 3] = [200, 300, 400];
const MAX_PAGES: usize = 6;
const HOST: &str = "session";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct PageM {
    pub w: u32,
    pub rot: i32,
    pub marks: usize,
    #[serde(default)]
    pub boxes: usize,
    #[serde(default)]
    pub stamps: usize,
    /// Each text box's font (`FONTS`), in the page's order.
    #[serde(default)]
    pub fonts: Vec<u8>,
}

/// A state undo comes back to: the pages and whether saving could still append an update.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Snap {
    pub pages: Vec<PageM>,
    /// A step removed data or changed the page list: the file can only be rewritten.
    pub rewrite: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    Rotate { page: usize, deg: i32 },
    Delete { page: usize },
    Move { from: usize, to: usize },
    Duplicate { page: usize },
    Highlight { page: usize },
    Unmark { page: usize },
    /// A text box: one that grows with its words, or one set to fit a small box (its words
    /// smaller to fit).
    TextBox { page: usize, fit: bool, font: u8 },
    /// The page's first text box set in another font.
    Refont { page: usize, font: u8 },
    Stamp { page: usize },
    /// The page's latest stamp put on every other page, as one edit.
    Repeat { page: usize },
    Undo,
    Redo,
    SaveCopy { incremental: bool },
    Crash,
}

#[derive(Default, Serialize)]
pub struct State {
    pub pages: Vec<PageM>,
    /// Whether the document as it stands can no longer be saved by appending an update.
    pub rewrite: bool,
    pub undo: Vec<Snap>,
    pub redo: Vec<Snap>,
}

pub struct Session {
    doc: EditDoc,
    dir: PathBuf,
    bug: bool,
    font_bug: bool,
    /// Calls so far, naming the highlights and copies they make.
    calls: usize,
}

fn open_file(path: &std::path::Path) -> Result<EditDoc, Failure> {
    let bytes = Bytes::open(path).map_err(|e| Failure::assert("open", e.to_string()))?;
    edit::open(Arc::new(bytes), None, Some(path)).map_err(|e| Failure::assert("open", e.to_string()))
}

/// The document as a reader of the file sees it: each page's width, rotation and highlights.
fn pages_of(doc: &EditDoc) -> Result<Vec<PageM>, Failure> {
    let mut out = Vec::new();
    for i in 0..doc.page_count() {
        let r = doc.page(i).map_err(|e| Failure::assert("read-page", e.to_string()))?;
        let w = doc
            .inherited(r, b"MediaBox")
            .map(|o| doc.resolve(&o))
            .and_then(|o| o.as_array().and_then(|a| a.get(2).map(|x| doc.resolve(x))))
            .and_then(|o| o.as_f64())
            .unwrap_or(0.0) as u32;
        let rot = doc.inherited(r, b"Rotate").and_then(|o| doc.resolve(&o).as_f64()).unwrap_or(0.0) as i32;
        let marks = live_marks(doc, i)?;
        let list = annots::list(doc, i).map_err(|e| Failure::assert("list-annots", e.to_string()))?;
        let kind = |k: &str| list.iter().filter(|a| a.subtype == k).count();
        let fonts = list.iter().filter(|a| a.subtype == "FreeText").map(|a| font_index(a.markup.as_ref())).collect();
        out.push(PageM { w, rot: rot.rem_euclid(360), marks, boxes: kind("FreeText"), stamps: kind("Stamp"), fonts });
    }
    Ok(out)
}

/// A text box's font as `FONTS` lists it (9: none of them, or no markup).
fn font_index(m: Option<&Markup>) -> u8 {
    let Some(Shape::FreeText { font, .. }) = m.map(|m| &m.shape) else { return 9 };
    let standard = match font {
        None => None,
        Some(FontSpec::Standard(f)) => Some(*f),
        Some(_) => return 9,
    };
    FONTS.iter().position(|f| *f == standard).map_or(9, |i| i as u8)
}

fn font_spec(font: u8) -> Option<FontSpec> {
    FONTS[font as usize].map(FontSpec::Standard)
}

fn live_marks(doc: &EditDoc, page: usize) -> Result<usize, Failure> {
    Ok(annots::list(doc, page).map_err(|e| Failure::assert("list-annots", e.to_string()))?.iter().filter(|a| a.subtype == "Highlight").count())
}

/// What saving would write, opened again; and whether every text box set to fit reads back as
/// it was, its words drawn (`/DA`) at the size that fits them.
fn written(doc: &EditDoc) -> Result<(Vec<PageM>, Result<(), String>), Failure> {
    let bytes = doc.to_bytes(&SaveOptions { new_file: true, ..Default::default() }).map_err(|e| Failure::assert("to-bytes", e.to_string()))?;
    let again = edit::open(Arc::new(Bytes::Owned(bytes)), None, None).map_err(|e| Failure::assert("reopen-bytes", e.to_string()))?;
    Ok((pages_of(&again)?, fits(doc, &again)))
}

fn fits(doc: &EditDoc, again: &EditDoc) -> Result<(), String> {
    for p in 0..doc.page_count() {
        let boxes = |d: &EditDoc| -> Result<Vec<annots::PageAnnot>, String> { Ok(annots::list(d, p).map_err(|e| e.to_string())?.into_iter().filter(|a| a.subtype == "FreeText").collect()) };
        for (a, b) in boxes(doc)?.iter().zip(boxes(again)?) {
            let (Some(m), Some(n)) = (&a.markup, &b.markup) else { return Err(format!("page {p}: a text box reads as no markup")) };
            // However the page has turned, the box reads back where it shows.
            if m.shape != n.shape || m.contents != n.contents {
                return Err(format!("page {p}: {:?} read back as {:?}", m.shape, n.shape));
            }
            // A page turned since the box was drawn keeps its words as they were drawn, in the frame
            // they were set in (no annotation is drawn again for a turn), so the size that fits its
            // shown rectangle is not theirs. A page turned back upright counts too (90 and then 270
            // more: the words run down the page); a box drawn on a page already turned is checked.
            if turned_since_drawn(again, p, b.annot) {
                continue;
            }
            let Shape::FreeText { rect, size, fit: true, ref font, .. } = m.shape else { continue };
            let text = m.contents.as_deref().unwrap_or("");
            let set = annots::text_box_fit_with_font(text, rect, size, font.as_ref()).map_err(|e| e.to_string())?;
            let tall = annots::text_box_preview_with_font(text, rect, set, font.as_ref()).map_err(|e| e.to_string())?.height;
            if set > size || set < annots::FIT_MIN || (set > annots::FIT_MIN && tall > rect[3] - rect[1] + 1e-6) || (size == 12.0 && set >= size) {
                return Err(format!("page {p}: words set at {set} ({tall} tall) in a {rect:?} box given {size}"));
            }
            let da = match b.annot_dict(again) {
                Some(da) => da,
                None => return Err(format!("page {p}: a text box has no /DA")),
            };
            if !da.contains(&format!(" {set:.2} Tf")) {
                return Err(format!("page {p}: /DA {da:?} doesn't name {set}, the size its words are drawn at"));
            }
        }
    }
    Ok(())
}

/// Whether page `p` has turned since text box `annot` was drawn: its words (the first `Tm` of its
/// appearance, the direction they run in user space) don't run left to right across the page as
/// it's shown now.
fn turned_since_drawn(d: &EditDoc, p: usize, annot: reader_ops::pdf::Ref) -> bool {
    let Ok(page) = d.page(p) else { return false };
    let Some(ap) = d.get_dict(annot).and_then(|a| d.dget(&a, b"AP")) else { return false };
    let Some(reader_ops::pdf::Obj::Stream(s)) = ap.as_dict().and_then(|ap| d.dget(ap, b"N")) else { return false };
    let Some(bytes) = d.stream_decoded(&s) else { return false };
    let text = String::from_utf8_lossy(&bytes);
    let words: Vec<&str> = text.split_whitespace().collect();
    let Some(at) = words.iter().position(|w| *w == "Tm").filter(|&at| at >= 6) else { return false };
    let (Ok(a), Ok(b)) = (words[at - 6].parse::<f64>(), words[at - 5].parse::<f64>()) else { return false };
    let m = edit::PageGeom::of(d, page).to_page().as_coeffs();
    let (x, y) = (m[0] * a + m[2] * b, m[1] * a + m[3] * b);
    !(x > 0.0 && y.abs() < 1e-3)
}

trait AnnotDa {
    fn annot_dict(&self, d: &EditDoc) -> Option<String>;
}

impl AnnotDa for annots::PageAnnot {
    fn annot_dict(&self, d: &EditDoc) -> Option<String> {
        match d.get_dict(self.annot)?.get(b"DA")? {
            reader_ops::pdf::Obj::Str(s) => Some(String::from_utf8_lossy(s).into_owned()),
            _ => None,
        }
    }
}

/// Words for a text box: more than fit the small box at 12 points.
const WORDS: &str = "Received with thanks, checked against the order and filed for the audit";

fn text_box(fit: bool, font: Option<FontSpec>) -> Result<Markup, Failure> {
    let rect = if fit {
        [40.0, 120.0, 160.0, 150.0]
    } else {
        let p = annots::text_box_preview_with_font(WORDS, [40.0, 120.0, 260.0, 140.0], 12.0, font.as_ref()).map_err(|e| Failure::assert("text-box", e.to_string()))?;
        [40.0, 120.0, 260.0, 120.0 + p.height]
    };
    Ok(Markup { shape: Shape::FreeText { rect, size: 12.0, align: None, border_color: None, fill_color: None, font, fit }, color: [0.1, 0.2, 0.6], contents: Some(WORDS.into()), ..Markup::default() })
}

fn highlight() -> Markup {
    Markup { shape: Shape::Highlight(vec![[40.0, 40.0, 140.0, 60.0]]), color: [1.0, 0.9, 0.2], opacity: 0.4, width: 1.0, contents: None, ..Markup::default() }
}

fn set_pages(doc: &mut EditDoc, picks: Vec<Pick>) -> Result<(), Failure> {
    doc.apply(Op::SetPages { picks, options: Default::default() }).map(|_| ()).map_err(|e| Failure::assert("set-pages", e.to_string()))
}

/// What the session answers: a copy saved (read back) or refused, what a crash's journal replayed,
/// whether a highlight was there to remove.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Reply {
    Done,
    Saved { mode: String, pages: Vec<PageM> },
    Refused(String),
    Replayed(usize),
    NoHighlight,
    NoStamp,
}

/// The session as a reader sees it: the live highlights page by page, the document saving would
/// write, and whether undo and redo are offered.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shown {
    pub marks: Vec<usize>,
    pub written: Vec<PageM>,
    /// Every text box set to fit reads back as it was, drawn at the size that fits it.
    pub fits: Result<(), String>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub history: usize,
}

pub struct SessionHost;

impl Host for SessionHost {
    type App = Session;
    type Action = Action;
    type Reply = Reply;
    type Snap = Result<Shown, String>;

    fn open(&self, ctx: &HostCtx) -> Result<Session, Failure> {
        let dir = common::trial_dir(ctx, "editing")?;
        let file = dir.join("doc.pdf");
        std::fs::write(&file, common::pages_by_width(&WIDTHS)).map_err(|e| Failure::assert("tmp", e.to_string()))?;
        let doc = open_file(&file)?;
        Ok(Session { doc, dir, bug: ctx.bug.as_deref() == Some(BUG), font_bug: ctx.bug.as_deref() == Some(BUG_FONT), calls: 0 })
    }

    fn act(&self, app: &mut Session, action: Action, _ctx: &HostCtx) -> Result<Reply, Failure> {
        app.calls += 1;
        match action {
            Action::Rotate { page, deg } => {
                app.doc.apply(Op::Rotate { pages: vec![page], degrees: deg, absolute: false }).map_err(|e| Failure::assert("rotate", e.to_string()))?;
            }
            Action::Delete { page } => {
                let picks = app.doc.picks().into_iter().enumerate().filter(|(i, _)| *i != page).map(|(_, p)| p).collect();
                set_pages(&mut app.doc, picks)?;
            }
            Action::Move { from, to } => {
                let mut picks = app.doc.picks();
                let p = picks.remove(from);
                picks.insert(to, p);
                set_pages(&mut app.doc, picks)?;
            }
            Action::Duplicate { page } => {
                let mut picks = app.doc.picks();
                picks.insert(page + 1, picks[page]);
                set_pages(&mut app.doc, picks)?;
            }
            Action::Highlight { page } => {
                let id = format!("m{}", app.calls);
                app.doc.apply(Op::AddMarkup { page, markup: highlight(), id, date: "D:20261204000000Z".into() }).map_err(|e| Failure::assert("highlight", e.to_string()))?;
            }
            Action::Unmark { page } => {
                let list = annots::list(&app.doc, page).map_err(|e| Failure::assert("list-annots", e.to_string()))?;
                let Some(a) = list.iter().find(|a| a.subtype == "Highlight") else { return Ok(Reply::NoHighlight) };
                app.doc.apply(Op::DeleteAnnots { items: vec![(page, a.annot)] }).map_err(|e| Failure::assert("unmark", e.to_string()))?;
            }
            Action::TextBox { page, fit, font } => {
                // Named as this app names what it makes (`annots::stamp`): only those read back as boxes.
                let id = format!("reader-b{}", app.calls);
                app.doc.apply(Op::AddMarkup { page, markup: text_box(fit, font_spec(font))?, id, date: "D:20261204000000Z".into() }).map_err(|e| Failure::assert("text-box", e.to_string()))?;
            }
            Action::Refont { page, font } => {
                let list = annots::list(&app.doc, page).map_err(|e| Failure::assert("list-annots", e.to_string()))?;
                let a = list.into_iter().find(|a| a.subtype == "FreeText").ok_or_else(|| Failure::assert("refont-finds-box", format!("page {page} shows no text box")))?;
                let mut m = a.markup.ok_or_else(|| Failure::assert("refont", "the text box reads as no markup"))?;
                // As the app does it (`markup::reflow_box`): the box as tall as its lines in the new font.
                if let Shape::FreeText { rect, size, font: f, fit, .. } = &mut m.shape {
                    *f = if app.font_bug { None } else { font_spec(font) };
                    if !*fit {
                        let p = annots::text_box_preview_with_font(m.contents.as_deref().unwrap_or(""), *rect, *size, f.as_ref()).map_err(|e| Failure::assert("refont", e.to_string()))?;
                        rect[3] = rect[1] + p.height;
                    }
                }
                app.doc.apply(Op::EditMarkup { page, annot: a.annot, markup: m, date: "D:20261204000000Z".into() }).map_err(|e| Failure::assert("refont", e.to_string()))?;
            }
            Action::Stamp { page } => {
                let fill = Fill { word: "Approved".into(), name: "Tear".into(), date: "2026-12-04".into(), page: page + 1, pages: app.doc.page_count() };
                let look = stamps::resolve(&Design::Standard(Standard::Approved), &fill);
                let id = format!("s{}", app.calls);
                app.doc.apply(Op::AddStamp { page, center: [150.0, 200.0], width: 120.0, angle: 15.0, look, author: "Tear".into(), id, date: "D:20261204000000Z".into() }).map_err(|e| Failure::assert("stamp", e.to_string()))?;
            }
            Action::Repeat { page } => {
                let list = annots::list(&app.doc, page).map_err(|e| Failure::assert("list-annots", e.to_string()))?;
                let Some(a) = list.iter().rev().find(|a| a.subtype == "Stamp") else { return Ok(Reply::NoStamp) };
                let pages: Vec<usize> = (0..app.doc.page_count()).filter(|p| *p != page).collect();
                let id = format!("r{}", app.calls);
                let made = app.doc.apply(Op::RepeatStamp { page, annot: a.annot, pages: pages.clone(), id, date: "D:20261204000000Z".into() }).map_err(|e| Failure::assert("repeat", e.to_string()))?;
                // The same size on each page, at the same share of it, kept on the page.
                let (w, h) = (a.rect[2] - a.rect[0], a.rect[3] - a.rect[1]);
                let from = stamps::page_size(&app.doc, page).map_err(|e| Failure::assert("page-size", e.to_string()))?;
                if let reader_ops::edit::OpResult::Refs(rs) = made {
                    tear_host::expect_eq!("repeat-count", rs.len(), pages.len());
                    for (q, r) in pages.iter().zip(rs) {
                        let to = stamps::page_size(&app.doc, *q).map_err(|e| Failure::assert("page-size", e.to_string()))?;
                        let got = annots::list(&app.doc, *q).map_err(|e| Failure::assert("list-annots", e.to_string()))?.into_iter().find(|x| x.annot == r).ok_or_else(|| Failure::assert("repeat-on-page", format!("page {q} lacks its copy")))?;
                        let g = got.rect;
                        let keeps = |c: f64, half: f64, size: f64| c.clamp(half, (size - half).max(half));
                        let want = [keeps((a.rect[0] + a.rect[2]) / 2.0 / from[0] * to[0], w / 2.0, to[0]), keeps((a.rect[1] + a.rect[3]) / 2.0 / from[1] * to[1], h / 2.0, to[1])];
                        if ((g[2] - g[0]) - w).abs() > 0.05 || ((g[3] - g[1]) - h).abs() > 0.05 || ((g[0] + g[2]) / 2.0 - want[0]).abs() > 0.05 || ((g[1] + g[3]) / 2.0 - want[1]).abs() > 0.05 {
                            return Err(Failure::assert("repeat-place", format!("page {q}: {g:?}, from page {page}'s {:?}", a.rect)));
                        }
                    }
                } else {
                    return Err(Failure::assert("repeat-result", "no copies listed"));
                }
            }
            Action::Undo => {
                if app.bug && app.doc.can_undo() {
                    let _ = app.doc.undo_many(2);
                } else {
                    app.doc.undo().map_err(|e| Failure::assert("undo", e.to_string()))?;
                }
            }
            Action::Redo => {
                app.doc.redo().map_err(|e| Failure::assert("redo", e.to_string()))?;
            }
            Action::SaveCopy { incremental } => {
                let out = app.dir.join(format!("copy-{}.pdf", app.calls));
                let mode = if incremental { SaveMode::Incremental } else { SaveMode::Rewrite };
                return match app.doc.save(&out, false, &SaveOptions { mode, ..Default::default() }) {
                    Ok(r) => Ok(Reply::Saved { mode: r.mode, pages: pages_of(&open_file(&out)?)? }),
                    Err(e) => Ok(Reply::Refused(e.message)),
                };
            }
            Action::Crash => {
                let j = Journal::of(&app.doc, 0).map_err(|e| Failure::assert("journal", e.to_string()))?;
                let jdir = app.dir.join("journals");
                let path = j.write(&jdir).map_err(|e| Failure::assert("journal-write", e.to_string()))?;
                let back = Journal::read(&path).map_err(|e| Failure::assert("journal-read", e.to_string()))?;
                if !matches!(back.fit(), Fit::Same) {
                    return Err(Failure::assert("journal-fits", "the unchanged file doesn't fit its journal".to_string()));
                }
                let mut doc = back.open(None).map_err(|e| Failure::assert("journal-open", e.to_string()))?;
                let (n, err) = back.replay(&mut doc);
                if let Some(e) = err {
                    return Err(Failure::assert("journal-replays", format!("stopped after {n}: {e}")));
                }
                app.doc = doc;
                let _ = std::fs::remove_file(&path);
                return Ok(Reply::Replayed(n));
            }
        }
        Ok(Reply::Done)
    }

    fn observe(&self, app: &Session, _ctx: &HostCtx) -> Option<Result<Shown, String>> {
        let shown = (|| {
            let marks = (0..app.doc.page_count()).map(|i| live_marks(&app.doc, i)).collect::<Result<_, _>>()?;
            let (written, fits) = written(&app.doc)?;
            Ok(Shown { marks, written, fits, can_undo: app.doc.can_undo(), can_redo: app.doc.can_redo(), history: app.doc.history().len() })
        })();
        Some(shown.map_err(|f: Failure| format!("{}: {}", f.name.unwrap_or_default(), f.message)))
    }

    fn close(&self, app: Session, _ctx: &HostCtx) {
        let _ = std::fs::remove_dir_all(&app.dir);
    }
}

pub struct EditingTest;

impl Test for EditingTest {
    type State = State;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: "editing".into(),
            description: Some("The editing session: pages, highlights, text boxes set to fit and in their fonts, stamps repeated on every page, undo/redo, saves and journal recovery".into()),
            max_steps: Some(24),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, SessionHost)
    }

    fn state(&self) -> State {
        State { pages: WIDTHS.iter().map(|&w| PageM { w, rot: 0, marks: 0, ..Default::default() }).collect(), rewrite: false, undo: vec![], redo: vec![] }
    }

    fn choices(&self, w: &World<'_, State>) -> Vec<Choice<Action>> {
        let s = &*w.state;
        let n = s.pages.len();
        let mut c = Vec::new();
        for (i, p) in s.pages.iter().enumerate() {
            c.push(Choice::exact(Action::Rotate { page: i, deg: 90 }));
            c.push(Choice::exact(Action::Highlight { page: i }).weight(2));
            if p.marks > 0 {
                c.push(Choice::exact(Action::Unmark { page: i }));
            }
            // The font from the seed and the step, so each shape of box comes in each font.
            let font = ((w.seed.wrapping_add(i as u64 + s.undo.len() as u64)) % FONTS.len() as u64) as u8;
            c.push(Choice::exact(Action::TextBox { page: i, fit: true, font }));
            c.push(Choice::exact(Action::TextBox { page: i, fit: false, font: (font + 1) % FONTS.len() as u8 }));
            if let Some(&now) = p.fonts.first() {
                c.push(Choice::exact(Action::Refont { page: i, font: (now + 1 + (w.seed % 2) as u8) % FONTS.len() as u8 }).weight(2));
            }
            c.push(Choice::exact(Action::Stamp { page: i }));
            if p.stamps > 0 && n > 1 {
                c.push(Choice::exact(Action::Repeat { page: i }));
            }
            if n > 1 {
                c.push(Choice::exact(Action::Delete { page: i }));
                c.push(Choice::exact(Action::Move { from: i, to: (i + 1) % n }));
            }
            if n < MAX_PAGES {
                c.push(Choice::exact(Action::Duplicate { page: i }));
            }
        }
        if !s.undo.is_empty() {
            c.push(Choice::exact(Action::Undo).weight(4));
        }
        if !s.redo.is_empty() {
            c.push(Choice::exact(Action::Redo).weight(3));
        }
        c.push(Choice::exact(Action::SaveCopy { incremental: true }).weight(2));
        c.push(Choice::exact(Action::SaveCopy { incremental: false }).weight(2));
        c.push(Choice::exact(Action::Crash).weight(2));
        c
    }

    fn act(&self, w: &mut World<'_, State>, action: Action) -> Result<(), Failure> {
        let s = &mut *w.state;
        let before = s.pages.clone();
        let before_rewrite = s.rewrite;
        let mut edited = true;
        match &action {
            Action::Rotate { page, deg } => s.pages[*page].rot = (s.pages[*page].rot + deg).rem_euclid(360),
            Action::Delete { page } => {
                s.pages.remove(*page);
                s.rewrite = true;
            }
            Action::Move { from, to } => {
                let m = s.pages.remove(*from);
                s.pages.insert(*to, m);
                s.rewrite = true;
            }
            Action::Duplicate { page } => {
                let m = s.pages[*page].clone();
                s.pages.insert(page + 1, m);
                s.rewrite = true;
            }
            Action::Highlight { page } => s.pages[*page].marks += 1,
            Action::TextBox { page, font, .. } => {
                s.pages[*page].boxes += 1;
                s.pages[*page].fonts.push(*font);
            }
            Action::Refont { page, font } => s.pages[*page].fonts[0] = *font,
            Action::Stamp { page } => s.pages[*page].stamps += 1,
            Action::Repeat { page } => s.pages.iter_mut().enumerate().filter(|(i, _)| i != page).for_each(|(_, p)| p.stamps += 1),
            Action::Unmark { page } => {
                s.pages[*page].marks -= 1;
                // Deleting an annotation removes data: an appended update would keep it.
                s.rewrite = true;
            }
            Action::Undo => {
                edited = false;
                let prev = s.undo.pop().ok_or_else(|| Failure::assert("undo-offered", "nothing to undo"))?;
                let now = Snap { pages: std::mem::replace(&mut s.pages, prev.pages), rewrite: std::mem::replace(&mut s.rewrite, prev.rewrite) };
                s.redo.push(now);
            }
            Action::Redo => {
                edited = false;
                let next = s.redo.pop().ok_or_else(|| Failure::assert("redo-offered", "nothing to redo"))?;
                let now = Snap { pages: std::mem::replace(&mut s.pages, next.pages), rewrite: std::mem::replace(&mut s.rewrite, next.rewrite) };
                s.undo.push(now);
            }
            Action::SaveCopy { .. } => edited = false,
            // The journal keeps what undo can replay; redo doesn't survive a crash.
            Action::Crash => {
                edited = false;
                s.redo.clear();
            }
        }
        if edited {
            s.undo.push(Snap { pages: before, rewrite: before_rewrite });
            s.redo.clear();
        }
        w.send(HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, State>, sent: &Sent, reply: Value) -> Result<(), Failure> {
        let s = &*w.state;
        let reply: Reply = serde_json::from_value(reply).map_err(|e| Failure::assert("reply", e.to_string()))?;
        match (sent.decode::<Action>()?, reply) {
            (Action::Unmark { page }, Reply::NoHighlight) => Err(Failure::assert("unmark-finds-highlight", format!("page {page} shows no highlight"))),
            (Action::Repeat { page }, Reply::NoStamp) => Err(Failure::assert("repeat-finds-stamp", format!("page {page} shows no stamp"))),
            (Action::SaveCopy { incremental }, Reply::Saved { mode, pages }) => {
                expect_eq!("save-mode", mode, if incremental { "incremental" } else { "rewrite" });
                if incremental {
                    expect_eq!("append-allowed", s.rewrite, false);
                }
                expect_eq!("saved-copy-reads-back", pages, s.pages);
                Ok(())
            }
            // An incremental update the policy refuses is an answer, not a failure: only a step
            // that removed data or changed the page list makes it impossible.
            (Action::SaveCopy { incremental: true }, Reply::Refused(why)) if why.contains("can't append an update") => {
                expect_eq!("append-refused", s.rewrite, true);
                Ok(())
            }
            (Action::SaveCopy { .. }, Reply::Refused(why)) => Err(Failure::assert("save", why)),
            (Action::Crash, Reply::Replayed(n)) => {
                expect_eq!("journal-replay-count", n, s.undo.len());
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn check(&self, w: &World<'_, State>) -> Result<(), Failure> {
        let s = &*w.state;
        let shown: Result<Shown, String> = serde_json::from_value(w.snapshot(HOST).cloned().unwrap_or_default()).map_err(|e| Failure::assert("snapshot", e.to_string()))?;
        let shown = shown.map_err(|e| Failure::assert("read-session", e))?;
        expect_eq!("page-count", shown.marks.len(), s.pages.len());
        let expected: Vec<usize> = s.pages.iter().map(|p| p.marks).collect();
        expect_eq!("live-highlights", shown.marks, expected);
        expect_eq!("written-document", shown.written, s.pages);
        shown.fits.map_err(|e| Failure::assert("text-boxes-fit", e))?;
        expect_eq!("history", shown.history, s.undo.len());
        expect_eq!("can-undo", shown.can_undo, !s.undo.is_empty());
        expect_eq!("can-redo", shown.can_redo, !s.redo.is_empty());
        Ok(())
    }
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(EditingTest)]
}
