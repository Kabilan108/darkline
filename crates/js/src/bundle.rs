//! The one module a document's scripts compile into.
//!
//! A PDF's scripts do not live in one place: `/Names/JavaScript` entries, an `/OpenAction`, a
//! field's `/AA`, a page's, an annotation's. Psychoscript's module top level is a lexical scope,
//! so compiling them together is what lets a document-level helper (`function total() {…}`) be
//! visible to the field script that calls it — and what makes each distinct handler compile once
//! even when four hundred fields share the same `AFNumber_Format(2,0,2,0,"$",true)` source.
//!
//! The module this builds has one entry function:
//!
//! ```text
//! function __bundle(event) {
//!   <every /Names/JavaScript source, in name-tree order>
//!   var __dl0h = [];
//!   __dl0h[0] = function (event) { <unique source 0> };
//!   …
//!   return __dl0h;
//! }
//! __bundle
//! ```
//!
//! Calling `__bundle.call(doc, event)` at open runs the document scripts with `this` = the
//! document, exactly as the reference viewer does, and gives back the handler closures; they keep
//! the document scripts' declarations in their scope. Every later event is one direct call into
//! `__dl0h[n]`, with no compilation and no trampoline.
//!
//! The document is a document-level script's global object, so its globals and the document's
//! properties are one: `this.x = 1` makes a bare `x` resolve and `var y` is `this.y`, in every
//! later script and handler. The engine has no global object a script can add to, so the bundle
//! declares each such name (what a document script declares at its top level, and what any script
//! writes as a property of its own `this`) once at the top of `__bundle`, and binds it to the
//! document as an accessor (`__docGlobal`, which leaves the document's own API alone):
//!
//! ```text
//!   var ADBE, total;
//!   __dl0g("ADBE", function () { return ADBE; }, function (v) { ADBE = v; });
//!   …
//! ```
//!
//! The bundle reaches `__docGlobal` and the error bridge through aliases made outside `__bundle`
//! (`__dl0g`, `__dl0e`), and keeps its handlers in `__dl0h`, all tagged so no script's source
//! contains them (`__dl1…` when one does): a script declaring one can't take the bundle down. The
//! prepared scripts call through two more (`compat`): `__dl0d`, the document a sloppy function
//! called without a receiver gets as `this`, and `__dl0v`, which a direct `eval` becomes.
//!
//! Each document script runs in a `try` block of its own (`var` and function declarations still
//! hoist to `__bundle`): one that throws is reported by name and the next one runs, and the
//! handlers are made whatever the document scripts did. A thrown script must never cost the form
//! its field events.
//!
//! Fault isolation: a single malformed legacy script must not take the document's working scripts
//! with it. If the combined module does not compile, each unique source is probed on its own; the
//! ones that fail are dropped (and reported) and the module is rebuilt. Only sources the engine
//! rejects are lost.

use std::collections::{BTreeSet, HashMap, HashSet};

use psychoscript::Runtime;
use reader_core::action::{ActionOwner, ActionTrigger};
use reader_ops::action::DocumentActions;

use crate::compat::{self, Place};

/// Which object a handler belongs to. The ids are object numbers (or the reader's synthetic ids
/// for direct objects); `Page` is 0-based.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Owner {
    Catalog,
    NameTree,
    Page(u32),
    Annotation(u32),
    Field(u32),
    Outline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trigger {
    NamesInit,
    OpenAction,
    Action,
    DocWillClose,
    DocWillSave,
    DocDidSave,
    DocWillPrint,
    DocDidPrint,
    PageOpen,
    PageClose,
    MouseEnter,
    MouseExit,
    MouseDown,
    MouseUp,
    Focus,
    Blur,
    PageOpenAnnot,
    PageCloseAnnot,
    PageVisible,
    PageInvisible,
    Keystroke,
    Format,
    Validate,
    Calculate,
}

impl Trigger {
    pub fn key(self) -> u8 {
        match self {
            Trigger::NamesInit => 0,
            Trigger::OpenAction => 1,
            Trigger::Action => 2,
            Trigger::DocWillClose => 3,
            Trigger::DocWillSave => 4,
            Trigger::DocDidSave => 5,
            Trigger::DocWillPrint => 6,
            Trigger::DocDidPrint => 7,
            Trigger::PageOpen => 8,
            Trigger::PageClose => 9,
            Trigger::MouseEnter => 10,
            Trigger::MouseExit => 11,
            Trigger::MouseDown => 12,
            Trigger::MouseUp => 13,
            Trigger::Focus => 14,
            Trigger::Blur => 15,
            Trigger::PageOpenAnnot => 16,
            Trigger::PageCloseAnnot => 17,
            Trigger::PageVisible => 18,
            Trigger::PageInvisible => 19,
            Trigger::Keystroke => 20,
            Trigger::Format => 21,
            Trigger::Validate => 22,
            Trigger::Calculate => 23,
        }
    }
}

impl Owner {
    pub fn key(self) -> (u8, u32) {
        match self {
            Owner::Catalog => (0, 0),
            Owner::NameTree => (1, 0),
            Owner::Page(p) => (2, p),
            Owner::Annotation(id) => (3, id),
            Owner::Field(id) => (4, id),
            Owner::Outline => (5, 0),
        }
    }
}

impl From<ActionOwner> for Owner {
    fn from(value: ActionOwner) -> Self {
        match value {
            ActionOwner::Catalog => Owner::Catalog,
            ActionOwner::NameTree => Owner::NameTree,
            ActionOwner::Page(page) => Owner::Page(page as u32),
            ActionOwner::Annotation(id) => Owner::Annotation(id),
            ActionOwner::Field(id) => Owner::Field(id),
            ActionOwner::Outline => Owner::Outline,
        }
    }
}

impl From<ActionTrigger> for Trigger {
    fn from(value: ActionTrigger) -> Self {
        match value {
            ActionTrigger::NamesInit => Trigger::NamesInit,
            ActionTrigger::OpenAction => Trigger::OpenAction,
            ActionTrigger::Action => Trigger::Action,
            ActionTrigger::DocWillClose => Trigger::DocWillClose,
            ActionTrigger::DocWillSave => Trigger::DocWillSave,
            ActionTrigger::DocDidSave => Trigger::DocDidSave,
            ActionTrigger::DocWillPrint => Trigger::DocWillPrint,
            ActionTrigger::DocDidPrint => Trigger::DocDidPrint,
            ActionTrigger::PageOpen => Trigger::PageOpen,
            ActionTrigger::PageClose => Trigger::PageClose,
            ActionTrigger::MouseEnter => Trigger::MouseEnter,
            ActionTrigger::MouseExit => Trigger::MouseExit,
            ActionTrigger::MouseDown => Trigger::MouseDown,
            ActionTrigger::MouseUp => Trigger::MouseUp,
            ActionTrigger::Focus => Trigger::Focus,
            ActionTrigger::Blur => Trigger::Blur,
            ActionTrigger::PageOpenAnnot => Trigger::PageOpenAnnot,
            ActionTrigger::PageCloseAnnot => Trigger::PageCloseAnnot,
            ActionTrigger::PageVisible => Trigger::PageVisible,
            ActionTrigger::PageInvisible => Trigger::PageInvisible,
            ActionTrigger::Keystroke => Trigger::Keystroke,
            ActionTrigger::Format => Trigger::Format,
            ActionTrigger::Validate => Trigger::Validate,
            ActionTrigger::Calculate => Trigger::Calculate,
        }
    }
}

/// The compiled document: its module source, where each handler index came from, and what had to
/// be dropped.
#[derive(Clone, Debug)]
pub struct Bundle {
    pub source: String,
    /// `(owner, trigger)` to handler index.
    pub by_key: HashMap<(u8, u32, u8), usize>,
    /// Sources dropped because the engine rejected them, with why.
    pub removed: Vec<String>,
    /// The document scripts in the module, by the index their `catch` reports.
    pub labels: Vec<String>,
}

/// One script to place in the module.
#[derive(Clone)]
struct Piece {
    source: String,
    label: String,
    /// A document script's top-level functions, placed ahead of its `try` block.
    functions: String,
}

/// Build the module. `runtime` is used only if fault isolation is needed: a document whose scripts
/// all compile pays one compile. `members` are the document object's own properties and methods
/// (and what it inherits): never rebound as a document global.
pub fn build(runtime: &Runtime, actions: &DocumentActions, members: &HashSet<String>) -> Bundle {
    let mut removed = Vec::new();
    if actions.truncated {
        removed.push("document action collection exceeded the safety budget and was truncated".to_string());
    }

    // The aliases' tag: the first `__dlN` no script contains.
    let tag = compat::tag_for(actions.names.iter().map(|(_, source)| source.as_str()).chain(actions.scripts.iter().map(|s| s.source.as_str())));
    let mut candidates: BTreeSet<String> = BTreeSet::new();
    let mut names: Vec<Piece> = Vec::new();
    for (name, source) in &actions.names {
        if source.trim().is_empty() {
            continue;
        }
        let label = format!("document script {name}");
        let prepared = compat::prepare(source, Place::Document, &tag);
        if prepared.top_return {
            // A document-level script is a script, not a function body: a standard viewer refuses
            // it as a syntax error. Inside `__bundle` it would end the document's scripts.
            removed.push(format!("{label}: SyntaxError: return outside a function"));
            continue;
        }
        candidates.extend(prepared.declared);
        candidates.extend(prepared.this_writes);
        names.push(Piece { source: prepared.source, label, functions: prepared.functions });
    }

    // Each distinct handler source, prepared once; its `this.x` writes are document globals too.
    let mut handler_sources: HashMap<&str, compat::Prepared> = HashMap::new();
    // `/Names` scripts are listed as `NamesInit` actions too; they run above, never as handlers.
    for script in &actions.scripts {
        if script.trigger == ActionTrigger::NamesInit || script.source.trim().is_empty() || handler_sources.contains_key(script.source.as_str()) {
            continue;
        }
        let prepared = compat::prepare(&script.source, Place::Handler(&BTreeSet::new()), &tag);
        candidates.extend(prepared.this_writes.iter().cloned());
        handler_sources.insert(script.source.as_str(), prepared);
    }
    let globals: Vec<String> = candidates.into_iter().filter(|name| is_document_global(name, members)).collect();
    // A handler that writes a document global without declaring it writes the document's, as in
    // a standard viewer, rather than a hoisted local of its own.
    let bound: BTreeSet<String> = globals.iter().cloned().collect();
    for (source, prepared) in handler_sources.iter_mut() {
        if prepared.undeclared.iter().any(|name| bound.contains(name)) {
            *prepared = compat::prepare(source, Place::Handler(&bound), &tag);
        }
    }

    // Deduplicate handlers by prepared source: identical scripts share one closure.
    let mut unique: Vec<Piece> = Vec::new();
    let mut index_of: HashMap<String, usize> = HashMap::new();
    let mut by_key = HashMap::new();
    for script in &actions.scripts {
        if script.trigger == ActionTrigger::NamesInit {
            continue;
        }
        let Some(prepared) = handler_sources.get(script.source.as_str()) else {
            continue;
        };
        let prepared = prepared.source.clone();
        let index = match index_of.get(&prepared) {
            Some(&i) => i,
            None => {
                let i = unique.len();
                index_of.insert(prepared.clone(), i);
                unique.push(Piece {
                    source: prepared,
                    label: format!("{:?} {:?}", script.owner, script.trigger),
                    functions: String::new(),
                });
                i
            }
        };
        by_key.insert(key_of(script.owner, script.trigger), index);
    }

    let render = |names: &[Piece], handlers: &[Piece], globals: &[String]| render(names, handlers, globals, &tag);
    let mut source = render(&names, &unique, &globals);
    let mut labels: Vec<String> = names.iter().map(|p| p.label.clone()).collect();
    if !compiles(runtime, &source) {
        // Fault isolation: drop the sources the engine refuses, one at a time, and rebuild.
        let kept_names = keep(runtime, &names, &mut removed);
        let kept_handlers = keep(runtime, &unique, &mut removed);
        // The handler indexes shift when a duplicate-free source is dropped; rebuild the map from
        // the surviving labels.
        let mut remap = HashMap::new();
        for (new, old) in kept_handlers.iter().enumerate() {
            remap.insert(*old, new);
        }
        let handlers: Vec<Piece> = kept_handlers.iter().map(|&i| unique[i].clone()).collect();
        let names: Vec<Piece> = kept_names.iter().map(|&i| names[i].clone()).collect();
        by_key = by_key
            .into_iter()
            .filter_map(|(key, index)| remap.get(&index).map(|&new| (key, new)))
            .collect();
        labels = names.iter().map(|p| p.label.clone()).collect();
        source = render(&names, &handlers, &globals);
        if !compiles(runtime, &source) {
            // Last resort: handlers alone, then nothing.
            removed.push(
                "the combined document module did not compile; only individually valid scripts run"
                    .to_string(),
            );
            labels.clear();
            // The handlers keep the document's globals: they were prepared to write them.
            source = render(&[], &handlers, &globals);
            if !compiles(runtime, &source) {
                by_key.clear();
                source = render(&[], &[], &[]);
            }
        }
    }

    Bundle {
        source,
        by_key,
        removed,
        labels,
    }
}

/// Whether `name` can be a document global: a plain identifier the bundle may declare with `var`,
/// not one of the engine's or the prelude's globals (declaring it would hide the real one), not
/// the bundle's own (`__…`), and not one of the document's own properties or methods.
fn is_document_global(name: &str, members: &HashSet<String>) -> bool {
    let mut chars = name.chars();
    let plain = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    plain && !name.starts_with("__") && !RESERVED.contains(&name) && !compat::is_known_global(name) && !members.contains(name)
}

/// Words a strict-mode `var` can't declare.
const RESERVED: &[&str] = &[
    "await", "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do", "else", "enum", "export", "extends", "false",
    "finally", "for", "function", "if", "import", "in", "instanceof", "new", "null", "return", "super", "switch", "this", "throw", "true", "try",
    "typeof", "var", "void", "while", "with", "yield", "let", "static", "implements", "interface", "package", "private", "protected", "public",
    "arguments", "eval",
];

fn key_of(owner: ActionOwner, trigger: ActionTrigger) -> (u8, u32, u8) {
    let (o, id) = Owner::from(owner).key();
    (o, id, Trigger::from(trigger).key())
}

fn render(names: &[Piece], handlers: &[Piece], globals: &[String], tag: &str) -> String {
    let mut out = String::with_capacity(
        128 + names.iter().map(|p| p.source.len() + p.functions.len() + 64).sum::<usize>()
            + handlers.iter().map(|p| p.source.len() + 40).sum::<usize>()
            + globals.iter().map(|g| g.len() * 4 + 80).sum::<usize>(),
    );
    out.push_str(&format!("const {tag}g = __docGlobal, {tag}e = __pdf_script_error, {tag}d = doc, {tag}v = __evalAt;\n"));
    out.push_str("function __bundle(event) {\n");
    if !globals.is_empty() {
        out.push_str(&format!("var {};\n", globals.join(", ")));
        for name in globals {
            out.push_str(&format!("{tag}g(\"{name}\", function () {{ return {name}; }}, function (v) {{ {name} = v; }});\n"));
        }
    }
    for (i, piece) in names.iter().enumerate() {
        out.push_str(&piece.functions);
        out.push_str("try {\n");
        out.push_str(&piece.source);
        out.push_str(&format!("\n}} catch ({tag}x) {{ {tag}e({i}, {tag}x); }}\n"));
    }
    out.push_str(&format!("var {tag}h = [];\n"));
    for (i, piece) in handlers.iter().enumerate() {
        out.push_str(&format!("{tag}h[{i}] = function (event) {{\n"));
        out.push_str(&piece.source);
        out.push_str("\n};\n");
    }
    out.push_str(&format!("return {tag}h;\n}}\nreturn __bundle;"));
    out
}

fn compiles(runtime: &Runtime, source: &str) -> bool {
    runtime.compile_module(source, "document").is_ok()
}

/// Which of `pieces` compile on their own (`function __probe(event) { … }`), and a note for each
/// that does not.
fn keep(runtime: &Runtime, pieces: &[Piece], removed: &mut Vec<String>) -> Vec<usize> {
    let mut kept = Vec::new();
    for (i, piece) in pieces.iter().enumerate() {
        let wrapper = format!("function __probe(event) {{\n{}\n{}\n}}\n__probe", piece.functions, piece.source);
        match runtime.compile_module(&wrapper, "probe") {
            Ok(_) => kept.push(i),
            Err(diagnostic) => {
                removed.push(format!("{}: {}", piece.label, diagnostic.message_lossy()))
            }
        }
    }
    kept
}
