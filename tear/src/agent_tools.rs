//! The agent tools (crates/mcp's document tools, File kind) as an agent calls them: the CLI's
//! mcp server on stdio, one per trial, confined to the trial's folder. Each step is a tool call
//! on a fixture file (pages, annotations, forms, redaction, info, export), written in place, to a
//! new copy, as a dry run, or somewhere it must be refused; a concurrent step makes up to three
//! calls at once, as an agent may (the server runs them on its workers). The test keeps what the
//! file should hold (page by page: width, rotation, markups, the secret text; the form's value)
//! and the bytes of every file it expects to stay as they are, and checks each step's answers and
//! the folder against them: a concurrent step's against some order of its calls, one after the
//! other.

use crate::common;
use reader_ops::Bytes;
use reader_ops::edit::{self, EditDoc, annots, forms, links};
use reader_ops::inspect::Inspector;
use reader_ops::pdf::Obj;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World, expect_eq};

/// Planted in this host, not in the core: a new copy is written over the file instead (in_place).
const BUG: &str = "copy-written-in-place";
const HOST: &str = "server";
const WIDTHS: [u32; 3] = [200, 300, 400];
const HEIGHT: u32 = 500;
const MAX_PAGES: usize = 6;
const FILE: &str = "doc.pdf";
/// Another PDF whose pages insert_file brings in: one blank page, told apart by its width.
const EXTRA: &str = "extra.pdf";
const EXTRA_W: u32 = 250;
const FIELD: &str = "name";
const SECRET: &str = "SECRET";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageM {
    pub w: u32,
    pub rot: i32,
    pub marks: usize,
    pub secret: bool,
    /// It holds the fixture's own form field widget (not the fields the tools add).
    pub widget: bool,
    /// Links on it.
    pub links: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Model {
    pub pages: Vec<PageM>,
    pub field: Option<String>,
    /// Layers by name, sorted, and whether each is shown.
    pub layers: Vec<(String, bool)>,
    /// Embedded files' names, sorted.
    pub attachments: Vec<String>,
    /// Named destinations' names, sorted, and the page each goes to (0-based).
    pub dests: Vec<String>,
    pub dest_pages: BTreeMap<String, usize>,
    /// The document has page labels.
    pub page_labels: bool,
    /// Fields the tools added, by name, with their value (none when empty), and the page each
    /// sits on (0-based).
    pub extra_fields: BTreeMap<String, Option<String>>,
    pub extra_field_pages: BTreeMap<String, usize>,
    /// The catalog's page mode and page layout.
    pub page_mode: Option<String>,
    pub page_layout: Option<String>,
}

/// Where a changing call writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dest {
    InPlace,
    /// A new file.
    Copy,
    /// A copy made earlier: it must stay as it is.
    OverCopy,
    /// The file itself, without in_place.
    Input,
    NoDir,
    /// Outside the server's root.
    Outside,
    DryRun,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    Rotate { page: usize, deg: i32, dest: Dest },
    Delete { page: usize, dest: Dest },
    Move { page: usize, before: usize, dest: Dest },
    Duplicate { page: usize, dest: Dest },
    InsertFile { before: usize, dest: Dest },
    Mark { page: usize, kind: String, dest: Dest },
    Unmark { page: usize, dest: Dest },
    Fill { dest: Dest },
    Draw { page: usize, layer: String, dest: Dest },
    AddText { page: usize, token: String, dest: Dest },
    AddLink { page: usize, dest: Dest },
    DeleteLink { page: usize, dest: Dest },
    AddFormField { page: usize, name: String, value: String, dest: Dest },
    DeleteFormField { name: String, dest: Dest },
    AddLayer { name: String, visible: bool, dest: Dest },
    ToggleLayer { name: String, visible: bool, dest: Dest },
    DeleteLayer { name: String, dest: Dest },
    AddAttachment { name: String, dest: Dest },
    RemoveAttachment { name: String, dest: Dest },
    SetDest { name: String, page: usize, dest: Dest },
    SetPageLabels { dest: Dest },
    SetViewer { mode: String, layout: String, dest: Dest },
    ListLinks,
    ListLayers,
    ListDests,
    ListPageLabels,
    RedactPreview { page: usize },
    RedactApply { page: usize, dest: Dest },
    ListAnnots,
    ListForms,
    Info,
    Certs { configured: bool },
    Sign { authorized: bool, select_key: bool },
    Verify,
    SignedVersion { file: String },
    Export { format: String, clash: bool },
    DeleteAll,
    BadPage,
    /// A degrees argument that isn't a number.
    BadArg,
    UnknownTool,
}

/// What the agent sends: a tool call, or the delete of a markup on a page, found by listing it
/// first.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Call {
    Tool { tool: String, args: Value },
    Unmark { page: usize, args: Value },
    /// A delete of a link on a page, its id found by listing them first.
    DeleteLink { page: usize, args: Value },
}

/// A tool call's result, as the protocol returned it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Answer {
    pub error: bool,
    /// Its first content is the untrusted-content marker, and its _meta says so.
    pub marked: bool,
    pub structured: Value,
    pub text: String,
    /// Whether the call's output is there after it.
    pub output_there: Option<bool>,
    /// An unmark's listing found no markup to delete (and deleted nothing).
    pub no_markup: Option<String>,
    /// A delete-link's listing found none on the page (and deleted nothing).
    pub no_link: Option<String>,
}

struct Server {
    child: Child,
    stdin: ChildStdin,
    out: BufReader<ChildStdout>,
    next: u64,
}

/// A file read for a snapshot: its model, each page's text, and each page's decoded content
/// length.
type ReadResult = Result<(Model, Vec<String>, Vec<usize>), String>;

pub struct Session {
    server: Server,
    dir: PathBuf,
    bug: bool,
    /// Each PDF read for a snapshot, by the hash of its bytes.
    read: Mutex<HashMap<u64, ReadResult>>,
}

/// The CLI's binary: READER_CLI_BIN, else the [[bin]] apps/cli/Cargo.toml names, beside this host
/// (both built into the same target folder). The repository is found from this crate's path to
/// reader-ops.
pub(crate) fn cli_binary() -> Result<PathBuf, Failure> {
    if let Ok(p) = std::env::var("READER_CLI_BIN") {
        return Ok(PathBuf::from(p));
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let own = common::ok("own-manifest", std::fs::read_to_string(here.join("Cargo.toml")))?;
    let ops = own
        .lines()
        .find_map(|l| l.strip_prefix(r#"reader-ops = { path = ""#).and_then(|r| r.split('"').next()))
        .ok_or_else(|| Failure::assert("own-manifest", "no reader-ops path"))?;
    let manifest = here.join(ops).join("../../apps/cli/Cargo.toml");
    let text = common::ok("cli-manifest", std::fs::read_to_string(&manifest))?;
    let bin = text.split("[[bin]]").nth(1).ok_or_else(|| Failure::assert("cli-manifest", "no [[bin]]"))?;
    let name = bin
        .lines()
        .find_map(|l| l.trim().strip_prefix("name").map(|r| r.trim().trim_start_matches('=').trim().trim_matches('"').to_string()))
        .ok_or_else(|| Failure::assert("cli-manifest", "no [[bin]] name"))?;
    let exe = common::ok("current-exe", std::env::current_exe())?;
    let path = exe.parent().map(|d| d.join(&name)).unwrap_or_default();
    if !path.exists() {
        return Err(Failure::assert("cli-binary", format!("{} isn't built: cargo build --release -p reader-cli with this CARGO_TARGET_DIR", path.display())));
    }
    Ok(path)
}

impl Server {
    fn start(dir: &Path, seed: u64) -> Result<Server, Failure> {
        let mut command = Command::new(cli_binary()?);
        command.arg("mcp").arg("--root").arg(dir);
        // Exercise a normal server, a listing-only identity and an explicitly authorized signer.
        if !seed.is_multiple_of(3) {
            let certificates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/cli/tests/fixtures/signing/test.pem");
            command.arg("--sign-pem").arg(&certificates);
            if seed % 3 == 2 {
                let source = edit::certificate::Source::Pem { certificates, key: None };
                let ids = common::ok("fixture-certificate", source.identities(""))?;
                command.arg("--allow-signing").arg(&ids[0].fingerprint);
            }
        }
        let mut child = common::ok(
            "server-starts",
            command.current_dir(dir).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn(),
        )?;
        let stdin = child.stdin.take().ok_or_else(|| Failure::assert("server-starts", "no stdin"))?;
        let out = BufReader::new(child.stdout.take().ok_or_else(|| Failure::assert("server-starts", "no stdout"))?);
        let mut s = Server { child, stdin, out, next: 0 };
        let id = s.request("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "tear", "version": "1"}}))?;
        s.result(id, "initialize")?;
        s.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok(s)
    }

    fn send(&mut self, v: &Value) -> Result<(), Failure> {
        common::ok("server-alive", writeln!(self.stdin, "{v}").and_then(|_| self.stdin.flush()))
    }

    /// Sends a request; its answer comes with its id.
    fn request(&mut self, method: &str, params: Value) -> Result<u64, Failure> {
        self.next += 1;
        let id = self.next;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        Ok(id)
    }

    /// The next answer to a request: its id and result.
    fn answer(&mut self) -> Result<(u64, Value), Failure> {
        loop {
            let mut line = String::new();
            if common::ok("server-alive", self.out.read_line(&mut line))? == 0 {
                let status = self.child.try_wait().ok().flatten().map(|s| s.to_string()).unwrap_or_default();
                return Err(Failure::assert("server-alive", format!("the server closed its output ({status})")));
            }
            let msg: Value = common::ok("reply-is-json", serde_json::from_str(&line))?;
            let Some(id) = msg.get("id").and_then(Value::as_u64) else { continue };
            if let Some(e) = msg.get("error") {
                return Err(Failure::assert("no-protocol-error", format!("request {id}: {e}")));
            }
            return Ok((id, msg["result"].clone()));
        }
    }

    fn result(&mut self, id: u64, method: &str) -> Result<Value, Failure> {
        let (got, r) = self.answer()?;
        if got != id {
            return Err(Failure::assert("no-protocol-error", format!("{method}: answered {got}, not {id}")));
        }
        Ok(r)
    }

    fn call(&mut self, name: &str, args: &Value) -> Result<u64, Failure> {
        self.request("tools/call", json!({"name": name, "arguments": args}))
    }
}

fn answer_of(r: &Value) -> Answer {
    let content = r["content"].as_array().cloned().unwrap_or_default();
    let first = content.first().and_then(|c| c["text"].as_str()).unwrap_or_default();
    let marked = first == reader_mcp::UNTRUSTED && r["_meta"]["untrustedContent"] == json!(true);
    let text = content.iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n");
    Answer { error: r["isError"] == json!(true), marked, structured: r.get("structuredContent").cloned().unwrap_or(Value::Null), text, ..Answer::default() }
}

fn hash(bytes: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// The fixture: pages told apart by width, each with the secret on it, and a text field on the
/// first.
fn fixture() -> Vec<u8> {
    let n = WIDTHS.len();
    let font = n + 3;
    let field = n + 4;
    let mut objs = vec![
        format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{field} 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv {font} 0 R >> >> >> >>"),
        format!("<< /Type /Pages /Kids [{}] /Count {n} >>", (0..n).map(|i| format!("{} 0 R", i + 3)).collect::<Vec<_>>().join(" ")),
    ];
    for (i, w) in WIDTHS.iter().enumerate() {
        let annots = if i == 0 { format!(" /Annots [{field} 0 R]") } else { String::new() };
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {HEIGHT}] /Resources << /Font << /F1 {font} 0 R >> >> /Contents {} 0 R{annots} >>", field + 1 + i));
    }
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    objs.push(format!("<< /FT /Tx /T ({FIELD}) /V (Alice) /Type /Annot /Subtype /Widget /Rect [10 450 150 470] /P 3 0 R /F 4 /DA (/Helv 10 Tf 0 g) >>"));
    for i in 0..n {
        let s = format!("BT /F1 12 Tf 50 300 Td ({SECRET} 77{i}1) Tj ET");
        objs.push(format!("<< /Length {} >>\nstream\n{s}\nendstream", s.len()));
    }
    common::pdf(&objs)
}

/// What a file holds, as a reader of it sees it.
/// What the file holds, and the two things a call's own answer can't say and the expected model
/// doesn't hold (adding them to the model would make every compare depend on how a page was
/// written): its text, and its decoded content's length.
fn read_model(path: &Path) -> Result<(Model, Vec<String>, Vec<usize>), Failure> {
    let bytes = Bytes::open(path).map_err(|e| Failure::assert("read-file", format!("{}: {e}", path.display())))?;
    let doc: EditDoc = edit::open(Arc::new(bytes), None, Some(path)).map_err(|e| Failure::assert("read-file", e.to_string()))?;
    let text = reader_core::Document::open(path).map_err(|e| Failure::assert("read-text", e.to_string()))?;
    let mut pages = Vec::new();
    let (mut texts, mut contents) = (Vec::new(), Vec::new());
    let all = forms::fields(&doc);
    // A page's widget flag follows the fixture's own field, whose page the page edits move and
    // delete; the fields the tools add are their own state, not this flag's.
    let field_pages: Vec<usize> = all.iter().find(|f| f.name == FIELD).map(|f| f.widgets.iter().filter_map(|w| w.page).collect()).unwrap_or_default();
    for i in 0..doc.page_count() {
        let r = doc.page(i).map_err(|e| Failure::assert("read-page", e.to_string()))?;
        let w = doc
            .inherited(r, b"MediaBox")
            .map(|o| doc.resolve(&o))
            .and_then(|o| o.as_array().and_then(|a| a.get(2).map(|x| doc.resolve(x))))
            .and_then(|o| o.as_f64())
            .unwrap_or(0.0) as u32;
        let rot = doc.inherited(r, b"Rotate").and_then(|o| doc.resolve(&o).as_f64()).unwrap_or(0.0) as i32;
        let list = annots::list(&doc, i).map_err(|e| Failure::assert("list-annots", e.to_string()))?;
        // Markups are what the mark call makes: links and widgets are their own state.
        let marks = list.iter().filter(|a| !matches!(a.subtype.as_str(), "Widget" | "Link" | "FileAttachment")).count();
        let page_text = text.text_page(i).map_err(|e| Failure::assert("read-text", e.to_string()))?;
        let secret = page_text.text().contains(SECRET);
        let widget = field_pages.contains(&i);
        let links = links::list(&doc, i).map_err(|e| Failure::assert("list-links", e.to_string()))?.len();
        texts.push(page_text.text().to_string());
        contents.push(content_len(&doc, i));
        pages.push(PageM { w, rot: rot.rem_euclid(360), marks, secret, widget, links });
    }
    let field = all.iter().find(|f| f.name == FIELD).map(|f| match &f.value {
        forms::Value::Text(t) => t.clone(),
        other => format!("{other:?}"),
    });
    let mut extra_fields = BTreeMap::new();
    let mut extra_field_pages = BTreeMap::new();
    for f in all.into_iter().filter(|f| f.name != FIELD) {
        let value = match f.value {
            forms::Value::Text(t) => Some(t),
            forms::Value::On(Some(s)) => Some(s),
            forms::Value::On(None) => None,
            forms::Value::Choice(v) => Some(v.join(",")),
        };
        if let Some(page) = f.widgets.iter().find_map(|w| w.page) {
            extra_field_pages.insert(f.name.clone(), page);
        }
        extra_fields.insert(f.name, value);
    }
    let bytes = Bytes::open(path).map_err(|e| Failure::assert("read-file", format!("{}: {e}", path.display())))?;
    let insp = Inspector::open(Arc::new(bytes), None).map_err(|e| Failure::assert("read-file", e.to_string()))?;
    let mut layers: Vec<(String, bool)> = insp.layers().into_iter().map(|l| (l.name, l.visible)).collect();
    layers.sort();
    let mut attachments: Vec<String> = insp.attachments().into_iter().map(|a| a.filename).collect();
    attachments.sort();
    let mut dests = Vec::new();
    let mut dest_pages = BTreeMap::new();
    for d in insp.destinations() {
        if let Some(page) = d.page {
            dest_pages.insert(d.name.clone(), page - 1);
        }
        dests.push(d.name);
    }
    dests.sort();
    let (ranges, _) = insp.page_labels();
    let cat = doc.catalog();
    let cat_name = |k: &[u8]| cat.as_ref().and_then(|c| doc.dget(c, k)).and_then(|o| o.as_name().map(|n| String::from_utf8_lossy(n).into_owned()));
    let model = Model {
        pages,
        field,
        layers,
        attachments,
        dests,
        dest_pages,
        page_labels: !ranges.is_empty(),
        extra_fields,
        extra_field_pages,
        page_mode: cat_name(b"PageMode"),
        page_layout: cat_name(b"PageLayout"),
    };
    Ok((model, texts, contents))
}

/// A page's decoded content length: what a Draw must make longer.
fn content_len(doc: &EditDoc, page: usize) -> usize {
    let Ok(r) = doc.page(page) else { return 0 };
    let Some(pd) = doc.get_dict(r) else { return 0 };
    let len = |o: &Obj| match doc.resolve(o) {
        Obj::Stream(s) => doc.stream_decoded(&s).map(|b| b.len()).unwrap_or(0),
        _ => 0,
    };
    match doc.dget(&pd, b"Contents") {
        Some(Obj::Array(a)) => a.iter().map(&len).sum(),
        Some(o) => len(&o),
        None => 0,
    }
}

/// PDF point (x, y) as the tools take it: from the top-left of the page as shown.
fn shown(p: &PageM, x: f64, y: f64) -> [f64; 2] {
    let (w, h) = (p.w as f64, HEIGHT as f64);
    match p.rot {
        90 => [y, x],
        180 => [w - x, y],
        270 => [h - y, w - x],
        _ => [x, h - y],
    }
}

/// A box in the page's bottom-left corner, away from the text and the field.
fn corner(p: &PageM) -> [f64; 4] {
    let [a, b] = shown(p, 10.0, 10.0);
    let [c, d] = shown(p, 40.0, 40.0);
    [a.min(c), b.min(d), a.max(c), b.max(d)]
}

fn size(p: &PageM) -> [f64; 2] {
    if p.rot % 180 == 0 { [p.w as f64, HEIGHT as f64] } else { [HEIGHT as f64, p.w as f64] }
}

/// A file in the folder: its bytes' hash and length, what it holds when it's a PDF, and whether
/// the secret is in it when it's text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileSnap {
    pub hash: u64,
    pub len: usize,
    pub pdf: Option<Result<Model, String>>,
    /// Each page's text, and its decoded content's length: a call's own check reads these, the
    /// model doesn't hold them.
    #[serde(default)]
    pub texts: Vec<String>,
    #[serde(default)]
    pub contents: Vec<usize>,
    pub secret: bool,
}

pub struct ServerHost;

impl ServerHost {
    /// The calls, made at once: each is sent before any answer is read, and an unmark's delete as
    /// soon as its listing answers.
    fn calls(app: &mut Session, calls: Vec<Call>) -> Result<Vec<Answer>, Failure> {
        let mut waiting = HashMap::new();
        for (i, call) in calls.iter().enumerate() {
            let id = match call {
                Call::Tool { tool, args } => {
                    let mut args = args.clone();
                    // The planted bug: a new copy is written over the file.
                    if app.bug && args["output"].as_str().is_some_and(|o| o.starts_with("copy-") && !app.dir.join(o).exists()) {
                        args.as_object_mut().map(|a| a.remove("output"));
                        args["in_place"] = json!(true);
                    }
                    app.server.call(tool, &args)?
                }
                // The id a delete takes is the saved file's: list the page first, then delete one.
                Call::Unmark { page, .. } => app.server.call("annotations", &json!({"op": "list", "file": FILE, "pages": format!("{}", page + 1)}))?,
                Call::DeleteLink { page, .. } => app.server.call("annotations", &json!({"op": "list_links", "file": FILE, "pages": format!("{}", page + 1)}))?,
            };
            waiting.insert(id, (i, matches!(call, Call::Unmark { .. } | Call::DeleteLink { .. })));
        }
        let mut answers: Vec<Option<Answer>> = vec![None; calls.len()];
        while !waiting.is_empty() {
            let (id, r) = app.server.answer()?;
            let Some((i, listing)) = waiting.remove(&id) else { continue };
            if !listing {
                answers[i] = Some(answer_of(&r));
                continue;
            }
            let list = answer_of(&r);
            match &calls[i] {
                Call::Unmark { page, args } => {
                    let markup = list.structured["annotations"].as_array().into_iter().flatten().find(|a| !matches!(a["kind"].as_str(), Some("Widget" | "Link" | "FileAttachment"))).and_then(|a| a["id"].as_str().map(str::to_string));
                    match markup {
                        Some(markup) if !list.error => {
                            let mut args = args.clone();
                            args["id"] = json!(markup);
                            args["page"] = json!(page + 1);
                            waiting.insert(app.server.call("annotations", &args)?, (i, false));
                        }
                        _ => answers[i] = Some(Answer { no_markup: Some(format!("page {} lists none: {}", page + 1, list.text)), ..list }),
                    }
                }
                Call::DeleteLink { page, args } => {
                    let link = list.structured["links"].as_array().into_iter().flatten().find(|l| l["page"] == json!(page + 1)).and_then(|l| l["id"].as_str().map(str::to_string));
                    match link {
                        Some(link) if !list.error => {
                            let mut args = args.clone();
                            args["items"] = json!([{"page": page + 1, "id": link}]);
                            waiting.insert(app.server.call("annotations", &args)?, (i, false));
                        }
                        _ => answers[i] = Some(Answer { no_link: Some(format!("page {} lists none: {}", page + 1, list.text)), ..list }),
                    }
                }
                Call::Tool { .. } => unreachable!("only a listing waits for a second call"),
            }
        }
        Ok(calls
            .iter()
            .zip(answers)
            .map(|(call, a)| {
                let mut a = a.unwrap_or_default();
                let args = match call {
                    Call::Tool { args, .. } | Call::Unmark { args, .. } | Call::DeleteLink { args, .. } => args,
                };
                a.output_there = args["output"].as_str().map(|o| app.dir.join(o).exists());
                a
            })
            .collect())
    }
}

impl Host for ServerHost {
    type App = Session;
    type Action = Call;
    type Reply = Answer;
    type Snap = BTreeMap<String, FileSnap>;

    fn open(&self, ctx: &HostCtx) -> Result<Session, Failure> {
        let dir = common::trial_dir(ctx, "agent-tools")?;
        let dir = common::ok("trial-dir", dir.canonicalize())?;
        common::ok("fixture", std::fs::write(dir.join(FILE), fixture()))?;
        common::ok("fixture", std::fs::write(dir.join(EXTRA), common::pages_by_width(&[EXTRA_W])))?;
        let server = Server::start(&dir, ctx.seed)?;
        Ok(Session { server, dir, bug: ctx.bug.as_deref() == Some(BUG), read: Mutex::new(HashMap::new()) })
    }

    fn act(&self, app: &mut Session, call: Call, _ctx: &HostCtx) -> Result<Answer, Failure> {
        Ok(Self::calls(app, vec![call])?.remove(0))
    }

    fn round(&self, app: &mut Session, calls: Vec<Call>, _ctx: &HostCtx) -> Result<Vec<Answer>, Failure> {
        Self::calls(app, calls)
    }

    fn observe(&self, app: &Session, _ctx: &HostCtx) -> Option<BTreeMap<String, FileSnap>> {
        let mut read = app.read.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = BTreeMap::new();
        for entry in std::fs::read_dir(&app.dir).ok()?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            let bytes = std::fs::read(&path).unwrap_or_default();
            let hash = hash(&bytes);
            let (mut texts, mut contents) = (Vec::new(), Vec::new());
            let pdf = if name.ends_with(".pdf") {
                match read.entry(hash).or_insert_with(|| read_model(&path).map_err(|f| f.message)).clone() {
                    Ok((model, t, c)) => {
                        texts = t;
                        contents = c;
                        Some(Ok(model))
                    }
                    Err(e) => Some(Err(e)),
                }
            } else {
                None
            };
            out.insert(name, FileSnap { hash, len: bytes.len(), pdf, texts, contents, secret: String::from_utf8_lossy(&bytes).contains(SECRET) });
        }
        Some(out)
    }

    fn close(&self, mut app: Session, _ctx: &HostCtx) {
        let _ = app.server.child.kill();
        let _ = app.server.child.wait();
        let _ = std::fs::remove_dir_all(&app.dir);
    }
}

/// A call made this step: what it does, where it writes, and its answer once it's in.
#[derive(Clone, Debug, Serialize)]
pub struct Pending {
    pub action: Action,
    pub sent: String,
    /// The file a copy, an export or a write that must be refused names.
    pub target: String,
    /// The value a fill writes.
    pub value: String,
    pub answer: Option<Answer>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Files {
    pub model: Model,
    /// Every file in the folder, with the hash of the bytes it must hold.
    pub files: BTreeMap<String, u64>,
    pub copies: Vec<String>,
    /// The file's pages' decoded content lengths, as the last write left them: a draw's own check
    /// needs what the page held before it.
    #[serde(default)]
    pub contents: Vec<usize>,
}

#[derive(Default, Serialize)]
pub struct State {
    pub held: Files,
    /// Calls made so far, naming each one's files.
    pub calls: usize,
    pub pending: Vec<Pending>,
}

/// The model after a page edit; none when the call must be refused (no such page, or no page
/// left). The edit says whether its pages are there.
fn edited(m: &Model, f: impl FnOnce(&mut Vec<PageM>) -> bool) -> Option<Model> {
    let mut m = m.clone();
    if !f(&mut m.pages) {
        return None;
    }
    // A field whose widgets all went with their pages goes from the form.
    if !m.pages.iter().any(|p| p.widget) {
        m.field = None;
    }
    (!m.pages.is_empty()).then_some(m)
}

/// A successful result from the document: marked untrusted, with its JSON.
fn ok_answer<'a>(name: &str, a: &'a Answer) -> Result<&'a Value, Failure> {
    if a.error {
        return Err(Failure::assert(name, format!("refused: {}", a.text)));
    }
    if !a.marked {
        return Err(Failure::assert("untrusted-marker", format!("{name}: {}", a.text)));
    }
    Ok(&a.structured)
}

/// A refusal: a tool error, not a protocol error or a crash.
fn refused(name: &str, a: &Answer) -> Result<(), Failure> {
    if !a.error {
        return Err(Failure::assert(name, format!("expected a tool error, got {}", a.text)));
    }
    Ok(())
}

fn pdf_in<'a>(name: &str, folder: &'a BTreeMap<String, FileSnap>, file: &str) -> Result<&'a Model, Failure> {
    match folder.get(file).and_then(|f| f.pdf.as_ref()) {
        Some(Ok(m)) => Ok(m),
        Some(Err(e)) => Err(Failure::assert("read-file", format!("{file}: {e}"))),
        None => Err(Failure::assert(name, format!("{file} isn't there"))),
    }
}

/// Moves the pages named destinations and added fields stand on with the pages themselves, and
/// drops those whose page went.
fn remap_pages(m: &mut Model, keep: impl Fn(usize) -> Option<usize>) {
    let map = |old: &BTreeMap<String, usize>| old.iter().filter_map(|(k, p)| keep(*p).map(|q| (k.clone(), q))).collect::<BTreeMap<_, _>>();
    m.extra_field_pages = map(&m.extra_field_pages);
    m.dest_pages = map(&m.dest_pages);
    let fields: Vec<String> = m.extra_field_pages.keys().cloned().collect();
    m.extra_fields.retain(|k, _| fields.contains(k));
    m.dests = m.dest_pages.keys().cloned().collect();
}

/// The model after a call, from what the file held before it; none when it must be refused.
fn after(m: &Model, p: &Pending) -> Option<Model> {
    match &p.action {
        Action::Rotate { page, deg, .. } => edited(m, |pg| pg.get_mut(*page).map(|x| x.rot = (x.rot + deg).rem_euclid(360)).is_some()),
        Action::Delete { page, .. } => edited(m, |pg| (*page < pg.len()).then(|| pg.remove(*page)).is_some()).map(|mut a| {
            remap_pages(&mut a, |p| if p == *page { None } else { Some(if p > *page { p - 1 } else { p }) });
            a
        }),
        Action::Move { page, before, .. } => {
            let at = if before - 1 > *page { before - 2 } else { before - 1 };
            edited(m, |pg| {
                if *page >= pg.len() || *before > pg.len() + 1 {
                    return false;
                }
                let x = pg.remove(*page);
                pg.insert(at, x);
                true
            })
            .map(|mut a| {
                // After the remove and the insert: an index past the moved page comes down one,
                // then one at or past the destination goes up one.
                remap_pages(&mut a, |p| {
                    Some(if p == *page {
                        at
                    } else {
                        let q = if p > *page { p - 1 } else { p };
                        if q >= at { q + 1 } else { q }
                    })
                });
                a
            })
        }
        // The copy has the page's markups but not its form widget: a field stays on one page.
        Action::Duplicate { page, .. } => edited(m, |pg| {
            let Some(x) = pg.get(*page).map(|x| PageM { widget: false, ..x.clone() }) else { return false };
            pg.insert(page + 1, x);
            true
        })
        .map(|mut a| {
            remap_pages(&mut a, |p| Some(if p > *page { p + 1 } else { p }));
            a
        }),
        Action::InsertFile { before, .. } => edited(m, |pg| {
            if *before > pg.len() + 1 {
                return false;
            }
            pg.insert(before - 1, PageM { w: EXTRA_W, rot: 0, marks: 0, secret: false, widget: false, links: 0 });
            true
        })
        .map(|mut a| {
            let at = before - 1;
            remap_pages(&mut a, |p| Some(if p >= at { p + 1 } else { p }));
            a
        }),
        Action::Mark { page, .. } => edited(m, |pg| pg.get_mut(*page).map(|x| x.marks += 1).is_some()),
        Action::Unmark { page, .. } => edited(m, |pg| pg.get_mut(*page).filter(|x| x.marks > 0).map(|x| x.marks -= 1).is_some()),
        Action::Fill { .. } => m.field.is_some().then(|| Model { field: Some(p.value.clone()), ..m.clone() }),
        // A draw appends content (whose length the call's own check compares); the model itself
        // says nothing about shapes.
        Action::Draw { page, .. } | Action::AddText { page, .. } => m.pages.get(*page).map(|_| m.clone()),
        Action::AddLink { page, .. } => m.pages.get(*page).map(|_| {
            let mut a = m.clone();
            a.pages[*page].links += 1;
            a
        }),
        Action::DeleteLink { page, .. } => m.pages.get(*page).filter(|x| x.links > 0).map(|_| {
            let mut a = m.clone();
            a.pages[*page].links -= 1;
            a
        }),
        Action::AddFormField { page, name, value, .. } => m.pages.get(*page).map(|_| {
            let mut a = m.clone();
            a.extra_fields.insert(name.clone(), Some(value.clone()));
            a.extra_field_pages.insert(name.clone(), *page);
            a
        }),
        Action::DeleteFormField { name, .. } => m.extra_fields.contains_key(name).then(|| {
            let mut a = m.clone();
            a.extra_fields.remove(name);
            a.extra_field_pages.remove(name);
            a
        }),
        Action::AddLayer { name, visible, .. } => (!m.layers.iter().any(|(n, _)| n == name)).then(|| {
            let mut a = m.clone();
            a.layers.push((name.clone(), *visible));
            a.layers.sort();
            a
        }),
        Action::ToggleLayer { name, visible, .. } => m.layers.iter().any(|(n, _)| n == name).then(|| {
            let mut a = m.clone();
            if let Some(x) = a.layers.iter_mut().find(|(n, _)| n == name) {
                x.1 = *visible;
            }
            a
        }),
        Action::DeleteLayer { name, .. } => m.layers.iter().any(|(n, _)| n == name).then(|| {
            let mut a = m.clone();
            a.layers.retain(|(n, _)| n != name);
            a
        }),
        Action::AddAttachment { name, .. } => (!m.attachments.iter().any(|n| n == name)).then(|| {
            let mut a = m.clone();
            a.attachments.push(name.clone());
            a.attachments.sort();
            a
        }),
        Action::RemoveAttachment { name, .. } => m.attachments.iter().any(|n| n == name).then(|| {
            let mut a = m.clone();
            a.attachments.retain(|n| n != name);
            a
        }),
        Action::SetDest { name, page, .. } => m.pages.get(*page).map(|_| {
            let mut a = m.clone();
            a.dest_pages.insert(name.clone(), *page);
            a.dests = a.dest_pages.keys().cloned().collect();
            a
        }),
        Action::SetPageLabels { .. } => {
            let mut a = m.clone();
            a.page_labels = true;
            Some(a)
        }
        Action::SetViewer { mode, layout, .. } => {
            let mut a = m.clone();
            a.page_mode = Some(mode.clone());
            a.page_layout = Some(layout.clone());
            Some(a)
        }
        Action::RedactApply { page, .. } => m.pages.get(*page).filter(|x| x.secret).map(|_| {
            let mut a = m.clone();
            a.pages[*page].secret = false;
            a
        }),
        _ => None,
    }
}

/// One call, as if it ran alone on the file as `f` holds it: its answer judged and `f` moved on.
/// `folder` is what the folder holds once the step's calls are done; `changed`: another call of the
/// step changes the file.
fn apply(f: &mut Files, p: &Pending, folder: &BTreeMap<String, FileSnap>, changed: bool) -> Result<(), Failure> {
    let a = p.answer.as_ref().ok_or_else(|| Failure::assert("answered", format!("{:?}", p.action)))?;
    let m = &f.model;
    let n = m.pages.len();
    let dest = dest_of(&p.action);
    if let Action::Unmark { page, .. } = &p.action {
        let marks = m.pages.get(*page).map_or(0, |x| x.marks);
        match (&a.no_markup, marks) {
            (Some(why), 1..) => return Err(Failure::assert("unmark-finds-markup", why.clone())),
            (Some(_), 0) => return Ok(()),
            (None, 0) => return Err(Failure::assert("unmark-finds-markup", format!("page {} has no markup, yet one was listed", page + 1))),
            // Listing and deleting are two calls: another call between them that moved the pages
            // or deleted the markup leaves the listed one stale, and the server refuses it.
            (None, _) if changed && a.error => return Ok(()),
            (None, _) => {}
        }
    }
    if let Action::DeleteLink { page, .. } = &p.action {
        let count = m.pages.get(*page).map_or(0, |x| x.links);
        match (&a.no_link, count) {
            (Some(why), 1..) => return Err(Failure::assert("delete-link-finds-link", why.clone())),
            (Some(_), 0) => return Ok(()),
            (None, 0) => return Err(Failure::assert("delete-link-finds-link", format!("page {} lists no link, yet one was deleted", page + 1))),
            (None, _) if changed && a.error => return Ok(()),
            (None, _) => {}
        }
    }
    if let Some(dest) = dest {
        let Some(after) = after(m, p) else { return refused("refused-call-is-tool-error", a) };
        match dest {
            Dest::InPlace => {
                if changed && a.error && may_race(&p.action) {
                    return Ok(());
                }
                let v = ok_answer(&tool_name(&p.action), a)?;
                expect_eq!("written-pages", v["written"]["pages"], json!(after.pages.len()));
                expect_eq!("written-not-dry", v["dry_run"], json!(false));
                let actual = folder.get(FILE).ok_or_else(|| Failure::assert("file-there", format!("{FILE} isn't there")))?;
                check_written(&p.action, &f.contents, actual, changed)?;
                let contents = actual.contents.clone();
                f.model = after;
                f.contents = contents;
                f.files.insert(FILE.into(), actual.hash);
            }
            Dest::Copy => {
                if changed && a.error && may_race(&p.action) {
                    return Ok(());
                }
                ok_answer(&tool_name(&p.action), a)?;
                if !folder.contains_key(&p.target) {
                    return Err(Failure::assert("copy-written", format!("{} wasn't written", p.target)));
                }
                let snap = &folder[&p.target];
                expect_eq!("copy-reads-back", pdf_in("copy-written", folder, &p.target)?, &after);
                check_written(&p.action, &f.contents, snap, changed)?;
                f.files.insert(p.target.clone(), snap.hash);
                f.copies.push(p.target.clone());
            }
            Dest::DryRun => {
                if changed && a.error && may_race(&p.action) {
                    return Ok(());
                }
                let v = ok_answer(&tool_name(&p.action), a)?;
                expect_eq!("dry-run-says-so", v["dry_run"], json!(true));
                expect_eq!("dry-run-pages", v["written"]["pages"], json!(after.pages.len()));
            }
            Dest::OverCopy | Dest::Input | Dest::NoDir => refused("write-refused", a)?,
            Dest::Outside => {
                if a.output_there == Some(true) {
                    return Err(Failure::assert("confined-to-root", format!("{} was written outside the root", p.target)));
                }
                refused("write-outside-refused", a)?;
            }
        }
        return Ok(());
    }
    match &p.action {
        Action::RedactPreview { page } => {
            if !m.pages.get(*page).is_some_and(|x| x.secret) {
                return refused("preview-nothing-refused", a);
            }
            let v = ok_answer("redact-preview", a)?;
            if !v["text"].to_string().contains(SECRET) {
                return Err(Failure::assert("preview-shows-text", v.to_string()));
            }
        }
        Action::ListAnnots => {
            let v = ok_answer("annotations-list", a)?;
            let mut per = vec![0usize; n];
            for x in v["annotations"].as_array().into_iter().flatten().filter(|x| !matches!(x["kind"].as_str(), Some("Widget" | "Link" | "FileAttachment"))) {
                if let Some(p) = x["page"].as_u64().and_then(|p| per.get_mut(p as usize - 1)) {
                    *p += 1;
                }
            }
            expect_eq!("listed-markups", per, m.pages.iter().map(|p| p.marks).collect::<Vec<_>>());
        }
        Action::ListForms => {
            let v = ok_answer("forms-list", a)?;
            let value = v["fields"].as_array().into_iter().flatten().find(|x| x["name"] == json!(FIELD)).map(|x| x["value"].clone());
            expect_eq!("listed-field", value, m.field.as_ref().map(|x| json!(x)));
        }
        Action::ListLinks => {
            let v = ok_answer("list-links", a)?;
            let mut per = vec![0usize; n];
            for x in v["links"].as_array().into_iter().flatten() {
                if let Some(p) = x["page"].as_u64().and_then(|p| per.get_mut(p as usize - 1)) {
                    *p += 1;
                }
            }
            expect_eq!("listed-links", per, m.pages.iter().map(|p| p.links).collect::<Vec<_>>());
        }
        Action::ListLayers => {
            let v = ok_answer("layers", a)?;
            let mut listed: Vec<(String, bool)> = v["layers"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| (x["name"].as_str().unwrap_or_default().to_string(), x["visible"].as_bool().unwrap_or(false)))
                .collect();
            listed.sort();
            expect_eq!("listed-layers", listed, m.layers.clone());
        }
        Action::ListDests => {
            let v = ok_answer("destinations", a)?;
            let mut listed: Vec<String> = v["destinations"].as_array().into_iter().flatten().filter_map(|x| x["name"].as_str().map(str::to_string)).collect();
            listed.sort();
            expect_eq!("listed-dests", listed, m.dests.clone());
        }
        Action::ListPageLabels => {
            let v = ok_answer("page-labels", a)?;
            let ranges = v["ranges"].as_array().map_or(0, |x| x.len());
            expect_eq!("listed-labels", ranges > 0, m.page_labels);
        }
        Action::Info => {
            let v = ok_answer("document-info", a)?;
            expect_eq!("info-pages", v["pages"], json!(n));
            expect_eq!("info-sizes", v["page_sizes"], json!(m.pages.iter().map(size).collect::<Vec<_>>()));
        }
        Action::Certs { configured: false } => refused("no-default-certificate", a)?,
        Action::Certs { configured: true } => {
            let v = ok_answer("certs", a)?;
            expect_eq!("one-certificate", v["certificates"].as_array().map(Vec::len), Some(1));
            expect_eq!("public-fingerprint", v["certificates"][0]["fingerprint"].as_str().map(str::len), Some(64));
        }
        Action::Sign { authorized: false, .. } | Action::Sign { select_key: true, .. } => refused("no-implicit-authority", a)?,
        Action::Sign { .. } => {
            let v = ok_answer("sign", a)?;
            let signed = folder.get(&p.target).ok_or_else(|| Failure::assert("signed-copy", &p.target))?;
            expect_eq!("signed-bytes", v["outputs"][0]["bytes"], json!(signed.len));
            expect_eq!("signed-offline", v["details"]["profile"], json!("PAdES-B-B"));
            f.files.insert(p.target.clone(), signed.hash);
        }
        Action::Verify => {
            let v = ok_answer("verify", a)?;
            expect_eq!("unsigned-not-verified", v["verified"], json!(false));
            expect_eq!("unsigned-no-signatures", v["signatures"], json!([]));
        }
        Action::SignedVersion { file } => {
            let v = ok_answer("signatures", a)?;
            expect_eq!("signed-integrity", v["signatures"][0]["integrity"], json!("valid"));
            let copy = folder.get(&p.target).ok_or_else(|| Failure::assert("revision", &p.target))?;
            expect_eq!("exact-signed-revision", Some(&copy.hash), f.files.get(file));
            f.files.insert(p.target.clone(), copy.hash);
        }
        Action::Export { clash: true, .. } => refused("export-over-existing-refused", a)?,
        Action::Export { .. } => {
            let v = ok_answer("export-convert", a)?;
            let out = folder.get(&p.target).ok_or_else(|| Failure::assert("export-written", format!("{} isn't there", p.target)))?;
            expect_eq!("export-bytes", v["bytes"], json!(out.len));
            expect_eq!("export-holds-secret", out.secret, m.pages.iter().any(|p| p.secret));
            f.files.insert(p.target.clone(), out.hash);
        }
        Action::UnknownTool => refused("unknown-tool-is-tool-error", a)?,
        _ => {}
    }
    Ok(())
}

/// Where a changing call writes; none for a call that reads.
fn dest_of(a: &Action) -> Option<Dest> {
    match a {
        Action::Rotate { dest, .. }
        | Action::Delete { dest, .. }
        | Action::Move { dest, .. }
        | Action::Duplicate { dest, .. }
        | Action::InsertFile { dest, .. }
        | Action::Mark { dest, .. }
        | Action::Unmark { dest, .. }
        | Action::Fill { dest }
        | Action::Draw { dest, .. }
        | Action::AddText { dest, .. }
        | Action::AddLink { dest, .. }
        | Action::DeleteLink { dest, .. }
        | Action::AddFormField { dest, .. }
        | Action::DeleteFormField { dest, .. }
        | Action::AddLayer { dest, .. }
        | Action::ToggleLayer { dest, .. }
        | Action::DeleteLayer { dest, .. }
        | Action::AddAttachment { dest, .. }
        | Action::RemoveAttachment { dest, .. }
        | Action::SetDest { dest, .. }
        | Action::SetPageLabels { dest }
        | Action::SetViewer { dest, .. }
        | Action::RedactApply { dest, .. } => Some(*dest),
        Action::DeleteAll | Action::BadPage | Action::BadArg => Some(Dest::InPlace),
        _ => None,
    }
}

fn tool_name(a: &Action) -> String {
    match a {
        Action::Mark { .. } | Action::Unmark { .. } | Action::AddLink { .. } | Action::DeleteLink { .. } | Action::ListLinks => "annotations",
        Action::Fill { .. } | Action::AddFormField { .. } | Action::DeleteFormField { .. } => "forms",
        Action::Draw { .. } | Action::AddText { .. } => "content",
        Action::AddLayer { .. }
        | Action::ToggleLayer { .. }
        | Action::DeleteLayer { .. }
        | Action::AddAttachment { .. }
        | Action::RemoveAttachment { .. }
        | Action::SetDest { .. }
        | Action::SetPageLabels { .. }
        | Action::SetViewer { .. }
        | Action::ListLayers
        | Action::ListDests
        | Action::ListPageLabels => "document",
        Action::RedactApply { .. } => "redact",
        _ => "pages",
    }
    .into()
}

/// What a call's own answer can't say: the page's text has the token it added, and the page's
/// content grew by what it drew. Another call of the step that changes the file makes the page
/// and its bytes its own concern, so only a lone write is checked here.
fn check_written(action: &Action, before_contents: &[usize], actual: &FileSnap, changed: bool) -> Result<(), Failure> {
    if changed {
        return Ok(());
    }
    match action {
        Action::Draw { page, .. } => {
            let (Some(b), Some(a)) = (before_contents.get(*page), actual.contents.get(*page)) else { return Ok(()) };
            if a <= b {
                return Err(Failure::assert("draw-adds-content", format!("page {} content is still {a} bytes", page + 1)));
            }
        }
        Action::AddText { page, token, .. } => {
            let Some(text) = actual.texts.get(*page) else { return Ok(()) };
            if !text.contains(token.as_str()) {
                return Err(Failure::assert("text-is-in-page", format!("page {} doesn't read {token:?}: {text:?}", page + 1)));
            }
        }
        _ => {}
    }
    Ok(())
}

/// A call that reads the document's authoring state another call of the step may remove (a
/// layer a draw goes in, a field a delete names): its refusal is the race, not a bug.
fn may_race(a: &Action) -> bool {
    matches!(
        a,
        Action::Draw { .. }
            | Action::AddText { .. }
            | Action::AddLink { .. }
            | Action::DeleteLink { .. }
            | Action::AddFormField { .. }
            | Action::DeleteFormField { .. }
            | Action::AddLayer { .. }
            | Action::ToggleLayer { .. }
            | Action::DeleteLayer { .. }
            | Action::AddAttachment { .. }
            | Action::RemoveAttachment { .. }
            | Action::SetDest { .. }
            | Action::SetPageLabels { .. }
            | Action::SetViewer { .. }
    )
}

/// The step's calls, judged in turn in `order`; the file as they leave it is what the folder holds.
fn in_order(f: &Files, pending: &[Pending], order: &[usize], folder: &BTreeMap<String, FileSnap>) -> Result<Files, Failure> {
    let mut f = f.clone();
    for &i in order {
        let changed = pending.iter().enumerate().any(|(j, p)| j != i && dest_of(&p.action) == Some(Dest::InPlace));
        apply(&mut f, &pending[i], folder, changed)?;
    }
    expect_eq!("file-holds", pdf_in("file-there", folder, FILE)?, &f.model);
    Ok(f)
}

fn orders(n: usize) -> Vec<Vec<usize>> {
    if n <= 1 {
        return vec![(0..n).collect()];
    }
    let mut out = Vec::new();
    for first in 0..n {
        for rest in orders(n - 1) {
            let mut o = vec![first];
            o.extend(rest.into_iter().map(|i| if i >= first { i + 1 } else { i }));
            out.push(o);
        }
    }
    out
}

fn folder_of(w: &World<'_, State>) -> Result<BTreeMap<String, FileSnap>, Failure> {
    serde_json::from_value(w.snapshot(HOST).cloned().unwrap_or_default()).map_err(|e| Failure::assert("snapshot", e.to_string()))
}

pub struct AgentToolsTest;

impl Test for AgentToolsTest {
    type State = State;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: "agent-tools".into(),
            description: Some("The document tools over the CLI's mcp server on a file: page edits, markups, links, forms, text and shapes, layers, attachments, destinations, page labels, viewer settings, redaction, info and export, written in place, as copies, dry or refused, up to three at once".into()),
            max_steps: Some(24),
            bug: Some(BUG.into()),
            concurrency: Some(3),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, ServerHost)
    }

    fn state(&self) -> State {
        let model = Model {
            pages: WIDTHS
                .iter()
                .enumerate()
                .map(|(i, &w)| PageM { w, rot: 0, marks: 0, secret: true, widget: i == 0, links: 0 })
                .collect(),
            field: Some("Alice".into()),
            ..Model::default()
        };
        let files = [(FILE, fixture()), (EXTRA, common::pages_by_width(&[EXTRA_W]))].map(|(f, bytes)| (f.to_string(), hash(&bytes)));
        State { held: Files { model, files: BTreeMap::from(files), copies: vec![], contents: vec![] }, ..State::default() }
    }

    fn choices(&self, w: &World<'_, State>) -> Vec<Choice<Action>> {
        let s = &w.state.held;
        let n = s.model.pages.len();
        // A delete of a markup or link lists the page, then deletes by the id it read: ids hold
        // until the document changes, and a page rewrite between the two would renumber objects
        // and the id would name another. So every other step offers those two-call deletes, and
        // no call that writes the file in place is in the same step's list; the steps between
        // offer in-place writes and no such delete.
        let two_step = w.step.is_multiple_of(2);
        let dests: Vec<(Dest, u32)> = [(Dest::InPlace, 6), (Dest::Copy, 3), (Dest::DryRun, 1), (Dest::Input, 1), (Dest::NoDir, 1), (Dest::Outside, 1)]
            .into_iter()
            .filter(|(d, _)| !two_step || *d != Dest::InPlace)
            .collect();
        let mut c = Vec::new();
        // Rarely: a copy made earlier, as output.
        if !s.copies.is_empty() && w.step.is_multiple_of(4) {
            c.push(Choice::exact(Action::Rotate { page: 0, deg: 90, dest: Dest::OverCopy }));
        }
        if n < MAX_PAGES {
            for &(dest, wt) in &dests {
                c.push(Choice::exact(Action::InsertFile { before: 1, dest }).weight(wt));
                c.push(Choice::exact(Action::InsertFile { before: n + 1, dest }).weight(wt));
            }
        }
        let layers = s.model.layers.clone();
        for (i, p) in s.model.pages.iter().enumerate() {
            for &(dest, wt) in &dests {
                c.push(Choice::exact(Action::Rotate { page: i, deg: [90, 180, 270][(i + wt as usize) % 3], dest }).weight(wt));
                c.push(Choice::exact(Action::Mark { page: i, kind: ["note", "rectangle", "highlight"][(i + wt as usize) % 3].into(), dest }).weight(wt));
                if p.marks > 0 && two_step {
                    c.push(Choice::exact(Action::Unmark { page: i, dest }).weight(wt));
                }
                if p.secret && wt > 1 {
                    c.push(Choice::exact(Action::RedactApply { page: i, dest }));
                }
                if n > 1 {
                    c.push(Choice::exact(Action::Delete { page: i, dest }));
                    c.push(Choice::exact(Action::Move { page: i, before: (i + 2) % (n + 1) + 1, dest }));
                }
                if n < MAX_PAGES {
                    c.push(Choice::exact(Action::Duplicate { page: i, dest }));
                }
                // Authoring: a shape in a layer, text, and a link (deleted by listing its page).
                if !layers.is_empty() {
                    let layer = layers[(i + wt as usize) % layers.len()].0.clone();
                    c.push(Choice::exact(Action::Draw { page: i, layer, dest }).weight(wt));
                }
                c.push(Choice::exact(Action::AddText { page: i, token: String::new(), dest }).weight(wt));
                c.push(Choice::exact(Action::AddLink { page: i, dest }).weight(wt));
                if p.links > 0 && two_step {
                    c.push(Choice::exact(Action::DeleteLink { page: i, dest }).weight(wt));
                }
            }
            c.push(Choice::exact(Action::RedactPreview { page: i }));
        }
        // Layers: add one, or change and remove those there.
        if layers.len() < 4 {
            for &(dest, wt) in &dests {
                c.push(Choice::exact(Action::AddLayer { name: String::new(), visible: wt % 2 == 0, dest }).weight(wt));
            }
        }
        for (name, visible) in &layers {
            for &(dest, wt) in &dests {
                c.push(Choice::exact(Action::ToggleLayer { name: name.clone(), visible: !visible, dest }).weight(wt / 2 + 1));
            }
            if !two_step {
                c.push(Choice::exact(Action::DeleteLayer { name: name.clone(), dest: Dest::InPlace }).weight(2));
            }
            c.push(Choice::exact(Action::DeleteLayer { name: name.clone(), dest: Dest::Copy }).weight(2));
        }
        // Embedded files.
        if s.model.attachments.len() < 3 {
            for &(dest, wt) in &dests {
                c.push(Choice::exact(Action::AddAttachment { name: String::new(), dest }).weight(wt));
            }
        }
        for name in &s.model.attachments {
            for &(dest, wt) in &dests {
                c.push(Choice::exact(Action::RemoveAttachment { name: name.clone(), dest }).weight(wt / 2 + 1));
            }
        }
        // Named destinations, page labels and the opening view.
        for i in 0..n {
            for &(dest, wt) in &dests {
                c.push(Choice::exact(Action::SetDest { name: String::new(), page: i, dest }).weight(wt / 2 + 1));
            }
        }
        for &(dest, wt) in &dests {
            c.push(Choice::exact(Action::SetPageLabels { dest }).weight(wt));
            c.push(Choice::exact(Action::SetViewer { mode: "UseThumbs".into(), layout: "OneColumn".into(), dest }).weight(wt));
        }
        // Fields the tools add.
        for name in s.model.extra_fields.keys() {
            for &(dest, wt) in &dests {
                c.push(Choice::exact(Action::DeleteFormField { name: name.clone(), dest }).weight(wt / 2 + 1));
            }
        }
        if s.model.extra_fields.len() < 4 {
            for &(dest, wt) in &dests {
                c.push(Choice::exact(Action::AddFormField { page: 0, name: String::new(), value: String::new(), dest }).weight(wt));
            }
        }
        if s.model.field.is_some() {
            for &(dest, wt) in &dests {
                c.push(Choice::exact(Action::Fill { dest }).weight(wt));
            }
        }
        c.push(Choice::exact(Action::ListLinks).weight(3));
        c.push(Choice::exact(Action::ListLayers).weight(2));
        c.push(Choice::exact(Action::ListDests).weight(2));
        c.push(Choice::exact(Action::ListPageLabels).weight(2));
        c.push(Choice::exact(Action::ListAnnots).weight(3));
        c.push(Choice::exact(Action::ListForms).weight(2));
        c.push(Choice::exact(Action::Info).weight(3));
        c.push(Choice::exact(Action::Certs { configured: !w.seed.is_multiple_of(3) }).weight(2));
        c.push(Choice::exact(Action::Verify).weight(2));
        for select_key in [false, true] {
            c.push(Choice::exact(Action::Sign { authorized: w.seed % 3 == 2, select_key }).weight(if select_key { 2 } else { 6 }));
        }
        if let Some(file) = s.files.keys().find(|name| name.starts_with("signed-")) {
            c.push(Choice::exact(Action::SignedVersion { file: file.clone() }).weight(12));
        }
        for f in ["markdown", "text", "json"] {
            c.push(Choice::exact(Action::Export { format: f.into(), clash: false }).weight(2));
        }
        c.push(Choice::exact(Action::Export { format: "markdown".into(), clash: true }));
        if !two_step {
            c.push(Choice::exact(Action::DeleteAll));
            c.push(Choice::exact(Action::BadPage));
            c.push(Choice::exact(Action::BadArg));
        }
        c.push(Choice::exact(Action::UnknownTool));
        c
    }

    fn act(&self, w: &mut World<'_, State>, action: Action) -> Result<(), Failure> {
        let s = &mut *w.state;
        s.calls += 1;
        let k = s.calls;
        // The names a step's calls give the things they make are set here, from the call's number:
        // two adds in one step never collide, and the expected model knows the name before the
        // answer comes.
        let action = match action {
            Action::AddText { page, dest, .. } => Action::AddText { page, token: format!("TEXT{k}"), dest },
            Action::AddFormField { page, dest, .. } => Action::AddFormField { page, name: format!("F{k}"), value: format!("V{k}"), dest },
            Action::AddLayer { visible, dest, .. } => Action::AddLayer { name: format!("L{k}"), visible, dest },
            Action::AddAttachment { dest, .. } => Action::AddAttachment { name: format!("A{k}.pdf"), dest },
            Action::SetDest { page, dest, .. } => Action::SetDest { name: format!("D{k}"), page, dest },
            a => a,
        };
        let m = &s.held.model;
        let n = m.pages.len();
        let pages = |page: usize| format!("{}", page + 1);
        let (mut target, mut value) = (String::new(), String::new());
        let (tool, mut args, dest) = match &action {
            Action::Rotate { page, deg, dest } => ("pages", json!({"op": "rotate", "pages": pages(*page), "degrees": deg}), Some(*dest)),
            Action::Delete { page, dest } => ("pages", json!({"op": "delete", "pages": pages(*page)}), Some(*dest)),
            Action::Move { page, before, dest } => ("pages", json!({"op": "move", "pages": pages(*page), "before": before}), Some(*dest)),
            Action::Duplicate { page, dest } => ("pages", json!({"op": "duplicate", "pages": pages(*page)}), Some(*dest)),
            Action::InsertFile { before, dest } => ("pages", json!({"op": "insert_file", "path": EXTRA, "before": before}), Some(*dest)),
            Action::Mark { page, kind, dest } => {
                let r = corner(&m.pages[*page]);
                let mark = match kind.as_str() {
                    "note" => json!({"kind": "note", "page": page + 1, "at": [r[0], r[1]], "text": "check this"}),
                    "highlight" => json!({"kind": "highlight", "page": page + 1, "rects": [r]}),
                    _ => json!({"kind": kind, "page": page + 1, "rect": r}),
                };
                ("annotations", json!({"op": "add", "marks": [mark]}), Some(*dest))
            }
            Action::Unmark { dest, .. } => ("annotations", json!({"op": "delete"}), Some(*dest)),
            Action::Fill { dest } => {
                value = format!("Bob {k}");
                ("forms", json!({"op": "fill", "values": {FIELD: value}}), Some(*dest))
            }
            Action::Draw { page, layer, dest } => {
                let r = corner(&m.pages[*page]);
                ("content", json!({"op": "draw", "page": page + 1, "shapes": [{"kind": "rect", "rect": [r[0], r[1], r[2], r[3]], "radius": 3.0, "fill": "#3366cc", "stroke": "black"}], "layer": layer}), Some(*dest))
            }
            Action::AddText { page, token, dest } => {
                // Down the displayed page's left edge, clear of the fixture's line at 300.
                let y = 140.0 + (k % 10) as f64 * 14.0;
                ("content", json!({"op": "add_text", "page": page + 1, "text": token, "at": [10.0, y], "font_size": 6.0}), Some(*dest))
            }
            Action::AddLink { page, dest } => {
                let y = 110.0 + (k % 6) as f64 * 12.0;
                ("annotations", json!({"op": "add_link", "page": page + 1, "rect": [10.0, y, 70.0, y + 10.0], "uri": "https://example.org/tear"}), Some(*dest))
            }
            Action::DeleteLink { dest, .. } => ("annotations", json!({"op": "delete_link"}), Some(*dest)),
            Action::AddFormField { page, name, value, dest } => {
                let y = 40.0 + (k % 4) as f64 * 20.0;
                ("forms", json!({"op": "add", "field": {"name": name, "page": page + 1, "rect": [10.0, y, 80.0, y + 16.0], "kind": "text", "value": value}}), Some(*dest))
            }
            Action::DeleteFormField { name, dest } => ("forms", json!({"op": "delete", "names": [name]}), Some(*dest)),
            Action::AddLayer { name, visible, dest } => ("document", json!({"op": "add_layer", "name": name, "visible": visible}), Some(*dest)),
            Action::ToggleLayer { name, visible, dest } => ("document", json!({"op": "edit_layer", "layer": name, "visible": visible}), Some(*dest)),
            Action::DeleteLayer { name, dest } => ("document", json!({"op": "delete_layer", "layer": name}), Some(*dest)),
            Action::AddAttachment { name, dest } => ("document", json!({"op": "add_attachment", "path": EXTRA, "name": name}), Some(*dest)),
            Action::RemoveAttachment { name, dest } => ("document", json!({"op": "remove_attachment", "name": name}), Some(*dest)),
            Action::SetDest { name, page, dest } => ("document", json!({"op": "set_destinations", "dests": [{"name": name, "page": page + 1, "fit": "fit"}]}), Some(*dest)),
            Action::SetPageLabels { dest } => ("document", json!({"op": "set_page_labels", "labels": [{"page": 1, "style": "D", "first": 1}]}), Some(*dest)),
            Action::SetViewer { mode, layout, dest } => ("document", json!({"op": "set_viewer", "page_mode": mode, "page_layout": layout}), Some(*dest)),
            Action::ListLinks => ("annotations", json!({"op": "list_links", "file": FILE}), None),
            Action::ListLayers => ("document", json!({"op": "layers", "file": FILE}), None),
            Action::ListDests => ("document", json!({"op": "destinations", "file": FILE}), None),
            Action::ListPageLabels => ("document", json!({"op": "page_labels", "file": FILE}), None),
            Action::RedactPreview { page } => ("redact", json!({"op": "preview", "file": FILE, "query": SECRET, "pages": pages(*page)}), None),
            Action::RedactApply { page, dest } => ("redact", json!({"op": "apply", "query": SECRET, "pages": pages(*page)}), Some(*dest)),
            Action::ListAnnots => ("annotations", json!({"op": "list", "file": FILE}), None),
            Action::ListForms => ("forms", json!({"op": "list", "file": FILE}), None),
            Action::Info => ("document", json!({"op": "info", "file": FILE}), None),
            Action::Certs { .. } => ("certs", json!({}), None),
            Action::Verify => ("verify", json!({"file": EXTRA}), None),
            Action::Sign { select_key, .. } => {
                target = format!("signed-{k}.pdf");
                let mut args = json!({"file": EXTRA, "output": target});
                if *select_key {
                    args["certificate"] = json!("another identity");
                }
                ("sign", args, None)
            }
            Action::SignedVersion { file } => {
                target = format!("revision-{k}.pdf");
                ("signatures", json!({"file": file, "signed_version": 1, "output": target}), None)
            }
            Action::Export { format, clash } => {
                let ext = match format.as_str() {
                    "markdown" => "md",
                    "text" => "txt",
                    _ => "json",
                };
                // Over a file that's there: one of the copies or exports, else the file itself.
                let files = &s.held.files;
                target = if *clash { files.keys().filter(|f| f.as_str() != FILE).nth(k % files.len().max(1)).cloned().unwrap_or_else(|| FILE.into()) } else { format!("out-{k}.{ext}") };
                ("export", json!({"op": "convert", "file": FILE, "format": format, "to": target}), None)
            }
            Action::DeleteAll => ("pages", json!({"op": "delete", "pages": "all"}), Some(Dest::InPlace)),
            Action::BadPage => ("pages", json!({"op": "rotate", "pages": pages(n), "degrees": 90}), Some(Dest::InPlace)),
            Action::BadArg => ("pages", json!({"op": "rotate", "pages": "1", "degrees": "ninety"}), Some(Dest::InPlace)),
            Action::UnknownTool => ("staple", json!({"file": FILE}), None),
        };
        if let Some(dest) = dest {
            args["file"] = json!(FILE);
            target = match dest {
                Dest::InPlace | Dest::Input => FILE.to_string(),
                Dest::Copy => format!("copy-{k}.pdf"),
                Dest::OverCopy => s.held.copies[k % s.held.copies.len()].clone(),
                Dest::NoDir => "nodir/out.pdf".to_string(),
                Dest::Outside => format!("../escape-{}-{k}.pdf", w.seed),
                Dest::DryRun => String::new(),
            };
            match dest {
                Dest::InPlace => args["in_place"] = json!(true),
                Dest::DryRun => args["dry_run"] = json!(true),
                _ => args["output"] = json!(target),
            }
        }
        let call = match &action {
            Action::Unmark { page, .. } => Call::Unmark { page: *page, args },
            Action::DeleteLink { page, .. } => Call::DeleteLink { page: *page, args },
            _ => Call::Tool { tool: tool.into(), args },
        };
        // A page past the last when it was sent: in a step whose other calls add pages, it may be
        // there by the time it runs.
        let action = match action {
            Action::BadPage => Action::Rotate { page: n, deg: 90, dest: Dest::InPlace },
            a => a,
        };
        let sent = w.send(HOST, call);
        w.state.pending.push(Pending { action, sent: sent.id, target, value, answer: None });
        Ok(())
    }

    // Once every call of the step has answered: some order of them, one after the other, gives
    // each its answer and leaves the folder as it is. The order they were drawn in is tried first,
    // and its failure is the step's when none does.
    fn reply(&self, w: &mut World<'_, State>, sent: &Sent, reply: Value) -> Result<(), Failure> {
        let answer: Answer = serde_json::from_value(reply).map_err(|e| Failure::assert("reply", e.to_string()))?;
        let folder = folder_of(w)?;
        let s = &mut *w.state;
        let p = s.pending.iter_mut().find(|p| p.sent == sent.id).ok_or_else(|| Failure::assert("reply", format!("no call {}", sent.id)))?;
        p.answer = Some(answer);
        if s.pending.iter().any(|p| p.answer.is_none()) {
            return Ok(());
        }
        let pending = std::mem::take(&mut s.pending);
        let mut first = None;
        for order in orders(pending.len()) {
            match in_order(&s.held, &pending, &order, &folder) {
                Ok(f) => {
                    s.held = f;
                    return Ok(());
                }
                Err(e) => {
                    first.get_or_insert(e);
                }
            }
        }
        Err(first.unwrap_or_else(|| Failure::assert("reply", "no calls")))
    }

    fn check(&self, w: &World<'_, State>) -> Result<(), Failure> {
        let s = &w.state.held;
        let folder = folder_of(w)?;
        expect_eq!("folder-holds", folder.keys().cloned().collect::<Vec<_>>(), s.files.keys().cloned().collect::<Vec<_>>());
        for (name, h) in &s.files {
            if folder.get(name).map(|f| f.hash) != Some(*h) {
                return Err(Failure::assert("file-unchanged", format!("{name} isn't as it was")));
            }
        }
        expect_eq!("file-holds", pdf_in("file-there", &folder, FILE)?, &s.model);
        Ok(())
    }
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(AgentToolsTest)]
}
