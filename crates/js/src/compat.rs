//! Compatibility transforms for the PDF JavaScript a document carries.
//!
//! Real forms were written against an ES3-era engine with sloppy semantics, and Psychoscript is
//! deliberately strict: an assignment to a name it has never seen is a `ReferenceError`, `new`
//! on a primitive wrapper is not constructible, and a module rejects the HTML comment lines old
//! editors wrote. None of that is a language bug; it is a boundary between a strict modern engine
//! and twenty-five years of documents.
//!
//! Everything that bridges that boundary lives in this one file, so removing it is mechanical:
//! if the engine ever grows an opt-in sloppy mode (undeclared assignment that creates a document
//! global), `hoist_undeclared` becomes unnecessary and its only caller, [`prepare_script`], can
//! drop the three steps below. Nothing else in the crate depends on the transforms themselves;
//! the compiled document module never remembers that they ran.
//!
//! The three transforms, in the order they run:
//!
//! 1. **HTML comment lines.** Old generators wrapped a script's body in `<!--`/`-->` so a browser
//!    that did not know `<script>` would show it as a comment. Annex B treats them as line
//!    comments; a module parser does not. They are removed per line, before parsing.
//! 2. **Undeclared left-hand sides (G1).** `total = a + b;` with no `var` is the single most
//!    common breakage in tax and invoice forms. The parsed AST is walked once, with the same
//!    scope nesting a script has; every identifier that is written (assignment or `++`/`--`)
//!    and bound by no enclosing `var`/`let`/`const`/`function`/`class`/parameter/`catch`, and
//!    that is not one of the document's globals, is collected and declared once at the top:
//!    `var total, subtotal;`. The cost is paid at compile time, never per event.
//! 3. **Boxed primitives (G2).** `new String(v)`, `new Number(v)`, `new Boolean(v)` become the
//!    plain conversions. Only those three bare constructors are rewritten: a `new` on any other
//!    plain function is left alone, because silently turning it into a call would drop `this` and
//!    change what the script means.
//!
//! A source the parser rejects is returned with only the comment lines stripped: Psychoscript
//! then reports its own syntax diagnostic, pointing at the line it could not compile, instead of
//! this layer inventing a message.
//!
//! The same walk reports what the bundle needs to give a document its global scope ([`prepare`]):
//! in a document-level script `this` is the document and the document is the script's global
//! object, so `this.x = 1` makes `x` a name every later script sees and `var y` is `this.y`. The
//! walk names the properties a script writes on its own `this` and what it declares at its top
//! level; a document-level script's top-level `let`, `const` and `class` become `var` bindings, so
//! they stay document-wide when the bundle runs each script in a `try` block of its own.
//!
//! Two more bridges follow from the document being the scripts' global object:
//!
//! - **`this` in a function called without a receiver.** A sloppy function called as `f()` gets
//!   the global object as `this`, so a document-level helper's `this.getField(…)` works however it
//!   is called. Psychoscript gives it `undefined`. In every function that is not strict (no
//!   `"use strict"`, not in a class) `this` becomes `(this == null ? {tag}d : this)`, `{tag}d`
//!   being the document: an explicit receiver, `new` and `.call`/`.apply` with an object are
//!   untouched. Arrow functions keep the `this` around them, so they are left alone too.
//! - **Direct `eval`.** `eval(s)` sees the caller's bindings. The engine has no `eval` and no
//!   scope a host can reach, so the call becomes `{tag}v(this, {get a() {…}, set a(v) {…}})(s)`:
//!   the caller's `this` and an object reaching every binding in scope there.
//!   `prepare_eval` turns the evaluated text into a function of that object and the document:
//!   a free name the caller binds reads and writes through the object, one it doesn't is the
//!   document's (a global, as in a sloppy script), and the value of the last expression statement
//!   is returned. It compiles into the same VM and runs under the same limits as every script.
//!
//! Every parse here is sized to the stack first (`on_stack`): oxc's parser recurses once per
//! level of syntax with no guard of its own, and a script nested deeply enough aborted the process.

use std::collections::BTreeSet;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty, BinaryOperator,
    BindingPattern, ConditionalExpression, Expression, Function, FunctionType, Statement,
    VariableDeclarationKind,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::{ParseOptions, Parser};
use oxc_span::{GetSpan, SourceType, Span};

/// Prepare one script for the document module: comment lines gone, undeclared writes declared,
/// boxed primitives converted, the source otherwise byte for byte.
pub fn prepare_script(source: &str) -> String {
    let tag = tag_for([source]);
    prepare(source, Place::Handler(&BTreeSet::new()), &tag).source
}

/// The tag of the names prepared code calls through (`{tag}d`, the document; `{tag}v`, a direct
/// `eval`): the first `__dlN` none of `sources` contains, so no script can name or shadow them. The
/// transforms add no `__dl` text but these, so the raw sources decide it.
pub(crate) fn tag_for<'s>(sources: impl IntoIterator<Item = &'s str> + Clone) -> String {
    // A name can be spelled with escapes (`_\u005fdl0d` is `__dl0d`): read those too.
    let texts: Vec<std::borrow::Cow<'s, str>> = sources.into_iter().map(unescaped).collect();
    let mut n = 0usize;
    while texts.iter().any(|s| s.contains(&format!("__dl{n}"))) {
        n += 1;
    }
    format!("__dl{n}")
}

/// `source` with its `\uXXXX` and `\u{X…}` escapes read as the characters they name (an escape that
/// names none is kept as written): the names a script can spell, whichever way it spells them.
fn unescaped(source: &str) -> std::borrow::Cow<'_, str> {
    if !source.contains("\\u") {
        return std::borrow::Cow::Borrowed(source);
    }
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(at) = rest.find("\\u") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        let (digits, used) = match after.strip_prefix('{') {
            Some(braced) => match braced.find('}') {
                Some(end) => (&braced[..end], end + 2),
                None => ("", 0),
            },
            None => (after.get(..4).unwrap_or(""), 4),
        };
        match u32::from_str_radix(digits, 16).ok().filter(|_| !digits.is_empty()).and_then(char::from_u32) {
            Some(c) => {
                out.push(c);
                rest = &after[used..];
            }
            None => {
                out.push_str("\\u");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    std::borrow::Cow::Owned(out)
}

/// Native stack a parse and the walks over its tree take per level of `nesting::bound`: the
/// engine's own figure for its parse and compile of the same syntax with the same parser
/// (`COMPILE_STACK_PER_LEVEL` at `ENGINE_REV`; its costliest form, a chain of prefix operators, took
/// 819 B a level in release builds and 12.9 KB in debug builds).
const STACK_PER_LEVEL: usize = if cfg!(debug_assertions) { 16 << 10 } else { 1 << 10 };
/// What a parse may take of the stack of the thread that asks for it. The engine counts on 512 KiB
/// being free wherever it runs a script (`RUN_STACK_BUDGET`), and a document's scripts are prepared
/// where they then run: half of that.
const INLINE_STACK: usize = 256 << 10;
/// The same inside a running script (`eval`). How much of its 512 KiB the script's own calls have
/// spent isn't known here, so natively such a parse always gets a thread of its own. The browser
/// has no threads, and its stack (1 MiB, Rust's wasm32 default) holds the engine's 512 KiB and the
/// margin the engine keeps itself for a compile nested in a run (`COMPILE_NESTED_BASE`).
#[cfg(target_arch = "wasm32")]
const NESTED_STACK: usize = 64 << 10;
#[cfg(not(target_arch = "wasm32"))]
const NESTED_STACK: usize = 0;
/// The deepest syntax parsed at all: past it the engine refuses to parse (`MAX_COMPILE_LEVELS`).
const MAX_LEVELS: usize = 1 << 16;
/// A helper thread's stack beyond what its parse needs (`THREAD_STACK_BASE`). The browser has none.
#[cfg(not(target_arch = "wasm32"))]
const THREAD_STACK_BASE: usize = 256 << 10;

/// Run `parse` (oxc's parse of `source` and the walks over its tree) where the native stack holds
/// it: on this thread when `source` nests shallowly enough for `inline` bytes of stack, on a thread
/// with the stack its nesting needs when it nests deeper, and not at all (`None`) past what the
/// engine itself parses or where no thread can be made (the browser, where the engine refuses such
/// a script too). A document script of 800 KB of `[` overflowed the stack here and aborted the app.
fn on_stack<R: Send>(source: &str, inline: usize, parse: impl FnOnce() -> R + Send) -> Option<R> {
    // A source nests no deeper than it has bytes: a short one needs no scan.
    let levels = if source.len().saturating_mul(STACK_PER_LEVEL) <= inline { 0 } else { crate::nesting::bound(source) };
    let need = levels.saturating_mul(STACK_PER_LEVEL);
    if need <= inline {
        return Some(parse());
    }
    if levels > MAX_LEVELS {
        return None;
    }
    #[cfg(target_arch = "wasm32")]
    {
        drop(parse);
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(need.max(512 << 10).saturating_add(THREAD_STACK_BASE))
            .spawn_scoped(scope, parse)
            .ok()?
            .join()
            .ok()
    })
}

/// Where a script runs in the document module.
#[derive(Clone, Copy)]
pub(crate) enum Place<'a> {
    /// A `/Names/JavaScript` script: its top level is the document's global scope.
    Document,
    /// A handler body, which sees the document's globals (`bound`) as declared: a write to one
    /// is a write to the document's, not a new local.
    Handler(&'a BTreeSet<String>),
}

/// One prepared script and what the bundle needs to know about its scope.
#[derive(Clone, Debug, Default)]
pub(crate) struct Prepared {
    pub source: String,
    /// Properties written on the script's own `this` outside any nested function
    /// (`this.x = …`, `this["x"] += …`, `this.x++`): on the document, names of its global scope.
    pub this_writes: BTreeSet<String>,
    /// Names declared at the script's top level, the hoisted undeclared writes among them.
    pub declared: BTreeSet<String>,
    /// Names written without a declaration, declared at the top as `var`.
    pub undeclared: BTreeSet<String>,
    /// A `return` outside any function: a syntax error in a document-level script.
    pub top_return: bool,
    /// A document-level script's top-level function declarations, taken out of `source` to go
    /// ahead of its `try` block: this engine binds a function declared in a block to the block's
    /// end, while a script's own functions are document-wide.
    pub functions: String,
}

/// Prepare one script for `place`, its aliases tagged `tag` (`tag_for`). A source the parser
/// rejects, or nests too deeply to parse, comes back with only its comment lines stripped and
/// nothing reported about it: the engine then reports (or compiles) it on its own.
pub(crate) fn prepare(source: &str, place: Place<'_>, tag: &str) -> Prepared {
    let text = strip_html_comments(source);
    let prepared = on_stack(&text, INLINE_STACK, || transform(&text, place, tag)).flatten();
    prepared.unwrap_or(Prepared { source: text, ..Prepared::default() })
}

/// The code `eval` runs, as a module whose value is `function ({tag}s, {tag}d) {…}`: called with
/// the caller's `this`, an object reaching the caller's bindings (`scope` names them) and the
/// document, it runs `source` and returns the value of its last expression statement. A free name
/// `scope` holds reads and writes the caller's binding; any other free name that isn't a global is
/// the document's property, as a sloppy script's undeclared name is the global object's. The
/// `var`s and functions `source` declares at its top level are the caller's (or the document's),
/// unless the caller is `strict`, whose eval keeps its declarations. `globals` are the names the
/// VM really has as globals. `Err` is the `SyntaxError`'s message.
pub(crate) fn prepare_eval(source: &str, scope: &BTreeSet<String>, strict: bool, globals: &BTreeSet<String>) -> Result<String, String> {
    // Read as the module it is compiled as: no HTML-like comment lines to take out.
    let tag = tag_for([source]);
    on_stack(source, NESTED_STACK, || transform_eval(source, scope, strict, globals, &tag))
        .unwrap_or_else(|| Err("Program is nested too deeply to compile.".to_string()))
}

/// The names a script may take for globals: what `eval` asks the VM which of it really has.
pub(crate) fn global_candidates() -> impl Iterator<Item = &'static str> {
    KNOWN_GLOBALS.iter().copied().chain(PRELUDE_INTERNALS.iter().copied()).chain(psychoscript::global_names().iter().copied())
}

/// Remove `<!--` and `-->` comment lines (Annex B's HTML-like comments). A line is a comment when
/// its first non-space characters are either opener; the rest of the line goes with it. The
/// opener must start the line so a string that merely contains `<!--` is untouched.
pub fn strip_html_comments(source: &str) -> String {
    if !source.contains("<!--") && !source.contains("-->") {
        return source.to_string();
    }
    let mut out = String::with_capacity(source.len());
    for line in source.split_inclusive('\n') {
        let body = line.trim_start();
        if body.starts_with("<!--") || body.starts_with("-->") {
            // Keep the newline so line numbers in a diagnostic still match the document.
            if line.ends_with('\n') {
                out.push('\n');
            }
            continue;
        }
        out.push_str(line);
    }
    out
}

/// Parse and transform; `None` when the parser rejects the source.
fn transform(source: &str, place: Place<'_>, tag: &str) -> Option<Prepared> {
    let allocator = Allocator::default();
    // PDF field scripts frequently use top-level `return;` (they run inside a handler function).
    let opts = ParseOptions {
        allow_return_outside_function: true,
        ..ParseOptions::default()
    };
    let parsed = Parser::new(&allocator, source, SourceType::script())
        .with_options(opts)
        .parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let mut scan = Scan::new(tag);
    if let Place::Handler(bound) = place {
        scan.outer = bound.clone();
    }
    // A document script's own top level is the document's: `eval` reaches those names through it.
    scan.program_is_document = matches!(place, Place::Document);
    scan.visit_program(&parsed.program);
    scan.finish_eval_sites();

    let mut declared = Vec::new();
    let mut replacements = std::mem::take(&mut scan.rewrites);
    if matches!(place, Place::Document) {
        function_vars(&parsed.program.body, &mut declared);
        lexical_names(&parsed.program.body, &mut declared);
        top_level_vars(source, &parsed.program.body, &mut replacements);
    }
    let mut out = apply_edits(source, &scan.removals, &scan.wraps, &replacements);
    if !scan.undeclared.is_empty() {
        let mut names = String::new();
        for (i, name) in scan.undeclared.iter().enumerate() {
            if i > 0 {
                names.push_str(", ");
            }
            names.push_str(name);
        }
        out = format!("var {names};\n{out}");
    }
    let mut declared: BTreeSet<String> = declared.into_iter().collect();
    declared.extend(scan.undeclared.iter().cloned());
    let mut functions = String::new();
    if matches!(place, Place::Document) && parsed.program.body.iter().any(|s| matches!(s, Statement::FunctionDeclaration(_))) {
        (functions, out) = split_functions(&out, SourceType::script());
    }
    Some(Prepared { source: out, this_writes: scan.this_writes, declared, undeclared: scan.undeclared, top_return: scan.top_return, functions })
}

/// `prepare_eval`'s parse and transform, on a stack that holds them.
fn transform_eval(source: &str, scope: &BTreeSet<String>, strict: bool, globals: &BTreeSet<String>, tag: &str) -> Result<String, String> {
    let allocator = Allocator::default();
    // Read as the engine reads it (a module: strict, and `<!--` is no comment), so text that parses
    // here can't end the function it goes into early. A `return` outside a function is an error.
    let parsed = Parser::new(&allocator, source, SourceType::mjs()).parse();
    if let Some(error) = parsed.diagnostics.first() {
        return Err(error.message.to_string());
    }
    let body = &parsed.program.body;
    let strict = strict || parsed.program.directives.iter().any(|d| d.directive == "use strict");
    let functions: Vec<String> = body
        .iter()
        .filter_map(|statement| match statement {
            Statement::FunctionDeclaration(func) => func.id.as_ref().map(|id| id.name.to_string()),
            _ => None,
        })
        .collect();
    // A sloppy eval's `var`s are the caller's bindings (or the document's): written through as the
    // code runs, so what it calls sees them. A declaration that destructures, or names a global or
    // one of the code's own functions or lexical bindings, is kept in the wrapper and copied in as it
    // starts and out as it ends. A strict eval keeps every declaration its own.
    let mut through = BTreeSet::new();
    let mut kept = BTreeSet::new();
    if !strict {
        let mut own = Vec::new();
        lexical_names(body, &mut own);
        own.retain(|name| functions.contains(name) || !var_declarations(body).iter().any(|(names, _)| names.contains(name)));
        let declarations = var_declarations(body);
        for (names, simple) in &declarations {
            let plain = *simple && names.iter().all(|n| !globals.contains(n) && !is_internal_global(n) && !own.contains(n));
            (if plain { &mut through } else { &mut kept }).extend(names.iter().cloned());
        }
        // A name some declaration keeps is kept in every one.
        loop {
            let before = kept.len();
            for (names, _) in &declarations {
                if names.iter().any(|n| kept.contains(n)) {
                    kept.extend(names.iter().cloned());
                }
            }
            if kept.len() == before {
                break;
            }
        }
        through.retain(|n| !kept.contains(n));
    }
    let mut scan = Scan::new(tag);
    scan.eval_scope = Some(scope.clone());
    scan.globals = globals.clone();
    scan.through = through;
    scan.strict_eval = strict;
    scan.visit_program(&parsed.program);
    // A string literal first in the code is a directive to the parser, and still a value:
    // `eval('"x"')` is "x", the round trip of `uneval` of a string.
    for directive in &parsed.program.directives {
        let span = directive.expression.span;
        scan.rewrites.push((span.start, span.start, format!("{tag}c = (")));
        scan.rewrites.push((span.end, span.end, ")".to_string()));
    }
    let target = |name: &str| if scope.contains(name) { format!("{tag}s.{name}") } else { format!("{tag}d.{name}") };
    let mut out = format!("return function ({tag}s, {tag}d) {{\nvar {tag}c;\n");
    let publish: Vec<String> = if strict { Vec::new() } else { functions.clone() };
    if kept.is_empty() {
        let body = apply_edits(source, &scan.removals, &scan.wraps, &scan.rewrites);
        // Its functions are declared before it runs: the caller (or the document) has them then.
        for name in &publish {
            out.push_str(&format!("{} = {name};\n", target(name)));
        }
        out.push_str(&body);
    } else {
        // The body runs in a `try` so what it keeps reaches the caller however it ends. Its functions
        // go ahead of it, since this engine binds a function declared in a block to the block, and
        // its own `let`, `const` and `class` are bound for the whole wrapper so they still see them.
        top_level_vars(source, body, &mut scan.rewrites);
        let body = apply_edits(source, &scan.removals, &scan.wraps, &scan.rewrites);
        let (lifted, rest) = if functions.is_empty() { (String::new(), body) } else { split_functions(&body, SourceType::mjs()) };
        out.push_str(&lifted);
        for name in &publish {
            out.push_str(&format!("{} = {name};\n", target(name)));
        }
        for name in &kept {
            out.push_str(&format!("{name} = {};\n", target(name)));
        }
        out.push_str(&format!("try {{\n{rest}\n}} finally {{\n"));
        for name in kept.iter().chain(publish.iter()) {
            // A write the target refuses (a read-only property) is dropped, as a sloppy script's is.
            out.push_str(&format!("try {{ {} = {name}; }} catch ({tag}e) {{}}\n", target(name)));
        }
        out.push_str("}\n");
    }
    out.push_str(&format!("\nreturn {tag}c;\n}};"));
    Ok(out)
}

/// The `var` declarations a script makes where they hoist to its top (not in a function or class):
/// each one's names, and whether it only names (no destructuring).
fn var_declarations(statements: &[Statement<'_>]) -> Vec<(Vec<String>, bool)> {
    #[derive(Default)]
    struct Vars(Vec<(Vec<String>, bool)>, u32);
    impl<'a> Visit<'a> for Vars {
        fn visit_variable_declaration(&mut self, decl: &oxc_ast::ast::VariableDeclaration<'a>) {
            if self.1 == 0 && decl.kind == VariableDeclarationKind::Var {
                let mut names = Vec::new();
                for declarator in &decl.declarations {
                    pattern_names(&declarator.id, &mut names);
                }
                let simple = decl.declarations.iter().all(|d| matches!(d.id, BindingPattern::BindingIdentifier(_)));
                self.0.push((names, simple));
            }
            walk::walk_variable_declaration(self, decl);
        }
        fn visit_function(&mut self, func: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
            self.1 += 1;
            walk::walk_function(self, func, flags);
            self.1 -= 1;
        }
        fn visit_arrow_function_expression(&mut self, func: &oxc_ast::ast::ArrowFunctionExpression<'a>) {
            self.1 += 1;
            walk::walk_arrow_function_expression(self, func);
            self.1 -= 1;
        }
        fn visit_class(&mut self, class: &oxc_ast::ast::Class<'a>) {
            self.1 += 1;
            walk::walk_class(self, class);
            self.1 -= 1;
        }
    }
    let mut vars = Vars::default();
    for statement in statements {
        vars.visit_statement(statement);
    }
    vars.0
}

/// A script's top-level function declarations, and the script without them (each replaced by `;`
/// and as many newlines: the `;` keeps the statements on either side apart, as the declaration
/// did, and the newlines keep a diagnostic's line on the document's own line).
fn split_functions(source: &str, kind: SourceType) -> (String, String) {
    let allocator = Allocator::default();
    let opts = ParseOptions {
        allow_return_outside_function: true,
        ..ParseOptions::default()
    };
    let parsed = Parser::new(&allocator, source, kind).with_options(opts).parse();
    if !parsed.diagnostics.is_empty() {
        return (String::new(), source.to_string());
    }
    let spans: Vec<Span> = parsed
        .program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::FunctionDeclaration(func) => Some(func.span),
            _ => None,
        })
        .collect();
    if spans.is_empty() {
        return (String::new(), source.to_string());
    }
    let mut functions = String::new();
    let mut rest = String::with_capacity(source.len());
    let mut at = 0usize;
    for span in spans {
        let (start, end) = (span.start as usize, span.end as usize);
        let text = &source[start..end];
        functions.push_str(text);
        functions.push('\n');
        rest.push_str(&source[at..start]);
        rest.push(';');
        rest.extend(std::iter::repeat_n('\n', text.matches('\n').count()));
        at = end;
    }
    rest.push_str(&source[at..]);
    (functions, rest)
}

/// A document-level script's top-level `let` and `const` as `var`, and `class C {…}` as
/// `var C = class C {…};`: the bundle runs the script inside a `try` block, where a lexical
/// declaration would end at the block, and a sloppy script's top-level bindings are global.
fn top_level_vars(source: &str, body: &[Statement<'_>], out: &mut Vec<(u32, u32, String)>) {
    for statement in body {
        match statement {
            Statement::VariableDeclaration(decl) => {
                let keyword = match decl.kind {
                    VariableDeclarationKind::Let => "let",
                    VariableDeclarationKind::Const => "const",
                    _ => continue,
                };
                let start = decl.span.start;
                if source.get(start as usize..).is_some_and(|s| s.starts_with(keyword)) {
                    out.push((start, start + keyword.len() as u32, "var".to_string()));
                }
            }
            Statement::ClassDeclaration(class) => {
                if let Some(id) = &class.id {
                    out.push((class.span.start, class.span.start, format!("var {} = ", id.name)));
                    out.push((class.span.end, class.span.end, ";".to_string()));
                }
            }
            _ => {}
        }
    }
}

/// `this == null ? __dlNd : this`: a sloppy function's `this` as a prepared script already has it
/// (the caller checks `__dlNd` is no binding of the script's own).
fn is_document_this(expr: &ConditionalExpression<'_>) -> bool {
    let alias = |name: &str| {
        name.strip_prefix("__dl").and_then(|rest| rest.strip_suffix('d')).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    matches!(&expr.alternate, Expression::ThisExpression(_))
        && matches!(&expr.consequent, Expression::Identifier(id) if alias(&id.name))
        && matches!(&expr.test, Expression::BinaryExpression(test)
            if test.operator == BinaryOperator::Equality
                && matches!(test.left, Expression::ThisExpression(_))
                && matches!(test.right, Expression::NullLiteral(_)))
}

/// The span of the call a stripped `new String/Number/Boolean(...)` becomes, or `None` for any
/// other expression.
fn stripped_call_span(new_expr: &oxc_ast::ast::NewExpression<'_>) -> Option<Span> {
    match &new_expr.callee {
        Expression::Identifier(id)
            if matches!(id.name.as_str(), "String" | "Number" | "Boolean") =>
        {
            Some(Span::new(id.span.start, new_expr.span.end))
        }
        _ => None,
    }
}

/// Apply the `new ` removals, the parentheses that keep a nested `new` parseable and the top-level
/// declaration rewrites, back to front so earlier spans keep their offsets.
fn apply_edits(source: &str, removals: &[Span], wraps: &[Span], replacements: &[(u32, u32, String)]) -> String {
    if removals.is_empty() && wraps.is_empty() && replacements.is_empty() {
        return source.to_string();
    }
    let mut edits: Vec<(u32, u32, &str)> = Vec::with_capacity(removals.len() + wraps.len() * 2 + replacements.len());
    for (start, end, text) in replacements {
        edits.push((*start, *end, text.as_str()));
    }
    for span in removals {
        edits.push((span.start, span.end, ""));
    }
    for span in wraps {
        edits.push((span.start, span.start, "("));
        edits.push((span.end, span.end, ")"));
    }
    edits.sort_by_key(|&(start, end, _)| (std::cmp::Reverse(start), std::cmp::Reverse(end)));
    let mut out = source.to_string();
    for (start, end, text) in edits {
        let start = start as usize;
        let end = (end as usize).min(out.len());
        if start <= end {
            out.replace_range(start..end, text);
        }
    }
    out
}

/// The names a document script can already see without declaring them: the prelude's objects,
/// the document/field API, and the engine's own globals. A write to one of these is a write to
/// the global, which Psychoscript would reject too, but hoisting it would shadow the real thing
/// with `undefined` — far worse than the error. The list is deliberately broad.
const KNOWN_GLOBALS: &[&str] = &[
    // The document model the prelude publishes.
    "doc",
    "app",
    "util",
    "color",
    "global",
    "event",
    "console",
    "this",
    "Doc",
    "Field",
    "Event",
    // Constants.
    "display",
    "border",
    "Border",
    "highlight",
    "position",
    "scaleHow",
    "scaleWhen",
    "style",
    "zoomtype",
    "font",
    "cursor",
    "trans",
    "ColorConvert",
    "ColorEqual",
    // Document methods, published as bare globals.
    "getField",
    "numFields",
    "getNthFieldName",
    "calculateNow",
    "resetForm",
    "printDoc",
    "gotoNamedDest",
    "getPrintParams",
    "syncAnnotScan",
    "addScript",
    "removeScript",
    "getPageBox",
    "getPageNumWords",
    "getPageNthWord",
    "getPageRotation",
    // The engine's standard globals.
    "undefined",
    "NaN",
    "Infinity",
    "globalThis",
    "Object",
    "Array",
    "String",
    "Number",
    "Boolean",
    "Symbol",
    "Math",
    "JSON",
    "Date",
    "RegExp",
    "Error",
    "TypeError",
    "RangeError",
    "ReferenceError",
    "SyntaxError",
    "EvalError",
    "URIError",
    "AggregateError",
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "Promise",
    "Proxy",
    "Reflect",
    "ArrayBuffer",
    "DataView",
    "Int8Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "Int16Array",
    "Uint16Array",
    "Int32Array",
    "Uint32Array",
    "Float32Array",
    "Float64Array",
    "BigInt",
    "BigInt64Array",
    "BigUint64Array",
    "TextEncoder",
    "TextDecoder",
    "URL",
    "URLSearchParams",
    "Headers",
    "Buffer",
    "Iterator",
    "Function",
    "parseInt",
    "parseFloat",
    "isNaN",
    "isFinite",
    "escape",
    "unescape",
    "encodeURI",
    "decodeURI",
    "encodeURIComponent",
    "decodeURIComponent",
    "atob",
    "btoa",
    "structuredClone",
    "crypto",
    "Intl",
    // The prelude's, and what an XFA form's version check reads (session.rs).
    "eval",
    "uneval",
    "eMailValidate",
    "xfa_installed",
    "xfa_version",
];

/// The prelude's internal exports (dom.js), which the session and the bundle call. The bundle's
/// own names are tagged so no script contains them (bundle.rs).
const PRELUDE_INTERNALS: &[&str] = &["__mkEvent", "__merge", "__timers", "__fireTimer", "__global", "__docGlobal", "__docMembers", "__evalAt"];

/// The host bridges and the prelude's internals: globals whatever the VM is asked.
fn is_internal_global(name: &str) -> bool {
    name.starts_with("__pdf_") || PRELUDE_INTERNALS.contains(&name)
}

pub(crate) fn is_known_global(name: &str) -> bool {
    // The host bridges and the prelude's own exports, which no script may shadow.
    name.starts_with("AF")
        || name.starts_with("__pdf_")
        || PRELUDE_INTERNALS.contains(&name)
        || KNOWN_GLOBALS.contains(&name)
        || psychoscript::global_names().contains(&name)
}

/// One scope's bindings.
#[derive(Default)]
struct Frame {
    names: Vec<String>,
}

#[derive(Default)]
struct Scan {
    frames: Vec<Frame>,
    /// Names written but bound nowhere: the `var` list to prepend.
    undeclared: BTreeSet<String>,
    /// `new ` prefixes to delete (from `new`'s start to the callee's start).
    removals: Vec<Span>,
    /// Stripped constructors that are an outer `new`'s direct callee, as the call span to
    /// parenthesise (`new new String(1)` -> `new (String(1))`).
    wraps: Vec<Span>,
    /// Names bound outside the script (the document's globals, for a handler).
    outer: BTreeSet<String>,
    /// Properties written on the script's own `this`.
    this_writes: BTreeSet<String>,
    /// Nesting of functions and classes that bind their own `this` (arrows don't).
    this_depth: u32,
    /// Nesting of every function, arrows included.
    fn_depth: u32,
    top_return: bool,
    /// The aliases' tag (`tag_for`).
    tag: String,
    /// Per function that binds `this`, innermost last: whether it is sloppy, so a call without a
    /// receiver gives it the document. Classes push `false`; the top level pushes nothing (its
    /// `this` is the document, or what `eval`'s caller had).
    sloppy_this: Vec<bool>,
    /// Per function and class, innermost last: whether its code is strict.
    strict: Vec<bool>,
    /// The program's own frame is the document's scope (a document script): `eval` reaches its
    /// names through the document, so a call site's scope object leaves them out.
    program_is_document: bool,
    /// Code `eval` runs (`prepare_eval`): the caller's bindings it reaches.
    eval_scope: Option<BTreeSet<String>>,
    /// Text replacements: `this`, direct `eval` callees, an evaluated script's free names and
    /// completion values. Never overlapping each other or the `new ` edits.
    rewrites: Vec<(u32, u32, String)>,
    /// Direct `eval` calls, written once the walk knows every undeclared name (`finish_eval_sites`).
    eval_sites: Vec<EvalSite>,
    /// Per function and class, innermost last: whether `arguments` is a function's own there.
    has_arguments: Vec<bool>,
    /// Inside a `finally` block, whose value never is the code's.
    in_finally: u32,
    /// Evaluated code: the names the VM really has as globals.
    globals: BTreeSet<String>,
    /// Evaluated code: the `var`s written through to the caller's binding or the document.
    through: BTreeSet<String>,
    /// Evaluated code: its caller is strict, or it says so itself.
    strict_eval: bool,
}

/// A direct `eval`'s callee, and what the call there sees.
struct EvalSite {
    /// Its rewrite's index in `Scan::rewrites`.
    at: usize,
    this: String,
    names: BTreeSet<String>,
    strict: bool,
    arguments: bool,
}

/// The identifier a call is made on, through parentheses: `f()`, `(f)()`.
fn bare_callee<'b, 'a>(expr: &'b Expression<'a>) -> Option<&'b oxc_ast::ast::IdentifierReference<'a>> {
    match expr {
        Expression::Identifier(id) => Some(id),
        Expression::ParenthesizedExpression(inner) => bare_callee(&inner.expression),
        _ => None,
    }
}

impl Scan {
    fn new(tag: &str) -> Scan {
        Scan { tag: tag.to_string(), ..Scan::default() }
    }

    /// `this` where the code stands, as a sloppy function sees it: the document when called
    /// without a receiver.
    fn this_text(&self) -> String {
        if self.sloppy_this.last() == Some(&true) { format!("(this == null ? {}d : this)", self.tag) } else { "this".to_string() }
    }

    /// Every binding in scope where the code stands: what a direct `eval` there sees. A document
    /// script's own top level is left out: those names are the document's properties, which
    /// evaluated code reaches through it.
    fn scope_names(&self) -> BTreeSet<String> {
        let skip = usize::from(self.program_is_document);
        self.frames.iter().skip(skip).flat_map(|f| f.names.iter().cloned()).collect()
    }

    /// The direct `eval` calls, now that the undeclared names (hoisted to the top of a handler,
    /// so in scope at every call) are known: `{tag}v(this, {get a() {…}, set a(v) {…}, …})`, and
    /// `, true` after it when the caller is strict.
    fn finish_eval_sites(&mut self) {
        let tag = self.tag.clone();
        for site in std::mem::take(&mut self.eval_sites) {
            let mut names = site.names;
            if !self.program_is_document {
                names.extend(self.undeclared.iter().cloned());
            }
            let mut out = String::from("{");
            if site.arguments {
                out.push_str("arguments: arguments");
            }
            for name in &names {
                if out.len() > 1 {
                    out.push_str(", ");
                }
                // A `const` gets a setter too: writing it throws the TypeError the binding itself would.
                out.push_str(&format!("get {name}() {{ return {name}; }}, set {name}({tag}a) {{ {name} = {tag}a; }}"));
            }
            out.push('}');
            let strict = if site.strict { ", true" } else { "" };
            self.rewrites[site.at].2 = format!("{tag}v({}, {out}{strict})", site.this);
        }
    }

    /// At the top of evaluated code (not in a function or class), where its `var`s hoist to.
    fn eval_top(&self) -> bool {
        self.eval_scope.is_some() && self.fn_depth == 0 && self.this_depth == 0
    }

    /// A frame's names, without the `var`s evaluated code writes through.
    fn own(&self, mut names: Vec<String>) -> Vec<String> {
        if self.eval_top() && !self.through.is_empty() {
            names.retain(|n| !self.through.contains(n));
        }
        names
    }

    /// What a free name in evaluated code becomes: the caller's binding, nothing (a global), or the
    /// document's property. `None` outside evaluated code and for a name the code binds itself.
    fn free_name(&self, name: &str) -> Option<String> {
        let scope = self.eval_scope.as_ref()?;
        if self.bound(name) {
            return None;
        }
        if scope.contains(name) {
            return Some(format!("{}s.{name}", self.tag));
        }
        if self.globals.contains(name) || is_internal_global(name) || name.starts_with("AF") {
            return None;
        }
        Some(format!("{}d.{name}", self.tag))
    }

    fn push(&mut self, names: Vec<String>) {
        self.frames.push(Frame { names });
    }

    fn pop(&mut self) {
        self.frames.pop();
    }

    fn bound(&self, name: &str) -> bool {
        self.frames
            .iter()
            .any(|f| f.names.iter().any(|n| n == name))
    }

    fn write(&mut self, name: &str) {
        // Evaluated code writes a free name through the caller's scope or the document instead.
        if self.eval_scope.is_none() && !self.bound(name) && !is_known_global(name) && !self.outer.contains(name) {
            self.undeclared.insert(name.to_string());
        }
    }

    /// Every name an assignment target writes, including nested patterns, defaults and rests:
    /// `[a, {b: c = 1}, ...d] = v` writes a, c and d. A member target (`obj.x`, `arr[0]`) writes
    /// through an object, not a name, so it contributes nothing.
    /// A write to `object.name`: kept when `object` is the script's own `this`.
    fn write_member(&mut self, object: &Expression<'_>, name: &str) {
        if self.this_depth == 0 && matches!(object, Expression::ThisExpression(_)) {
            self.this_writes.insert(name.to_string());
        }
    }

    fn write_assignment_target(&mut self, target: &AssignmentTarget<'_>) {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(id) => self.write(&id.name),
            AssignmentTarget::StaticMemberExpression(member) => self.write_member(&member.object, &member.property.name),
            AssignmentTarget::ComputedMemberExpression(member) => {
                if let Expression::StringLiteral(key) = &member.expression
                    && let Some(name) = key.value.as_str()
                {
                    self.write_member(&member.object, name);
                }
            }
            AssignmentTarget::ArrayAssignmentTarget(array) => {
                for element in array.elements.iter().flatten() {
                    self.write_assignment_target_maybe_default(element);
                }
                if let Some(rest) = &array.rest {
                    self.write_assignment_target(&rest.target);
                }
            }
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                for property in &object.properties {
                    match property {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(property) => {
                            self.write(&property.binding.name);
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(property) => {
                            self.write_assignment_target_maybe_default(&property.binding);
                        }
                    }
                }
                if let Some(rest) = &object.rest {
                    self.write_assignment_target(&rest.target);
                }
            }
            _ => {}
        }
    }

    fn write_assignment_target_maybe_default(&mut self, target: &AssignmentTargetMaybeDefault<'_>) {
        match target {
            AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(with_default) => {
                self.write_assignment_target(&with_default.binding);
            }
            target => {
                if let Some(target) = target.as_assignment_target() {
                    self.write_assignment_target(target);
                }
            }
        }
    }

    fn frame_with(&mut self, names: Vec<String>, f: impl FnOnce(&mut Self)) {
        self.push(names);
        f(self);
        self.pop();
    }
}

/// Every binding a pattern introduces (`{a, b: [c, ...d]}`, `x = 1`).
fn pattern_names(pattern: &BindingPattern<'_>, out: &mut Vec<String>) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => out.push(id.name.to_string()),
        BindingPattern::ObjectPattern(object) => {
            for property in &object.properties {
                pattern_names(&property.value, out);
            }
            if let Some(rest) = &object.rest {
                pattern_names(&rest.argument, out);
            }
        }
        BindingPattern::ArrayPattern(array) => {
            for element in array.elements.iter().flatten() {
                pattern_names(element, out);
            }
            if let Some(rest) = &array.rest {
                pattern_names(&rest.argument, out);
            }
        }
        BindingPattern::AssignmentPattern(assign) => pattern_names(&assign.left, out),
    }
}

/// The `var` and function declarations of a function body — what hoists to its frame — without
/// entering a nested function or class.
fn function_vars(statements: &[Statement<'_>], out: &mut Vec<String>) {
    hoisted(statements, out, true);
}

fn hoisted(statements: &[Statement<'_>], out: &mut Vec<String>, functions: bool) {
    for statement in statements {
        match statement {
            Statement::VariableDeclaration(decl) if decl.kind == VariableDeclarationKind::Var => {
                for declarator in &decl.declarations {
                    pattern_names(&declarator.id, out);
                }
            }
            Statement::FunctionDeclaration(func) if functions => {
                if let Some(id) = &func.id {
                    out.push(id.name.to_string());
                }
            }
            Statement::BlockStatement(block) => hoisted(&block.body, out, functions),
            Statement::IfStatement(stmt) => {
                hoisted(std::slice::from_ref(&stmt.consequent), out, functions);
                if let Some(alternate) = &stmt.alternate {
                    hoisted(std::slice::from_ref(alternate), out, functions);
                }
            }
            Statement::ForStatement(stmt) => {
                if let Some(init) = &stmt.init
                    && let oxc_ast::ast::ForStatementInit::VariableDeclaration(decl) = init
                    && decl.kind == VariableDeclarationKind::Var
                {
                    for declarator in &decl.declarations {
                        pattern_names(&declarator.id, out);
                    }
                }
                hoisted(std::slice::from_ref(&stmt.body), out, functions);
            }
            Statement::ForInStatement(stmt) => {
                if let oxc_ast::ast::ForStatementLeft::VariableDeclaration(decl) = &stmt.left
                    && decl.kind == VariableDeclarationKind::Var
                {
                    for declarator in &decl.declarations {
                        pattern_names(&declarator.id, out);
                    }
                }
                hoisted(std::slice::from_ref(&stmt.body), out, functions);
            }
            Statement::ForOfStatement(stmt) => {
                if let oxc_ast::ast::ForStatementLeft::VariableDeclaration(decl) = &stmt.left
                    && decl.kind == VariableDeclarationKind::Var
                {
                    for declarator in &decl.declarations {
                        pattern_names(&declarator.id, out);
                    }
                }
                hoisted(std::slice::from_ref(&stmt.body), out, functions);
            }
            Statement::WhileStatement(stmt) => {
                hoisted(std::slice::from_ref(&stmt.body), out, functions);
            }
            Statement::DoWhileStatement(stmt) => {
                hoisted(std::slice::from_ref(&stmt.body), out, functions);
            }
            Statement::LabeledStatement(stmt) => {
                hoisted(std::slice::from_ref(&stmt.body), out, functions);
            }
            Statement::WithStatement(stmt) => {
                hoisted(std::slice::from_ref(&stmt.body), out, functions);
            }
            Statement::TryStatement(stmt) => {
                hoisted(&stmt.block.body, out, functions);
                if let Some(handler) = &stmt.handler {
                    hoisted(&handler.body.body, out, functions);
                }
                if let Some(finalizer) = &stmt.finalizer {
                    hoisted(&finalizer.body, out, functions);
                }
            }
            Statement::SwitchStatement(stmt) => {
                for case in &stmt.cases {
                    hoisted(&case.consequent, out, functions);
                }
            }
            _ => {}
        }
    }
}

/// Block-level declarations (`let`, `const`, `class`, and a function name), without descending.
fn lexical_names(statements: &[Statement<'_>], out: &mut Vec<String>) {
    for statement in statements {
        match statement {
            Statement::VariableDeclaration(decl) => {
                for declarator in &decl.declarations {
                    pattern_names(&declarator.id, out);
                }
            }
            Statement::FunctionDeclaration(func) => {
                if let Some(id) = &func.id {
                    out.push(id.name.to_string());
                }
            }
            Statement::ClassDeclaration(class) => {
                if let Some(id) = &class.id {
                    out.push(id.name.to_string());
                }
            }
            _ => {}
        }
    }
}

impl<'a> Visit<'a> for Scan {
    fn visit_program(&mut self, program: &oxc_ast::ast::Program<'a>) {
        // Record top-level `var`, `let`, `const`, `function` and `class` bindings so a write to
        // a top-level `let x = 1; x = 2;` is never re-hoisted as `var x;` (which would collide).
        let mut names = Vec::new();
        if self.eval_scope.is_some() && !self.strict_eval {
            // A sloppy eval's own: its lexical bindings and top-level functions, and the `var`s it
            // keeps (a function declared in a block is that block's, as is anything it declares).
            lexical_names(&program.body, &mut names);
            names = self.own(names);
        } else {
            function_vars(&program.body, &mut names);
            lexical_names(&program.body, &mut names);
        }
        self.strict.push(self.strict_eval || program.directives.iter().any(|d| d.directive == "use strict"));
        self.frame_with(names, |scan| walk::walk_program(scan, program));
        self.strict.pop();
    }

    fn visit_return_statement(&mut self, stmt: &oxc_ast::ast::ReturnStatement<'a>) {
        if self.fn_depth == 0 {
            self.top_return = true;
        }
        walk::walk_return_statement(self, stmt);
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        let mut names = Vec::new();
        for param in &func.params.items {
            pattern_names(&param.pattern, &mut names);
        }
        if let Some(rest) = &func.params.rest {
            pattern_names(&rest.rest.argument, &mut names);
        }
        if let Some(body) = &func.body {
            function_vars(&body.statements, &mut names);
            // Its body's own `let`, `const` and `class` (no block of its own holds them).
            lexical_names(&body.statements, &mut names);
        }
        // A function expression's own name is bound inside it.
        if func.r#type == FunctionType::FunctionExpression
            && let Some(id) = &func.id
        {
            names.push(id.name.to_string());
        }
        let strict = self.strict.last() == Some(&true)
            || func.body.as_ref().is_some_and(|body| body.directives.iter().any(|d| d.directive == "use strict"));
        self.strict.push(strict);
        self.sloppy_this.push(!strict);
        self.has_arguments.push(true);
        self.this_depth += 1;
        self.fn_depth += 1;
        self.frame_with(names, |scan| walk::walk_function(scan, func, flags));
        self.this_depth -= 1;
        self.fn_depth -= 1;
        self.has_arguments.pop();
        self.sloppy_this.pop();
        self.strict.pop();
    }

    fn visit_arrow_function_expression(
        &mut self,
        func: &oxc_ast::ast::ArrowFunctionExpression<'a>,
    ) {
        let mut names = Vec::new();
        for param in &func.params.items {
            pattern_names(&param.pattern, &mut names);
        }
        if let Some(rest) = &func.params.rest {
            pattern_names(&rest.rest.argument, &mut names);
        }
        let mut strict = self.strict.last() == Some(&true);
        if let oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) = &func.body {
            function_vars(&body.statements, &mut names);
            lexical_names(&body.statements, &mut names);
            strict |= body.directives.iter().any(|d| d.directive == "use strict");
        }
        // Its `this` is the code around it's, but a "use strict" in it is its functions' too.
        self.strict.push(strict);
        self.fn_depth += 1;
        self.frame_with(names, |scan| {
            walk::walk_arrow_function_expression(scan, func)
        });
        self.fn_depth -= 1;
        self.strict.pop();
    }

    fn visit_block_statement(&mut self, block: &oxc_ast::ast::BlockStatement<'a>) {
        let mut names = Vec::new();
        lexical_names(&block.body, &mut names);
        let names = self.own(names);
        self.frame_with(names, |scan| walk::walk_block_statement(scan, block));
    }

    fn visit_catch_clause(&mut self, clause: &oxc_ast::ast::CatchClause<'a>) {
        let mut names = Vec::new();
        if let Some(param) = &clause.param {
            pattern_names(&param.pattern, &mut names);
        }
        self.frame_with(names, |scan| walk::walk_catch_clause(scan, clause));
    }

    fn visit_for_statement(&mut self, stmt: &oxc_ast::ast::ForStatement<'a>) {
        let mut names = Vec::new();
        if let Some(oxc_ast::ast::ForStatementInit::VariableDeclaration(decl)) = &stmt.init {
            for declarator in &decl.declarations {
                pattern_names(&declarator.id, &mut names);
            }
        }
        let names = self.own(names);
        self.frame_with(names, |scan| walk::walk_for_statement(scan, stmt));
    }

    fn visit_for_in_statement(&mut self, stmt: &oxc_ast::ast::ForInStatement<'a>) {
        let mut names = Vec::new();
        if let oxc_ast::ast::ForStatementLeft::VariableDeclaration(decl) = &stmt.left {
            for declarator in &decl.declarations {
                pattern_names(&declarator.id, &mut names);
            }
        } else if let Some(target) = stmt.left.as_assignment_target() {
            self.write_assignment_target(target);
        }
        let names = self.own(names);
        self.frame_with(names, |scan| walk::walk_for_in_statement(scan, stmt));
    }

    fn visit_for_of_statement(&mut self, stmt: &oxc_ast::ast::ForOfStatement<'a>) {
        let mut names = Vec::new();
        if let oxc_ast::ast::ForStatementLeft::VariableDeclaration(decl) = &stmt.left {
            for declarator in &decl.declarations {
                pattern_names(&declarator.id, &mut names);
            }
        } else if let Some(target) = stmt.left.as_assignment_target() {
            self.write_assignment_target(target);
        }
        let names = self.own(names);
        self.frame_with(names, |scan| walk::walk_for_of_statement(scan, stmt));
    }

    fn visit_switch_statement(&mut self, stmt: &oxc_ast::ast::SwitchStatement<'a>) {
        let mut names = Vec::new();
        for case in &stmt.cases {
            lexical_names(&case.consequent, &mut names);
        }
        let names = self.own(names);
        self.frame_with(names, |scan| walk::walk_switch_statement(scan, stmt));
    }

    fn visit_class(&mut self, class: &oxc_ast::ast::Class<'a>) {
        use oxc_ast::ast::ClassElement;
        // What it extends and its computed keys are evaluated where the class stands, with the
        // `this` there (strict code all the same).
        self.strict.push(true);
        if let Some(heritage) = &class.heritage {
            self.visit_expression(&heritage.expression);
        }
        for element in &class.body.body {
            let key = match element {
                ClassElement::MethodDefinition(m) if m.computed => Some(&m.key),
                ClassElement::PropertyDefinition(p) if p.computed => Some(&p.key),
                ClassElement::AccessorProperty(p) if p.computed => Some(&p.key),
                _ => None,
            };
            if let Some(key) = key {
                self.visit_property_key(key);
            }
        }
        let mut names = Vec::new();
        if let Some(id) = &class.id {
            names.push(id.name.to_string());
        }
        // Its methods, fields and static blocks: `this` is the instance or the class.
        self.sloppy_this.push(false);
        self.has_arguments.push(false);
        self.this_depth += 1;
        self.frame_with(names, |scan| {
            for element in &class.body.body {
                match element {
                    ClassElement::MethodDefinition(m) => scan.visit_function(&m.value, oxc_syntax::scope::ScopeFlags::Function),
                    ClassElement::PropertyDefinition(p) => {
                        if let Some(value) = &p.value {
                            scan.visit_expression(value);
                        }
                    }
                    ClassElement::AccessorProperty(p) => {
                        if let Some(value) = &p.value {
                            scan.visit_expression(value);
                        }
                    }
                    ClassElement::StaticBlock(block) => walk::walk_static_block(scan, block),
                    _ => {}
                }
            }
        });
        self.this_depth -= 1;
        self.has_arguments.pop();
        self.sloppy_this.pop();
        self.strict.pop();
    }

    fn visit_this_expression(&mut self, expr: &oxc_ast::ast::ThisExpression) {
        if self.sloppy_this.last() == Some(&true) {
            self.rewrites.push((expr.span.start, expr.span.end, self.this_text()));
        }
    }

    fn visit_conditional_expression(&mut self, expr: &ConditionalExpression<'a>) {
        // What `visit_this_expression` wrote, met again (a second pass): already the document's.
        if is_document_this(expr)
            && let Expression::Identifier(alias) = &expr.consequent
            && !self.bound(&alias.name)
        {
            return;
        }
        walk::walk_conditional_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &oxc_ast::ast::CallExpression<'a>) {
        // A direct `eval`: the caller's `this` and bindings go with it. Evaluated code calling
        // `eval` again calls the global one (the document's scope only).
        if self.eval_scope.is_none()
            && !call.optional
            && let Expression::Identifier(id) = &call.callee
            && id.name == "eval"
            && !self.bound("eval")
        {
            self.eval_sites.push(EvalSite {
                at: self.rewrites.len(),
                this: self.this_text(),
                names: self.scope_names(),
                strict: self.strict.last() == Some(&true),
                arguments: self.has_arguments.last() == Some(&true),
            });
            self.rewrites.push((id.span.start, id.span.end, String::new()));
        }
        // Evaluated code calling one of the caller's functions calls it without a receiver, as the
        // caller would: `(0, {tag}s.f)(…)`, not `{tag}s.f(…)` with the scope object as `this`.
        if let Some(id) = bare_callee(&call.callee)
            && let Some(text) = self.free_name(&id.name)
            && self.eval_scope.as_ref().is_some_and(|scope| scope.contains(id.name.as_str()))
        {
            self.rewrites.push((id.span.start, id.span.end, format!("(0, {text})")));
            for argument in &call.arguments {
                self.visit_argument(argument);
            }
            return;
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_tagged_template_expression(&mut self, expr: &oxc_ast::ast::TaggedTemplateExpression<'a>) {
        // A tag is called too: one of the caller's functions without a receiver.
        if let Some(id) = bare_callee(&expr.tag)
            && let Some(text) = self.free_name(&id.name)
            && self.eval_scope.as_ref().is_some_and(|scope| scope.contains(id.name.as_str()))
        {
            self.rewrites.push((id.span.start, id.span.end, format!("(0, {text})")));
            self.visit_template_literal(&expr.quasi);
            return;
        }
        walk::walk_tagged_template_expression(self, expr);
    }

    fn visit_unary_expression(&mut self, expr: &oxc_ast::ast::UnaryExpression<'a>) {
        // `delete x` of a caller's binding deletes nothing, as a sloppy script's of a variable.
        if expr.operator == oxc_syntax::operator::UnaryOperator::Delete
            && let Some(id) = bare_callee(&expr.argument)
            && self.eval_scope.as_ref().is_some_and(|scope| scope.contains(id.name.as_str()))
            && !self.bound(&id.name)
        {
            self.rewrites.push((expr.span.start, expr.span.end, "false".to_string()));
            return;
        }
        walk::walk_unary_expression(self, expr);
    }

    fn visit_variable_declaration(&mut self, decl: &oxc_ast::ast::VariableDeclaration<'a>) {
        // A sloppy eval's `var x = 1` written through: `{tag}d.x = 1` (or the caller's binding).
        if self.eval_top()
            && decl.kind == VariableDeclarationKind::Var
            && decl.declarations.iter().all(|d| matches!(&d.id, BindingPattern::BindingIdentifier(id) if self.through.contains(id.name.as_str())))
        {
            self.rewrites.push((decl.span.start, decl.span.start + 3, String::new()));
            for declarator in &decl.declarations {
                if let BindingPattern::BindingIdentifier(id) = &declarator.id
                    && let Some(text) = self.free_name(&id.name)
                {
                    self.rewrites.push((id.span.start, id.span.end, text));
                }
                if let Some(init) = &declarator.init {
                    self.visit_expression(init);
                }
            }
            return;
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_try_statement(&mut self, stmt: &oxc_ast::ast::TryStatement<'a>) {
        self.visit_block_statement(&stmt.block);
        if let Some(handler) = &stmt.handler {
            self.visit_catch_clause(handler);
        }
        if let Some(finalizer) = &stmt.finalizer {
            self.in_finally += 1;
            self.visit_block_statement(finalizer);
            self.in_finally -= 1;
        }
    }

    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        if let Some(text) = self.free_name(&id.name) {
            self.rewrites.push((id.span.start, id.span.end, text));
        }
    }

    fn visit_object_property(&mut self, property: &oxc_ast::ast::ObjectProperty<'a>) {
        // `{x}` with a free `x` keeps its key: `{x: {tag}d.x}`.
        if property.shorthand
            && let Expression::Identifier(id) = &property.value
            && let Some(text) = self.free_name(&id.name)
        {
            self.rewrites.push((id.span.start, id.span.end, format!("{}: {text}", id.name)));
            return;
        }
        walk::walk_object_property(self, property);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        property: &oxc_ast::ast::AssignmentTargetPropertyIdentifier<'a>,
    ) {
        // `({x} = o)` and `({x = 1} = o)` with a free `x`: `({x: {tag}d.x} = o)`.
        if let Some(text) = self.free_name(&property.binding.name) {
            let span = property.binding.span;
            self.rewrites.push((span.start, span.end, format!("{}: {text}", property.binding.name)));
            if let Some(init) = &property.init {
                self.visit_expression(init);
            }
            return;
        }
        walk::walk_assignment_target_property_identifier(self, property);
    }

    fn visit_expression_statement(&mut self, stmt: &oxc_ast::ast::ExpressionStatement<'a>) {
        // Evaluated code's value is its last expression statement's: each one at its top level
        // (not in a function or class) records its value.
        if self.eval_top() && self.in_finally == 0 {
            let span = stmt.expression.span();
            self.rewrites.push((span.start, span.start, format!("{}c = (", self.tag)));
            self.rewrites.push((span.end, span.end, ")".to_string()));
        }
        walk::walk_expression_statement(self, stmt);
    }

    fn visit_assignment_expression(&mut self, expr: &oxc_ast::ast::AssignmentExpression<'a>) {
        self.write_assignment_target(&expr.left);
        walk::walk_assignment_expression(self, expr);
    }

    fn visit_update_expression(&mut self, expr: &oxc_ast::ast::UpdateExpression<'a>) {
        match &expr.argument {
            oxc_ast::ast::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => self.write(&id.name),
            oxc_ast::ast::SimpleAssignmentTarget::StaticMemberExpression(member) => self.write_member(&member.object, &member.property.name),
            oxc_ast::ast::SimpleAssignmentTarget::ComputedMemberExpression(member) => {
                if let Expression::StringLiteral(key) = &member.expression
                    && let Some(name) = key.value.as_str()
                {
                    self.write_member(&member.object, name);
                }
            }
            _ => {}
        }
        walk::walk_update_expression(self, expr);
    }

    fn visit_new_expression(&mut self, expr: &oxc_ast::ast::NewExpression<'a>) {
        if let Some(call) = stripped_call_span(expr) {
            self.removals.push(Span::new(expr.span.start, call.start));
        } else if let Expression::NewExpression(inner) = &expr.callee
            && let Some(call) = stripped_call_span(inner)
        {
            // `new new String(1)` parses as `new (new String(1))`: deleting the inner `new `
            // would leave `new String(1)`, changing the tree and keeping a boxed constructor.
            // Parenthesise the call the inner constructor becomes, so the outer `new` still
            // receives exactly one argument and a second pass has nothing left to rewrite.
            self.wraps.push(call);
        }
        walk::walk_new_expression(self, expr);
    }
}
