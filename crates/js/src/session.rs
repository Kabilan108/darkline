//! A document's JavaScript session: one confined VM, the document's compiled scripts, its form
//! shadow state, and the event API a UI calls.
//!
//! The VM is created on the first event that needs it. A PDF with no scripts never calls
//! [`JsSession::new`] and pays nothing; one with scripts pays the prelude module's evaluation once
//! and the document bundle's compilation once.
//!
//! Nothing here mutates the document. An event's outcome is at most one
//! [`Op::UpdateForm`](reader_ops::edit::Op::UpdateForm), which the caller applies as one undo step.
//! A validation that rejects (`event.rc = false`) or a prompt with no answer yet leaves the
//! document untouched: the shadow state is a snapshot that is restored, and the caller replays
//! with the answer.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use psychoscript::{CompiledModule, DiagnosticKind, LiveSession, ProgramOptions, Root};
use reader_ops::action::{ActionEffect, ActionHost, HostPrompt, OcgViewState, PromptAnswer};
use reader_ops::edit::EditDoc;
use reader_ops::edit::Op;
use reader_ops::edit::forms::{self, Kind, Value};

use crate::bundle::{self, Bundle, Trigger};
use crate::dispatch::{self, HostInfo, Spec, Target};
use crate::limits;
use crate::shadow::Shadow;

/// The answers a caller already has. A prompt's id is stable across replays of one event.
#[derive(Clone, Debug, Default)]
pub struct PromptAnswers(pub BTreeMap<u32, PromptAnswer>);

impl PromptAnswers {
    pub fn new() -> PromptAnswers {
        PromptAnswers(BTreeMap::new())
    }

    pub fn insert(&mut self, id: u32, answer: PromptAnswer) {
        self.0.insert(id, answer);
    }

    pub fn get(&self, id: u32) -> Option<&PromptAnswer> {
        self.0.get(&id)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<BTreeMap<u32, PromptAnswer>> for PromptAnswers {
    fn from(map: BTreeMap<u32, PromptAnswer>) -> Self {
        PromptAnswers(map)
    }
}

/// What one event did.
#[derive(Clone, Debug, Default)]
pub struct JsOutcome {
    /// Every prompt was answered and the event ran to its end.
    pub complete: bool,
    /// The prompts waiting for an answer, with their ids; empty when complete.
    pub pending: Vec<(u32, HostPrompt)>,
    /// The document change the event produced, if any.
    pub op: Option<Op>,
    /// What the script asked the host to show or do, in the order it asked.
    pub effects: Vec<ActionEffect>,
    /// The `/CO` cascade reached a fixed point (false: it was still changing after the cap).
    pub converged: bool,
    /// Caught exceptions and dropped scripts, for a report. Not fatal.
    pub diagnostics: Vec<String>,
    /// The event was the person's own act: typing, a value picked or toggled, a click (mouse down
    /// or up, a link's or button's action), a reset, and the calculations after them. Its change
    /// is an edit. Any other's (the document or a page opening or closing, a timer, focus moving,
    /// the pointer passing, a save or print) is the document's own: an edit only with the person's
    /// unsaved edits, and on a document with none the host takes it as the document as it is
    /// (its clean point). What a script sets `this.dirty` to changes neither.
    pub user: bool,
    /// The event began with a direct person click: a push button, a link's or widget's script, or
    /// a mouse down or up. Automatic and non-click triggers (opening, timers, focus, typing, a
    /// toggle, a reset or a calculation) are false, so a submit they ask for is never silent.
    pub user_initiated: bool,
}

impl JsOutcome {
    fn unfinished() -> JsOutcome {
        JsOutcome {
            complete: false,
            converged: true,
            ..JsOutcome::default()
        }
    }
}

/// A text field's keystroke result: whether the change was accepted, and the text and selection
/// the caller should show.
#[derive(Clone, Debug, Default)]
pub struct KeystrokeOutcome {
    pub accepted: bool,
    pub text: String,
    pub sel_start: usize,
    pub sel_end: usize,
    pub js: JsOutcome,
}

/// A session's whole mutable world while scripts run. Shared with the host bridges by `Rc`; a
/// bridge borrows it only for the length of its own work.
pub(crate) struct HostState {
    pub shadow: Shadow,
    pub readonly: bool,
    pub effects: Vec<ActionEffect>,
    pub pending: Vec<(u32, HostPrompt)>,
    pub answers: BTreeMap<u32, PromptAnswer>,
    pub asked: u32,
    pub paused: bool,
    pub now: i64,
    pub seed: u64,
    pub random_counter: u64,
    pub diagnostics: Vec<String>,
    pub doc_root: Option<Root>,
    pub bundle_root: Option<Root>,
    pub handlers_root: Option<Root>,
    pub by_key: std::collections::HashMap<(u8, u32, u8), usize>,
    pub calc_running: bool,
    pub converged: bool,
    pub info: std::collections::HashMap<&'static str, String>,
    pub pages: usize,
    pub page: usize,
    /// The document's optional content groups, as `this.getOCGs()` sees them.
    pub ocgs: Vec<OcgViewState>,
    /// Whether `ocgs` was read from the document (a host with no viewer) or a host's live view.
    pub ocgs_loaded: bool,
    pub page_size: [f64; 2],
    pub file_size: u64,
    pub goto_name: Option<String>,
    pub commit: Option<(bool, String, usize, usize)>,
    /// The host's word on the person's unsaved changes (`DocViewState::unsaved`), and whether this
    /// event is theirs: what `this.dirty` reads.
    pub unsaved: bool,
    pub user: bool,
    /// The document scripts' labels, by the index the bundle's `catch` reports.
    pub script_labels: Vec<String>,
    /// The functions `eval` compiled, by their scope's names and text (`dispatch::eval`).
    pub eval_cache: std::collections::HashMap<String, Root>,
    /// What they took: their prepared code and keys, in bytes.
    pub eval_bytes: usize,
    /// The names the VM has as globals, as evaluated code needs them (`dispatch::eval_globals`).
    pub eval_globals: Option<Rc<std::collections::BTreeSet<String>>>,
}

pub(crate) type Key = (u8, u32, u8);

/// The borrow of the VM one dispatch gets.
pub(crate) struct Rt<'a, 'b> {
    pub ctx: &'a mut psychoscript::HostCtx<'b>,
    pub state: &'a Rc<RefCell<HostState>>,
}

/// One document's scripts.
pub struct JsSession {
    live: Option<LiveSession>,
    state: Rc<RefCell<HostState>>,
    bundle: Option<Bundle>,
    module: Option<CompiledModule>,
    synced: (u64, usize),
    poisoned: bool,
    diagnostics: Vec<String>,
    /// The shadow as it was before an event that paused; the next call for that event starts here.
    paused_shadow: Option<Shadow>,
}

impl JsSession {
    /// Prepare a session for `doc`: reads the form once, starts no VM.
    pub fn new(doc: &EditDoc) -> reader_core::Result<JsSession> {
        let shadow = Shadow::from_doc(doc);
        let readonly = forms::certification(doc) == Some(1);
        Ok(JsSession {
            live: None,
            state: Rc::new(RefCell::new(HostState {
                shadow,
                readonly,
                effects: Vec::new(),
                pending: Vec::new(),
                answers: BTreeMap::new(),
                asked: 0,
                paused: false,
                now: 0,
                seed: 0,
                random_counter: 0,
                diagnostics: Vec::new(),
                doc_root: None,
                bundle_root: None,
                handlers_root: None,
                by_key: std::collections::HashMap::new(),
                calc_running: false,
                converged: true,
                info: std::collections::HashMap::new(),
                pages: doc.page_count(),
                page: 0,
                ocgs: Vec::new(),
                ocgs_loaded: false,
                page_size: [612.0, 792.0],
                file_size: 0,
                goto_name: None,
                commit: None,
                unsaved: false,
                user: false,
                script_labels: Vec::new(),
                eval_cache: std::collections::HashMap::new(),
                eval_bytes: 0,
                eval_globals: None,
            })),
            bundle: None,
            module: None,
            synced: (doc.revision(), doc.history().len()),
            poisoned: false,
            diagnostics: Vec::new(),
            paused_shadow: None,
        })
    }

    /// Whether a fatal VM limit ended this session. Ordinary script exceptions are caught and do
    /// not poison it.
    pub fn is_poisoned(&self) -> bool {
        self.poisoned
    }

    /// Everything dropped or caught so far.
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// A field's read-only flag and its options as the scripts left them (an opening script may
    /// unlock a field or fill a list). `None` for a field the session doesn't know.
    pub fn field_state(&self, name: &str) -> Option<(bool, Vec<(String, String)>)> {
        let st = self.state.borrow();
        let field = &st.shadow.fields[st.shadow.find(name)?];
        Some((field.readonly, field.options.clone()))
    }

    /// Whether the document is certified read-only (`/DocMDP /P = 1`).
    pub fn is_read_only(&self) -> bool {
        self.state.borrow().readonly
    }

    // ---- document lifecycle ----

    pub fn open(
        &mut self,
        doc: &EditDoc,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        // The document scripts ran before this event's body if it is the session's first (`run`);
        // they never run twice.
        self.run(doc, host, answers, false, false, |rt| {
            let _ = dispatch::run(
                rt.ctx,
                rt.state,
                dispatch::catalog_key(Trigger::OpenAction),
                &Spec::new("Open", Target::Doc),
            );
            dispatch::page_open(rt.ctx, rt.state, 0);
            let all: Vec<usize> = (0..rt.state.borrow().shadow.len()).collect();
            dispatch::format_fields(rt.ctx, rt.state, &all);
            Ok(())
        })
    }

    pub fn page_open(
        &mut self,
        doc: &EditDoc,
        page: usize,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.run(doc, host, answers, false, false, move |rt| {
            {
                let mut st = rt.state.borrow_mut();
                st.page = page.min(st.pages.saturating_sub(1));
            }
            dispatch::page_open(rt.ctx, rt.state, page);
            Ok(())
        })
    }

    pub fn page_close(
        &mut self,
        doc: &EditDoc,
        page: usize,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.run(doc, host, answers, false, false, move |rt| {
            dispatch::page_close(rt.ctx, rt.state, page);
            Ok(())
        })
    }


    /// A link's or widget's JavaScript action (`/S /JavaScript`): its source runs with the
    /// document as `this` and a Mouse Up event of type Link, then the /CO cascade formats what
    /// it wrote.
    pub fn run_script(
        &mut self,
        doc: &EditDoc,
        source: &str,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        if source.trim().is_empty() {
            return JsOutcome {
                complete: true,
                converged: true,
                user_initiated: true,
                ..JsOutcome::default()
            };
        }
        let source = source.to_string();
        self.run(doc, host, answers, true, true, move |rt| {
            dispatch::run_source(rt.ctx, rt.state, &source)?;
            let (touched, value_touched) = {
                let st = rt.state.borrow();
                (st.shadow.touched.iter().any(|t| *t), st.shadow.value_touched)
            };
            if value_touched {
                dispatch::calculate(rt.ctx, rt.state);
            }
            if touched {
                dispatch::format_touched(rt.ctx, rt.state);
            }
            Ok(())
        })
    }
    pub fn will_save(
        &mut self,
        doc: &EditDoc,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.document_event(doc, Trigger::DocWillSave, "WillSave", host, answers)
    }

    pub fn did_save(
        &mut self,
        doc: &EditDoc,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.document_event(doc, Trigger::DocDidSave, "DidSave", host, answers)
    }

    pub fn will_print(
        &mut self,
        doc: &EditDoc,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.document_event(doc, Trigger::DocWillPrint, "WillPrint", host, answers)
    }

    pub fn did_print(
        &mut self,
        doc: &EditDoc,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.document_event(doc, Trigger::DocDidPrint, "DidPrint", host, answers)
    }

    pub fn will_close(
        &mut self,
        doc: &EditDoc,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        let outcome = self.document_event(doc, Trigger::DocWillClose, "WillClose", host, answers);
        // A closed document has no timers and no further events.
        self.paused_shadow = None;
        outcome
    }

    fn document_event(
        &mut self,
        doc: &EditDoc,
        trigger: Trigger,
        name: &'static str,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.run(doc, host, answers, false, false, move |rt| {
            let _ = dispatch::run(
                rt.ctx,
                rt.state,
                dispatch::catalog_key(trigger),
                &Spec::new(name, Target::Doc),
            );
            Ok(())
        })
    }

    // ---- fields ----

    pub fn focus(
        &mut self,
        doc: &EditDoc,
        field: &str,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.field_event(doc, field, Trigger::Focus, "Focus", host, answers)
    }

    pub fn blur(
        &mut self,
        doc: &EditDoc,
        field: &str,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.field_event(doc, field, Trigger::Blur, "Blur", host, answers)
    }

    pub fn mouse_enter(
        &mut self,
        doc: &EditDoc,
        field: &str,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.field_event(
            doc,
            field,
            Trigger::MouseEnter,
            "Mouse Enter",
            host,
            answers,
        )
    }

    pub fn mouse_exit(
        &mut self,
        doc: &EditDoc,
        field: &str,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.field_event(doc, field, Trigger::MouseExit, "Mouse Exit", host, answers)
    }

    pub fn mouse_down(
        &mut self,
        doc: &EditDoc,
        field: &str,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.field_event(doc, field, Trigger::MouseDown, "Mouse Down", host, answers)
    }

    pub fn mouse_up(
        &mut self,
        doc: &EditDoc,
        field: &str,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.field_event(doc, field, Trigger::MouseUp, "Mouse Up", host, answers)
    }

    fn field_event(
        &mut self,
        doc: &EditDoc,
        field: &str,
        trigger: Trigger,
        name: &'static str,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        let field = field.to_string();
        // A press is the person's act; focus moving or the pointer passing isn't a change of theirs.
        // Only a click is user-initiated: focus and the pointer passing are not.
        let user = matches!(trigger, Trigger::MouseDown | Trigger::MouseUp);
        let user_initiated = matches!(trigger, Trigger::MouseDown | Trigger::MouseUp);
        self.run(doc, host, answers, user, user_initiated, move |rt| {
            let Some(index) = rt.state.borrow().shadow.find(&field) else {
                return Ok(());
            };
            dispatch::widget_event(rt.ctx, rt.state, index, trigger, name);
            Ok(())
        })
    }
    /// One keystroke (`willCommit = false`): whether it was accepted, and the text and selection
    /// the caller should show.
    #[allow(clippy::too_many_arguments)]
    pub fn keystroke(
        &mut self,
        doc: &EditDoc,
        field: &str,
        text: &str,
        change: &str,
        sel_start: usize,
        sel_end: usize,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> KeystrokeOutcome {
        let field = field.to_string();
        let text = text.to_string();
        let fallback = text.clone();
        let change = change.to_string();
        let js = self.run(doc, host, answers, true, false, move |rt| {
            let Some(index) = rt.state.borrow().shadow.find(&field) else {
                return Ok(());
            };
            let (id, name, kind) = {
                let st = rt.state.borrow();
                let field = &st.shadow.fields[index];
                (field.field.num, field.name.clone(), field.kind.clone())
            };
            let mut spec = Spec::new("Keystroke", Target::Field(name)).value(text.clone());
            spec.change = change.clone();
            spec.sel_start = sel_start as i64;
            spec.sel_end = sel_end as i64;
            spec.key_down = true;
            if let Some(ran) = dispatch::run(
                rt.ctx,
                rt.state,
                dispatch::field_key(id, Trigger::Keystroke),
                &spec,
            ) && !ran.rc
            {
                rt.state.borrow_mut().commit = Some((false, text.clone(), sel_start, sel_end));
                return Ok(());
            }
            let merged = merge(&text, &change, sel_start, sel_end);
            let _ = kind;
            let end = sel_start + change.len();
            rt.state.borrow_mut().commit = Some((true, merged, end, end));
            Ok(())
        });
        let (accepted, value, start, end) = self
            .state
            .borrow()
            .commit
            .clone()
            .unwrap_or((true, fallback, sel_start, sel_end));
        KeystrokeOutcome {
            accepted,
            text: value,
            sel_start: start,
            sel_end: end,
            js,
        }
    }

    /// Commit an edited text field: `K(willCommit)`, `V`, the value, the `/CO` cascade and `F`.
    pub fn commit_text(
        &mut self,
        doc: &EditDoc,
        field: &str,
        text: &str,
        commit_key: i64,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> KeystrokeOutcome {
        let field = field.to_string();
        let text = text.to_string();
        let fallback = text.clone();
        let js = self.run(doc, host, answers, true, false, move |rt| {
            let Some(index) = rt.state.borrow().shadow.find(&field) else {
                rt.state.borrow_mut().diagnostics.push(format!("no form field named {field:?}"));
                return Ok(());
            };
            if rt.state.borrow().readonly {
                rt.state.borrow_mut().diagnostics.push("NotAllowedError: this document is certified read-only; its fields cannot change.".to_string());
                rt.state.borrow_mut().commit = Some((false, text.clone(), 0, 0));
                return Ok(());
            }
            let (id, name) = {
                let st = rt.state.borrow();
                let field = &st.shadow.fields[index];
                (field.field.num, field.name.clone())
            };
            let mut value = text.clone();
            let mut spec = Spec::new("Keystroke", Target::Field(name.clone())).value(value.clone());
            spec.will_commit = true;
            spec.commit_key = commit_key;
            spec.key_down = true;
            if let Some(ran) = dispatch::run(rt.ctx, rt.state, dispatch::field_key(id, Trigger::Keystroke), &spec) {
                if !ran.rc {
                    let message = rejection_message(rt.state);
                    rt.state.borrow_mut().effects.push(ActionEffect::FieldError { field: name.clone(), message });
                    rt.state.borrow_mut().commit = Some((false, text.clone(), 0, 0));
                    return Ok(());
                }
                value = ran.value;
            }
            let mut spec = Spec::new("Validate", Target::Field(name.clone())).value(value.clone());
            spec.key_down = true;
            if let Some(ran) = dispatch::run(rt.ctx, rt.state, dispatch::field_key(id, Trigger::Validate), &spec) {
                if !ran.rc {
                    let message = rejection_message(rt.state);
                    rt.state.borrow_mut().effects.push(ActionEffect::FieldError { field: name.clone(), message });
                    rt.state.borrow_mut().commit = Some((false, text.clone(), 0, 0));
                    return Ok(());
                }
                value = ran.value;
            }
            let kind = {
                let st = rt.state.borrow();
                st.shadow.fields[index].kind.clone()
            };
            commit_value(rt, index, &kind, &value);
            if matches!(kind, Kind::Check | Kind::Radio) {
                run_button_action(rt, index, &name, value.clone());
            }
            dispatch::calculate(rt.ctx, rt.state);
            dispatch::format_fields(rt.ctx, rt.state, &[index]);
            dispatch::format_touched(rt.ctx, rt.state);
            let len = value.chars().count();
            rt.state.borrow_mut().commit = Some((true, value, len, len));
            Ok(())
        });
        let (accepted, value, start, end) = self
            .state
            .borrow()
            .commit
            .clone()
            // Never reached the commit (no such field, or the event paused or hit a limit): nothing
            // was taken.
            .unwrap_or((false, fallback, 0, 0));
        KeystrokeOutcome {
            accepted,
            text: value,
            sel_start: start,
            sel_end: end,
            js,
        }
    }

    /// Toggle a check box or radio group (`V`, then the value, `/CO`, `F`).
    pub fn toggle_button(
        &mut self,
        doc: &EditDoc,
        field: &str,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        let field = field.to_string();
        self.run(doc, host, answers, true, false, move |rt| {
            let Some(index) = rt.state.borrow().shadow.find(&field) else { return Ok(()) };
            if rt.state.borrow().readonly {
                rt.state.borrow_mut().diagnostics.push("NotAllowedError: this document is certified read-only; its fields cannot change.".to_string());
                return Ok(());
            }
            let (id, name, value, on_states) = {
                let st = rt.state.borrow();
                let field = &st.shadow.fields[index];
                (field.field.num, field.name.clone(), field.value.clone(), field.on_states.clone())
            };
            let target = match &value {
                Value::On(Some(_)) => None,
                _ => on_states.first().cloned(),
            };
            let text = target.clone().unwrap_or_else(|| "Off".to_string());
            let mut spec = Spec::new("Validate", Target::Field(name.clone())).value(text.clone());
            spec.key_down = true;
            if let Some(ran) = dispatch::run(rt.ctx, rt.state, dispatch::field_key(id, Trigger::Validate), &spec)
                && !ran.rc
            {
                return Ok(());
            }
            rt.state.borrow_mut().shadow.set_value(index, Value::On(target));
            run_button_action(rt, index, &name, text.clone());
            dispatch::calculate(rt.ctx, rt.state);
            dispatch::format_fields(rt.ctx, rt.state, &[index]);
            dispatch::format_touched(rt.ctx, rt.state);
            Ok(())
        })
    }

    /// Choose items in a combo or list box by their option indices.
    pub fn select_choice(
        &mut self,
        doc: &EditDoc,
        field: &str,
        indices: &[usize],
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.select_choice_checked(doc, field, indices, host, answers).0
    }

    /// Choose items in a combo or list box, returning both the script outcome and whether the
    /// selection was accepted (`false` when read-only or rejected by `Validate` setting
    /// `event.rc = false`).
    pub fn select_choice_checked(
        &mut self,
        doc: &EditDoc,
        field: &str,
        indices: &[usize],
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> (JsOutcome, bool) {
        let field = field.to_string();
        let indices = indices.to_vec();
        let js = self.run(doc, host, answers, true, false, move |rt| {
            let Some(index) = rt.state.borrow().shadow.find(&field) else {
                rt.state.borrow_mut().commit = Some((false, String::new(), 0, 0));
                return Ok(());
            };
            if rt.state.borrow().readonly {
                rt.state.borrow_mut().diagnostics.push("NotAllowedError: this document is certified read-only; its fields cannot change.".to_string());
                rt.state.borrow_mut().commit = Some((false, String::new(), 0, 0));
                return Ok(());
            }
            let (id, name, options) = {
                let st = rt.state.borrow();
                let field = &st.shadow.fields[index];
                (field.field.num, field.name.clone(), field.options.clone())
            };
            if let Some(&missing) = indices.iter().find(|&&i| i >= options.len()) {
                rt.state.borrow_mut().diagnostics.push(format!("{name} has no option {missing}"));
                rt.state.borrow_mut().commit = Some((false, String::new(), 0, 0));
                return Ok(());
            }
            let chosen: Vec<String> = indices.iter().filter_map(|&i| options.get(i).map(|(e, _)| e.clone())).collect();
            let text = chosen.join(",");
            let mut spec = Spec::new("Validate", Target::Field(name.clone())).value(text.clone());
            spec.key_down = true;
            if let Some(ran) = dispatch::run(rt.ctx, rt.state, dispatch::field_key(id, Trigger::Validate), &spec)
                && !ran.rc
            {
                let message = rejection_message(rt.state);
                rt.state.borrow_mut().effects.push(ActionEffect::FieldError { field: name, message });
                rt.state.borrow_mut().commit = Some((false, text, 0, 0));
                return Ok(());
            }
            rt.state.borrow_mut().shadow.set_value(index, Value::Choice(chosen));
            {
                let mut st = rt.state.borrow_mut();
                st.shadow.fields[index].selected = indices.clone();
            }
            dispatch::calculate(rt.ctx, rt.state);
            dispatch::format_fields(rt.ctx, rt.state, &[index]);
            let len = text.chars().count();
            rt.state.borrow_mut().commit = Some((true, text, len, len));
            Ok(())
        });
        let accepted = self.state.borrow().commit.as_ref().is_some_and(|(ok, _, _, _)| *ok);
        (js, accepted)
    }

    /// A push button's click: `D`, then its action (`/A` wins over `/AA /U`), then a calculation
    /// if the script changed anything.
    pub fn click_pushbutton(
        &mut self,
        doc: &EditDoc,
        field: &str,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        let field = field.to_string();
        self.run(doc, host, answers, true, true, move |rt| {
            let Some(index) = rt.state.borrow().shadow.find(&field) else {
                return Ok(());
            };
            let (widget, name, id, value) = {
                let st = rt.state.borrow();
                let field = &st.shadow.fields[index];
                (
                    field.widgets.first().copied(),
                    field.name.clone(),
                    field.field.num,
                    field.text(),
                )
            };
            let down = match widget {
                Some(w) => dispatch::annotation_key(w.num, Trigger::MouseDown),
                None => dispatch::field_key(id, Trigger::MouseDown),
            };
            let _ = dispatch::run(
                rt.ctx,
                rt.state,
                down,
                &Spec::new("Mouse Down", Target::Field(name.clone())).value(value.clone()),
            );
            let action = widget.map(|w| dispatch::annotation_key(w.num, Trigger::Action));
            let ran_action = action.and_then(|key| {
                dispatch::run(
                    rt.ctx,
                    rt.state,
                    key,
                    &Spec::new("Action", Target::Field(name.clone())).value(value.clone()),
                )
            });
            if ran_action.is_none() {
                let up = match widget {
                    Some(w) => dispatch::annotation_key(w.num, Trigger::MouseUp),
                    None => dispatch::field_key(id, Trigger::MouseUp),
                };
                let _ = dispatch::run(
                    rt.ctx,
                    rt.state,
                    up,
                    &Spec::new("Mouse Up", Target::Field(name)).value(value),
                );
            }
            let (touched, value_touched) = {
                let st = rt.state.borrow();
                (st.shadow.touched.iter().any(|t| *t), st.shadow.value_touched)
            };
            if value_touched {
                dispatch::calculate(rt.ctx, rt.state);
            }
            if touched {
                dispatch::format_touched(rt.ctx, rt.state);
            }
            Ok(())
        })
    }

    // ---- calculations, reset and timers ----

    pub fn calculate_now(
        &mut self,
        doc: &EditDoc,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.run(doc, host, answers, true, false, |rt| {
            dispatch::calculate(rt.ctx, rt.state);
            Ok(())
        })
    }

    pub fn reset_form(
        &mut self,
        doc: &EditDoc,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.run(doc, host, answers, true, false, |rt| {
            dispatch::reset_document(rt.ctx, rt.state);
            Ok(())
        })
    }

    /// A `ResetForm` action's reset: the named fields put back at their defaults (every field but
    /// them when `exclude`; every field when none is named), then one calculation.
    pub fn reset_fields(
        &mut self,
        doc: &EditDoc,
        fields: &[String],
        exclude: bool,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        let fields = fields.to_vec();
        self.run(doc, host, answers, true, false, move |rt| {
            let only = if fields.is_empty() {
                None
            } else if exclude {
                let st = rt.state.borrow();
                Some(st.shadow.fields.iter().map(|f| f.name.clone()).filter(|n| !fields.contains(n)).collect())
            } else {
                Some(fields.clone())
            };
            if dispatch::reset_fields(rt.ctx, rt.state, only).is_ok() {
                dispatch::calculate(rt.ctx, rt.state);
            }
            Ok(())
        })
    }

    /// The timers a document has armed: `(id, due epoch ms)`, earliest first.
    pub fn pending_timers(&mut self) -> Vec<(u32, i64)> {
        let Some(live) = self.live.as_mut() else {
            return Vec::new();
        };
        let result = live.enter_with(&limits::event(), |ctx| {
            let Ok(list) = ctx.get_global("__timers") else {
                return Vec::new();
            };
            let Ok(items) = ctx.call(list, psychoscript::Val::undefined(), &[]) else {
                return Vec::new();
            };
            let mut out = Vec::new();
            let mut i = 0u32;
            while let Ok(item) = ctx.get_index(items, i) {
                if item.is_undefined() {
                    break;
                }
                let id = ctx
                    .get(item, "id")
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as u32;
                let at = ctx
                    .get(item, "at")
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as i64;
                out.push((id, at));
                i += 1;
            }
            out.sort_by_key(|(_, at)| *at);
            out
        });
        result.unwrap_or_default()
    }

    pub fn fire_timer(
        &mut self,
        id: u32,
        doc: &EditDoc,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
    ) -> JsOutcome {
        self.run(doc, host, answers, false, false, move |rt| {
            let Ok(fire) = rt.ctx.get_global("__fireTimer") else {
                return Ok(());
            };
            let _ = rt.ctx.call(
                fire,
                psychoscript::Val::undefined(),
                &[psychoscript::Val::num(id as f64)],
            );
            Ok(())
        })
    }

    // ---- the one runner ----

    fn run<F>(
        &mut self,
        doc: &EditDoc,
        host: &mut dyn ActionHost,
        answers: &PromptAnswers,
        user: bool,
        user_initiated: bool,
        body: F,
    ) -> JsOutcome
    where
        F: Fn(&mut Rt<'_, '_>) -> Result<(), String>,
    {
        if self.poisoned {
            return JsOutcome {
                complete: false,
                diagnostics: self.diagnostics.clone(),
                ..JsOutcome::default()
            };
        }
        self.sync(doc);
        if let Err(message) = self.ensure_live(doc) {
            self.diagnostics.push(message);
            return JsOutcome {
                complete: false,
                diagnostics: self.diagnostics.clone(),
                ..JsOutcome::default()
            };
        }
        if let Err(message) = self.ensure_bundle(doc) {
            self.diagnostics.push(message);
            return JsOutcome {
                complete: false,
                diagnostics: self.diagnostics.clone(),
                ..JsOutcome::default()
            };
        }
        {
            let mut st = self.state.borrow_mut();
            st.by_key = self
                .bundle
                .as_ref()
                .map(|b| b.by_key.clone())
                .unwrap_or_default();
            st.readonly = forms::certification(doc) == Some(1);
            st.commit = None;
        }
        // The host's live view: the page on screen, the page count now, and its layers. A headless
        // host reports no pages and no groups: a script-set page stays, and the document's own
        // OCGs are read once below.
        let view = host.doc_view();
        {
            let mut st = self.state.borrow_mut();
            (st.unsaved, st.user) = (view.unsaved, user);
            st.pages = doc.page_count();
            if view.num_pages > 0 {
                st.pages = view.num_pages;
            }
            st.page = st.page.min(st.pages.saturating_sub(1));
            if view.num_pages > 0 {
                st.page = view.page.min(st.pages.saturating_sub(1));
            }
            if !view.ocgs.is_empty() {
                st.ocgs = view.ocgs.clone();
                st.ocgs_loaded = true;
            } else if !st.ocgs_loaded {
                st.ocgs = ocgs_from_doc(doc);
                st.ocgs_loaded = true;
            }
        }
        let mut answers_now = answers.0.clone();
        let snapshot = match self.paused_shadow.take() {
            Some(snapshot) => snapshot,
            None => {
                let now = host.now_epoch_ms();
                let seed = host.random_f64().to_bits();
                let mut st = self.state.borrow_mut();
                st.now = now;
                st.seed = seed;
                st.shadow.clone()
            }
        };

        let mut attempts = 0usize;
        loop {
            {
                let mut st = self.state.borrow_mut();
                st.answers = answers_now.clone();
                st.shadow = snapshot.clone();
                st.shadow.clear_touched();
                st.paused = false;
                st.pending.clear();
                st.effects.clear();
                st.diagnostics.clear();
                st.random_counter = 0;
                st.converged = true;
                st.asked = 0;
                st.commit = None;
                st.goto_name = None;
            }
            let state = Rc::clone(&self.state);
            let live = self.live.as_mut().expect("ensured above");
            // The document scripts run before the session's first event, whatever it is, with the
            // opening budget. Their failing never stops the event: its value is still committed,
            // as with no scripts.
            let first = state.borrow().handlers_root.is_none();
            let budget = if first { limits::open() } else { limits::event() };
            let result = live.enter_with(&budget, |ctx| {
                let mut rt = Rt { ctx, state: &state };
                if first && let Err(message) = dispatch::start_document(rt.ctx, rt.state) {
                    rt.state.borrow_mut().diagnostics.push(message);
                }
                body(&mut rt)
            });
            let mut fatal = false;
            match result {
                Ok(Ok(())) => {}
                Ok(Err(message)) => state.borrow_mut().diagnostics.push(message),
                Err(diagnostic) => {
                    let kind = diagnostic.kind.clone();
                    fatal = matches!(
                        kind,
                        DiagnosticKind::TimeoutExceeded
                            | DiagnosticKind::SliceExceeded
                            | DiagnosticKind::MemoryLimitExceeded
                            | DiagnosticKind::StepExceeded
                    );
                    state
                        .borrow_mut()
                        .diagnostics
                        .push(diagnostic.message_lossy());
                }
            }
            if self.live.as_ref().is_some_and(|live| live.is_fatal()) {
                fatal = true;
            }
            if fatal {
                // Nothing of the event is kept: no commit, and the shadow as it was.
                {
                    let mut st = state.borrow_mut();
                    st.commit = None;
                    st.shadow = snapshot.clone();
                }
                self.poisoned = true;
                let messages = state.borrow().diagnostics.clone();
                self.diagnostics.extend(messages.iter().cloned());
                let mut outcome = JsOutcome::unfinished();
                outcome.diagnostics = self.diagnostics.clone();
                return outcome;
            }

            let paused = state.borrow().paused;
            if paused {
                // A paused event's document scripts went on with a placeholder answer: when this
                // event started them, they start again on the replay, with the real one, and
                // ask their questions in the same order.
                if first {
                    state.borrow_mut().handlers_root = None;
                }
                state.borrow_mut().commit = None;
                let pending = state.borrow().pending.clone();
                let mut progress = false;
                for (id, prompt) in &pending {
                    if let Some(answer) = host.resolve_prompt(*id, prompt) {
                        answers_now.insert(*id, answer);
                        progress = true;
                    }
                }
                if !progress || attempts >= 64 {
                    // The document was never touched; put the shadow back too, so an observer
                    // sees exactly the pre-event state until the replay.
                    state.borrow_mut().shadow = snapshot.clone();
                    self.paused_shadow = Some(snapshot);
                    let mut outcome = JsOutcome::unfinished();
                    outcome.pending = pending;
                    return outcome;
                }
                attempts += 1;
                continue;
            }

            let (changes, effects, diags, converged, goto) = {
                let st = state.borrow();
                (
                    st.shadow.diff(&snapshot),
                    st.effects.clone(),
                    st.diagnostics.clone(),
                    st.converged,
                    st.goto_name.clone(),
                )
            };
            self.diagnostics.extend(diags.iter().cloned());
            let mut effects = effects;
            if let Some(name) = goto {
                match resolve_dest(doc, &name) {
                    Some(page) => effects.push(ActionEffect::GoTo { page, top: None }),
                    None => self
                        .diagnostics
                        .push(format!("gotoNamedDest: no destination named {name}")),
                }
            }
            let op = if changes.is_empty() {
                None
            } else {
                Some(Op::UpdateForm {
                    changes,
                    clear_need_appearances: false,
                })
            };
            return JsOutcome {
                complete: true,
                pending: Vec::new(),
                op,
                effects,
                converged,
                diagnostics: diags,
                user,
                user_initiated,
            };
        }
    }

    fn sync(&mut self, doc: &EditDoc) {
        let mark = (doc.revision(), doc.history().len());
        if mark != self.synced {
            self.state.borrow_mut().shadow.resync(doc);
            self.synced = mark;
        }
        // Pages can be inserted or deleted: `this.numPages` is the count now, and the current
        // page stays inside it.
        let mut st = self.state.borrow_mut();
        st.pages = doc.page_count();
        if st.pages > 0 {
            st.page = st.page.min(st.pages - 1);
        }
    }

    fn ensure_live(&mut self, doc: &EditDoc) -> Result<(), String> {
        if self.live.is_some() {
            return Ok(());
        }
        let runtime = crate::runtime();
        let prelude = crate::prelude_module().ok_or_else(|| {
            crate::prelude_error().map_or_else(
                || "the JavaScript prelude did not compile for this build".to_string(),
                |error| format!("the JavaScript prelude did not compile for this build: {error}"),
            )
        })?;
        let mut live = runtime
            .live_session("0", &ProgramOptions::new())
            .map_err(|d| d.message_lossy())?;
        let state = Rc::clone(&self.state);
        let info = host_info(doc);
        let xfa_with_fields = has_xfa(doc) && !self.state.borrow().shadow.fields.is_empty();
        let result = live.enter_with(&limits::open(), |ctx| {
            dispatch::install(ctx, &state, info)?;
            let exports = ctx
                .eval_compiled(prelude)
                .map_err(|thrown| ctx.format_val(thrown))?;
            let mut pairs: Vec<(String, psychoscript::Val<'_>)> = Vec::new();
            ctx.for_each_own(exports, |name, value| {
                pairs.push((name.to_string(), value));
                Ok(())
            })
            .map_err(|_| "the prelude's exports could not be read".to_string())?;
            for (name, value) in pairs {
                let _ = ctx.set_global(&name, value);
            }
            // A form with both an XFA form and an AcroForm (every current IRS form) opens with a
            // version check: with no `xfa_installed`, or an `xfa_version` below 2.8, it alerts that
            // the form needs a newer viewer before anything else. This viewer shows the AcroForm,
            // which works, so the check gets the answer an XFA viewer gives. An XFA-only form
            // (nothing to fill here) keeps its warning.
            if xfa_with_fields {
                let _ = ctx.set_global("xfa_installed", psychoscript::Val::bool(true));
                let _ = ctx.set_global("xfa_version", psychoscript::Val::num(3.3));
                // The document is the scripts' global object: `this.xfa_installed` too.
                if let Ok(doc) = ctx.get_global("doc") {
                    let _ = ctx.set(doc, "xfa_installed", psychoscript::Val::bool(true));
                    let _ = ctx.set(doc, "xfa_version", psychoscript::Val::num(3.3));
                }
            }
            let doc = ctx
                .get_global("doc")
                .map_err(|_| "the prelude published no document".to_string())?;
            let root = ctx
                .root(doc)
                .ok_or_else(|| "the document object could not be pinned".to_string())?;
            state.borrow_mut().doc_root = Some(root);
            Ok(())
        });
        match result {
            Ok(Ok(())) => {}
            Ok(Err(message)) => return Err(message),
            Err(diagnostic) => return Err(diagnostic.message_lossy()),
        }
        self.live = Some(live);
        Ok(())
    }

    fn ensure_bundle(&mut self, doc: &EditDoc) -> Result<(), String> {
        if self.module.is_some() {
            return Ok(());
        }
        let runtime = crate::runtime();
        let actions = reader_ops::action::document_actions(doc);
        let live = self.live.as_mut().ok_or("the VM is not running")?;
        let members = live.enter_with(&limits::open(), doc_members).unwrap_or_default();
        let bundle = bundle::build(runtime, &actions, &members);
        if !bundle.removed.is_empty() {
            self.diagnostics.extend(bundle.removed.iter().cloned());
        }
        let module = runtime
            .compile_module(&bundle.source, "document")
            .map_err(|d| d.message_lossy())?;
        self.state.borrow_mut().script_labels = bundle.labels.clone();
        let state = Rc::clone(&self.state);
        let result = live.enter_with(&limits::open(), |ctx| {
            let function = ctx
                .eval_compiled(&module)
                .map_err(|thrown| ctx.format_val(thrown))?;
            let root = ctx
                .root(function)
                .ok_or_else(|| "the document module could not be pinned".to_string())?;
            state.borrow_mut().bundle_root = Some(root);
            Ok(())
        });
        match result {
            Ok(Ok(())) => {}
            Ok(Err(message)) => return Err(message),
            Err(diagnostic) => return Err(diagnostic.message_lossy()),
        }
        self.module = Some(module);
        self.bundle = Some(bundle);
        Ok(())
    }
}

/// The names the document object has (`__docMembers`): its API, which no document global rebinds.
fn doc_members(ctx: &mut psychoscript::HostCtx<'_>) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    let Ok(list) = ctx.get_global("__docMembers") else { return out };
    let Ok(names) = ctx.call(list, psychoscript::Val::undefined(), &[]) else { return out };
    let mut i = 0u32;
    while let Ok(name) = ctx.get_index(names, i) {
        if name.is_undefined() {
            break;
        }
        if let Some(text) = ctx.text(name) {
            out.insert(text.into_owned());
        }
        i += 1;
    }
    out
}

/// Whether the document's AcroForm carries an XFA form too.
fn has_xfa(doc: &EditDoc) -> bool {
    let Some(catalog) = doc.catalog() else { return false };
    let Some(form) = catalog.get(b"AcroForm").map(|f| doc.resolve(f)) else { return false };
    form.as_dict().is_some_and(|form| form.get(b"XFA").is_some())
}

fn rejection_message(state: &Rc<RefCell<HostState>>) -> String {
    state
        .borrow()
        .diagnostics
        .last()
        .cloned()
        .unwrap_or_else(|| "The value entered does not match the format of the field.".to_string())
}

fn merge(text: &str, change: &str, sel_start: usize, sel_end: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let start = sel_start.min(chars.len());
    let end = sel_end.min(chars.len()).max(start);
    let mut out = String::with_capacity(text.len() + change.len());
    out.extend(chars[..start].iter());
    out.push_str(change);
    out.extend(chars[end..].iter());
    out
}

/// Run a button widget's `/A`, else its `/AA /U`, after its value changed: the script sees the
/// new value (`this.getField("chk").value`, `isBoxChecked`). The caller calculates and formats
/// afterwards, so fields the script wrote are committed with the toggle.
fn run_button_action(rt: &mut Rt<'_, '_>, index: usize, name: &str, value: String) {
    // The widget that set this value (a radio group's clicked button), else the field's first.
    let (widget, id) = {
        let st = rt.state.borrow();
        match st.shadow.fields.get(index) {
            Some(f) => {
                let at = f.on_states.iter().position(|s| *s == value).unwrap_or(0);
                (f.widgets.get(at).copied(), f.field.num)
            }
            None => (None, 0),
        }
    };
    let Some(widget) = widget else { return };
    let ran = dispatch::run(
        rt.ctx,
        rt.state,
        dispatch::annotation_key(widget.num, Trigger::Action),
        &Spec::new("Action", Target::Field(name.to_string())).value(value.clone()),
    );
    if ran.is_none() {
        let ran = dispatch::run(
            rt.ctx,
            rt.state,
            dispatch::annotation_key(widget.num, Trigger::MouseUp),
            &Spec::new("Mouse Up", Target::Field(name.to_string())).value(value.clone()),
        );
        // A merged field and widget share the annotation id, but a split field's widget may
        // carry the trigger on the field dictionary: fall back to it, as a push button does.
        if ran.is_none() {
            let _ = dispatch::run(
                rt.ctx,
                rt.state,
                dispatch::field_key(id, Trigger::MouseUp),
                &Spec::new("Mouse Up", Target::Field(name.to_string())).value(value),
            );
        }
    }
}
fn commit_value(rt: &mut Rt<'_, '_>, index: usize, kind: &Kind, text: &str) {
    let value = match kind {
        Kind::Text { .. } => Value::Text(text.to_string()),
        Kind::Check | Kind::Radio => Value::On(if text.is_empty() || text == "Off" {
            None
        } else {
            Some(text.to_string())
        }),
        Kind::Combo { .. } | Kind::List { .. } => Value::Choice(if text.is_empty() {
            Vec::new()
        } else {
            text.split(',').map(|s| s.to_string()).collect()
        }),
        _ => return,
    };
    rt.state.borrow_mut().shadow.set_value(index, value);
}

/// A named destination's 0-based page: `/Dests`, the `/Names /Dests` tree, an explicit array or
/// a dictionary with `/D`.
fn resolve_dest(doc: &EditDoc, name: &str) -> Option<usize> {
    let catalog = doc.catalog()?;
    let key = name.as_bytes();
    let mut target = catalog
        .get(b"Dests")
        .and_then(|dests| match doc.resolve(dests) {
            reader_ops::pdf::Obj::Dict(dict) => dict.get(key).cloned(),
            _ => None,
        });
    if target.is_none()
        && let Some(tree) = catalog
            .get(b"Names")
            .map(|n| doc.resolve(n))
            .and_then(|n| n.as_dict().cloned())
            .and_then(|n| n.get(b"Dests").cloned())
    {
        target = reader_ops::pdf::names::walk_edit(doc, &tree)
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v);
    }
    let mut target = doc.resolve(&target?);
    for _ in 0..4 {
        target = match target {
            reader_ops::pdf::Obj::Array(items) => return page_of(doc, items.first()?),
            reader_ops::pdf::Obj::Dict(dict) => {
                let next = dict.get(b"D")?.clone();
                doc.resolve(&next)
            }
            reader_ops::pdf::Obj::Name(n) => {
                let dict = catalog
                    .get(b"Dests")
                    .map(|d| doc.resolve(d))
                    .and_then(|d| d.as_dict().cloned())?;
                doc.resolve(dict.get(&n)?)
            }
            _ => return None,
        };
    }
    None
}

fn page_of(doc: &EditDoc, object: &reader_ops::pdf::Obj) -> Option<usize> {
    let reference = match object {
        reader_ops::pdf::Obj::Ref(reference) => *reference,
        _ => return None,
    };
    (0..doc.page_count()).find(|&i| doc.page(i).ok() == Some(reference))
}

/// The document's optional content groups from its `/OCProperties` (a host with no viewer's live
/// layers): `/BaseState` decides the default, `/ON` and `/OFF` the exceptions, `/Locked` what an
/// action alone may toggle.
fn ocgs_from_doc(doc: &EditDoc) -> Vec<OcgViewState> {
    use reader_ops::pdf::Obj;
    let Some(cat) = doc.catalog() else { return Vec::new() };
    let Some(ocp) = cat.get(b"OCProperties").map(|o| doc.resolve(o)).and_then(|o| o.as_dict().cloned()) else {
        return Vec::new();
    };
    let Some(Obj::Array(list)) = ocp.get(b"OCGs").map(|o| doc.resolve(o)) else { return Vec::new() };
    let d = ocp.get(b"D").map(|o| doc.resolve(o)).and_then(|o| o.as_dict().cloned());
    let base_on = d
        .as_ref()
        .and_then(|d| d.get(b"BaseState"))
        .and_then(|o| doc.resolve(o).as_name().map(|n| n == b"ON"))
        .unwrap_or(true);
    let refs = |key: &[u8]| -> Vec<reader_ops::pdf::Ref> {
        let Some(d) = &d else { return Vec::new() };
        match d.get(key).map(|o| doc.resolve(o)) {
            Some(Obj::Array(a)) => a.iter().filter_map(|x| x.as_ref()).collect(),
            _ => Vec::new(),
        }
    };
    let (on, off, locked) = (refs(b"ON"), refs(b"OFF"), refs(b"Locked"));
    let mut out = Vec::new();
    for item in list {
        let Obj::Dict(ocg) = doc.resolve(&item) else { continue };
        let id = match item {
            Obj::Ref(r) => format!("{} {}", r.num, r.gn),
            _ => String::new(),
        };
        let name = ocg
            .get(b"Name")
            .map(|o| match doc.resolve(o) {
                Obj::Str(s) => reader_core::decode_text_raw(&s),
                Obj::Name(n) => String::from_utf8_lossy(&n).into_owned(),
                _ => String::new(),
            })
            .unwrap_or_default();
        let r = item.as_ref();
        let state = if base_on {
            !r.is_some_and(|r| off.contains(&r))
        } else {
            r.is_some_and(|r| on.contains(&r))
        };
        out.push(OcgViewState {
            id,
            name,
            state,
            init_state: state,
            locked: r.is_some_and(|r| locked.contains(&r)),
        });
    }
    out
}
fn host_info(doc: &EditDoc) -> HostInfo {
    let mut info = std::collections::HashMap::new();
    for key in [
        "title",
        "author",
        "subject",
        "keywords",
        "creator",
        "producer",
        "creationdate",
        "moddate",
    ] {
        info.insert(key, info_value(doc, key));
    }
    info.insert("filename", String::new());
    let page_size = doc
        .page(0)
        .ok()
        .and_then(|page| doc.get_dict(page))
        .and_then(|dict| dict.get(b"MediaBox").cloned())
        .and_then(|obj| match doc.resolve(&obj) {
            reader_ops::pdf::Obj::Array(array) => {
                let mut values = [0.0f64; 4];
                for (i, item) in array.iter().enumerate().take(4) {
                    values[i] = doc.resolve(item).as_f64().unwrap_or(0.0);
                }
                Some([(values[2] - values[0]).abs(), (values[3] - values[1]).abs()])
            }
            _ => None,
        })
        .unwrap_or([612.0, 792.0]);
    HostInfo {
        info,
        pages: doc.page_count(),
        page: 0,
        page_size,
        file_size: 0,
    }
}

fn info_value(doc: &EditDoc, key: &str) -> String {
    let Some(info) = doc.info_ref().and_then(|r| doc.get_dict(r)) else {
        return String::new();
    };
    let pdf_key = match key {
        "title" => b"Title".as_slice(),
        "author" => b"Author",
        "subject" => b"Subject",
        "keywords" => b"Keywords",
        "creator" => b"Creator",
        "producer" => b"Producer",
        "creationdate" => b"CreationDate",
        "moddate" => b"ModDate",
        _ => return String::new(),
    };
    let Some(obj) = info.get(pdf_key) else {
        return String::new();
    };
    match doc.resolve(obj) {
        reader_ops::pdf::Obj::Str(bytes) => decode_pdf_text(&bytes),
        reader_ops::pdf::Obj::Name(name) => String::from_utf8_lossy(&name).into_owned(),
        _ => String::new(),
    }
}

/// The text of a PDF string: UTF-16BE with its BOM, else the bytes as Latin-1 (the ASCII range is
/// all a form's info dictionary names in practice; this is display text, not a field value).
fn decode_pdf_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let mut units = Vec::with_capacity((bytes.len() - 2) / 2);
        let mut i = 2;
        while i + 1 < bytes.len() {
            units.push(u16::from_be_bytes([bytes[i], bytes[i + 1]]));
            i += 2;
        }
        String::from_utf16_lossy(&units)
    } else {
        bytes.iter().map(|&b| b as char).collect()
    }
}
