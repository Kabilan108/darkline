//! Copying an image in one document and pasting it into another, through the real app on Rune's
//! headless Runtime: ⌘C (Ctrl+C) on a picked image, ⌘V and Edit ▸ Paste (a clipboard read), Rune's
//! root paste (the browser's ⌘V, macOS's Edit ▸ Paste), tab switches, text copies, undo and redo. The system's clipboard is the model's: it holds the image copied when it
//! took the write, someone else's text, or nothing; a write it turns down is answered as the
//! platform does (`edit::picture::refused`). After every step each document's images (every one
//! the fixture's 3 × 2 pixels), its undo and redo, the image kept and what's picked are checked.
//!
//! --plant-bug hides the image kept from each paste: one the system's clipboard can't serve puts
//! nothing on the page.

use super::{FRAME, Pdf, WINDOW, page, page_text, primary_mod, settle, stream};
use crate::common;
use reader_desktop::app::App;
use reader_desktop::edit::{self, markup::{self, Tool}, picture::{self, Pick}};
use reader_desktop::rune::{ClipboardContent, ClipboardImage, Env, Key, KeyEvent, Mods, Runtime};
use reader_ops::inspect::{ExtractMode, Inspector, PixelData};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

const HOST: &str = "desktop-ui-image-paste";
const BUG: &str = "image-paste-kept-copy-hidden";
const NAMES: [&str; 2] = ["image.pdf", "words.pdf"];
/// The images each document's page draws before any paste.
const BASE: [usize; 2] = [1, 0];
const A: usize = 0;
const B: usize = 1;

fn pixels() -> Vec<u8> {
    (0..6u8).flat_map(|i| [40 * i, 255 - 40 * i, 7 * i]).collect()
}

/// One 300 × 300 page drawing a 3 × 2 image across its middle.
fn image_pdf() -> Result<Vec<u8>, String> {
    let mut png = Vec::new();
    {
        let mut e = png::Encoder::new(&mut png, 3, 2);
        e.set_color(png::ColorType::Rgb);
        e.write_header().and_then(|mut w| w.write_image_data(&pixels())).map_err(|e| e.to_string())?;
    }
    let input = reader_ops::edit::ImageInput { name: "p.png".into(), bytes: png };
    let doc = reader_ops::edit::images_to_pdf(&[input], reader_ops::edit::PageSize::Fixed { w: 300.0, h: 300.0, margin: 0.0 }).map_err(|e| e.to_string())?;
    doc.to_bytes(&reader_ops::edit::SaveOptions::default()).map_err(|e| e.to_string())
}

/// One page of words and no image.
fn words_pdf() -> Vec<u8> {
    let mut p = Pdf::new();
    p.str(1, "<< /Type /Catalog /Pages 2 0 R >>");
    p.str(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    p.str(3, page(600.0, 800.0, 5, 4, &[]));
    p.str(4, stream(&page_text("Paste here"), ""));
    p.str(5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
    p.finish()
}

/// What the system's clipboard holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Sys {
    #[default]
    Nothing,
    /// The image copied last, which it took.
    Ours,
    /// Words another app or a text copy put there.
    Text,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Action {
    /// The other tab.
    Switch,
    /// image.pdf's own image, picked by the Edit text tool.
    PickOriginal,
    /// Esc on what's picked.
    Unpick,
    /// words.pdf's text, all of it.
    SelectAll,
    Deselect,
    /// ⌘C; whether the system's clipboard takes an image written to it.
    Copy { took: bool },
    /// Another app copies words.
    Foreign,
    /// ⌘V: a clipboard read, answered with what it holds (nothing readable: empty).
    Paste { sys: Sys },
    /// Edit ▸ Paste: the same read.
    MenuPaste { sys: Sys },
    /// Rune's root paste, answered as the system's clipboard does (nothing readable: no answer).
    RootPaste { sys: Sys },
    Undo,
    Redo,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(super) enum Picked {
    Original,
    /// A paste into a tab, by its serial.
    Pasted(usize, u32),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Model {
    active: usize,
    /// The pastes each tab shows (their serials, in order) and those undone that redo brings back.
    pasted: [Vec<u32>; 2],
    undone: [Vec<u32>; 2],
    serial: u32,
    picked: Option<Picked>,
    selection: [bool; 2],
    /// The image kept, and whether the system's clipboard refused it.
    kept: Option<bool>,
    sys: Sys,
}

impl Model {
    /// The tab an image was picked on: another one shows nothing picked.
    fn shown(&self) -> Option<Picked> {
        self.picked.filter(|p| match p {
            Picked::Original => self.active == A,
            Picked::Pasted(t, _) => *t == self.active,
        })
    }

    fn present(&self, p: Picked) -> bool {
        match p {
            Picked::Original => true,
            Picked::Pasted(t, n) => self.pasted[t].contains(&n),
        }
    }

    fn paste(&mut self, lands: bool) {
        if lands {
            let t = self.active;
            self.serial += 1;
            self.pasted[t].push(self.serial);
            self.undone[t].clear();
            // Picked to be moved, as a dropped image is.
            self.picked = Some(Picked::Pasted(t, self.serial));
            // A page an edit redraws drops its text selection (a paste, its undo and redo).
            self.selection[t] = false;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Snap {
    active: usize,
    images: [usize; 2],
    /// Every image drawn is the fixture's 3 × 2 pixels.
    exact: bool,
    undo: [bool; 2],
    redo: [bool; 2],
    kept: Option<bool>,
    /// "drawn" or "added".
    picked: Option<String>,
    selection: bool,
    error: Option<String>,
}

type Rt = Runtime<App>;
type Job = Box<dyn FnOnce(&mut Rt) -> Result<Snap, String> + Send>;

enum Cmd {
    Run(Job, Sender<Result<Snap, String>>),
    Close(Sender<()>),
}

thread_local! {
    /// The image the system's clipboard holds (PNG), as the app wrote it.
    static SYSTEM: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

pub(super) struct PasteApp {
    tx: Sender<Cmd>,
    join: Option<std::thread::JoinHandle<()>>,
    bug: bool,
}

impl PasteApp {
    fn start(dir: PathBuf, bug: bool) -> Result<Self, Failure> {
        std::fs::write(dir.join(NAMES[A]), image_pdf().map_err(|e| Failure::assert("fixture", e))?).map_err(|e| Failure::assert("fixture", e.to_string()))?;
        std::fs::write(dir.join(NAMES[B]), words_pdf()).map_err(|e| Failure::assert("fixture", e.to_string()))?;
        let (tx, rx) = channel();
        let (ready, built) = channel();
        let join = std::thread::Builder::new()
            .name(HOST.into())
            .spawn(move || owner(dir, rx, ready))
            .map_err(|e| Failure::assert("image-paste/thread", e.to_string()))?;
        built.recv().map_err(|_| Failure::assert("image-paste/start", "the app's thread stopped while starting"))??;
        Ok(Self { tx, join: Some(join), bug })
    }

    fn run<F>(&self, f: F) -> Result<Snap, String>
    where
        F: FnOnce(&mut Rt) -> Result<Snap, String> + Send + 'static,
    {
        let (out, reply) = channel();
        self.tx.send(Cmd::Run(Box::new(f), out)).map_err(|_| "the app's thread is gone".to_string())?;
        reply.recv().map_err(|_| "the app's thread stopped".to_string())?
    }
}

impl Drop for PasteApp {
    fn drop(&mut self) {
        if let Some(join) = self.join.take() {
            let (out, ack) = channel();
            let _ = self.tx.send(Cmd::Close(out));
            let _ = ack.recv();
            let _ = join.join();
        }
    }
}

fn owner(dir: PathBuf, rx: Receiver<Cmd>, ready: Sender<Result<(), Failure>>) {
    // SAFETY: tear runs one trial at a time in this host process, and this thread is it.
    unsafe {
        std::env::set_var("RUNE_DIRS_ROOT", dir.join("dirs"));
        std::env::set_var("READER_GPU", "0");
    }
    reader_desktop::init_headless_process();
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let app = reader_desktop::build_headless_app(WINDOW);
        let mut rt = app.headless_runtime(WINDOW, Env::new(false, 1.0));
        rt.frame(FRAME);
        for n in NAMES {
            rt.state.open_path(dir.join(n));
        }
        rt.state.activate(A);
        settle(&mut rt);
        rt
    }));
    let Ok(mut rt) = built else {
        let _ = ready.send(Err(Failure::assert("image-paste/start", "a panic starting the app")));
        return;
    };
    if ready.send(Ok(())).is_err() {
        return;
    }
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Run(job, out) => {
                let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut rt))).unwrap_or_else(|_| Err("a panic in the app".into()));
                let _ = out.send(res);
            }
            Cmd::Close(out) => {
                drop(rt);
                let _ = out.send(());
                return;
            }
        }
    }
}

/// How many images page 0 of tab `i` draws, and whether each is the fixture's pixels.
fn images(s: &App, i: usize) -> Result<(usize, bool), String> {
    let doc = s.tabs.get(i).and_then(|t| t.doc.clone()).ok_or("a tab has no document")?;
    let insp = Inspector::from_document(&doc).ok_or("can't inspect the document")?;
    let hits = insp.page_image_hits(0).map_err(|e| e.to_string())?;
    let want = pixels();
    let exact = hits.iter().all(|h| {
        matches!(insp.extract_image(0, &h.info.id, ExtractMode::Decoded, None), Ok(Some((_, PixelData::Raw { width: 3, height: 2, channels: 3, ref data }))) if *data == want)
    });
    Ok((hits.len(), exact))
}

fn snap_of(rt: &mut Rt) -> Result<Snap, String> {
    let s = &rt.state;
    let (a, ea) = images(s, A)?;
    let (b, eb) = images(s, B)?;
    let ed = |i: usize| s.tabs[i].edit.editor.as_ref().map_or((false, false), |e| (e.doc.can_undo(), e.doc.can_redo()));
    Ok(Snap {
        active: s.active,
        images: [a, b],
        exact: ea && eb,
        undo: [ed(A).0, ed(B).0],
        redo: [ed(A).1, ed(B).1],
        kept: s.edit.pi.clip.as_ref().map(|c| c.1),
        picked: picture::current(s).map(|p| match p.1 {
            Pick::Drawn(_) => "drawn".into(),
            Pick::Added(_) => "added".into(),
        }),
        selection: reader_desktop::export::has_selection(s),
        error: s.edit.error.clone(),
    })
}

fn mod_key(rt: &mut Rt, ch: char) {
    rt.key(KeyEvent { key: Key::Text(ch.to_string()), mods: primary_mod() });
    rt.frame(FRAME);
}

/// What the system's clipboard gives a read: its image, words, or nothing readable.
fn content(sys: Sys) -> Result<ClipboardContent, String> {
    Ok(match sys {
        Sys::Nothing => ClipboardContent::default(),
        Sys::Text => ClipboardContent::new("Someone else's words"),
        Sys::Ours => {
            let png = SYSTEM.with(|s| s.borrow().clone()).ok_or("the system's clipboard lost the image")?;
            ClipboardContent::default().with_image(ClipboardImage::from_png(png).ok_or("not a PNG")?)
        }
    })
}

/// Runs `answer` with the image kept hidden from it when the bug is planted.
fn hiding(rt: &mut Rt, bug: bool, answer: impl FnOnce(&mut Rt) -> Result<(), String>) -> Result<(), String> {
    let kept = if bug { rt.state.edit.pi.clip.take() } else { None };
    let r = answer(rt);
    if bug && rt.state.edit.pi.clip.is_none() {
        rt.state.edit.pi.clip = kept;
    }
    r
}

fn apply(rt: &mut Rt, action: Action, bug: bool) -> Result<Snap, String> {
    match action {
        Action::Switch => {
            let to = 1 - rt.state.active;
            rt.state.activate(to);
        }
        Action::PickOriginal => {
            // A press with Edit text in the middle of the page, which its image covers (images
            // pasted there are the select tool's: Edit text picks the page's own).
            markup::set_tool(&mut rt.state, Tool::Text);
            settle(rt);
            let (x, y) = rt.find("page-0").ok_or("image.pdf's page isn't shown")?;
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
        }
        Action::Unpick => rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() }),
        Action::SelectAll => rt.state.select_all(),
        Action::Deselect => {
            if let Some(t) = rt.state.tab_mut() {
                t.view.selection = None;
            }
        }
        Action::Copy { took } => {
            let before = rt.state.edit.pi.clip.as_ref().map(|c| c.0.clone());
            mod_key(rt, 'c');
            let now = rt.state.edit.pi.clip.as_ref().map(|c| c.0.clone());
            // A new image copied: the system's clipboard takes it, or turns it down as the
            // platform answers the write.
            if let Some(png) = now.filter(|n| before.as_ref().is_none_or(|b| !std::sync::Arc::ptr_eq(b, n))) {
                if took {
                    SYSTEM.with(|s| *s.borrow_mut() = Some(png.to_vec()));
                } else {
                    picture::refused(&mut rt.state, &png);
                }
            }
        }
        Action::Foreign => {}
        Action::Paste { sys } | Action::MenuPaste { sys } => hiding(rt, bug, |rt| {
            if matches!(action, Action::Paste { .. }) {
                mod_key(rt, 'v');
            } else {
                let c = reader_desktop::commands::by_id("paste").ok_or("no Edit ▸ Paste")?;
                if !c.is_enabled(&rt.state) {
                    return Err("Edit ▸ Paste isn't offered with a document shown".into());
                }
                rt.update(|s, tx| c.run(s, tx));
                rt.frame(FRAME);
            }
            let pastes = rt.take_paste_requests();
            if !pastes.is_empty() {
                return Err(format!("{action:?} went to Rune's paste ({} requests), not a clipboard read", pastes.len()));
            }
            let reqs = rt.take_clipboard_read_requests();
            let [req] = reqs.as_slice() else { return Err(format!("{action:?} read the clipboard {} times", reqs.len())) };
            rt.complete_clipboard_read(req.id, content(sys)?);
            rt.frame(FRAME);
            Ok(())
        })?,
        Action::RootPaste { sys } => hiding(rt, bug, |rt| {
            rt.update(|_, tx| tx.request_paste());
            rt.frame(FRAME);
            let reqs = rt.take_paste_requests();
            let [req] = reqs.as_slice() else { return Err(format!("the root paste asked for {} pastes", reqs.len())) };
            if req.target.is_some() {
                return Err(format!("the paste went to a field: {:?}", req.target));
            }
            // An empty clipboard answers nothing (Rune's PasteEmpty): no handler hears it.
            let answer = if sys == Sys::Nothing { None } else { Some(content(sys)?) };
            rt.complete_paste(req.id, answer);
            rt.frame(FRAME);
            Ok(())
        })?,
        Action::Undo => edit::undo(&mut rt.state),
        Action::Redo => edit::redo(&mut rt.state),
    }
    settle(rt);
    snap_of(rt)
}

pub(super) struct ImagePasteHost;

impl Host for ImagePasteHost {
    type App = PasteApp;
    type Action = Action;
    type Reply = Snap;
    type Snap = Snap;

    fn open(&self, ctx: &HostCtx) -> Result<PasteApp, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        PasteApp::start(dir, ctx.bug.as_deref() == Some(BUG))
    }

    fn act(&self, app: &mut PasteApp, action: Action, _ctx: &HostCtx) -> Result<Snap, Failure> {
        let bug = app.bug;
        app.run(move |rt| apply(rt, action, bug)).map_err(|e| Failure::assert(HOST, e))
    }

    fn observe(&self, app: &PasteApp, _ctx: &HostCtx) -> Option<Snap> {
        app.run(snap_of).ok()
    }
}

pub(super) struct ImagePaste;

impl Test for ImagePaste {
    type State = Model;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("An image copied in one document pastes into another (⌘C, ⌘V, Edit ▸ Paste), whatever the system's clipboard holds; undo and redo".into()),
            max_steps: Some(24),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, ImagePasteHost)
    }

    fn state(&self) -> Model {
        Model::default()
    }

    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<Action>> {
        let m = &*w.state;
        let sys = m.sys;
        let mut out = vec![
            Choice::exact(Action::Switch).weight(4),
            Choice::exact(Action::Copy { took: true }).weight(4),
            Choice::exact(Action::Copy { took: false }).weight(2),
            Choice::exact(Action::Foreign).weight(1),
            Choice::exact(Action::Paste { sys }).weight(4),
            Choice::exact(Action::MenuPaste { sys }).weight(2),
            Choice::exact(Action::RootPaste { sys }).weight(2),
            Choice::exact(Action::Undo).weight(2),
            Choice::exact(Action::Redo).weight(1),
        ];
        if m.active == A {
            out.push(Choice::exact(Action::PickOriginal).weight(4));
        }
        if m.active == B {
            out.push(Choice::exact(Action::SelectAll).weight(1));
        }
        if m.selection[m.active] {
            out.push(Choice::exact(Action::Deselect).weight(2));
        }
        if m.shown().is_some() {
            out.push(Choice::exact(Action::Unpick).weight(1));
        }
        out
    }

    fn act(&self, w: &mut World<'_, Model>, action: Action) -> Result<(), Failure> {
        let m = &mut *w.state;
        let t = m.active;
        match action {
            // What's picked stays the tab's it was picked on.
            Action::Switch => m.active = 1 - t,
            Action::PickOriginal => m.picked = Some(Picked::Original),
            Action::Unpick => m.picked = None,
            Action::SelectAll => m.selection[t] = true,
            Action::Deselect => m.selection[t] = false,
            Action::Copy { took } => {
                if m.selection[t] {
                    // The text, which the system's clipboard takes; the image kept goes.
                    m.kept = None;
                    m.sys = Sys::Text;
                } else if m.shown().is_some_and(|p| m.present(p)) {
                    m.kept = Some(!took);
                    if took {
                        m.sys = Sys::Ours;
                    }
                }
            }
            Action::Foreign => m.sys = Sys::Text,
            // The system's image first; else the one kept, when the system's clipboard answered
            // with something else after refusing it. Nothing readable: Rune hears no paste.
            Action::RootPaste { sys } => {
                let lands = match sys {
                    Sys::Ours => true,
                    Sys::Text => m.kept == Some(true),
                    Sys::Nothing => false,
                };
                m.paste(lands);
            }
            // A read always answers: nothing readable falls back to the image kept.
            Action::Paste { sys } | Action::MenuPaste { sys } => {
                let lands = match sys {
                    Sys::Ours => true,
                    Sys::Text => m.kept == Some(true),
                    Sys::Nothing => m.kept.is_some(),
                };
                m.paste(lands);
            }
            Action::Undo => {
                if let Some(n) = m.pasted[t].pop() {
                    m.undone[t].push(n);
                    m.selection[t] = false;
                }
            }
            Action::Redo => {
                if let Some(n) = m.undone[t].pop() {
                    m.pasted[t].push(n);
                    m.selection[t] = false;
                }
            }
        }
        w.send(HOST, action);
        Ok(())
    }

    fn check(&self, w: &World<'_, Model>) -> Result<(), Failure> {
        let snap: Snap = serde_json::from_value(w.snapshot(HOST).cloned().unwrap_or(Value::Null)).map_err(|e| Failure::assert("snapshot", e.to_string()))?;
        let m = &*w.state;
        let fail = |name: &str, what: String| Err(Failure::assert(name, format!("{what}; app: {snap:?}")));
        if let Some(e) = &snap.error {
            return fail("no-error", format!("an edit failed: {e}"));
        }
        if snap.active != m.active {
            return fail("active-tab", format!("tab {} should show", m.active));
        }
        let want = [BASE[A] + m.pasted[A].len(), BASE[B] + m.pasted[B].len()];
        if snap.images != want {
            return fail("images", format!("the pages should draw {want:?} images"));
        }
        if !snap.exact {
            return fail("pixels", "every image should be the 3 × 2 pixels copied".into());
        }
        for t in [A, B] {
            if snap.undo[t] != !m.pasted[t].is_empty() || snap.redo[t] != !m.undone[t].is_empty() {
                return fail("undo-redo", format!("tab {t}: undo {} and redo {}", !m.pasted[t].is_empty(), !m.undone[t].is_empty()));
            }
        }
        if snap.kept != m.kept {
            return fail("kept", format!("the image kept should be {:?}", m.kept));
        }
        let picked = m.shown().map(|p| match p {
            Picked::Original => "drawn".to_string(),
            Picked::Pasted(..) => "added".to_string(),
        });
        if snap.picked != picked {
            return fail("picked", format!("picked should be {picked:?}"));
        }
        if snap.selection != m.selection[m.active] {
            return fail("selection", format!("the text selection should be {}", m.selection[m.active]));
        }
        Ok(())
    }
}
