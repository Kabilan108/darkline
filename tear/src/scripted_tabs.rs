//! Push-button "tabs" in a scripted form, through reader-js' JsSession on an EditDoc as the apps
//! drive it (#648). Every trial writes a different form from its seed: two to four tabs of one to
//! three fields each, the tab shown when it opens, and which of a legacy form's habits its
//! document script has: its own colours added to `color`, its functions called without a receiver
//! (`this` must still be the document), its state read back with `eval` and written with
//! `toSource()`; or the modern spelling of each. Then seeded steps: a tab pressed, a shown field
//! filled in, a save (Will Save, a rewrite or an incremental update, the file reopened and opened),
//! a value printed by `uneval` and read back with `eval`, and a probe of `this` and `color`.
//!
//! After every step: exactly the fields of the tab in view are shown, each tab's colour says
//! whether it's the one in view, every value typed is kept, the saved state is what the form's own
//! script writes, no script failed and the session is alive. A save renders the saved file with
//! reader-core: a shown field's label and text are drawn, a hidden one's nothing. `uneval` prints
//! what SpiderMonkey prints (its format modelled here in Rust), `toSource()` the same, and `eval`
//! reads it back to the same text.
//!
//! --plant-bug drops what a tab's press changed (a host that never applies the script's change);
//! --bug-name `scripted-tabs-save-skips-will-save` saves without the Will Save script, and
//! `scripted-tabs-reopen-skips-open` reopens without the document opening. The same checks fail.

use crate::common;
use reader_core::{Bitmap, CancelToken, Document, RenderRequest};
use reader_js::{JsOutcome, JsSession, PromptAnswers};
use reader_ops::Bytes;
use reader_ops::action::{ActionEffect, ActionHost, DocViewState, HostPrompt, PromptAnswer};
use reader_ops::edit::forms::{self, Value};
use reader_ops::edit::{self, EditDoc, SaveMode, SaveOptions};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, HostRng, Hosts, Sent, Test, TestInfo, World, expect_eq};

const HOST: &str = "tabs";
/// Planted in this host: a tab's press runs, and its change is never applied.
const BUG: &str = "scripted-tabs-press-dropped";
const BUG_SKIP_WILL_SAVE: &str = "scripted-tabs-save-skips-will-save";
const BUG_SKIP_OPEN: &str = "scripted-tabs-reopen-skips-open";
const PAGE_HEIGHT: f64 = 792.0;
const ON: [f64; 3] = [0.33, 0.53, 0.55];
const OFF: [f64; 3] = [0.75, 0.75, 0.75];
const TEXTS: [&str; 4] = ["Ana", "O'Brien \"Q\"", "Zo\u{eb} \u{4e2d}\u{6587}", ""];

// ---------- the form ----------

/// What a trial's form is made of.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Plan {
    /// Fields per tab; tabs count from 1.
    pub fields: Vec<usize>,
    /// The tab shown when the form opens.
    pub start: usize,
    /// The colours are added to `color` (or kept in an object of the script's own).
    pub color: bool,
    /// Functions are called without a receiver (or through `this.`).
    pub bare: bool,
    /// State is read with `eval` and written with `toSource()` (or with JSON).
    pub eval: bool,
    /// Where the values a trial prints come from.
    pub salt: u64,
}

impl Plan {
    fn tabs(&self) -> usize {
        self.fields.len()
    }

    /// The input fields of tab `t`.
    fn inputs(&self, t: usize) -> Vec<String> {
        (1..=self.fields[t - 1]).map(|k| format!("t{t}f{k}")).collect()
    }

    /// What `showTab` shows for tab `t`: each field's label, then the field.
    fn shows(&self, t: usize) -> Vec<String> {
        self.inputs(t).into_iter().flat_map(|f| [format!("{f}Label"), f]).collect()
    }

    /// The state the form keeps of which tab shows which fields, as its script writes it.
    fn tab_fields(&self) -> String {
        let tabs: Vec<V> = std::iter::once(V::Null).chain((1..=self.tabs()).map(|t| V::Arr(self.shows(t).into_iter().map(|s| Some(V::Str(s))).collect()))).collect();
        let value = V::Arr(tabs.into_iter().map(Some).collect());
        if self.eval { uneval(&value, true) } else { json(&value) }
    }
}

fn plan(seed: u64) -> Plan {
    let mut rng = HostRng::new(seed);
    let tabs = 2 + rng.next_range(3) as usize;
    let fields = (0..tabs).map(|_| 1 + rng.next_range(3) as usize).collect();
    let start = 1 + rng.next_range(tabs as u64) as usize;
    Plan { fields, start, color: rng.next_range(2) == 0, bare: rng.next_range(2) == 0, eval: rng.next_range(2) == 0, salt: rng.next_u64() }
}

fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            _ => out.push(c),
        }
    }
    out
}

fn action(code: &str) -> String {
    format!("<< /S /JavaScript /JS ({}) >>", esc(code))
}

/// The document script, in the plan's habits.
fn script(p: &Plan) -> String {
    let this = if p.bare { "" } else { "this." };
    let colours = if p.color { "color" } else { "tabColors" };
    let mut s = String::new();
    if p.color {
        s.push_str("color.tabOn = [\"RGB\", 0.33, 0.53, 0.55];\ncolor.tabOff = [\"G\", 0.75];\n");
    } else {
        s.push_str("var tabColors = {tabOn: [\"RGB\", 0.33, 0.53, 0.55], tabOff: [\"G\", 0.75]};\n");
    }
    s.push_str("var activeTab;\nvar tabFields = [];\n");
    s.push_str(&format!("function start() {{ {this}loadState(); }}\n"));
    let assign = if p.eval { "eval(parts[i]);" } else { "activeTab = Number(parts[i].split(\"=\")[1]);" };
    let read = if p.eval { "eval(this.getField(\"stateTabs\").value)" } else { "JSON.parse(this.getField(\"stateTabs\").value)" };
    s.push_str(&format!("function loadState() {{\n  var parts = this.getField(\"state\").value.split(\"#\");\n  for (var i = 0; i < parts.length; i++) {{ if (parts[i] != \"\") {assign} }}\n  tabFields = {read};\n}}\n"));
    s.push_str(&format!(
        "function showTab(n) {{\n  if (n == activeTab) return;\n  for (var i = 0; i < tabFields[activeTab].length; i++) this.getField(tabFields[activeTab][i]).display = display.hidden;\n  for (var i = 0; i < tabFields[n].length; i++) this.getField(tabFields[n][i]).display = display.visible;\n  this.getField(\"tab\" + activeTab).fillColor = {colours}.tabOff;\n  this.getField(\"tab\" + n).fillColor = {colours}.tabOn;\n  activeTab = n;\n}}\n"
    ));
    let write = if p.eval { "tabFields.toSource()" } else { "JSON.stringify(tabFields)" };
    s.push_str(&format!("function saveState() {{\n  {this}showTab(1);\n  this.getField(\"state\").value = \"activeTab=\" + activeTab + \"#\";\n  this.getField(\"stateTabs\").value = {write};\n}}\n"));
    s.push_str("function whoAmI() { return this === doc ? \"doc\" : typeof this; }\n");
    s
}

/// Each tab's fields on rows of their own, so a render tells them apart.
fn row_rect(row: usize, label: bool) -> [f64; 4] {
    let y = 690.0 - row as f64 * 26.0;
    if label { [40.0, y, 114.0, y + 18.0] } else { [120.0, y, 400.0, y + 18.0] }
}

fn fixture(p: &Plan) -> Vec<u8> {
    let this = if p.bare { "" } else { "this." };
    // 1 catalog, 2 pages, 3 page, 4 contents, 5 font, 6 to 8 the scripts, then the widgets.
    let mut objects = vec![
        String::new(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 612 792] >>".to_string(),
        String::new(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_string(),
        action(&script(p)),
        action("this.start();"),
        action(&format!("{this}saveState();")),
    ];
    let mut widgets = Vec::new();
    let mut add = |objects: &mut Vec<String>, body: String| {
        objects.push(body);
        widgets.push(objects.len());
    };
    for t in 1..=p.tabs() {
        let bg = if t == p.start { "0.33 0.53 0.55" } else { "0.75" };
        let x = 40.0 + (t - 1) as f64 * 130.0;
        add(&mut objects, format!("<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (tab{t}) /Rect [{x} 730 {} 750] /P 3 0 R /F 4 /MK << /BG [{bg}] /CA (Tab {t}) >> /DA (/Helv 9 Tf 0 g) /A {} >>", x + 120.0, action(&format!("{this}showTab({t});"))));
    }
    let mut row = 0;
    for t in 1..=p.tabs() {
        let flags = if t == p.start { 4 } else { 2 };
        for name in p.inputs(t) {
            let [a, b, c, d] = row_rect(row, true);
            add(&mut objects, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /Ff 1 /T ({name}Label) /V ({name}:) /Rect [{a} {b} {c} {d}] /P 3 0 R /F {flags} /DA (/Helv 10 Tf 0 g) >>"));
            let [a, b, c, d] = row_rect(row, false);
            add(&mut objects, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /V () /Rect [{a} {b} {c} {d}] /P 3 0 R /F {flags} /DA (/Helv 10 Tf 0 g) >>"));
            row += 1;
        }
    }
    // The probe: a hidden button, so its script is one of the document's (it sees the document's
    // functions as the tabs' buttons do).
    let call = if p.bare { "whoAmI()" } else { "this.whoAmI()" };
    let probe = format!("var o = {{who: whoAmI}}; color.red = [\"G\", 0]; this.getField(\"probe\").value = [whoAmI(), whoAmI.call(null), o.who(), {call}].join() + \"|\" + typeof color.tabOn + \"|\" + color.red;");
    add(&mut objects, format!("<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (probeButton) /Rect [0 0 0 0] /P 3 0 R /F 2 /A {} >>", action(&probe)));
    let hidden = [("state".to_string(), format!("activeTab={}#", p.start)), ("stateTabs".to_string(), p.tab_fields()), ("probe".to_string(), String::new()), ("probe2".to_string(), String::new())];
    for (name, value) in hidden {
        add(&mut objects, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /V ({}) /Rect [0 0 0 0] /P 3 0 R /F 2 >>", esc(&value)));
    }
    let refs = widgets.iter().map(|n| format!("{n} 0 R")).collect::<Vec<_>>().join(" ");
    objects[0] = format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{refs}] /DA (/Helv 10 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >> /Names << /JavaScript << /Names [(tabs) 6 0 R] >> >> /OpenAction 7 0 R /AA << /WS 8 0 R >> >>");
    objects[2] = format!("<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Font << /Helv 5 0 R >> >> /Annots [{refs}] >>");
    common::pdf(&objects)
}

// ---------- values, and SpiderMonkey's source text for them ----------

/// A value a trial prints with `uneval` and reads back with `eval`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum V {
    Undefined,
    Null,
    Bool(bool),
    Int(i64),
    /// Hundredths.
    Cents(i64),
    NegZero,
    NaN,
    Infinity(bool),
    Str(String),
    /// A hole is None.
    Arr(Vec<Option<V>>),
    /// Keys in the order the literal writes them, none twice.
    Obj(Vec<(String, V)>),
}

fn number(n: f64) -> String {
    if n == 0.0 && n.is_sign_negative() { "-0".into() } else { format!("{n}") }
}

/// The JavaScript that makes `v`: JSON's string literals, the rest as written.
fn literal(v: &V) -> String {
    match v {
        V::Undefined => "undefined".into(),
        V::Null => "null".into(),
        V::Bool(b) => b.to_string(),
        V::Int(i) => i.to_string(),
        V::Cents(c) => format!("({})", number(*c as f64 / 100.0)),
        V::NegZero => "(-0)".into(),
        V::NaN => "NaN".into(),
        V::Infinity(positive) => if *positive { "Infinity".into() } else { "(-Infinity)".into() },
        V::Str(s) => serde_json::to_string(s).unwrap_or_default(),
        V::Arr(items) => format!("[{}]", holes(items, literal)),
        V::Obj(entries) => format!("({{{}}})", entries.iter().map(|(k, v)| format!("{}: {}", serde_json::to_string(k).unwrap_or_default(), literal(v))).collect::<Vec<_>>().join(", ")),
    }
}

/// An array's elements, a hole as nothing and a hole at the end keeping its comma: `1, , 3`, `1, ,`.
fn holes(items: &[Option<V>], each: fn(&V) -> String) -> String {
    let mut out = items.iter().map(|i| i.as_ref().map(each).unwrap_or_default()).collect::<Vec<_>>().join(", ");
    if matches!(items.last(), Some(None)) {
        out.push(',');
    }
    out
}

fn json(v: &V) -> String {
    match v {
        V::Null => "null".into(),
        V::Str(s) => serde_json::to_string(s).unwrap_or_default(),
        V::Arr(items) => format!("[{}]", items.iter().map(|i| i.as_ref().map(json).unwrap_or_else(|| "null".into())).collect::<Vec<_>>().join(",")),
        other => literal(other),
    }
}

/// SpiderMonkey's quoting: the quote and backslash escaped, \b \f \n \r \t \v, every other code
/// unit outside printable ASCII as \xHH (NUL too) or \uHHHH.
fn quote(s: &str, mark: char) -> String {
    let mut out = String::from(mark);
    for unit in s.encode_utf16() {
        match unit {
            0x08 => out.push_str("\\b"),
            0x0c => out.push_str("\\f"),
            0x0a => out.push_str("\\n"),
            0x0d => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            0x0b => out.push_str("\\v"),
            0x5c => out.push_str("\\\\"),
            u if u == mark as u16 => {
                out.push('\\');
                out.push(mark);
            }
            0x20..=0x7e => out.push(unit as u8 as char),
            0..=0xff => out.push_str(&format!("\\x{unit:02X}")),
            _ => out.push_str(&format!("\\u{unit:04X}")),
        }
    }
    out.push(mark);
    out
}

fn index(key: &str) -> Option<u32> {
    let canonical = key == "0" || (!key.starts_with('0') && !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()));
    key.parse::<u32>().ok().filter(|n| canonical && *n < u32::MAX)
}

fn bare(key: &str) -> bool {
    index(key).is_some() || (key.bytes().next().is_some_and(|b| b.is_ascii_alphabetic() || b == b'_' || b == b'$') && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'$'))
}

/// The order an object's own keys come out in: array indexes rising, then the rest as written.
fn key_order(entries: &[(String, V)]) -> Vec<&(String, V)> {
    let mut indexed: Vec<&(String, V)> = entries.iter().filter(|(k, _)| index(k).is_some()).collect();
    indexed.sort_by_key(|(k, _)| index(k));
    indexed.extend(entries.iter().filter(|(k, _)| index(k).is_none()));
    indexed
}

/// `uneval(v)`, as SpiderMonkey prints it: a top-level object in parentheses.
fn uneval(v: &V, top: bool) -> String {
    match v {
        V::Undefined => "(void 0)".into(),
        V::Null => "null".into(),
        V::Bool(b) => b.to_string(),
        V::Int(i) => i.to_string(),
        V::Cents(c) => number(*c as f64 / 100.0),
        V::NegZero => "-0".into(),
        V::NaN => "NaN".into(),
        V::Infinity(positive) => if *positive { "Infinity".into() } else { "-Infinity".into() },
        V::Str(s) => quote(s, '"'),
        V::Arr(items) => format!("[{}]", holes(items, |v| uneval(v, false))),
        V::Obj(entries) => {
            let body = key_order(entries).iter().map(|(k, v)| format!("{}:{}", if bare(k) { k.clone() } else { quote(k, '\'') }, uneval(v, false))).collect::<Vec<_>>().join(", ");
            if top { format!("({{{body}}})") } else { format!("{{{body}}}") }
        }
    }
}

const CHARS: [&str; 17] = ["a", "Z", " ", "\"", "'", "\\", "\n", "\t", "\u{0}", "\u{1f}", "\u{7f}", "\u{e9}", "\u{4e2d}", "\u{1f600}", "\u{2028}", "#", "0"];
const KEYS: [&str; 13] = ["a", "b_c", "$d", "0", "7", "12", "x y", "it's", "\u{e9}", "", "01", "-1", "tabOn"];

fn string(rng: &mut HostRng) -> String {
    (0..rng.next_range(6)).map(|_| CHARS[rng.next_range(CHARS.len() as u64) as usize]).collect()
}

/// A value from `rng`, nested at most `depth` deep.
fn value(rng: &mut HostRng, depth: u32) -> V {
    let kinds = if depth == 0 { 9 } else { 11 };
    match rng.next_range(kinds) {
        0 => V::Undefined,
        1 => V::Null,
        2 => V::Bool(rng.next_range(2) == 0),
        3 => V::Int(rng.next_range(2001) as i64 - 1000),
        4 => V::Cents(rng.next_range(200_001) as i64 - 100_000),
        5 => [V::NegZero, V::NaN, V::Infinity(true), V::Infinity(false)][rng.next_range(4) as usize].clone(),
        6..=8 => V::Str(string(rng)),
        9 => V::Arr((0..rng.next_range(5)).map(|_| (rng.next_range(5) != 0).then(|| value(rng, depth - 1))).collect()),
        _ => {
            let mut entries: Vec<(String, V)> = Vec::new();
            for _ in 0..rng.next_range(5) {
                let key = KEYS[rng.next_range(KEYS.len() as u64) as usize].to_string();
                if !entries.iter().any(|(k, _)| *k == key) {
                    let v = value(rng, depth - 1);
                    entries.push((key, v));
                }
            }
            V::Obj(entries)
        }
    }
}

// ---------- the host ----------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    Boot,
    /// Press tab n.
    Press(usize),
    /// Fill a shown field in.
    Fill { field: String, text: String },
    /// Save (Will Save, then a rewrite or an incremental update), reopen and open.
    Save { incremental: bool },
    /// Print a value with uneval and read it back with eval.
    RoundTrip(V),
    /// `this` in the document's function, and `color`.
    Probe,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Reply {
    pub plan: Option<Plan>,
    /// uneval's text, and whether toSource() said the same and eval read it back to it.
    pub printed: Option<String>,
    pub back: Option<String>,
    pub probe: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Shown {
    /// Every field whose widgets are all shown.
    pub shown: Vec<String>,
    pub backgrounds: Vec<Option<[f64; 3]>>,
    pub values: BTreeMap<String, String>,
    pub state: String,
    pub state_tabs: String,
    /// Every script failure reported so far.
    pub errors: Vec<String>,
    pub poisoned: bool,
    /// After a save: whether the saved file draws anything in each field's box.
    pub drawn: Option<BTreeMap<String, bool>>,
}

pub struct App {
    doc: EditDoc,
    session: JsSession,
    plan: Plan,
    bug: Option<String>,
    errors: Vec<String>,
    drawn: Option<BTreeMap<String, bool>>,
}

// SAFETY: a JsSession keeps its VM in Rc/RefCell, so it is not Send. Its VM starts with the first
// event (Boot), after tear has moved the app to the thread that runs the trial, and tear never
// touches the app from two threads at once (pdfjs' Session is moved the same way).
unsafe impl Send for App {}

struct Headless;

impl ActionHost for Headless {
    fn doc_view(&self) -> DocViewState {
        DocViewState::default()
    }
    fn resolve_prompt(&mut self, _id: u32, _prompt: &HostPrompt) -> Option<PromptAnswer> {
        Some(PromptAnswer::Ok)
    }
    fn emit(&mut self, _effect: ActionEffect) {}
    fn now_epoch_ms(&mut self) -> i64 {
        1_700_000_000_000
    }
    fn random_f64(&mut self) -> f64 {
        0.5
    }
}

fn open_doc(bytes: Vec<u8>) -> Result<EditDoc, Failure> {
    common::ok("open", edit::open(Arc::new(Bytes::Owned(bytes)), None, None))
}

fn text_of(doc: &EditDoc, name: &str) -> String {
    match forms::fields(doc).into_iter().find(|f| f.name == name).map(|f| f.value) {
        Some(Value::Text(t)) => t,
        _ => String::new(),
    }
}

impl App {
    /// Applies what an event changed and keeps what it reported.
    fn take(&mut self, o: JsOutcome, apply: bool) -> Result<(), Failure> {
        self.errors.extend(o.diagnostics);
        if apply && let Some(op) = o.op {
            common::ok("apply", self.doc.apply(op))?;
        }
        Ok(())
    }

    fn open(&mut self) -> Result<(), Failure> {
        self.session = common::ok("session", JsSession::new(&self.doc))?;
        if self.bug.as_deref() != Some(BUG_SKIP_OPEN) {
            let o = self.session.open(&self.doc, &mut Headless, &PromptAnswers::new());
            self.take(o, true)?;
        }
        Ok(())
    }

    fn run(&mut self, code: &str) -> Result<(), Failure> {
        let o = self.session.run_script(&self.doc, code, &mut Headless, &PromptAnswers::new());
        self.take(o, true)
    }
}

/// Whether anything is drawn inside `r` (page space) of a render at 2x, a pixel in from its edge.
fn ink(b: &Bitmap, r: [f64; 4]) -> bool {
    let (x0, x1) = ((r[0] * 2.0) as u32 + 1, ((r[2] * 2.0) as u32).saturating_sub(1).min(b.width));
    let (y0, y1) = (((PAGE_HEIGHT - r[3]) * 2.0) as u32 + 1, (((PAGE_HEIGHT - r[1]) * 2.0) as u32).saturating_sub(1).min(b.height));
    (y0..y1).any(|y| (x0..x1).any(|x| {
        let i = ((y * b.width + x) * 4) as usize;
        b.data[i] < 200 || b.data[i + 1] < 200 || b.data[i + 2] < 200
    }))
}

fn drawn(bytes: &[u8], plan: &Plan) -> Result<BTreeMap<String, bool>, Failure> {
    let doc = common::ok("render-open", Document::from_bytes(bytes.to_vec(), None))?;
    let page = common::ok("render", doc.render(&RenderRequest::page(0, 2.0), &CancelToken::new()))?;
    let mut out = BTreeMap::new();
    let mut row = 0;
    for t in 1..=plan.tabs() {
        for name in plan.inputs(t) {
            out.insert(format!("{name}Label"), ink(&page, row_rect(row, true)));
            out.insert(name, ink(&page, row_rect(row, false)));
            row += 1;
        }
    }
    Ok(out)
}

pub struct TabsHost;

impl Host for TabsHost {
    type App = App;
    type Action = Action;
    type Reply = Reply;
    type Snap = Shown;

    fn open(&self, ctx: &HostCtx) -> Result<App, Failure> {
        let plan = plan(ctx.seed);
        let doc = open_doc(fixture(&plan))?;
        let session = common::ok("session", JsSession::new(&doc))?;
        Ok(App { doc, session, plan, bug: ctx.bug.clone(), errors: Vec::new(), drawn: None })
    }

    fn act(&self, app: &mut App, action: Action, _ctx: &HostCtx) -> Result<Reply, Failure> {
        app.drawn = None;
        let mut reply = Reply::default();
        match action {
            Action::Boot => {
                app.open()?;
                reply.plan = Some(app.plan.clone());
            }
            Action::Press(t) => {
                let o = app.session.click_pushbutton(&app.doc, &format!("tab{t}"), &mut Headless, &PromptAnswers::new());
                let apply = app.bug.as_deref() != Some(BUG);
                app.take(o, apply)?;
            }
            Action::Fill { field, text } => {
                let o = app.session.commit_text(&app.doc, &field, &text, 2, &mut Headless, &PromptAnswers::new());
                app.take(o.js, true)?;
            }
            Action::Save { incremental } => {
                if app.bug.as_deref() != Some(BUG_SKIP_WILL_SAVE) {
                    let o = app.session.will_save(&app.doc, &mut Headless, &PromptAnswers::new());
                    app.take(o, true)?;
                }
                let mode = if incremental { SaveMode::Incremental } else { SaveMode::Rewrite };
                let bytes = common::ok("save", app.doc.to_bytes(&SaveOptions { mode, ..Default::default() }))?;
                app.drawn = Some(drawn(&bytes, &app.plan)?);
                app.doc = open_doc(bytes)?;
                app.open()?;
            }
            Action::RoundTrip(v) => {
                let code = format!(
                    "var v = {}; var s = uneval(v); var t = typeof v === \"object\" && v !== null ? v.toSource() : s; this.getField(\"probe\").value = s; this.getField(\"probe2\").value = String(t === s) + \":\" + String(uneval(eval(s)) === s);",
                    literal(&v)
                );
                app.run(&code)?;
                reply.printed = Some(text_of(&app.doc, "probe"));
                reply.back = Some(text_of(&app.doc, "probe2"));
            }
            Action::Probe => {
                let o = app.session.click_pushbutton(&app.doc, "probeButton", &mut Headless, &PromptAnswers::new());
                app.take(o, true)?;
                reply.probe = Some(text_of(&app.doc, "probe"));
            }
        }
        Ok(reply)
    }

    fn observe(&self, app: &App, _ctx: &HostCtx) -> Option<Shown> {
        let fields = forms::fields(&app.doc);
        let mut errors = app.errors.clone();
        errors.extend(app.session.diagnostics().iter().cloned());
        Some(Shown {
            shown: fields.iter().filter(|f| !f.widgets.is_empty() && f.widgets.iter().all(|w| w.is_visible())).map(|f| f.name.clone()).collect(),
            backgrounds: (1..=app.plan.tabs()).map(|t| fields.iter().find(|f| f.name == format!("tab{t}")).and_then(|f| f.widgets[0].background)).collect(),
            values: (1..=app.plan.tabs()).flat_map(|t| app.plan.inputs(t)).map(|n| (n.clone(), text_of(&app.doc, &n))).collect(),
            state: text_of(&app.doc, "state"),
            state_tabs: text_of(&app.doc, "stateTabs"),
            errors,
            poisoned: app.session.is_poisoned(),
            drawn: app.drawn.clone(),
        })
    }
}

// ---------- the model ----------

#[derive(Clone, Debug, Default, Serialize)]
pub struct State {
    pub booted: bool,
    pub plan: Plan,
    pub active: usize,
    pub values: BTreeMap<String, String>,
    pub state: String,
    pub state_tabs: String,
    /// Values printed so far: the next one comes from the plan's salt and this.
    pub trips: u64,
}

pub struct ScriptedTabs;

impl Test for ScriptedTabs {
    type State = State;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: "scripted-tabs".into(),
            description: Some("Push-button tabs a document script switches with field.display: color extended, functions called without a receiver, state kept with eval and toSource across saves; uneval's format and eval's round trip".into()),
            max_steps: Some(16),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, TabsHost)
    }

    fn state(&self) -> State {
        State::default()
    }

    fn choices(&self, w: &World<'_, State>) -> Vec<Choice<Action>> {
        let s = &*w.state;
        if !s.booted {
            return vec![Choice::exact(Action::Boot)];
        }
        let mut c: Vec<Choice<Action>> = (1..=s.plan.tabs()).map(|t| Choice::exact(Action::Press(t)).weight(3)).collect();
        for field in s.plan.inputs(s.active) {
            for text in TEXTS {
                c.push(Choice::exact(Action::Fill { field: field.clone(), text: text.into() }));
            }
        }
        c.push(Choice::exact(Action::Save { incremental: false }));
        c.push(Choice::exact(Action::Save { incremental: true }));
        let mut rng = HostRng::new(s.plan.salt ^ s.trips.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        c.push(Choice::exact(Action::RoundTrip(value(&mut rng, 3))).weight(3));
        c.push(Choice::exact(Action::Probe));
        c
    }

    fn act(&self, w: &mut World<'_, State>, action: Action) -> Result<(), Failure> {
        let s = &mut *w.state;
        match &action {
            Action::Boot => s.booted = true,
            Action::Press(t) => s.active = *t,
            Action::Fill { field, text } => {
                s.values.insert(field.clone(), text.clone());
            }
            Action::Save { .. } => {
                // The form's Will Save shows the first tab and writes its state.
                s.active = 1;
                s.state = "activeTab=1#".into();
                s.state_tabs = s.plan.tab_fields();
            }
            Action::RoundTrip(_) => s.trips += 1,
            Action::Probe => {}
        }
        w.send(HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, State>, sent: &Sent, reply: serde_json::Value) -> Result<(), Failure> {
        let r: Reply = serde_json::from_value(reply).map_err(|e| Failure::assert("reply", e.to_string()))?;
        let s = &mut *w.state;
        if let Some(plan) = r.plan {
            s.active = plan.start;
            s.values = (1..=plan.tabs()).flat_map(|t| plan.inputs(t)).map(|n| (n, String::new())).collect();
            s.state = format!("activeTab={}#", plan.start);
            s.state_tabs = plan.tab_fields();
            s.plan = plan;
        }
        if let Ok(Action::RoundTrip(v)) = serde_json::from_value::<Action>(sent.action.clone()) {
            expect_eq!("uneval-prints-what-spidermonkey-prints", r.printed.unwrap_or_default(), uneval(&v, true));
            expect_eq!("to-source-and-eval-read-it-back", r.back.unwrap_or_default(), "true:true");
        }
        if let Some(probe) = r.probe {
            let added = if s.plan.color { "object" } else { "undefined" };
            expect_eq!("this-is-the-document-and-color-keeps-its-own", probe, format!("doc,doc,object,doc|{added}|RGB,1,0,0"));
        }
        Ok(())
    }

    fn check(&self, w: &World<'_, State>) -> Result<(), Failure> {
        let s = &*w.state;
        if !s.booted || s.plan.fields.is_empty() {
            return Ok(());
        }
        let app: Shown = serde_json::from_value(w.snapshot(HOST).cloned().unwrap_or_default()).map_err(|e| Failure::assert("snapshot", e.to_string()))?;
        expect_eq!("no-script-failed", app.errors, Vec::<String>::new());
        expect_eq!("session-alive", app.poisoned, false);
        let mut shown = s.plan.shows(s.active);
        shown.extend((1..=s.plan.tabs()).map(|t| format!("tab{t}")));
        shown.sort();
        let mut seen: Vec<String> = app.shown.into_iter().filter(|n| n.starts_with('t')).collect();
        seen.sort();
        expect_eq!("only-the-tab-in-view-shows", seen, shown);
        let colours: Vec<Option<[f64; 3]>> = (1..=s.plan.tabs()).map(|t| Some(if t == s.active { ON } else { OFF })).collect();
        expect_eq!("the-tab-in-view-has-its-colour", app.backgrounds, colours);
        expect_eq!("typed-values-kept", app.values, s.values);
        expect_eq!("state-as-the-form-writes-it", app.state, s.state);
        expect_eq!("tab-state-as-the-form-writes-it", app.state_tabs, s.state_tabs);
        if let Some(drawn) = app.drawn {
            // The saved file: the first tab shows (its Will Save), and only what shows is drawn.
            let visible = s.plan.shows(1);
            let expected: BTreeMap<String, bool> = drawn.keys().map(|n| (n.clone(), visible.contains(n) && (n.ends_with("Label") || !s.values.get(n).is_none_or(|v| v.trim().is_empty())))).collect();
            expect_eq!("a-saved-file-draws-only-what-shows", drawn, expected);
        }
        Ok(())
    }
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(ScriptedTabs)]
}