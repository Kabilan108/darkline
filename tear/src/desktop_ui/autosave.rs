//! Auto-save (Settings ▸ General, edit/autosave.rs), driven as a person does: its switch, a check
//! box ticked, undone and redone on a form and on a signed form, a text field being typed in and
//! left, and time passing on the frame clock. After every step: a form's file is written only with
//! the switch on, once its edits have rested `REST` (counted from the switch going on, for
//! edits made while it was off) with nothing being typed, holding what the
//! form shows, the tab clean and its receipt up after; a signed form's file is never written.
//!
//! --plant-bug saves every tab with changes as time passes, whatever the switch, the rest, the
//! typing or the signature (the host calls Save itself): the checks must fail.

use super::{Desktop, Rt, Snap, field_index, forms_pdf, key, mod_key, name, page, primary_mod, settle, stream, Pdf, FORMS};
use crate::common;
use reader_desktop::edit::autosave::{self, REST};
use reader_desktop::rune::{Key, KeyEvent, Mods};
use reader_desktop::tab::Fit;
use reader_ops::Bytes;
use reader_ops::edit::{self, forms};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World};

const HOST: &str = "desktop-ui-autosave";
const BUG: &str = "desktop-ui-autosave-eager";
const SIGNED: &str = "signed.pdf";
/// The tabs, in the order the trial opens them.
const DOCS: [&str; 2] = ["forms_js.pdf", SIGNED];
/// Room for the frame clock's own steps around a deadline.
const EPS: f64 = 1e-6;

/// One page with a check box (agree) and a signed signature field.
fn signed_pdf() -> Vec<u8> {
    let mut p = Pdf::new();
    p.str(1, "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R] /SigFlags 1 /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 4 0 R >> >> >> >>");
    p.str(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    p.str(3, page(600.0, 700.0, 4, 8, &[5, 6]));
    p.str(4, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    p.str(5, "<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /V /Off /Rect [40 505 62 527] /P 3 0 R /F 4 /AS /Off /AP << /N << /Yes 9 0 R /Off 10 0 R >> >> >>");
    p.str(6, "<< /Type /Annot /Subtype /Widget /FT /Sig /T (sig) /V 7 0 R /Rect [300 505 500 560] /P 3 0 R /F 4 >>");
    p.str(7, "<< /Type /Sig /ByteRange [0 10 20 10] /Contents <0102030405060708> /M (D:20260101000000Z) >>");
    p.str(8, stream("0.1 0.1 0.1 rg BT /F1 11 Tf 40 600 Td (Signed form) Tj ET", ""));
    p.str(9, stream("0 g 2 2 18 18 re f", "/Type /XObject /Subtype /Form /BBox [0 0 22 22]"));
    p.str(10, stream("", "/Type /XObject /Subtype /Form /BBox [0 0 22 22]"));
    p.finish()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    /// Both forms opened, the plain one first.
    OpenBoth,
    /// Settings ▸ General's switch pressed until it's `on`.
    Auto { on: bool },
    /// The check box of tab `doc` pressed.
    Toggle { doc: u8 },
    Undo { doc: u8 },
    Redo { doc: u8 },
    /// The form's text field clicked and typed in, not committed.
    Focus,
    /// Escape: the field left as it was.
    Leave,
    /// Time with no input, in seconds of the frame clock.
    Idle { secs: u8 },
}

/// What the host reads back after a step.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct AutoSnap {
    /// The frame clock (`Runtime::clock`), which `app::poll` hands auto-save.
    pub clock: f64,
    pub auto: bool,
    pub dirty: [bool; 2],
    /// Each file's bytes hashed, and its check box as the file holds it.
    pub disk: [u64; 2],
    pub disk_agree: [Option<bool>; 2],
    /// A text field has the keys.
    pub typing: bool,
    /// The toolbar's "Saved 14:32".
    pub receipt: bool,
    pub active: usize,
    pub tabs: usize,
}

fn agree_on_disk(path: &Path) -> Option<bool> {
    let bytes = Bytes::open(path).ok()?;
    let doc = edit::open(Arc::new(bytes), None, Some(path)).ok()?;
    let f = forms::fields(&doc).into_iter().find(|f| f.name == "agree")?;
    Some(matches!(f.value, forms::Value::On(Some(ref v)) if v != "Off"))
}

fn auto_snap(rt: &Rt, dir: &Path) -> AutoSnap {
    let s = &rt.state;
    let tab = |d: usize| s.tabs.iter().find(|t| t.path.ends_with(DOCS[d]));
    let typing = s.edit.fm.focus.is_some_and(|(id, fi, _)| s.tabs.iter().find(|t| t.id == id).and_then(|t| t.edit.fields.get(fi)).is_some_and(|f| matches!(f.kind, forms::Kind::Text { .. })));
    AutoSnap {
        clock: rt.clock(),
        auto: autosave::enabled(),
        dirty: [0, 1].map(|d| tab(d).is_some_and(|t| t.edit.dirty())),
        disk: [0, 1].map(|d| super::disk_hash(&dir.join(DOCS[d]))),
        disk_agree: [0, 1].map(|d| agree_on_disk(&dir.join(DOCS[d]))),
        typing,
        receipt: rt.find("saved-receipt").is_some(),
        active: s.active,
        tabs: s.tabs.len(),
    }
}

fn show(rt: &mut Rt, doc: u8) -> Result<(), String> {
    let i = rt.state.tabs.iter().position(|t| t.path.ends_with(DOCS[doc as usize])).ok_or("no such tab")?;
    rt.state.activate(i);
    settle(rt);
    Ok(())
}

fn click_field(rt: &mut Rt, doc: u8, field: &str) -> Result<(), String> {
    show(rt, doc)?;
    // The fields are on the first page, laid out to fit the window.
    rt.state.fit(Fit::Width);
    rt.state.go_to_page(0, None);
    settle(rt);
    let fi = field_index(&rt.state, field).ok_or("no such field")?;
    rt.try_click(&format!("form-{fi}-0")).map_err(|e| e.to_string())?;
    settle(rt);
    Ok(())
}

fn apply(rt: &mut Rt, a: &Action, bug: bool, dir: &Path) -> Result<Snap, String> {
    match a {
        Action::OpenBoth => {
            for d in DOCS {
                rt.state.open_path(dir.join(d));
                settle(rt);
            }
        }
        Action::Auto { on } => {
            if autosave::enabled() != *on {
                rt.update(|s, tx| reader_desktop::settings::open_at(s, "general", tx));
                settle(rt);
                rt.try_click("auto-save-switch").map_err(|e| e.to_string())?;
                settle(rt);
                reader_desktop::settings::close(&mut rt.state);
                settle(rt);
            }
        }
        Action::Toggle { doc } => click_field(rt, *doc, "agree")?,
        Action::Undo { doc } => {
            show(rt, *doc)?;
            mod_key(rt, 'z');
            settle(rt);
        }
        Action::Redo { doc } => {
            show(rt, *doc)?;
            let mut m = primary_mod();
            m.shift = true;
            key(rt, Key::Text("z".into()), m);
            settle(rt);
        }
        Action::Focus => {
            click_field(rt, 0, "qty")?;
            for ch in ["7", "1"] {
                rt.key(KeyEvent { key: Key::Text(ch.into()), mods: Mods::default() });
            }
            settle(rt);
        }
        Action::Leave => {
            rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
            settle(rt);
        }
        Action::Idle { secs } => {
            if bug {
                // The planted fault: every tab with changes saved, whatever the rules.
                for i in 0..rt.state.tabs.len() {
                    if rt.state.tabs[i].edit.dirty() {
                        reader_desktop::edit::save(&mut rt.state, i, None);
                    }
                }
            }
            for _ in 0..*secs {
                rt.frame(1.0);
            }
            settle(rt);
        }
    }
    Ok(Snap { auto: Some(auto_snap(rt, dir)), ..Snap::default() })
}

// ---- The model -------------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DocM {
    /// The check box after each edit kept (undone ones beyond `pos` are redo's).
    pub states: Vec<bool>,
    pub pos: usize,
    /// The state the file holds (none: one an edit cut off).
    pub saved: Option<usize>,
    /// When the state now was reached: between the clock before and after that step.
    pub since: (f64, f64),
}

impl DocM {
    fn new() -> DocM {
        DocM { states: vec![false], pos: 0, saved: Some(0), since: (0.0, 0.0) }
    }
    fn dirty(&self) -> bool {
        self.saved != Some(self.pos)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Model {
    pub booted: bool,
    pub auto: bool,
    pub docs: Vec<DocM>,
    pub typing: bool,
    /// Typing when the step began.
    pub typing_before: bool,
    /// Docs whose state changed this step, and the state each was at before it.
    pub changed: [bool; 2],
    pub prev: [usize; 2],
    pub last: AutoSnap,
}

pub struct AutoSave;

fn fail(name: &str, msg: impl std::fmt::Display) -> Failure {
    Failure::assert(name, msg.to_string())
}

impl Test for AutoSave {
    type State = Model;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("Auto-save: its switch, edits undone and redone, typing, time on the frame clock; a file written only with the switch on, after the rest, with nothing typed, holding what's shown; a signed form never".into()),
            max_steps: Some(16),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, AutoHost)
    }

    fn state(&self) -> Model {
        Model { docs: vec![DocM::new(), DocM::new()], ..Model::default() }
    }

    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<Action>> {
        use Action::*;
        let m: &Model = w.state;
        if !m.booted {
            return vec![Choice::exact(OpenBoth)];
        }
        let mut c = vec![Choice::exact(Idle { secs: 1 }).weight(3), Choice::exact(Idle { secs: 4 }).weight(4)];
        if m.typing {
            c.push(Choice::exact(Leave).weight(4));
            return c;
        }
        c.push(Choice::exact(Auto { on: !m.auto }).weight(if m.auto { 1 } else { 3 }));
        for doc in 0..2u8 {
            let d = &m.docs[doc as usize];
            c.push(Choice::exact(Toggle { doc }).weight(if doc == 0 { 5 } else { 3 }));
            if d.pos > 0 {
                c.push(Choice::exact(Undo { doc }).weight(2));
            }
            if d.pos + 1 < d.states.len() {
                c.push(Choice::exact(Redo { doc }).weight(2));
            }
        }
        c.push(Choice::exact(Focus).weight(2));
        c
    }

    fn act(&self, w: &mut World<'_, Model>, a: Action) -> Result<(), Failure> {
        let m = &mut *w.state;
        m.changed = [false; 2];
        m.prev = [m.docs[0].pos, m.docs[1].pos];
        m.typing_before = m.typing;
        match &a {
            Action::OpenBoth => m.booted = true,
            Action::Auto { on } => {
                // Switched on, the rest starts then: edits made while it was off aren't saved the
                // moment it goes on.
                if *on && !m.auto {
                    m.changed = [true; 2];
                }
                m.auto = *on;
            }
            Action::Toggle { doc } => {
                let d = &mut m.docs[*doc as usize];
                let next = !d.states[d.pos];
                d.states.truncate(d.pos + 1);
                d.states.push(next);
                if d.saved.is_some_and(|s| s > d.pos) {
                    d.saved = None;
                }
                d.pos += 1;
                m.changed[*doc as usize] = true;
            }
            Action::Undo { doc } => {
                let d = &mut m.docs[*doc as usize];
                d.pos = d.pos.checked_sub(1).ok_or_else(|| fail("undo", "nothing to undo"))?;
                m.changed[*doc as usize] = true;
            }
            Action::Redo { doc } => {
                let d = &mut m.docs[*doc as usize];
                if d.pos + 1 >= d.states.len() {
                    return Err(fail("redo", "nothing to redo"));
                }
                d.pos += 1;
                m.changed[*doc as usize] = true;
            }
            Action::Focus => m.typing = true,
            Action::Leave => m.typing = false,
            Action::Idle { .. } => {}
        }
        w.send(HOST, a);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, Model>, sent: &Sent, reply: Value) -> Result<(), Failure> {
        let a: Action = sent.decode()?;
        let s: Snap = serde_json::from_value(reply).map_err(|e| fail("reply", e))?;
        let s = s.auto.ok_or_else(|| fail("reply", "no auto-save snapshot"))?;
        let m = &mut *w.state;
        let (before, now) = (m.last.clock, s.clock);
        if s.auto != m.auto || s.typing != m.typing {
            return Err(fail("autosave/state", format!("switch {} typing {}, the model {} {}", s.auto, s.typing, m.auto, m.typing)));
        }
        if matches!(a, Action::OpenBoth) {
            if s.tabs != 2 || s.disk_agree != [Some(false), Some(false)] {
                return Err(fail("autosave/open", format!("{} tabs, check boxes on disk {:?}", s.tabs, s.disk_agree)));
            }
        } else {
            for (d, file) in DOCS.iter().enumerate() {
                // An edit this step: the state before it may have come due in the step's own
                // frames, before the edit (a click lays the page out first), and been saved then.
                let prev = m.prev[d];
                let prev_due = m.changed[d] && m.auto && !m.typing_before && m.docs[d].saved != Some(prev) && now - m.docs[d].since.0 >= REST - EPS;
                if m.changed[d] {
                    m.docs[d].since = (before, now);
                }
                let doc = &mut m.docs[d];
                // Saved: the file's bytes changed, or the tab went clean by itself (a save of what
                // the file already holds leaves the same bytes).
                let written = s.disk[d] != m.last.disk[d] || (doc.dirty() && !s.dirty[d]);
                // A signed form is never saved by itself: Save asks first.
                if d == 1 {
                    if written {
                        return Err(fail("autosave/signed", "the signed form's file was written by itself"));
                    }
                } else if written && prev_due {
                    doc.saved = Some(prev);
                    if s.disk_agree[d] != Some(doc.states[prev]) {
                        return Err(fail("autosave/content", format!("the file holds {:?}, the form showed {} before the edit", s.disk_agree[d], doc.states[prev])));
                    }
                } else {
                    let blocked = !m.auto || (m.typing_before && m.typing) || !doc.dirty();
                    let must = m.auto && !m.typing && doc.dirty() && now - doc.since.1 >= REST + EPS;
                    let must_not = blocked || now - doc.since.0 < REST - EPS;
                    if written && must_not {
                        return Err(fail("autosave/unasked", format!("the form's file was written: switch {} typing {} dirty {}, {:.3} s after the edit (rest {REST} s)", m.auto, m.typing, doc.dirty(), now - doc.since.1)));
                    }
                    if !written && must {
                        return Err(fail("autosave/missed", format!("the form's changes rested {:.3} s with the switch on and weren't saved", now - doc.since.1)));
                    }
                    if written {
                        doc.saved = Some(doc.pos);
                        if s.disk_agree[d] != Some(doc.states[doc.pos]) {
                            return Err(fail("autosave/content", format!("the file holds {:?}, the form shows {}", s.disk_agree[d], doc.states[doc.pos])));
                        }
                        if s.active == d && !s.receipt {
                            return Err(fail("autosave/receipt", "saved by itself, but the toolbar doesn't say when"));
                        }
                    }
                }
                if s.dirty[d] != m.docs[d].dirty() {
                    return Err(fail("autosave/dirty", format!("{file} edited {}, the model {}", s.dirty[d], m.docs[d].dirty())));
                }
            }
        }
        m.last = s;
        Ok(())
    }
}

pub struct AutoHost;

impl Host for AutoHost {
    type App = Desktop;
    type Action = Action;
    type Reply = Snap;
    type Snap = Snap;

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        for (n, bytes) in [(name(FORMS), forms_pdf()), (SIGNED, signed_pdf())] {
            std::fs::write(dir.join(n), bytes).map_err(|e| Failure::assert("fixture", e.to_string()))?;
        }
        Desktop::start(dir)
    }

    fn act(&self, app: &mut Desktop, action: Action, ctx: &HostCtx) -> Result<Snap, Failure> {
        let bug = ctx.bug.as_deref() == Some(BUG);
        let dir = app.dir.clone();
        app.run(move |rt| apply(rt, &action, bug, &dir)).map_err(|e| Failure::assert(HOST, e))
    }

    fn observe(&self, app: &Desktop, _ctx: &HostCtx) -> Option<Snap> {
        let dir = app.dir.clone();
        app.run(move |rt| Ok(Snap { auto: Some(auto_snap(rt, &dir)), ..Snap::default() })).ok()
    }
}
