//! Push-button tabs a document script switches (#648), through the real app on Rune's headless
//! Runtime: the form's three tabs share one area of the page, each tab's button calls the
//! document's `showTab(n)` without a receiver, which hides one tab's fields and shows another's
//! through `field.display` and recolours the buttons from colours the script added to `color`; the
//! script keeps its state in hidden fields with `eval` and `toSource()`. Steps: a tab's button
//! pressed, and text typed into a field of the tab in view, clicked where every tab's field lies.
//! After every step: the page's form elements (what can be clicked and typed into) are exactly the
//! tab in view's fields, the document shows exactly them, the tab in view has its colour, and what
//! was typed went to the field shown, never to one hidden under it.
//!
//! --plant-bug leaves the view's fields as they were before a press (a view not told the script
//! changed them): the checks that pass clean runs must fail.

use super::{Desktop, Pdf, Rt, esc, settle, snap, stream};
use crate::common;
use reader_desktop::edit;
use reader_desktop::rune::{Key, KeyEvent, Mods};
use reader_desktop::tab::Fit;
use reader_ops::edit::forms::{self, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World, expect_eq};

const HOST: &str = "desktop-ui-scripted-tabs";
const BUG: &str = "desktop-ui-scripted-tabs-stale-view";
const TABS: usize = 3;
const FIELDS: usize = 2;
const TEXTS: [&str; 3] = ["Ana", "Zo\u{eb}", "x y"];
const ON: [f64; 3] = [0.33, 0.53, 0.55];
const OFF: [f64; 3] = [0.75, 0.75, 0.75];

const SCRIPT: &str = r##"color.tabOn = ["RGB", 0.33, 0.53, 0.55];
color.tabOff = ["G", 0.75];
var activeTab;
var tabFields = [];
function start() { loadState(); }
function loadState() {
  var parts = this.getField("state").value.split("#");
  for (var i = 0; i < parts.length; i++) { if (parts[i] != "") eval(parts[i]); }
  tabFields = eval(this.getField("stateTabs").value);
}
function showTab(n) {
  if (n == activeTab) return;
  for (var i = 0; i < tabFields[activeTab].length; i++) this.getField(tabFields[activeTab][i]).display = display.hidden;
  for (var i = 0; i < tabFields[n].length; i++) this.getField(tabFields[n][i]).display = display.visible;
  this.getField("tab" + activeTab).fillColor = color.tabOff;
  this.getField("tab" + n).fillColor = color.tabOn;
  activeTab = n;
}
function saveState() {
  showTab(1);
  this.getField("state").value = "activeTab=" + activeTab + "#";
  this.getField("stateTabs").value = tabFields.toSource();
}
"##;

fn action(code: &str) -> String {
    format!("<< /S /JavaScript /JS ({}) >>", esc(code))
}

fn input(t: usize, k: usize) -> String {
    format!("t{t}f{k}")
}

/// One page: the tabs' buttons in a row, then each tab's fields (a read-only label and a text
/// field) in the same two rows, only the first tab's shown.
fn form() -> Vec<u8> {
    let mut p = Pdf::new();
    let mut widgets = Vec::new();
    let mut next = 10;
    let mut add = |p: &mut Pdf, body: String| {
        p.str(next, body);
        widgets.push(next);
        next += 1;
    };
    for t in 1..=TABS {
        let (x, bg) = (40 + (t - 1) * 154, if t == 1 { "0.33 0.53 0.55" } else { "0.75" });
        add(&mut p, format!("<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (tab{t}) /Rect [{x} 724 {} 744] /P 3 0 R /F 4 /MK << /BG [{bg}] /CA (Tab {t}) >> /DA (/Helv 9 Tf 0 g) /A {} >>", x + 150, action(&format!("showTab({t});"))));
    }
    let mut tabs = vec!["null".to_string()];
    for t in 1..=TABS {
        let flags = if t == 1 { 4 } else { 2 };
        let mut names = Vec::new();
        for k in 1..=FIELDS {
            let (name, y) = (input(t, k), 690 - (k - 1) * 30);
            add(&mut p, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /Ff 1 /T ({name}Label) /V ({name}:) /Rect [40 {y} 114 {}] /P 3 0 R /F {flags} /DA (/Helv 10 Tf 0 g) >>", y + 20));
            add(&mut p, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /V () /Rect [120 {y} 400 {}] /P 3 0 R /F {flags} /DA (/Helv 10 Tf 0 g) /MK << /BC [0.6] >> >>", y + 20));
            names.push(format!("\"{name}Label\", \"{name}\""));
        }
        tabs.push(format!("[{}]", names.join(", ")));
    }
    for (name, value) in [("state", "activeTab=1#".to_string()), ("stateTabs", format!("[{}]", tabs.join(", ")))] {
        add(&mut p, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /V ({}) /Rect [0 0 0 0] /P 3 0 R /F 2 >>", esc(&value)));
    }
    let refs = widgets.iter().map(|n| format!("{n} 0 R")).collect::<Vec<_>>().join(" ");
    p.str(1, format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{refs}] /DA (/Helv 10 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> /Names << /JavaScript << /Names [(tabs) 6 0 R] >> >> /OpenAction 7 0 R /AA << /WS 8 0 R >> >>"));
    p.str(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    p.str(3, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /Helv 5 0 R >> >> /Contents 4 0 R /Annots [{refs}] >>"));
    p.str(4, stream("BT /Helv 16 Tf 40 760 Td (Travel expense claim) Tj ET", ""));
    p.str(5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    p.str(6, action(SCRIPT));
    p.str(7, action("this.start();"));
    p.str(8, action("saveState();"));
    p.finish()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) enum Action {
    /// Tab n's button pressed.
    Press(usize),
    /// Text typed over the tab in view's k-th field, clicked where every tab's k-th field lies.
    Type { tab: usize, k: usize, text: String },
}

/// What the app shows after a step.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Seen {
    /// The fields the page has elements for (buttons and text fields; labels are read-only).
    elements: Vec<String>,
    /// The text fields the document shows.
    shown: Vec<String>,
    backgrounds: Vec<Option<[f64; 3]>>,
    values: BTreeMap<String, String>,
}

/// The field a page element is for: `form-<index>-<widget>`, `form-text-<index>-<widget>` typing.
fn element_field(rt: &Rt, key: &str) -> Option<String> {
    let rest = key.strip_prefix("form-text-").or_else(|| key.strip_prefix("form-"))?;
    let index: usize = rest.split('-').next()?.parse().ok()?;
    rt.state.tab()?.edit.fields.get(index).map(|f| f.name.clone())
}

fn seen(rt: &Rt) -> Result<Seen, String> {
    let tab = rt.state.tab().ok_or("no document")?;
    // The document as the app has it: its editor's, once a script or a person changed it.
    let fields = match tab.edit.editor.as_ref() {
        Some(editor) => forms::fields(&editor.doc),
        None => tab.edit.fields.clone(),
    };
    let mut elements: Vec<String> = rt.elements().iter().filter_map(|e| e.key.as_deref().and_then(|k| element_field(rt, k))).collect();
    elements.sort();
    elements.dedup();
    let inputs: Vec<String> = (1..=TABS).flat_map(|t| (1..=FIELDS).map(move |k| input(t, k))).collect();
    Ok(Seen {
        elements,
        shown: fields.iter().filter(|f| inputs.contains(&f.name) && f.widgets.iter().all(|w| w.is_visible())).map(|f| f.name.clone()).collect(),
        backgrounds: (1..=TABS).map(|t| fields.iter().find(|f| f.name == format!("tab{t}")).and_then(|f| f.widgets[0].background)).collect(),
        values: fields.iter().filter(|f| inputs.contains(&f.name)).map(|f| (f.name.clone(), if let Value::Text(t) = &f.value { t.clone() } else { String::new() })).collect(),
    })
}

fn index_of(rt: &Rt, name: &str) -> Result<usize, String> {
    rt.state.tab().and_then(|t| t.edit.fields.iter().position(|f| f.name == name)).ok_or_else(|| format!("no field {name}"))
}

fn step(rt: &mut Rt, action: &Action, planted: bool) -> Result<(), String> {
    // The form fits the window's width at its top: every widget is in view.
    rt.state.fit(Fit::Width);
    rt.state.go_to_page(0, None);
    settle(rt);
    match action {
        Action::Press(t) => {
            let before = rt.state.tab().map(|t| t.edit.fields.clone());
            let button = index_of(rt, &format!("tab{t}"))?;
            rt.try_click(&format!("form-{button}-0")).map_err(|e| e.to_string())?;
            settle(rt);
            if planted && let (Some(before), Some(tab)) = (before, rt.state.tab_mut()) {
                tab.edit.fields = before;
                settle(rt);
            }
        }
        Action::Type { tab, k, text } => {
            let field = index_of(rt, &input(*tab, *k))?;
            rt.try_click(&format!("form-{field}-0")).map_err(|e| e.to_string())?;
            settle(rt);
            // What the field holds is replaced: select it all first.
            super::mod_key(rt, 'a');
            settle(rt);
            for ch in text.chars() {
                rt.key(KeyEvent { key: Key::Text(ch.to_string()), mods: Mods::default() });
            }
            // The keys reach the field on the next frame; then leave it as a click away does.
            settle(rt);
            if !edit::forms::leave_focused(&mut rt.state) {
                return Err(format!("the commit of {text:?} was refused"));
            }
            settle(rt);
        }
    }
    Ok(())
}

pub(super) struct ScriptedTabs;

impl Host for ScriptedTabs {
    type App = Desktop;
    type Action = Action;
    type Reply = Seen;
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        let path = dir.join("tabbed-form.pdf");
        std::fs::write(&path, form()).map_err(|e| Failure::assert(HOST, e.to_string()))?;
        let app = Desktop::start(dir)?;
        app.run(move |rt| {
            rt.state.open_path(path);
            settle(rt);
            Ok(snap(rt))
        })
        .map_err(|e| Failure::assert(HOST, e))?;
        Ok(app)
    }

    fn act(&self, app: &mut Desktop, action: Action, ctx: &HostCtx) -> Result<Seen, Failure> {
        let planted = ctx.bug.as_deref() == Some(BUG);
        let out = Arc::new(Mutex::new(None));
        let put = Arc::clone(&out);
        app.run(move |rt| {
            step(rt, &action, planted)?;
            *put.lock().map_err(|e| e.to_string())? = Some(seen(rt)?);
            Ok(snap(rt))
        })
        .map_err(|e| Failure::assert(HOST, e))?;
        let seen = out.lock().ok().and_then(|mut s| s.take());
        seen.ok_or_else(|| Failure::assert(HOST, "nothing seen"))
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct State {
    active: usize,
    values: BTreeMap<String, String>,
}

impl Test for ScriptedTabs {
    type State = State;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo { id: HOST.into(), max_steps: Some(8), bug: Some(BUG.into()), ..Default::default() }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, ScriptedTabs)
    }

    fn state(&self) -> State {
        State { active: 1, values: (1..=TABS).flat_map(|t| (1..=FIELDS).map(move |k| (input(t, k), String::new()))).collect() }
    }

    fn choices(&self, w: &World<'_, State>) -> Vec<Choice<Action>> {
        let s = &*w.state;
        let mut c: Vec<Choice<Action>> = (1..=TABS).map(|t| Choice::exact(Action::Press(t)).weight(2)).collect();
        for k in 1..=FIELDS {
            for text in TEXTS {
                c.push(Choice::exact(Action::Type { tab: s.active, k, text: text.into() }));
            }
        }
        c
    }

    fn act(&self, w: &mut World<'_, State>, action: Action) -> Result<(), Failure> {
        let s = &mut *w.state;
        match &action {
            Action::Press(t) => s.active = *t,
            Action::Type { tab, k, text } => {
                s.values.insert(input(*tab, *k), text.clone());
            }
        }
        w.send(HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, State>, _sent: &Sent, reply: serde_json::Value) -> Result<(), Failure> {
        let s = &*w.state;
        let seen: Seen = serde_json::from_value(reply).map_err(|e| Failure::assert("reply", e.to_string()))?;
        let inputs: Vec<String> = (1..=FIELDS).map(|k| input(s.active, k)).collect();
        let mut elements: Vec<String> = inputs.iter().cloned().chain((1..=TABS).map(|t| format!("tab{t}"))).collect();
        elements.sort();
        expect_eq!("only-the-tab-in-view-can-be-clicked", seen.elements, elements);
        expect_eq!("only-the-tab-in-view-shows", seen.shown, inputs);
        let colours: Vec<Option<[f64; 3]>> = (1..=TABS).map(|t| Some(if t == s.active { ON } else { OFF })).collect();
        expect_eq!("the-tab-in-view-has-its-colour", seen.backgrounds, colours);
        expect_eq!("typing-goes-to-the-field-shown", seen.values, s.values);
        Ok(())
    }
}