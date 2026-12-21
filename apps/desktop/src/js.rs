//! Document scripts (a PDF's JavaScript) in the window: a thin adapter between a tab's
//! [`JsSession`] and what the app shows. The session runs the scripts and returns at most one
//! form change and a list of requests; this applies the change as one undo step and turns each
//! request into the window's own: a dialog, a page, a focused field, a print dialog, a link asked
//! about first. Nothing here reads a script.
//!
//! Scripts run by default (Settings ▸ General ▸ Run document scripts): the engine is confined, so
//! a scripted form just works and shows nothing extra. A document without scripts never gets a
//! session: [`Scripts::present`] comes from the catalog's probe at open and, for a form, from the
//! opening worker's read of it, and everything here checks it first. With scripts off, or stopped
//! for the tab, a neutral notice under the top bar offers to turn them on.
//!
//! The engine never waits: a script's `app.alert` or `app.response` ends the event unfinished with
//! the question, the dialog shows it, and the answer replays the event from its start with that
//! answer known (the session restores its own state first, so the replay is exact and the document
//! is touched once, when the event finishes). An alert while a field's value is checked (typing,
//! committing) is said under the field instead (DESIGN.md: errors), never in a dialog.

use crate::app::App;
use reader_core::url::host_of;
use reader_i18n::t;
use reader_js::{JsOutcome, JsSession, PromptAnswers};
use reader_ops::action::submit::{self, PreparedSubmit, SubmitDecision, SubmitFormat, SubmitOutcome, SubmitRefusal};
use reader_ops::action::{ActionEffect, ActionHost, DocViewState, HostPrompt, OcgViewState, PromptAnswer};
use reader_ops::edit::EditDoc;
use reader_ops::edit::forms::FormField;
use rune::time::Instant;
use rune::{El, TextEdit, Tx, col, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Dialog, IconButton, IconButtonVariant, Kit, ScrollBar, Switch, TextInput};
use rune_theme_opencode::icons as ic;
use std::time::Duration;

/// Kept in Rune's prefs: whether documents' scripts run (true unless switched off).
const PREF: &str = "scripts";
/// Dialogs a document's scripts may open within [`BURST_WINDOW`]; one more pauses them, so a
/// script asking in a loop can never hold the window.
const BURST: usize = 3;
const BURST_WINDOW: Duration = Duration::from_secs(5);
/// A dialog open this long was read, not clicked through: the count starts again.
const DWELL: Duration = Duration::from_secs(2);
/// The most of a script's message or title a dialog shows (a hostile one can be megabytes).
const MAX_WORDS: usize = 2000;
const MAX_TITLE: usize = 120;

/// The app's side: the setting, and what waits for the window.
#[derive(Default)]
pub struct Js {
    /// Settings' switch, read when the first scripted document opens (or Settings does).
    enabled: Option<bool>,
    /// The tab printing, for its Did Print once the print dialog closes (the browser doesn't print).
    #[cfg(feature = "printing")]
    printing: Option<u64>,
    /// Requests that need the window (a dialog, a page, a field's focus), the tab that asked, and
    /// whether the event began with a direct person click.
    queue: Vec<(u64, ActionEffect, bool)>,
    /// What's typed in answer to a script's question (`app.response`).
    answer: TextEdit,
    /// A form submit in flight: the tab that asked, and the outcome its worker (on the desktop) or
    /// the page's fetch (in the browser) sends back. The request was already serialized.
    submit: Option<(u64, std::sync::mpsc::Receiver<SubmitOutcome>)>,
}

/// A tab's scripts.
#[derive(Default)]
pub struct Scripts {
    /// The document has scripts.
    pub present: bool,
    /// Turned on for this tab (the notice's Turn on while Settings has them off).
    on: bool,
    /// Stopped for this tab: a dialog's Stop scripts, or too many dialogs.
    stopped: bool,
    /// Too many dialogs: the pill with Resume shows.
    paused: bool,
    /// A script ran past its time or memory and ended the session.
    failed: bool,
    /// The notice was closed.
    dismissed: bool,
    session: Option<Box<JsSession>>,
    /// The document's open scripts ran.
    opened: bool,
    /// The page the scripts last saw open.
    page: Option<usize>,
    /// The question a script is waiting on, and how to replay it.
    pending: Option<Pending>,
    /// When the dialogs of the last few seconds showed ([`BURST`]).
    shown: Vec<Instant>,
    /// A link to open or a reset to make, asked first.
    ask: Option<Ask>,
    /// A request that was refused, said in a pill until it's closed.
    said: Option<Said>,
    /// A value a field's scripts refused, said under the field.
    pub error: Option<FieldError>,
    /// The next timer the scripts armed: its id and when it's due (epoch ms).
    timer: Option<(u32, i64)>,
}

/// A value a field's scripts refused: the field's name and what to say under it.
pub struct FieldError {
    pub field: String,
    pub words: String,
}

/// One event of the document's, to run or to replay.
#[derive(Clone, Debug)]
enum Event {
    Open,
    PageOpen(usize),
    PageClose(usize),
    Focus(String),
    Blur(String),
    Down(String),
    Up(String),
    /// A text field's typing: the text before, what replaces the selection and where it was.
    Key { field: String, text: String, change: String, start: usize, end: usize },
    Commit { field: String, text: String, key: i64 },
    Toggle(String),
    Choose(String, Vec<usize>),
    Click(String),
    /// The pointer entered (`E`) or left (`X`) a widget with a mouse-enter or mouse-exit script.
    Enter(String),
    Exit(String),
    /// A link's or widget action's `/JS` source.
    Script(String),
    WillSave,
    DidSave,
    #[cfg(feature = "printing")]
    WillPrint,
    #[cfg(feature = "printing")]
    DidPrint,
    Timer(u32),
    Reset { fields: Vec<String>, exclude: bool },
    /// An alert already answered (a value check's that was accepted): shown, nothing replays.
    Shown,
}

impl Event {
    /// A value being checked: its alerts are said under the field, not in a dialog.
    fn checks(&self) -> bool {
        matches!(self, Event::Key { .. } | Event::Commit { .. })
    }
}

struct Pending {
    event: Event,
    answers: PromptAnswers,
    id: u32,
    prompt: HostPrompt,
    since: Instant,
}

enum Ask {
    /// A link a script asked to open, and the form's fields whose text its query or fragment
    /// carries (nothing runs until the person says so).
    Link { uri: String, leaked_fields: Vec<String> },
    Reset { fields: Vec<String>, exclude: bool },
    /// A form submit a person clicked: confirmed with its whole destination and every field.
    Submit(PreparedSubmit),
}

pub(crate) enum Said {
    Link,
    /// A submit no click asked for, with the host to name.
    SubmitAuto(String),
    /// A plain http submit, with the host to name.
    SubmitHttp(String),
    /// A submit to a local or private address, with the host to name.
    SubmitPrivate(String),
    /// A submit to anything but http(s), or a malformed address.
    SubmitScheme,
    /// A submit in flight, with the host to name.
    SubmitSending(String),
    /// The server accepted the form.
    SubmitSent { host: String, status: u16 },
    /// The server answered with an error status.
    SubmitFailed { host: String, status: u16 },
    /// No connection was made.
    SubmitNetwork(String),
    /// The destination resolves to a local or private address.
    SubmitPrivateFailed(String),
    /// The browser's fetch was refused by the site's CORS policy.
    SubmitBrowserBlocked(String),
    Launch,
}

/// What running an event did.
enum Ran {
    /// The scripts don't run here (off, stopped, none).
    Off,
    /// A question waits for its answer.
    Waiting,
    /// It ran to its end: whether a value check accepted, and the text it left.
    Done { accepted: bool, text: Option<String> },
}

/// The engine's host: the clock and randomness (the browser's own, where the core has none), and
/// the view the scripts read (`this.pageNum`, `this.getOCGs()`). The requests come back in the
/// outcome and questions are answered by replaying, so nothing else.
struct Host {
    view: DocViewState,
}

impl ActionHost for Host {
    fn doc_view(&self) -> DocViewState {
        self.view.clone()
    }

    fn resolve_prompt(&mut self, _: u32, _: &HostPrompt) -> Option<PromptAnswer> {
        None
    }

    fn emit(&mut self, _: ActionEffect) {}

    #[cfg(target_arch = "wasm32")]
    fn now_epoch_ms(&mut self) -> i64 {
        js_sys::Date::now() as i64
    }

    #[cfg(target_arch = "wasm32")]
    fn random_f64(&mut self) -> f64 {
        js_sys::Math::random()
    }
}

fn read() -> bool {
    if let Some(on) = crate::config::switch(PREF) {
        return on;
    }
    // One-time migration from Rune Prefs into config.rs (settings.toml / browser localStorage).
    if let Some(on) = rune::prefs::Prefs::open(crate::brand::BUNDLE_ID).get::<bool>(PREF) {
        crate::config::set(PREF, Some(on));
        return on;
    }
    true
}

/// Whether tab `i`'s scripts run now.
fn runs(s: &App, i: usize) -> bool {
    s.tabs.get(i).is_some_and(|t| {
        let sc = &t.js;
        sc.present && t.doc.is_some() && !sc.stopped && !sc.failed && (sc.on || s.js.enabled.unwrap_or(true))
    })
}

/// What tab `i`'s scripts see of the window: the page on screen, the pages the document has now,
/// its zoom and title, and the layers with their live state.
fn view_state(s: &App, i: usize) -> DocViewState {
    let Some(tab) = s.tabs.get(i) else { return DocViewState::default() };
    let num_pages = match tab.edit.editor.as_ref() {
        Some(ed) => ed.doc.page_count(),
        None => tab.doc.as_ref().map_or(0, |d| d.page_count()),
    };
    let mut view = DocViewState {
        page: if tab.view.layout.is_empty() { 0 } else { tab.view.current_page(s.viewport) },
        num_pages,
        zoom: tab.view.layout.zoom as f64,
        title: tab.title.clone(),
        ocgs: Vec::new(),
        unsaved: tab.edit.dirty(),
    };
    if let Some(doc) = tab.doc.as_ref()
        && let (Some(catalog), Some(snapshot)) = (doc.layers(), doc.layer_snapshot())
    {
        view.ocgs = catalog
            .groups
            .iter()
            .map(|g| OcgViewState {
                id: g.id.to_string(),
                name: g.name.clone(),
                state: !snapshot.inactive.contains(&g.id),
                init_state: g.default_visible,
                locked: g.locked,
            })
            .collect();
    }
    view
}

/// Whether the active tab's scripts run (push buttons take clicks only then).
pub fn active(s: &App) -> bool {
    runs(s, s.active)
}

/// Whether field `f` has a script for `trigger` (its `/AA` key: `K`, `V`, `C`, `F`, …).
pub fn handles(f: &FormField, trigger: &str) -> bool {
    fn script(c: &reader_core::action::ActionChain) -> bool {
        matches!(c.action, reader_core::action::DocumentAction::JavaScript { .. }) || c.next.iter().any(script)
    }
    f.actions.iter().any(|(k, c)| k == trigger && script(c))
}

/// Tab `i`'s session, made the first time (with the editor it reads).
fn session(s: &mut App, i: usize) -> bool {
    match s.tabs.get(i) {
        None => return false,
        Some(t) if t.js.session.is_some() => return true,
        Some(_) => {}
    }
    let fresh = s.tabs[i].edit.editor.is_none();
    if crate::edit::editor_at(s, i).is_none() {
        return false;
    }
    let tab = &mut s.tabs[i];
    let Some(ed) = tab.edit.editor.as_ref() else { return false };
    // The opening worker's fields don't come once an editor exists: read them from it.
    if fresh {
        tab.edit.fields = crate::edit::forms::fields(&ed.doc);
    }
    match JsSession::new(&ed.doc) {
        Ok(js) => {
            tab.js.session = Some(Box::new(js));
            true
        }
        Err(e) => {
            tracing::warn!("document scripts didn't start: {e}");
            tab.js.failed = true;
            false
        }
    }
}

fn fire(js: &mut JsSession, doc: &EditDoc, event: &Event, answers: &PromptAnswers, h: &mut Host) -> (JsOutcome, Option<(bool, String)>) {
    match event {
        Event::Open => (js.open(doc, h, answers), None),
        Event::PageOpen(p) => (js.page_open(doc, *p, h, answers), None),
        Event::PageClose(p) => (js.page_close(doc, *p, h, answers), None),
        Event::Focus(f) => (js.focus(doc, f, h, answers), None),
        Event::Blur(f) => (js.blur(doc, f, h, answers), None),
        Event::Down(f) => (js.mouse_down(doc, f, h, answers), None),
        Event::Up(f) => (js.mouse_up(doc, f, h, answers), None),
        Event::Key { field, text, change, start, end } => {
            let k = js.keystroke(doc, field, text, change, *start, *end, h, answers);
            (k.js, Some((k.accepted, k.text)))
        }
        Event::Commit { field, text, key } => {
            let k = js.commit_text(doc, field, text, *key, h, answers);
            (k.js, Some((k.accepted, k.text)))
        }
        Event::Toggle(f) => (js.toggle_button(doc, f, h, answers), None),
        Event::Choose(f, picked) => (js.select_choice(doc, f, picked, h, answers), None),
        Event::Click(f) => (js.click_pushbutton(doc, f, h, answers), None),
        Event::Enter(f) => (js.mouse_enter(doc, f, h, answers), None),
        Event::Exit(f) => (js.mouse_exit(doc, f, h, answers), None),
        Event::Script(source) => (js.run_script(doc, source, h, answers), None),
        Event::WillSave => (js.will_save(doc, h, answers), None),
        Event::DidSave => (js.did_save(doc, h, answers), None),
        #[cfg(feature = "printing")]
        Event::WillPrint => (js.will_print(doc, h, answers), None),
        #[cfg(feature = "printing")]
        Event::DidPrint => (js.did_print(doc, h, answers), None),
        Event::Timer(id) => (js.fire_timer(*id, doc, h, answers), None),
        Event::Reset { fields, exclude } => (js.reset_fields(doc, fields, *exclude, h, answers), None),
        Event::Shown => (JsOutcome { complete: true, converged: true, ..JsOutcome::default() }, None),
    }
}

/// Run `event` on tab `i`'s scripts with the answers given so far, and show what it did: its
/// change as one undo step, its requests, its question in a dialog.
fn run(s: &mut App, i: usize, event: Event, mut answers: PromptAnswers) -> Ran {
    if !runs(s, i) || !session(s, i) {
        return Ran::Off;
    }
    let checks = event.checks();
    // A value check's alerts, answered here and said under the field.
    let mut alerts: Vec<String> = Vec::new();
    let mut host = Host { view: view_state(s, i) };
    let (outcome, value) = loop {
        let tab = &mut s.tabs[i];
        let (Some(js), Some(ed)) = (tab.js.session.as_mut(), tab.edit.editor.as_ref()) else { return Ran::Off };
        let (outcome, value) = fire(js, &ed.doc, &event, &answers, &mut host);
        if js.is_poisoned() {
            // Past its time or memory: this document's scripts end; its values stay as they are.
            tracing::warn!("document scripts stopped: {}", js.diagnostics().last().map_or("", String::as_str));
            let sc = &mut tab.js;
            (sc.failed, sc.dismissed, sc.session, sc.pending, sc.ask) = (true, false, None, None, None);
            return Ran::Off;
        }
        if outcome.complete || !checks || alerts.len() >= 16 {
            break (outcome, value);
        }
        for (id, prompt) in &outcome.pending {
            let answer = match prompt {
                HostPrompt::Alert { message, .. } => {
                    alerts.push(message.clone());
                    PromptAnswer::Ok
                }
                HostPrompt::Response { .. } => PromptAnswer::Cancel,
            };
            answers.insert(*id, answer);
        }
    };
    for d in &outcome.diagnostics {
        tracing::debug!("document script: {d}");
    }
    if !outcome.complete {
        // Unfinished with nothing to ask: a script failed, and nothing changed.
        let Some((id, prompt)) = outcome.pending.into_iter().next() else { return Ran::Off };
        return if may_ask(&mut s.tabs[i].js) {
            s.js.answer = TextEdit::new(match &prompt {
                HostPrompt::Response { default, .. } => truncate(default, MAX_WORDS),
                HostPrompt::Alert { .. } => String::new(),
            });
            s.tabs[i].js.pending = Some(Pending { event, answers, id, prompt, since: Instant::now() });
            Ran::Waiting
        } else {
            Ran::Off
        };
    }
    if s.trace {
        let changes = match &outcome.op {
            Some(reader_ops::edit::Op::UpdateForm { changes, .. }) => changes.len(),
            _ => 0,
        };
        eprintln!("trace: scripts: {event:?} changed {changes} fields, asked {} things", outcome.effects.len());
    }
    if let Some(op) = outcome.op {
        if matches!(event, Event::Timer(_)) {
            // Timer ticks update live fields without burying the user's undo history.
            crate::edit::apply_unrecorded_at(s, i, op);
        } else {
            // What the document's own scripts do, not the person (it opening, a page opening or
            // closing, focus moving, the pointer passing, a save or print: `JsOutcome::user`),
            // isn't an edit on its own: on a document with nothing unsaved it's the document as it
            // is, not a change to save or ask about.
            let clean = !outcome.user && !s.tabs[i].edit.dirty();
            if crate::edit::apply_at(s, i, op) && clean {
                crate::edit::settle_clean(s, i);
            }
        }
    }
    let (accepted, text) = value.map_or((true, None), |(a, t)| (a, Some(t)));
    if let Event::Key { field, .. } | Event::Commit { field, .. } = &event {
        let commit = matches!(event, Event::Commit { .. });
        let sc = &mut s.tabs[i].js;
        if !accepted {
            // A keystroke refused without a word is reverted quietly.
            if commit || !alerts.is_empty() {
                let words = alerts.first().map_or_else(|| t::field_invalid().to_string(), |m| truncate(m, MAX_WORDS));
                sc.error = Some(FieldError { field: field.clone(), words });
            }
        } else if commit {
            sc.error = None;
            // A check that accepted and still said something: shown, nothing to replay.
            if let Some(message) = alerts.into_iter().next() {
                let prompt = HostPrompt::Alert { title: None, message, kind: reader_ops::action::AlertKind::Info, buttons: 0 };
                if may_ask(sc) {
                    sc.pending = Some(Pending { event: Event::Shown, answers: PromptAnswers::new(), id: 0, prompt, since: Instant::now() });
                }
            }
        }
    }
    let id = s.tabs[i].id;
    let user_initiated = outcome.user_initiated;
    s.js.queue.extend(
        outcome
            .effects
            .into_iter()
            .filter(|e| !matches!(e, ActionEffect::FieldError { .. }))
            .map(|e| (id, e, user_initiated)),
    );
    let tab = &mut s.tabs[i];
    if let Some(js) = tab.js.session.as_mut() {
        tab.js.timer = js.pending_timers().first().copied();
    }
    Ran::Done { accepted, text }
}

/// A dialog the scripts open (a question, a link or a reset to confirm, a print): true when it may
/// show. One more than [`BURST`] within [`BURST_WINDOW`], none of them read for long, pauses the
/// tab's scripts instead, with a pill to resume them.
fn may_ask(sc: &mut Scripts) -> bool {
    sc.shown.retain(|t| t.elapsed() < BURST_WINDOW);
    sc.shown.push(Instant::now());
    if sc.shown.len() <= BURST {
        return true;
    }
    tracing::warn!("a document's scripts opened {} dialogs in {} s: paused", sc.shown.len(), BURST_WINDOW.as_secs());
    (sc.paused, sc.stopped, sc.pending, sc.ask) = (true, true, None, None);
    sc.shown.clear();
    false
}

fn truncate(s: &str, n: usize) -> String {
    match s.char_indices().nth(n) {
        Some((at, _)) => format!("{}…", &s[..at]),
        None => s.to_string(),
    }
}

// ---- What the rest of the app calls ----

/// From the app's poll: the requests that need the window, the active tab's open scripts (once
/// its first page is up), its page changes and its timers. A document without scripts returns at
/// its first check.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = false;
    // A form send that finished (a worker thread on the desktop, the page's fetch in the browser):
    // its outcome replaces the sending pill. The response body was never read.
    if let Some((tab, rx)) = &s.js.submit
        && let Ok(outcome) = rx.try_recv()
    {
        let tab = *tab;
        s.js.submit = None;
        if let Some(i) = s.tabs.iter().position(|t| t.id == tab) {
            s.tabs[i].js.said = Some(outcome_said(outcome));
        }
        changed = true;
    }
    for (tab, effect, user_initiated) in std::mem::take(&mut s.js.queue) {
        act(s, tab, effect, user_initiated, tx);
        changed = true;
    }
    let i = s.active;
    if !s.tabs.get(i).is_some_and(|t| t.js.present && t.doc.is_some()) {
        return changed;
    }
    if s.js.enabled.is_none() {
        s.js.enabled = Some(read());
    }
    if !runs(s, i) || s.tabs[i].js.pending.is_some() || !crate::launch::page_shown() {
        return changed;
    }
    let page = s.tabs[i].view.current_page(s.viewport);
    if !s.tabs[i].js.opened {
        s.tabs[i].js.opened = true;
        // `JsSession::open` runs page 0's `/AA /O`; record page 0 so opening directly on a
        // later page still fires that page's `PageOpen` once `Open` finishes.
        s.tabs[i].js.page = Some(0);
        let ran = run(s, i, Event::Open, PromptAnswers::new());
        if page != 0 && !matches!(ran, Ran::Waiting) && s.tabs.get(i).is_some_and(|t| t.js.page == Some(0)) {
            s.tabs[i].js.page = Some(page);
            if !matches!(run(s, i, Event::PageClose(0), PromptAnswers::new()), Ran::Waiting) {
                run(s, i, Event::PageOpen(page), PromptAnswers::new());
            }
        }
        return true;
    }
    if let Some(was) = s.tabs[i].js.page.filter(|p| *p != page) {
        s.tabs[i].js.page = Some(page);
        if !matches!(run(s, i, Event::PageClose(was), PromptAnswers::new()), Ran::Waiting) {
            run(s, i, Event::PageOpen(page), PromptAnswers::new());
        }
        changed = true;
    }
    if let Some((id, at)) = s.tabs.get(i).and_then(|t| t.js.timer) {
        let now = Host { view: DocViewState::default() }.now_epoch_ms();
        if now >= at {
            s.tabs[i].js.timer = None;
            run(s, i, Event::Timer(id), PromptAnswers::new());
            changed = true;
        } else {
            tx.wake_after(Duration::from_millis((at - now) as u64));
        }
    }
    changed
}

/// A submit destination's refusal, as the pill says it.
fn refusal_said(refusal: &SubmitRefusal) -> Said {
    match refusal {
        SubmitRefusal::Automatic { host } => Said::SubmitAuto(host.clone()),
        SubmitRefusal::Unencrypted { host } => Said::SubmitHttp(host.clone()),
        SubmitRefusal::PrivateAddress { host } => Said::SubmitPrivate(host.clone()),
        SubmitRefusal::UnsupportedScheme => Said::SubmitScheme,
    }
}

/// A submit a person clicked (a script's submitForm, a non-script SubmitForm link or button):
/// refused quietly if the destination may never be sent to, else confirmed with the whole
/// destination and every field before anything leaves the app. A script no click asked for is
/// refused the same quiet way.
pub(crate) fn follow_submit(s: &mut App, url: &str, fields: &[String], flags: u32, user_initiated: bool) {
    let i = s.active;
    follow_submit_at(s, i, url, fields, flags, user_initiated);
}

fn follow_submit_at(s: &mut App, i: usize, url: &str, fields: &[String], flags: u32, user_initiated: bool) {
    if s.tabs.get(i).is_none_or(|t| t.doc.is_none()) {
        return;
    }
    let decision = match crate::edit::editor_at(s, i) {
        Some(ed) => match submit::prepare_submit(&ed.doc, url, fields, flags, user_initiated) {
            Ok(decision) => decision,
            Err(e) => {
                tracing::warn!("a form couldn't be prepared: {e}");
                s.tabs[i].js.said = Some(Said::SubmitScheme);
                return;
            }
        },
        None => return,
    };
    match decision {
        SubmitDecision::Refused(refusal) => s.tabs[i].js.said = Some(refusal_said(&refusal)),
        SubmitDecision::Confirm(prepared) => {
            if may_ask(&mut s.tabs[i].js) {
                s.tabs[i].js.ask = Some(Ask::Submit(prepared));
            }
        }
    }
}

/// Say a refused request in the active tab's pill: a link, a launch or a submit a tap or a script
/// made. Navigation (a link's or a button's action) goes through here too, so a refused tap is
/// never silent.
pub(crate) fn say_refused(s: &mut App, said: Said) {
    if let Some(t) = s.tab_mut() {
        t.js.said = Some(said);
    }
}

pub(crate) fn refuse_link(s: &mut App) {
    say_refused(s, Said::Link);
}

pub(crate) fn refuse_launch(s: &mut App) {
    say_refused(s, Said::Launch);
}

/// A request a script made, as the window's own. Nothing a document asks for happens silently:
/// a link and a reset are asked first, a print opens the print dialog, and what's refused is said.
fn act(s: &mut App, tab: u64, effect: ActionEffect, user_initiated: bool, tx: &mut Tx) {
    let Some(i) = s.tabs.iter().position(|t| t.id == tab) else { return };
    // A request from a tab whose scripts were stopped since it was made is dropped.
    if !runs(s, i) {
        return;
    }
    let shown = i == s.active;
    match effect {
        ActionEffect::GoTo { page, top } if shown => s.go_to_page(page, top),
        ActionEffect::OpenUri { uri } if crate::open_url::allowed(&uri) => {
            if may_ask(&mut s.tabs[i].js) {
                // The form as it is now (the run's own changes applied): whether opening this
                // address would share what's typed in it.
                let leaked_fields = match s.tabs[i].edit.editor.as_ref() {
                    Some(ed) => reader_ops::action::leaked_fields_in_doc(&uri, &ed.doc),
                    None => Vec::new(),
                };
                s.tabs[i].js.ask = Some(Ask::Link { uri, leaked_fields });
            }
        }
        ActionEffect::OpenUri { .. } => s.tabs[i].js.said = Some(Said::Link),
        ActionEffect::Beep => beep(s, tx),
        ActionEffect::Print if shown => {
            if may_ask(&mut s.tabs[i].js) {
                crate::print::open(s, tx);
            }
        }
        ActionEffect::ResetForm { fields, exclude } => {
            if may_ask(&mut s.tabs[i].js) {
                s.tabs[i].js.ask = Some(Ask::Reset { fields, exclude });
            }
        }
        ActionEffect::SubmitForm { url, fields, flags } => follow_submit_at(s, i, &url, &fields, flags, user_initiated),
        ActionEffect::LaunchRequested { .. } => s.tabs[i].js.said = Some(Said::Launch),
        ActionEffect::SetFocus { field } if shown => crate::edit::forms::focus_named(s, &field, tx),
        ActionEffect::ConsoleLog { message } => tracing::debug!("document script: {message}"),
        // A layer change the document's scripts asked for (a button on the page runs
        // `setOCGState`): applied as one, and the view follows it as a link's.
        ActionEffect::SetOcgState { changes, preserve_rb } => {
            let Some(doc) = s.tabs.get(i).and_then(|t| t.doc.clone()) else { return };
            let id = doc.id();
            if doc.apply_ocg_state_changes(&changes, preserve_rb) {
                crate::tiles::layers_changed(s, id);
            }
        }
        _ => {}
    }
}

#[cfg(feature = "agents")]
fn beep(s: &mut App, tx: &mut Tx) {
    crate::sounds::beep(s, tx);
}

/// The browser makes no sounds (src/sounds.rs isn't in it).
#[cfg(not(feature = "agents"))]
fn beep(_: &mut App, _: &mut Tx) {}

/// The document opened in `tab`: whether its catalog says it has scripts (a few dictionary
/// lookups, made at open).
pub fn opened(tab: &mut crate::tab::Tab) {
    if let Some(doc) = &tab.doc {
        tab.js.present |= doc.js_probe().has_any_js_hint();
    }
}

/// The opening worker found scripts in the document's form, pages or catalog.
pub fn found(tab: &mut crate::tab::Tab) {
    tab.js.present = true;
}


/// A link's or widget action's `/S /JavaScript` source. A document whose catalog had no scripts
/// takes one now: a link can carry one, and it runs under the same setting as the rest.
pub fn run_script(s: &mut App, source: &str) -> bool {
    let i = s.active;
    let Some(tab) = s.tabs.get(i) else { return false };
    if !enabled(s) || tab.js.stopped || tab.js.failed || tab.doc.is_none() {
        return false;
    }
    s.tabs[i].js.present = true;
    !matches!(run(s, i, Event::Script(source.to_string()), PromptAnswers::new()), Ran::Off)
}
/// A field took the keys (`Fo`) or let go of them (`Bl`), or a click went down or up on it (`D`,
/// `U`).
pub fn focused(s: &mut App, field: &str) {
    run(s, s.active, Event::Focus(field.to_string()), PromptAnswers::new());
}

pub fn blurred(s: &mut App, field: &str) {
    run(s, s.active, Event::Blur(field.to_string()), PromptAnswers::new());
}

pub fn pressed(s: &mut App, field: &str, down: bool) {
    let field = field.to_string();
    run(s, s.active, if down { Event::Down(field) } else { Event::Up(field) }, PromptAnswers::new());
}

/// The pointer entered (`enter`) or left a widget with a mouse-enter or mouse-exit script.
pub fn hovered(s: &mut App, field: &str, enter: bool) {
    let field = field.to_string();
    let event = if enter { Event::Enter(field) } else { Event::Exit(field) };
    run(s, s.active, event, PromptAnswers::new());
}
/// Typing in field `fi` turned `before` into `now`: what its keystroke script makes of it. None
/// when it has none (or scripts don't run); else whether the change stands and the text to show.
pub fn keystroke(s: &mut App, fi: usize, before: &str, now: &str) -> Option<(bool, String)> {
    let f = s.tab()?.edit.fields.get(fi).filter(|f| handles(f, "K"))?;
    let field = f.name.clone();
    if !active(s) {
        return None;
    }
    // What changed, in characters: the selection it replaced in `before`, and what replaced it.
    let (a, b): (Vec<char>, Vec<char>) = (before.chars().collect(), now.chars().collect());
    let pre = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suf = a[pre..].iter().rev().zip(b[pre..].iter().rev()).take_while(|(x, y)| x == y).count();
    let change: String = b[pre..b.len() - suf].iter().collect();
    let event = Event::Key { field, text: before.to_string(), change, start: pre, end: a.len() - suf };
    match run(s, s.active, event, PromptAnswers::new()) {
        Ran::Done { accepted, text } => Some((accepted, text.unwrap_or_else(|| now.to_string()))),
        _ => None,
    }
}

/// Commit `text` to text field `fi` (`key`: 0 none, 1 a click away, 2 Return, 3 Tab): its
/// keystroke, validation, calculation and format scripts. None when scripts don't run here (the
/// caller writes it itself); else whether it was taken. Refused, the field's error is set and the
/// editor stays.
pub fn commit_text(s: &mut App, fi: usize, text: &str, key: i64) -> Option<bool> {
    if !active(s) {
        return None;
    }
    let f = s.tab()?.edit.fields.get(fi)?;
    let field = f.name.clone();
    // Committed only when it's changed (a click through a field leaves it as it was).
    if matches!(&f.value, reader_ops::edit::forms::Value::Text(v) if v == text) {
        if let Some(t) = s.tab_mut() {
            t.js.error = None;
        }
        return Some(true);
    }
    match run(s, s.active, Event::Commit { field, text: text.to_string(), key }, PromptAnswers::new()) {
        Ran::Done { accepted, .. } => Some(accepted),
        Ran::Waiting => Some(true),
        Ran::Off => None,
    }
}

/// A check box flipped, or a radio button chosen (by committing its on-state), through the
/// scripts. False when they don't run here (the caller does it).
pub fn toggled(s: &mut App, fi: usize, radio_on: Option<String>) -> bool {
    let Some(f) = s.tab().and_then(|t| t.edit.fields.get(fi)) else { return false };
    let field = f.name.clone();
    let event = match radio_on {
        Some(on) => Event::Commit { field, text: on, key: 0 },
        None => Event::Toggle(field),
    };
    !matches!(run(s, s.active, event, PromptAnswers::new()), Ran::Off)
}

/// A combo or list box's choice (its options' indices), through the scripts. False when they
/// don't run here.
pub fn chosen(s: &mut App, fi: usize, picked: Vec<usize>) -> bool {
    let Some(f) = s.tab().and_then(|t| t.edit.fields.get(fi)) else { return false };
    let field = f.name.clone();
    !matches!(run(s, s.active, Event::Choose(field, picked), PromptAnswers::new()), Ran::Off)
}

/// A push button clicked: its down, its action, its up.
pub fn clicked(s: &mut App, fi: usize) {
    let Some(f) = s.tab().and_then(|t| t.edit.fields.get(fi)) else { return };
    let field = f.name.clone();
    run(s, s.active, Event::Click(field), PromptAnswers::new());
}

/// Before tab `i` is saved (`WS`): its change goes into the save.
pub fn will_save(s: &mut App, i: usize) {
    run(s, i, Event::WillSave, PromptAnswers::new());
}

/// After tab `i` is saved (`DS`).
pub fn did_save(s: &mut App, i: usize) {
    run(s, i, Event::DidSave, PromptAnswers::new());
}

/// Before the active tab prints (`WP`): its change goes into the job.
#[cfg(feature = "printing")]
pub fn will_print(s: &mut App) {
    let i = s.active;
    if matches!(run(s, i, Event::WillPrint, PromptAnswers::new()), Ran::Done { .. }) {
        s.js.printing = s.tabs.get(i).map(|t| t.id);
    }
}

/// The print dialog closed (`DP`).
#[cfg(feature = "printing")]
pub fn printed(s: &mut App) {
    let Some(i) = s.js.printing.take().and_then(|id| s.tabs.iter().position(|t| t.id == id)) else { return };
    run(s, i, Event::DidPrint, PromptAnswers::new());
}

/// Tab `i` is closing (`WC`): its scripts run a last time, and what they'd change or ask goes
/// with the tab.
pub fn closing(s: &mut App, i: usize) {
    if !runs(s, i) {
        return;
    }
    let view = view_state(s, i);
    let Some(tab) = s.tabs.get_mut(i) else { return };
    if let (Some(js), Some(ed)) = (tab.js.session.as_mut(), tab.edit.editor.as_ref()) {
        let _ = js.will_close(&ed.doc, &mut Host { view }, &PromptAnswers::new());
    }
    tab.js.session = None;
}

/// Undo or redo moved the document (the session reads the fields again itself, and runs
/// nothing): an error about a value that's no longer there goes.
pub fn undone(s: &mut App) {
    if let Some(t) = s.tab_mut() {
        t.js.error = None;
    }
}

/// The error under field `name` of the active tab, if its scripts refused what was typed.
pub fn error_for<'a>(s: &'a App, name: &str) -> Option<&'a str> {
    s.tab()?.js.error.as_ref().filter(|e| e.field == name).map(|e| e.words.as_str())
}

// ---- Turning them on and off ----

pub fn reread(s: &mut App) {
    let on = read();
    s.js.enabled = Some(on);
    if !on {
        // Off: no session is kept (a tab turned on by itself keeps its own).
        for t in s.tabs.iter_mut().filter(|t| !t.js.on) {
            let sc = &mut t.js;
            (sc.session, sc.opened, sc.pending, sc.ask, sc.error, sc.timer) = (None, false, None, None, None, None);
        }
    }
}

fn set_enabled(s: &mut App, on: bool) {
    crate::config::set(PREF, Some(on));
    reread(s);
}

/// The notice's Turn on and the pill's Resume: this tab's scripts run (its open scripts too, if
/// they haven't), whatever stopped them.
fn turn_on(s: &mut App) {
    let Some(t) = s.tab_mut() else { return };
    let sc = &mut t.js;
    if sc.failed {
        (sc.session, sc.opened) = (None, false);
    }
    (sc.on, sc.stopped, sc.paused, sc.failed, sc.dismissed) = (true, false, false, false, false);
    sc.shown.clear();
}

/// A dialog's Stop scripts: the tab's scripts stop until they're turned on again, and the question
/// goes unanswered.
fn stop(s: &mut App) {
    let Some(t) = s.tab_mut() else { return };
    let sc = &mut t.js;
    (sc.stopped, sc.pending, sc.ask, sc.timer, sc.dismissed) = (true, None, None, None, false);
}

pub fn enabled(s: &App) -> bool {
    s.js.enabled.unwrap_or_else(read)
}

/// Settings ▸ General ▸ Active content: Run document scripts.
pub fn setting(s: &App, k: &Kit) -> El {
    let on = enabled(s);
    let switch = Switch::new(on)
        .label(t::scripts_setting())
        .hide_label()
        .on_toggle(move |s: &mut App| set_enabled(s, !on))
        .build(crate::chrome::switch_kit(k.dark))
        .key("scripts-switch");
    crate::settings::setting(k, "scripts", t::scripts_setting(), Some(t::scripts_setting_about()), Some(switch))
}

// ---- What shows ----

/// The notice under the top bar, neutral (it isn't an error): a document with scripts whose
/// scripts don't run, with Turn on and Close. Nothing while they run.
pub fn notice(s: &App, k: &Kit) -> Option<El> {
    let tab = s.tab()?;
    let sc = &tab.js;
    if !sc.present || sc.dismissed || sc.paused || tab.doc.is_none() || runs(s, s.active) {
        return None;
    }
    let words = if sc.failed {
        t::scripts_failed_notice()
    } else if sc.stopped {
        t::scripts_stopped_notice()
    } else {
        t::scripts_off_notice()
    };
    let c = &k.c;
    let dismiss: fn(&mut App) = |s| {
        if let Some(t) = s.tab_mut() {
            t.js.dismissed = true;
        }
    };
    let p = row()
        .key("scripts-notice")
        .min_h(28.0)
        .py(2.0)
        .pl(12.0)
        .pr(4.0)
        .gap(6.0)
        .radius(14.0)
        .center()
        .shrink()
        .min_w(0.0)
        .fill(c.bg_base)
        .child(text(words).font(k.ty.small_medium).color(c.text_muted).wrap().shrink().min_w(0.0))
        .child(Button::new(t::scripts_turn_on()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(turn_on).build(k).key("scripts-turn-on"))
        .child(close_button("scripts-notice-close", dismiss, k));
    Some(crate::chrome::top_notice(s, p, k))
}

fn close_button(key: &str, f: fn(&mut App), k: &Kit) -> El {
    IconButton::new(&ic::XMARK_SMALL).variant(IconButtonVariant::GhostMuted).help(t::close()).on_press(f).build(k).key(key.to_string())
}

/// What a refused request, a send in flight or its outcome says in the pill: the unified refusal
/// for a submit (automatic, unencrypted, private or unsupported), a link or a launch; and a form
/// submit's own words, from the moment Send form is pressed until the server answers.
fn said_words(said: &Said) -> String {
    match said {
        Said::Link => t::script_link_refused().to_string(),
        Said::SubmitAuto(host) => t::action_submit_auto_refused(host),
        Said::SubmitHttp(host) => t::action_submit_http_refused(host),
        Said::SubmitPrivate(host) => t::action_submit_private_refused(host),
        Said::SubmitScheme => t::action_submit_scheme_refused().to_string(),
        Said::SubmitSending(host) => t::submit_sending(host),
        Said::SubmitSent { host, status } => t::submit_sent(host, status),
        Said::SubmitFailed { host, status } => t::submit_http_error(host, status),
        Said::SubmitNetwork(host) => t::submit_network_error(host),
        Said::SubmitPrivateFailed(host) => t::submit_private_error(host),
        Said::SubmitBrowserBlocked(host) => t::submit_web_cors_error(host),
        Said::Launch => t::script_launch_refused().to_string(),
    }
}

/// A send that failed says its words in the danger colour; a refusal and a receipt stay neutral.
fn said_failed(said: &Said) -> bool {
    matches!(said, Said::SubmitFailed { .. } | Said::SubmitNetwork(_) | Said::SubmitPrivateFailed(_) | Said::SubmitBrowserBlocked(_))
}

/// A pill where the status pills sit, neutral and staying until it's closed: scripts paused for
/// asking too often (with Resume), or a request that was refused.
pub fn pill(s: &App, k: &Kit) -> Option<El> {
    let sc = &s.tab()?.js;
    let (key, words, resume, failed) = if sc.paused {
        ("scripts-paused", t::scripts_paused().to_string(), true, false)
    } else {
        let said = sc.said.as_ref()?;
        ("scripts-said", said_words(said), false, said_failed(said))
    };
    let c = &k.c;
    let mut p = row()
        .key(key)
        .role("status")
        .min_h(28.0)
        .pl(12.0)
        .pr(4.0)
        .gap(6.0)
        .radius(14.0)
        .center_y()
        .shrink()
        .min_w(0.0)
        .fill(c.bg_base)
        .child(text(words).font(k.ty.small_medium).color(if failed { c.danger.fg } else { c.text_muted }).wrap().shrink().min_w(0.0).py(5.0));
    if resume {
        p = p.child(Button::new(t::scripts_resume()).variant(ButtonVariant::Ghost).control_size(ControlSize::Small).on_press(turn_on).build(k).key("scripts-resume"));
    }
    let close: fn(&mut App) = if resume {
        // Closed, they stay paused: the notice under the top bar offers Turn on.
        |s| {
            if let Some(t) = s.tab_mut() {
                t.js.paused = false;
            }
        }
    } else {
        |s| {
            if let Some(t) = s.tab_mut() {
                t.js.said = None;
            }
        }
    };
    p = p.child(close_button(&format!("{key}-close"), close, k));
    Some(row().w_full().px(16.0).justify_center().child(k.elevate(p, &k.elevation.floating)))
}

/// What the active tab's script is waiting for (the dialog it opened), for tests and any
/// reader that reports it: \"alert\", \"response\", \"link\" or \"reset\".
pub fn waiting(s: &App) -> Option<&'static str> {
    let tab = s.tab()?;
    if let Some(p) = &tab.js.pending {
        return Some(match p.prompt {
            HostPrompt::Alert { .. } => "alert",
            HostPrompt::Response { .. } => "response",
        });
    }
    match tab.js.ask {
        Some(Ask::Link { .. }) => Some("link"),
        Some(Ask::Reset { .. }) => Some("reset"),
        Some(Ask::Submit(_)) => Some("submit"),
        None => None,
    }
}

/// A script's dialog or a confirmation is open over the active tab (Esc goes to it).
pub fn dialog_open(s: &App) -> bool {
    s.tab().is_some_and(|t| t.js.pending.is_some() || t.js.ask.is_some())
}

fn answer(s: &mut App, a: PromptAnswer) {
    let i = s.active;
    let Some(p) = s.tabs.get_mut(i).and_then(|t| t.js.pending.take()) else { return };
    if p.since.elapsed() >= DWELL {
        s.tabs[i].js.shown.clear();
    }
    let mut answers = p.answers;
    answers.insert(p.id, a);
    run(s, i, p.event, answers);
}

fn answer_text(s: &mut App) {
    let typed = s.js.answer.text.clone();
    s.js.answer = TextEdit::new("");
    answer(s, PromptAnswer::Text(typed));
}

/// The dialogs: a script's alert or question, with the provenance line under its title and Stop
/// scripts at its foot; a link or a reset a script asked for, confirmed first. Sentence-case verbs,
/// no × beside Cancel; Esc or a click outside is Cancel.
pub fn dialogs(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(tab) = s.tab() else { return };
    if let Some(p) = &tab.js.pending {
        prompt(s, tab, p, k, layer);
    } else if let Some(a) = &tab.js.ask {
        confirm(a, k, layer);
    }
}

fn prompt(s: &App, tab: &crate::tab::Tab, p: &Pending, k: &Kit, layer: &mut Vec<El>) {
    let ok = |label: &str, key: &str, f: fn(&mut App)| Button::new(label.to_string()).variant(ButtonVariant::Submit).shortcut("↩").on_press(f).build(k).key(key.to_string()).default_button();
    let ghost = |label: &str, key: &str, f: fn(&mut App)| Button::new(label.to_string()).variant(ButtonVariant::Ghost).on_press(f).build(k).key(key.to_string());
    // Autofocus the primary safe control (input for prompts, primary button for alerts) so
    // `scripts-stop` (first in the footer row) never receives initial focus and Return under
    // `Cx::press_on_return` never disables the document's scripts.
    // The dialog's title and accessible name always name the document, never the script's own
    // title: a document must not be able to impersonate the app or the system.
    let (header, subtitle, message, buttons, field) = match &p.prompt {
        HostPrompt::Alert { title, message, buttons, .. } => {
            let b: Vec<El> = match buttons {
                0 => vec![ok(t::close(), "script-ok", |s| answer(s, PromptAnswer::Ok)).autofocus()],
                1 => vec![ghost(t::cancel(), "script-cancel", |s| answer(s, PromptAnswer::Cancel)), ok(t::script_continue(), "script-ok", |s| answer(s, PromptAnswer::Ok)).autofocus()],
                _ => vec![ghost(t::script_dont_continue(), "script-no", |s| answer(s, PromptAnswer::Cancel)), ok(t::script_continue(), "script-ok", |s| answer(s, PromptAnswer::Ok)).autofocus()],
            };
            let subtitle = title.as_deref().filter(|t| !t.trim().is_empty()).map(|t| truncate(t, MAX_TITLE));
            (t::script_alert_title(&tab.title), subtitle, message.clone(), b, None)
        }
        HostPrompt::Response { title, question, password, .. } => {
            let mut input = TextInput::new(&s.js.answer).label(t::script_answer()).width(None).autofocus().on_edit(|s: &mut App| &mut s.js.answer).on_submit(|s: &mut App, _tx: &mut Tx| answer_text(s));
            // Masked when the script asks (the owner's call): the provenance line says whose question it is.
            if *password {
                input = input.secure();
            }
            let b = vec![ghost(t::cancel(), "script-cancel", |s| answer(s, PromptAnswer::Cancel)), ok(t::script_continue(), "script-ok", answer_text)];
            let subtitle = title.as_deref().filter(|t| !t.trim().is_empty()).map(|t| truncate(t, MAX_TITLE));
            (t::script_response_title(&tab.title), subtitle, question.clone(), b, Some(input.build(k).key("script-answer")))
        }
    };
    let on_close: fn(&mut App) = match &p.prompt {
        // One button: closing is its answer.
        HostPrompt::Alert { buttons: 0, .. } => |s| answer(s, PromptAnswer::Ok),
        _ => |s| answer(s, PromptAnswer::Cancel),
    };
    let actions = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .child(Button::new(t::scripts_stop()).variant(ButtonVariant::GhostMuted).on_press(stop).build(k).key("scripts-stop"))
        .child(rune::el().grow(1.0))
        .children(buttons);
    let mut d = Dialog::new("script-dialog", header)
        .close_button(false)
        .description(t::script_from_document(crate::brand::NAME).to_string())
        .width(440.0)
        .fit()
        .open(true)
        .on_close(on_close);
    if let Some(subtitle) = subtitle {
        d = d.child(text(subtitle).font(k.ty.small_medium).color(k.c.text_muted).wrap_anywhere().w_full().px(16.0).key("script-subtitle"));
    }
    d = d.child(text(truncate(&message, MAX_WORDS)).font(k.ty.ui).color(k.c.text_base).wrap_anywhere().selectable(true).w_full().px(16.0).pb(8.0).key("script-message"));
    if let Some(field) = field {
        d = d.child(row().w_full().px(16.0).pb(4.0).child(field.grow(1.0)));
        if matches!(&p.prompt, HostPrompt::Response { password: true, .. }) {
            d = d.child(text(t::script_password_hint(crate::brand::NAME)).font(k.ty.small).color(k.c.text_muted).w_full().px(16.0).key("script-password-hint"));
        }
    }
    d.child(actions).build(k, layer);
}

/// A confirmation's words and what its verb does; `warning` is said in the danger colour when
/// opening would share the form's own text, and such a dialog keeps Return away from its verb.
struct Confirm {
    title: String,
    body: String,
    verb: &'static str,
    variant: ButtonVariant,
    go: fn(&mut App),
    warning: Option<String>,
}

fn confirm(a: &Ask, k: &Kit, layer: &mut Vec<El>) {
    let cancel: fn(&mut App) = |s| {
        if let Some(t) = s.tab_mut() {
            t.js.ask = None;
        }
    };
    let Confirm { title, body, verb, variant, go, warning } = match a {
        Ask::Link { uri, leaked_fields } => {
            // The whole address, never the pill's 120 characters: the query or fragment is where
            // a script puts what it took from the form, and it must stay in sight.
            let shown = crate::open_url::display_full(uri);
            let host = host_of(&shown);
            let warning = (!leaked_fields.is_empty()).then(|| t::script_link_leak_warning(leaked_fields.join(", "), &host));
            Confirm { title: t::script_link_title(&host), body: t::script_link_about(&shown), verb: t::open_link(), variant: ButtonVariant::Submit, go: open_link, warning }
        }
        Ask::Reset { .. } => Confirm {
            title: t::script_reset_title().to_string(),
            body: t::script_reset_about().to_string(),
            verb: t::script_reset(),
            variant: ButtonVariant::Danger,
            go: reset,
            warning: None,
        },
        Ask::Submit(prepared) => {
            submit_confirm(prepared, k, layer);
            return;
        }
    };
    // Destructive confirmations and ones that would share the form's text never bind Return to
    // the verb: focus Cancel.
    let guarded = matches!(variant, ButtonVariant::Danger) || warning.is_some();
    let cancel_btn = Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(cancel).build(k).key("script-ask-cancel");
    let ok_btn = if guarded {
        Button::new(verb.to_string()).variant(variant).on_press(go).build(k).key("script-ask-ok")
    } else {
        Button::new(verb.to_string()).variant(variant).shortcut("↩").on_press(go).build(k).key("script-ask-ok").default_button().autofocus()
    };
    let actions = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .justify_end()
        .child(if guarded { cancel_btn.autofocus() } else { cancel_btn })
        .child(ok_btn);
    let mut d = Dialog::new("script-ask", title).close_button(false).width(440.0).fit().open(true).on_close(cancel);
    match a {
        // The address is body text (the dialog's description cannot scroll), in a box that takes
        // what a long one needs up to a few lines' room and scrolls beyond, so the verb stays in
        // sight and every character stays inspectable.
        Ask::Link { .. } => {
            let mut words = col()
                .key("script-link-address")
                .w_full()
                .px(16.0)
                .pb(8.0)
                .shrink()
                .min_h(0.0)
                .max_h(360.0)
                .scroll(rune::ScrollSpec { stick_bottom: false })
                .child(text(body).font(k.ty.ui).color(k.c.text_base).wrap_anywhere().selectable(true).w_full().key("script-link-about"));
            if let Some(warning) = warning {
                words = words.child(text(truncate(&warning, MAX_WORDS)).font(k.ty.ui).color(k.c.danger.fg).wrap_anywhere().selectable(true).w_full().pt(8.0).key("script-link-leak-warning"));
            }
            d = d.child(words.scroll_bar(k));
        }
        // A reset's words are short: the dialog's description (under its title) says them.
        Ask::Reset { .. } => d = d.description(body),
        Ask::Submit(_) => {}
    }
    d.child(actions).build(k, layer);
}

/// The format's name in the fields heading.
fn submit_format_label(format: SubmitFormat) -> String {
    match format {
        SubmitFormat::HtmlPost | SubmitFormat::HtmlGet => t::submit_format_html().to_string(),
        SubmitFormat::Fdf => t::submit_format_fdf().to_string(),
        SubmitFormat::Xfdf => t::submit_format_xfdf().to_string(),
        SubmitFormat::Pdf => t::submit_whole_pdf().to_string(),
    }
}

/// What a person sees before a form leaves: the whole destination in a box that scrolls rather
/// than grows, then every field it would send (or the whole document), with Cancel focused and
/// no Return shortcut and no always-allow on Send form.
fn submit_confirm(p: &PreparedSubmit, k: &Kit, layer: &mut Vec<El>) {
    let cancel: fn(&mut App) = |s| {
        if let Some(t) = s.tab_mut() {
            t.js.ask = None;
        }
    };
    let mut d = Dialog::new("script-submit", t::submit_title(&p.host)).close_button(false).width(480.0).fit().open(true).on_close(cancel);
    let address = col()
        .key("submit-address")
        .w_full()
        .px(16.0)
        .pb(8.0)
        .shrink()
        .min_h(0.0)
        .max_h(120.0)
        .scroll(rune::ScrollSpec { stick_bottom: false })
        .child(text(t::submit_about(&p.display_url)).font(k.ty.ui).color(k.c.text_base).wrap_anywhere().selectable(true).w_full().key("submit-about"));
    d = d.child(address.scroll_bar(k));
    if p.whole_document {
        d = d.child(text(t::submit_whole_heading()).font(k.ty.small_medium).color(k.c.text_muted).w_full().px(16.0).pt(4.0).key("submit-whole-heading"));
        d = d.child(text(t::submit_whole_pdf()).font(k.ty.ui).color(k.c.text_base).w_full().px(16.0).pb(8.0).key("submit-whole-pdf"));
    } else {
        d = d.child(text(t::submit_fields_heading(submit_format_label(p.format))).font(k.ty.small_medium).color(k.c.text_muted).w_full().px(16.0).pt(4.0).key("submit-fields-heading"));
        if p.fields.is_empty() {
            d = d.child(text(t::submit_fields_empty()).font(k.ty.ui).color(k.c.text_muted).w_full().px(16.0).pb(8.0).key("submit-fields-empty"));
        } else {
            let mut list = col().key("submit-fields").w_full().px(16.0).pb(8.0).shrink().min_h(0.0).max_h(240.0).scroll(rune::ScrollSpec { stick_bottom: false });
            for (i, (name, value)) in p.fields.iter().enumerate() {
                list = list.child(text(format!("{name}: {value}")).font(k.ty.ui).color(k.c.text_base).wrap_anywhere().selectable(true).w_full().py(2.0).key(format!("submit-field-{i}")));
            }
            d = d.child(list.scroll_bar(k));
        }
    }
    let actions = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .justify_end()
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(cancel).build(k).key("script-ask-cancel").autofocus())
        .child(Button::new(t::submit_send()).variant(ButtonVariant::Submit).on_press(start_submit).build(k).key("submit-send"));
    d.child(actions).build(k, layer);
}

/// Send form: the request is already serialized; the network runs off the window (a worker thread
/// on the desktop, fetch in the browser) and the outcome replaces the sending pill in `poll`.
fn start_submit(s: &mut App) {
    let Some(Ask::Submit(prepared)) = s.tab_mut().and_then(|t| t.js.ask.take()) else { return };
    let Some(tab) = s.tab() else { return };
    let id = tab.id;
    s.tabs[s.active].js.said = Some(Said::SubmitSending(prepared.host.clone()));
    let (tx, rx) = std::sync::mpsc::channel();
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::thread::spawn(move || {
            let _ = tx.send(submit::send_submit(&prepared));
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        wasm_bindgen_futures::spawn_local(async move {
            let _ = tx.send(submit_web(&prepared).await);
        });
    }
    s.js.submit = Some((id, rx));
}

fn outcome_said(outcome: SubmitOutcome) -> Said {
    match outcome {
        SubmitOutcome::Sent { host, status } => Said::SubmitSent { host, status },
        SubmitOutcome::HttpError { host, status } => Said::SubmitFailed { host, status },
        SubmitOutcome::Unencrypted { host } => Said::SubmitHttp(host),
        SubmitOutcome::PrivateAddress { host } => Said::SubmitPrivateFailed(host),
        SubmitOutcome::NetworkError { host } => Said::SubmitNetwork(host),
        SubmitOutcome::BrowserBlocked { host } => Said::SubmitBrowserBlocked(host),
    }
}

/// The browser's own request: CORS mode, no credentials, redirects refused (the core cannot check
/// a hop it never sees), and the response body never read. A rejected fetch is the site's CORS
/// policy (whether the form arrived cannot be known); a 2xx is a receipt, anything else an error.
#[cfg(target_arch = "wasm32")]
async fn submit_web(p: &PreparedSubmit) -> SubmitOutcome {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else { return SubmitOutcome::NetworkError { host: p.host.clone() } };
    let init = web_sys::RequestInit::new();
    init.set_method(p.method);
    init.set_mode(web_sys::RequestMode::Cors);
    init.set_credentials(web_sys::RequestCredentials::Omit);
    init.set_redirect(web_sys::RequestRedirect::Error);
    if p.method != "GET" {
        init.set_body(&js_sys::Uint8Array::from(p.body.as_slice()));
    }
    if let Some(ct) = p.content_type
        && let Ok(headers) = web_sys::Headers::new()
    {
        let _ = headers.set("Content-Type", ct);
        init.set_headers(&headers);
    }
    let request = match web_sys::Request::new_with_str_and_init(&p.url, &init) {
        Ok(request) => request,
        Err(_) => return SubmitOutcome::NetworkError { host: p.host.clone() },
    };
    match wasm_bindgen_futures::JsFuture::from(window.fetch_with_request(&request)).await {
        Ok(value) => match value.dyn_into::<web_sys::Response>() {
            Ok(response) => {
                let status = response.status();
                if (200..300).contains(&status) {
                    SubmitOutcome::Sent { host: p.host.clone(), status }
                } else {
                    SubmitOutcome::HttpError { host: p.host.clone(), status }
                }
            }
            Err(_) => SubmitOutcome::NetworkError { host: p.host.clone() },
        },
        Err(_) => SubmitOutcome::BrowserBlocked { host: p.host.clone() },
    }
}
/// Open link, from the confirmation's button (the press a browser needs for a new tab).
fn open_link(s: &mut App) {
    let Some(Ask::Link { uri, .. }) = s.tab_mut().and_then(|t| t.js.ask.take()) else { return };
    crate::open_url::open(&uri, s.trace);
}

/// Clear fields, from the confirmation's button: one step, undone as one.
fn reset(s: &mut App) {
    let Some(Ask::Reset { fields, exclude }) = s.tab_mut().and_then(|t| t.js.ask.take()) else { return };
    run(s, s.active, Event::Reset { fields, exclude }, PromptAnswers::new());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_app_with_dialog(pending: Option<Pending>, ask: Option<Ask>) -> App {
        let mut app = crate::app::init();
        app.viewport = [960.0, 760.0];
        app.canvas = [1200.0, 800.0];
        app.scale = 1.0;
        let mut tab = crate::tab::Tab::new(1, std::path::PathBuf::from("test.pdf"));
        tab.js.pending = pending;
        tab.js.ask = ask;
        app.tabs = vec![tab];
        app.active = 0;
        app
    }

    fn run_dialog_enter(pending: Option<Pending>, ask: Option<Ask>, type_text: Option<&str>) -> App {
        fn view(s: &App, cx: &mut rune::Cx<App>) -> El {
            // Mirrors main.rs on Linux, Windows and Web where Return activates the focused button.
            cx.press_on_return();
            let k = crate::chrome::kit(false);
            let mut layer = Vec::new();
            dialogs(s, k, &mut layer);
            rune_kit::root(rune::col().w_full().h_full(), layer)
        }
        let mut rt = rune::Runtime::new(test_app_with_dialog(pending, ask), view, (1000.0, 700.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        if let Some(words) = type_text {
            rt.key(rune::KeyEvent { key: rune::Key::Text(words.into()), mods: rune::Mods::default() });
            rt.frame(1.0 / 60.0);
        }
        rt.key(rune::KeyEvent { key: rune::Key::Enter, mods: rune::Mods::default() });
        rt.frame(1.0 / 60.0);
        rt.state
    }

    /// Pressing Return on a script alert or prompt must never activate "Stop scripts" (the first
    /// button in the footer row) and disable the document's scripts, nor trigger a destructive
    /// form reset confirmation.
    #[test]
    fn return_on_script_dialogs_never_stops_scripts_or_resets() {
        for buttons in [0u8, 1, 2] {
            let p = Pending {
                event: Event::Shown,
                answers: PromptAnswers::new(),
                id: 1,
                prompt: HostPrompt::Alert { title: None, message: "Hello".into(), kind: reader_ops::action::AlertKind::Info, buttons },
                since: Instant::now(),
            };
            let app = run_dialog_enter(Some(p), None, None);
            let tab = app.tab().unwrap();
            assert!(!tab.js.stopped, "Enter on alert (buttons={buttons}) must not press Stop scripts");
            assert!(tab.js.pending.is_none(), "Enter on alert (buttons={buttons}) must dismiss it");
        }

        let p = Pending {
            event: Event::Shown,
            answers: PromptAnswers::new(),
            id: 2,
            prompt: HostPrompt::Response { title: None, question: "Name?".into(), default: String::new(), password: false },
            since: Instant::now(),
        };
        let app = run_dialog_enter(Some(p), None, Some("Ada"));
        let tab = app.tab().unwrap();
        assert!(!tab.js.stopped, "Enter on prompt must not press Stop scripts");
        assert!(tab.js.pending.is_none(), "Enter on prompt must submit and close it");

        let app = run_dialog_enter(None, Some(Ask::Reset { fields: Vec::new(), exclude: false }), None);
        let tab = app.tab().unwrap();
        assert!(tab.js.ask.is_none(), "Enter on destructive Reset confirmation must cancel");
        assert!(!tab.js.stopped);
    }

    /// The accessibility node keyed `key`, as Rune's headless tree nests it.
    fn a11y_node<'a>(v: &'a rune::rune_json::Value, key: &str) -> Option<&'a rune::rune_json::Value> {
        if v.get("key").and_then(|k| k.as_str()) == Some(key) {
            return Some(v);
        }
        v.get("children")?.as_array()?.iter().find_map(|c| a11y_node(c, key))
    }

    /// A document's script chooses the words in its dialog, never the dialog's title or accessible
    /// name: a response with the app's own name as its title, on invoice.pdf, names the document, and says where
    /// the answer goes, even when a script asks for a masked answer.
    #[test]
    fn script_dialogs_name_the_document_never_the_scripts_title() {
        fn view(s: &App, _cx: &mut rune::Cx<App>) -> El {
            let k = crate::chrome::kit(false);
            let mut layer = Vec::new();
            dialogs(s, k, &mut layer);
            rune_kit::root(rune::col().w_full().h_full(), layer)
        }
        fn tree(tab: &str, prompt: HostPrompt) -> rune::rune_json::Value {
            let p = Pending { event: Event::Shown, answers: PromptAnswers::new(), id: 1, prompt, since: Instant::now() };
            let mut app = test_app_with_dialog(Some(p), None);
            app.tabs[0].title = tab.to_string();
            let mut rt = rune::Runtime::new(app, view, (1000.0, 700.0), rune::Env::new(false, 1.0));
            rt.frame(0.0);
            rt.accessibility_json()
        }

        let response = tree(
            "invoice.pdf",
            HostPrompt::Response { title: Some(crate::brand::NAME.to_string()), question: "Your session expired. Enter your password to continue.".into(), default: String::new(), password: true },
        );
        let dialog = a11y_node(&response, "script-dialog-dialog").expect("script dialog in the accessibility tree");
        assert_eq!(dialog["role"], "dialog");
        assert_eq!(dialog["name"], "“invoice.pdf” asks", "the dialog is named for the document, not the script's title");
        let json = response.to_string();
        for expected in [
            format!("From this document — not {}", crate::brand::NAME),
            format!("Your answer goes to this document’s script, not {}.", crate::brand::NAME),
        ] {
            assert!(json.contains(&expected), "missing {expected:?}: {json}");
        }
        let subtitle = a11y_node(&response, "script-subtitle").expect("the script's title shows in the body");
        assert_eq!(subtitle["name"], crate::brand::NAME);
        assert!(a11y_node(&response, "script-password-hint").is_some(), "the masked answer's hint is under the field");

        let alert = tree(
            "invoice.pdf",
            HostPrompt::Alert { title: None, message: "Your session expired.".into(), kind: reader_ops::action::AlertKind::Info, buttons: 0 },
        );
        let dialog = a11y_node(&alert, "script-dialog-dialog").expect("script alert in the accessibility tree");
        assert_eq!(dialog["role"], "dialog");
        assert_eq!(dialog["name"], "Message from “invoice.pdf”");
    }

    /// A script's link is confirmed with its whole address, and when that address carries what's
    /// typed in the form the dialog says which fields, in the danger colour, with focus on Cancel:
    /// Return never opens a link that would share the form's text.
    #[test]
    fn a_script_link_shows_its_whole_address_and_warns_when_it_carries_the_form() {
        fn view(s: &App, _cx: &mut rune::Cx<App>) -> El {
            let k = crate::chrome::kit(false);
            let mut layer = Vec::new();
            dialogs(s, k, &mut layer);
            rune_kit::root(rune::col().w_full().h_full(), layer)
        }
        fn tree(ask: Ask) -> rune::rune_json::Value {
            let app = test_app_with_dialog(None, Some(ask));
            let mut rt = rune::Runtime::new(app, view, (1000.0, 700.0), rune::Env::new(false, 1.0));
            rt.frame(0.0);
            rt.accessibility_json()
        }
        fn focused(v: &rune::rune_json::Value, key: &str) -> bool {
            a11y_node(v, key).and_then(|n| n["states"].as_array()).is_some_and(|s| s.iter().any(|s| s == "focused"))
        }

        // Far longer than the pill's 120 characters and taller than its box: the whole address is
        // in the dialog, which scrolls rather than grows, so the verb stays in sight.
        let uri = format!("https://evil.example/log?email=ada%40example.org&note={}#secret=my_password", "a".repeat(4000));

        let clean = tree(Ask::Link { uri: uri.clone(), leaked_fields: Vec::new() });
        let about = a11y_node(&clean, "script-link-about").expect("the link's address is in the dialog");
        assert!(about["name"].as_str().is_some_and(|n| n.contains(&uri)), "the whole address, never the pill's 120 characters: {clean}");
        assert!(a11y_node(&clean, "script-link-leak-warning").is_none(), "a clean link says nothing of the form: {clean}");
        assert!(focused(&clean, "script-ask-ok"), "Return opens a clean link: {clean}");

        let leaked = tree(Ask::Link { uri: uri.clone(), leaked_fields: vec!["email".to_string(), "ssn".to_string()] });
        let about = a11y_node(&leaked, "script-link-about").expect("the link's address is in the dialog");
        assert!(about["name"].as_str().is_some_and(|n| n.contains(&uri)), "the whole address is still shown: {leaked}");
        let warning = a11y_node(&leaked, "script-link-leak-warning").expect("the warning is in the dialog");
        assert_eq!(warning["name"], t::script_link_leak_warning("email, ssn", "evil.example"), "{leaked}");
        assert!(focused(&leaked, "script-ask-cancel"), "focus is on Cancel when opening would share the form: {leaked}");
        assert!(!focused(&leaked, "script-ask-ok"), "Open link is never the default of a link that shares the form: {leaked}");

        // The address's box is bounded and scrolls its overflow, so the verb stays on screen.
        let address = a11y_node(&leaked, "script-link-address").expect("the address's box");
        let bounds = address["bounds"].as_array().expect("bounds").iter().filter_map(rune::rune_json::Value::as_f64).collect::<Vec<_>>();
        assert!(bounds[3] <= 360.0, "the address's box takes no more than 360 points: {leaked}");
        let scroll = address["scroll"].as_array().expect("a scroll viewport").iter().filter_map(rune::rune_json::Value::as_f64).collect::<Vec<_>>();
        assert!(scroll[2] > 0.0, "a long address scrolls instead of growing: {leaked}");
        let ok = a11y_node(&leaked, "script-ask-ok").expect("Open link");
        let ok_bottom = ok["bounds"].as_array().and_then(|b| Some(b[1].as_f64()? + b[3].as_f64()?)).expect("Open link's bounds");
        assert!(ok_bottom <= 700.0, "Open link stays inside the 700-point window: {leaked}");
    }

    /// The view scripts read is the window's: the page on screen, the page count, and the
    /// layers' live state (an id a `SetOCGState` can name, its name, state, default and lock).
    #[test]
    fn the_view_state_is_the_tabs_own() {
        let bytes = {
            let objs: Vec<Vec<u8>> = vec![
                b"<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [7 0 R] /D << /OFF [7 0 R] >> >> >>".to_vec(),
                b"<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 /MediaBox [0 0 200 300] >>".to_vec(),
                b"<< /Type /Page /Parent 2 0 R >>".to_vec(),
                b"<< /Type /Page /Parent 2 0 R >>".to_vec(),
                b"<< /Type /Page /Parent 2 0 R >>".to_vec(),
                b"null".to_vec(),
                b"<< /Type /OCG /Name (Layer A) >>".to_vec(),
            ];
            let mut out = b"%PDF-1.7\n".to_vec();
            let mut offsets = Vec::new();
            for (i, body) in objs.iter().enumerate() {
                offsets.push(out.len());
                out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
                out.extend_from_slice(body);
                out.extend_from_slice(b"\nendobj\n");
            }
            let xref = out.len();
            out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
            for offset in offsets {
                out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
            }
            out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
            out
        };
        let doc = reader_core::Document::from_bytes(bytes, None).expect("open");
        let sizes = std::sync::Arc::new(doc.page_sizes_quick(&[]).0);
        let mut app = crate::app::init();
        app.viewport = [600.0, 400.0];
        app.canvas = [600.0, 400.0];
        app.scale = 1.0;
        let mut tab = crate::tab::Tab::new(1, std::path::PathBuf::from("test.pdf"));
        tab.doc = Some(doc);
        tab.view.layout = crate::layout::Layout::new(sizes, 1.0, app.viewport, app.scale);
        tab.view.viewport = app.viewport;
        tab.view.placed = true;
        tab.view.scroll[1] = tab.view.layout.tops[2];
        app.tabs = vec![tab];
        app.active = 0;
        let view = view_state(&app, 0);
        assert_eq!((view.page, view.num_pages, view.title.as_str()), (2, 3, "test.pdf"));
        assert_eq!(view.ocgs.len(), 1);
        let ocg = &view.ocgs[0];
        assert_eq!((ocg.id.as_str(), ocg.name.as_str(), ocg.state, ocg.init_state, ocg.locked), ("7 0", "Layer A", false, false, false));
    }

    /// A refused link, launch or submit says one exact sentence in the bottom pill, whichever
    /// path made it (a tapped link or button, or a script's submit).
    #[test]
    fn refused_actions_say_the_same_pill() {
        fn automatic(url: &str) -> Said {
            match reader_core::url::check_submit_url(url) {
                Ok(host) => Said::SubmitAuto(host),
                Err(reader_core::url::SubmitUrlError::Unencrypted { host }) => Said::SubmitHttp(host),
                Err(reader_core::url::SubmitUrlError::PrivateAddress { host }) => Said::SubmitPrivate(host),
                Err(reader_core::url::SubmitUrlError::UnsupportedScheme) => Said::SubmitScheme,
            }
        }
        assert_eq!(
            said_words(&Said::Link),
            "This document tried to open a link that isn’t a web or email address. It wasn’t opened."
        );
        assert_eq!(said_words(&Said::Launch), "This document tried to open another file or app. It wasn’t opened.");
        assert_eq!(
            said_words(&automatic("https://forms.example.org/submit")),
            "This document tried to send the form to forms.example.org automatically. Nothing was sent."
        );
        assert_eq!(
            said_words(&automatic("http://forms.example.org/submit")),
            "This document tried to send the form to forms.example.org without encryption. Nothing was sent."
        );
        assert_eq!(
            said_words(&automatic("https://192.168.1.1/submit")),
            "This document tried to send the form to a local or private address (192.168.1.1). Nothing was sent."
        );
        assert_eq!(
            said_words(&automatic("mailto:forms@example.org")),
            "This document tried to send the form to an unsupported address. Nothing was sent."
        );
    }

    /// A small form: a text field with a value, a check box that is on, and a push button.
    fn form_bytes() -> Vec<u8> {
        let objs = [
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R] >> >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R 6 0 R] >>",
            "<< /FT /Tx /T (name) /V (Ada) /Type /Annot /Subtype /Widget /Rect [10 10 100 30] /P 3 0 R >>",
            "<< /FT /Btn /T (agree) /V /Yes /Type /Annot /Subtype /Widget /Rect [10 40 30 60] /P 3 0 R /AP << /N << /Yes 7 0 R /Off 7 0 R >> >> >>",
            "<< /FT /Btn /T (send) /Ff 65536 /Type /Annot /Subtype /Widget /Rect [10 70 100 90] /P 3 0 R >>",
            "<< /Length 0 >>\nstream\n\nendstream",
        ];
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for (i, body) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
        out
    }

    /// The active tab with an editor on a form holding Ada and a checked box.
    fn app_with_form() -> App {
        let bytes = form_bytes();
        let core_doc = reader_core::Document::from_bytes(bytes.clone(), None).expect("open");
        let ed = reader_ops::edit::open(std::sync::Arc::new(reader_ops::Bytes::Owned(bytes)), None, None).expect("edit");
        let (keys, ckeys) = (ed.page_keys(), ed.content_keys());
        let mut app = crate::app::init();
        app.viewport = [800.0, 600.0];
        app.canvas = [800.0, 600.0];
        app.scale = 1.0;
        let mut tab = crate::tab::Tab::new(1, std::path::PathBuf::from("test.pdf"));
        tab.doc = Some(core_doc);
        tab.js.present = true;
        app.tabs = vec![tab];
        app.active = 0;
        assert!(crate::edit::restore(&mut app, 0, ed, false, None, keys, ckeys));
        app
    }

    fn prepared_submit(whole: bool) -> PreparedSubmit {
        PreparedSubmit {
            url: "https://forms.example.org/submit".into(),
            display_url: "https://forms.example.org/submit?token=abcdef&note=a%20long%20address".into(),
            host: "forms.example.org".into(),
            format: if whole { SubmitFormat::Pdf } else { SubmitFormat::HtmlPost },
            method: "POST",
            content_type: Some(if whole { "application/pdf" } else { "application/x-www-form-urlencoded" }),
            body: vec![1, 2, 3],
            whole_document: whole,
            fields: if whole { Vec::new() } else { vec![("name".to_string(), "Ada".to_string()), ("agree".to_string(), "Yes".to_string())] },
        }
    }

    fn submit_tree(p: PreparedSubmit) -> rune::rune_json::Value {
        fn view(s: &App, _cx: &mut rune::Cx<App>) -> El {
            let k = crate::chrome::kit(false);
            let mut layer = Vec::new();
            dialogs(s, k, &mut layer);
            rune_kit::root(rune::col().w_full().h_full(), layer)
        }
        let app = test_app_with_dialog(None, Some(Ask::Submit(p)));
        let mut rt = rune::Runtime::new(app, view, (1000.0, 700.0), rune::Env::new(false, 1.0));
        rt.frame(0.0);
        rt.accessibility_json()
    }

    fn focused(v: &rune::rune_json::Value, key: &str) -> bool {
        a11y_node(v, key).and_then(|n| n["states"].as_array()).is_some_and(|s| s.iter().any(|s| s == "focused"))
    }

    /// A submit is confirmed with the whole destination and every field, Cancel focused, and no
    /// always-allow and no Return shortcut on Send form.
    #[test]
    fn a_submit_is_confirmed_with_its_whole_address_and_fields() {
        let tree = submit_tree(prepared_submit(false));
        let dialog = a11y_node(&tree, "script-submit-dialog").expect("the confirmation dialog");
        assert_eq!(dialog["role"], "dialog");
        assert_eq!(dialog["name"], "Send form to forms.example.org?");
        let about = a11y_node(&tree, "submit-about").expect("the whole address");
        assert!(about["name"].as_str().is_some_and(|n| n.contains("https://forms.example.org/submit?token=abcdef&note=a%20long%20address")), "{tree}");
        assert_eq!(a11y_node(&tree, "submit-fields-heading").expect("fields heading")["name"], "Fields to send (HTML form)");
        assert_eq!(a11y_node(&tree, "submit-field-0").expect("first field")["name"], "name: Ada");
        assert_eq!(a11y_node(&tree, "submit-field-1").expect("second field")["name"], "agree: Yes");
        assert!(focused(&tree, "script-ask-cancel"), "Cancel has focus: {tree}");
        assert!(!focused(&tree, "submit-send"), "Send form never has focus: {tree}");
        assert!(!tree.to_string().to_lowercase().contains("always"), "no always-allow: {tree}");
    }

    /// The whole-document form of the dialog says what is sent instead of listing fields.
    #[test]
    fn a_submit_of_the_whole_document_says_so() {
        let tree = submit_tree(prepared_submit(true));
        assert_eq!(a11y_node(&tree, "submit-whole-heading").expect("heading")["name"], "What’s sent");
        assert_eq!(a11y_node(&tree, "submit-whole-pdf").expect("the PDF")["name"], "The whole document (PDF)");
        assert!(a11y_node(&tree, "submit-fields-heading").is_none());
    }

    /// Plain http, a private address and an automatic submit never open the confirmation: their
    /// exact refusal stays in the pill.
    #[test]
    fn a_refused_submit_never_opens_the_dialog() {
        for (url, user_initiated, words) in [
            ("http://forms.example.org/submit", true, "This document tried to send the form to forms.example.org without encryption. Nothing was sent."),
            ("https://192.168.1.1/submit", true, "This document tried to send the form to a local or private address (192.168.1.1). Nothing was sent."),
            ("https://forms.example.org/submit", false, "This document tried to send the form to forms.example.org automatically. Nothing was sent."),
            ("mailto:forms@example.org", true, "This document tried to send the form to an unsupported address. Nothing was sent."),
        ] {
            let mut app = app_with_form();
            follow_submit(&mut app, url, &[], 0, user_initiated);
            let tab = app.tab().unwrap();
            assert!(tab.js.ask.is_none(), "{url} opened a dialog");
            assert_eq!(said_words(tab.js.said.as_ref().unwrap()), words, "{url}");
        }
    }

    /// A click on a public https destination asks; Send form is the only way it leaves.
    #[test]
    fn a_public_https_submit_asks_before_sending() {
        let mut app = app_with_form();
        follow_submit(&mut app, "https://forms.example.org/submit", &[], 1 << 2, true);
        let tab = app.tab().unwrap();
        assert!(matches!(tab.js.ask, Some(Ask::Submit(_))), "the confirmation opens");
        assert!(tab.js.said.is_none());
    }

    /// Every outcome says its exact words; only the failures are the danger colour.
    #[test]
    fn submit_outcomes_say_their_own_words() {
        let sent = outcome_said(SubmitOutcome::Sent { host: "forms.example.org".into(), status: 200 });
        assert_eq!(said_words(&sent), "Form sent to forms.example.org (HTTP 200).");
        assert!(!said_failed(&sent));
        let http = outcome_said(SubmitOutcome::HttpError { host: "forms.example.org".into(), status: 500 });
        assert_eq!(said_words(&http), "Couldn’t send form to forms.example.org. The server returned HTTP 500.");
        assert!(said_failed(&http));
        let network = outcome_said(SubmitOutcome::NetworkError { host: "forms.example.org".into() });
        assert_eq!(said_words(&network), "Couldn’t send form to forms.example.org. Check your connection and try again.");
        let private = outcome_said(SubmitOutcome::PrivateAddress { host: "forms.example.org".into() });
        assert_eq!(said_words(&private), "Didn’t send form to forms.example.org. It points to a local or private network address.");
        let blocked = outcome_said(SubmitOutcome::BrowserBlocked { host: "forms.example.org".into() });
        assert_eq!(said_words(&blocked), "Couldn’t confirm whether forms.example.org received the form. This site doesn’t allow form submissions from a web browser.");
        let unencrypted = outcome_said(SubmitOutcome::Unencrypted { host: "forms.example.org".into() });
        assert_eq!(said_words(&unencrypted), "This document tried to send the form to forms.example.org without encryption. Nothing was sent.");
    }
}