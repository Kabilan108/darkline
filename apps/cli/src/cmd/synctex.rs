//! `synctex`: headless and live (`--open`) SyncTeX forward/inverse search and header inspection.

#[path = "../../../desktop/src/synctex/wire.rs"]
#[allow(dead_code)]
mod wire;

use crate::out::{Fail, line, print_json, r2, rect, schema};
use crate::{Cli, Global, brand};
use clap::{Args, CommandFactory, Subcommand};
use reader_core::synctex::{self, ForwardMatch, InputFile, InverseMatch, SyncTexIndex};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Args, Debug)]
pub struct SynctexArgs { #[command(subcommand)] pub sub: SynctexSub }

#[derive(Subcommand, Debug)]
pub enum SynctexSub {
    /// Forward search: map a TeX source file and line to PDF page and boxes.
    #[command(visible_alias = "view")] Forward(ForwardArgs),
    /// Inverse search: map a PDF page and point (PDF points from top-left) to TeX source file and line.
    #[command(visible_alias = "edit")] Inverse(InverseArgs),
    /// Inspect SyncTeX header metadata, page count, and input file table.
    Info(SynctexInfoArgs),
}

#[derive(Args, Debug)]
pub struct ForwardArgs {
    /// Path to the PDF (or directly to its `.synctex.gz` / `.synctex` file).
    pub pdf: PathBuf,
    /// Path to the TeX source file.
    #[arg(short = 's', long = "source", value_name = "FILE")] pub source: PathBuf,
    /// 1-based line number in the TeX source file.
    #[arg(short = 'l', long = "line", value_name = "N")] pub line: u32,
    /// Optional 1-based column number in the TeX source file.
    #[arg(short = 'c', long = "column", value_name = "C")] pub column: Option<u32>,
    /// Jump to the target in the desktop app via its local SyncTeX socket (launches it if not running).
    #[arg(short = 'o', long = "open")] pub open: bool,
    /// With --open: reload the PDF and SyncTeX index from disk before jumping.
    #[arg(short = 'r', long = "reload")] pub reload: bool,
    /// With --open: jump without raising or focusing the desktop window.
    #[arg(short = 'g', long = "background")] pub background: bool,
    /// With --open: jump without highlighting the matched box(es) on the page.
    #[arg(long = "no-highlight")] pub no_highlight: bool,
}

#[derive(Args, Debug)]
pub struct InverseArgs {
    /// Path to the PDF (or directly to its `.synctex.gz` / `.synctex` file).
    pub pdf: PathBuf,
    /// 1-based PDF page number.
    #[arg(short = 'p', long = "page", value_name = "P")] pub page: usize,
    /// X coordinate in PDF points from the left edge of the page.
    #[arg(short = 'x', long = "x", value_name = "X")] pub x: f32,
    /// Y coordinate in PDF points from the top edge of the page.
    #[arg(short = 'y', long = "y", value_name = "Y")] pub y: f32,
    /// Query the running desktop app's warm cached index when available (falls back to cold lookup).
    #[arg(short = 'o', long = "open")] pub open: bool,
    /// With --open: also ask the desktop app to launch the configured TeX editor at the match.
    #[arg(long = "open-editor", requires = "open")] pub open_editor: bool,
}

#[derive(Args, Debug)]
pub struct SynctexInfoArgs {
    /// Path to the PDF (or directly to its `.synctex.gz` / `.synctex` file).
    pub pdf: PathBuf,
}

#[derive(Serialize, JsonSchema)]
pub struct SynctexInputDoc { pub tag: u32, pub path: String, pub raw: String }

impl From<&InputFile> for SynctexInputDoc {
    fn from(i: &InputFile) -> Self { Self { tag: i.tag, path: i.path.display().to_string(), raw: i.raw.clone() } }
}

/// `reader.synctex/1`
#[derive(Default, Serialize, JsonSchema)]
pub struct SynctexDoc {
    pub schema: String, pub op: &'static str, pub pdf: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub synctex_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub live: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")] pub reloaded: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")] pub elapsed_us: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub page: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")] pub point: Option<[f32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")] pub rects: Option<Vec<[f32; 4]>>,
    #[serde(skip_serializing_if = "Option::is_none")] pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub exact: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")] pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub raw_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub column: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub tag: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub version: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub output: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub magnification: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub unit: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub x_offset: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub y_offset: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")] pub page_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")] pub inputs: Option<Vec<SynctexInputDoc>>,
}

impl SynctexDoc {
    fn base(op: &'static str, pdf: &Path) -> Self { Self { schema: schema("synctex"), op, pdf: pdf.display().to_string(), ..Default::default() } }
}

pub fn run(a: &SynctexArgs, g: &Global) -> Result<(), Fail> {
    match &a.sub { SynctexSub::Forward(f) => run_forward(f, g), SynctexSub::Inverse(inv) => run_inverse(inv, g), SynctexSub::Info(inf) => run_info(inf, g) }
}

fn check_confine(p: &Path) -> Result<(), Fail> {
    match p.to_str() {
        Some(s) => crate::confine::read(s),
        None if crate::confine::roots().is_some() => Err(Fail::usage("confined path must be valid UTF-8")),
        None => Ok(()),
    }
}
fn abs_path(p: &Path) -> PathBuf { std::fs::canonicalize(p).unwrap_or_else(|_| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())) }

fn resolve_synctex(pdf: &Path) -> Result<PathBuf, Fail> {
    check_confine(pdf)?;
    let found = synctex::discover(pdf).ok_or_else(|| {
        Fail::io(format!("no SyncTeX file found beside {}", pdf.display())).file(&pdf.display().to_string()).hint("compile the LaTeX document with -synctex=1")
    })?;
    check_confine(&found)?;
    Ok(found)
}

fn try_send_ipc(req: &Value) -> std::io::Result<Value> {
    serde_json::from_str(&wire::send_json(brand::BUNDLE_ID, req, Duration::from_secs(10))?).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

fn ipc_fail(v: &Value, pdf: &Path, fallback: &str) -> Fail {
    let (code, exit) = match v["code"].as_str().unwrap_or("") { "no_match" => ("no_match", 1), "io" => ("io", 3), "invalid_argument" => ("invalid_argument", 2), _ => ("internal", 6) };
    Fail::new(code, exit, v["error"].as_str().unwrap_or(fallback)).file(&pdf.display().to_string())
}

/// An agent's server (`mcp --root`): every file the source asked about could be (with `.tex`
/// added, from the working folder or the SyncTeX file's) is inside the roots.
fn check_source(source: &Path, synctex_dir: Option<&Path>) -> Result<(), Fail> {
    let mut names = vec![source.to_path_buf()];
    if source.extension().is_none() {
        let mut s = source.as_os_str().to_os_string();
        s.push(".tex");
        names.push(PathBuf::from(s));
    }
    let places = names.iter().flat_map(|n| [Some(n.clone()), synctex_dir.filter(|_| n.is_relative()).map(|d| d.join(n))]).flatten();
    if places.into_iter().all(|p| crate::confine::contains(&p)) {
        Ok(())
    } else {
        Err(Fail::new("outside_root", 2, "the source is outside the directories this server may read"))
    }
}

fn run_forward(a: &ForwardArgs, g: &Global) -> Result<(), Fail> {
    if a.line == 0 { return Err(Fail::usage("--line is 1-based (must be >= 1)")); }
    check_source(&a.source, None)?;
    let t0 = Instant::now();
    let (pdf, st_path, m, live, reloaded, elapsed_us) = if a.open {
        check_confine(&a.pdf)?;
        let (pdf_abs, src_abs) = (abs_path(&a.pdf), abs_path(&a.source));
        let req = json!({"op": "forward", "pdf": pdf_abs.to_string_lossy(), "source": src_abs.to_string_lossy(), "line": a.line, "column": a.column.unwrap_or(0), "reload": a.reload, "background": a.background, "highlight": !a.no_highlight});
        let v = send_ipc_or_launch(&req, &pdf_abs, a.background)?;
        if !v["ok"].as_bool().unwrap_or(false) { return Err(ipc_fail(&v, &a.pdf, "SyncTeX forward search failed in the desktop app")); }
        let pt: [f32; 2] = serde_json::from_value(v["point"].clone()).unwrap_or([0.0, 0.0]);
        let rects: Vec<[f32; 4]> = serde_json::from_value(v["rects"].clone()).unwrap_or_default();
        let m = ForwardMatch {
            page: v["page"].as_u64().unwrap_or(1).saturating_sub(1) as usize,
            point: reader_core::Point::new(pt[0], pt[1]),
            rects: rects.into_iter().map(|r| reader_core::Rect::new(r[0], r[1], r[2], r[3])).collect(),
            line: v["matched_line"].as_u64().map_or(a.line, |l| l as u32), exact: v["exact"].as_bool().unwrap_or(true),
        };
        (pdf_abs, None, m, Some(true), v["reloaded"].as_bool(), v["elapsed_us"].as_u64().unwrap_or_else(|| t0.elapsed().as_micros() as u64))
    } else {
        let st = resolve_synctex(&a.pdf)?;
        check_source(&a.source, st.parent())?;
        let Some(m) = SyncTexIndex::open(&st).map_err(Fail::from)?.forward(&a.source, a.line, a.column) else {
            return Err(Fail::new("no_match", 1, format!("no SyncTeX target for {}:{}", a.source.display(), a.line)).file(&a.pdf.display().to_string()).hint("check that the source file is listed in `synctex info`"));
        };
        (a.pdf.clone(), Some(st), m, None, None, t0.elapsed().as_micros() as u64)
    };
    if g.json {
        return print_json(&SynctexDoc {
            synctex_file: st_path.map(|p| p.display().to_string()), live, reloaded, elapsed_us: Some(elapsed_us),
            page: Some(m.page + 1), point: Some([r2(m.point.x), r2(m.point.y)]), rects: Some(m.rects.iter().map(rect).collect()),
            line: Some(m.line), exact: Some(m.exact), ..SynctexDoc::base("forward", &pdf)
        });
    }
    line(format!("page {} ({:.2}, {:.2}) line {}{}", m.page + 1, m.point.x, m.point.y, m.line, if m.exact { "" } else { " (nearest)" }))?;
    for r in &m.rects { line(format!("  rect {:.2} {:.2} {:.2} {:.2}", r.x0, r.y0, r.x1, r.y1))?; }
    Ok(())
}

fn run_inverse(a: &InverseArgs, g: &Global) -> Result<(), Fail> {
    if a.page == 0 { return Err(Fail::usage("--page is 1-based (must be >= 1)")); }
    if !a.x.is_finite() || !a.y.is_finite() { return Err(Fail::usage("--x and --y must be finite numbers")); }
    let t0 = Instant::now();
    let live_res = if a.open {
        check_confine(&a.pdf)?;
        let pdf_abs = abs_path(&a.pdf);
        try_send_ipc(&json!({"op": "inverse", "pdf": pdf_abs.to_string_lossy(), "page": a.page, "x": a.x, "y": a.y, "open_editor": a.open_editor})).ok().map(|v| (pdf_abs, v))
    } else { None };
    let (pdf, st_path, m, live, elapsed_us) = if let Some((pdf_abs, v)) = live_res {
        if !v["ok"].as_bool().unwrap_or(false) { return Err(ipc_fail(&v, &a.pdf, "no SyncTeX source match")); }
        let file = PathBuf::from(v["file"].as_str().unwrap_or_default());
        let m = InverseMatch {
            raw_file: v["raw_file"].as_str().map_or_else(|| file.display().to_string(), str::to_string),
            file, line: v["line"].as_u64().unwrap_or(1) as u32, column: v["column"].as_u64().map(|c| c as u32), tag: v["tag"].as_u64().unwrap_or(0) as u32,
        };
        (pdf_abs, None, m, Some(true), v["elapsed_us"].as_u64().unwrap_or_else(|| t0.elapsed().as_micros() as u64))
    } else {
        let st = resolve_synctex(&a.pdf)?;
        let Some(m) = SyncTexIndex::open(&st).map_err(Fail::from)?.inverse(a.page - 1, a.x, a.y) else {
            return Err(Fail::new("no_match", 1, format!("no SyncTeX source match on page {} at ({:.2}, {:.2})", a.page, a.x, a.y)).file(&a.pdf.display().to_string()));
        };
        (a.pdf.clone(), Some(st), m, None, t0.elapsed().as_micros() as u64)
    };
    // The file a match names comes from the SyncTeX file: an agent's server tells only of one
    // inside its roots, and doesn't name one outside them in its refusal either.
    if !crate::confine::contains(&m.file) {
        return Err(Fail::new("outside_root", 2, "the source file that spot comes from is outside the directories this server may read").file(&a.pdf.display().to_string()));
    }
    if g.json {
        return print_json(&SynctexDoc {
            synctex_file: st_path.map(|p| p.display().to_string()), live, elapsed_us: Some(elapsed_us), page: Some(a.page),
            file: Some(m.file.display().to_string()), raw_file: Some(m.raw_file), line: Some(m.line), column: m.column,
            tag: (m.tag > 0).then_some(m.tag), ..SynctexDoc::base("inverse", &pdf)
        });
    }
    line(m.column.map_or_else(|| format!("{}:{}", m.file.display(), m.line), |c| format!("{}:{}:{}", m.file.display(), m.line, c)))
}

fn run_info(a: &SynctexInfoArgs, g: &Global) -> Result<(), Fail> {
    let t0 = Instant::now();
    let st_path = resolve_synctex(&a.pdf)?;
    let mut info = SyncTexIndex::open(&st_path).map_err(Fail::from)?.info();
    // An agent's server lists only the inputs inside its roots.
    info.inputs.retain(|i| crate::confine::contains(&i.path));
    if g.json {
        return print_json(&SynctexDoc {
            synctex_file: Some(st_path.display().to_string()), elapsed_us: Some(t0.elapsed().as_micros() as u64),
            version: Some(info.version), output: Some(info.output), magnification: Some(info.magnification),
            unit: Some(info.unit), x_offset: Some(info.x_offset), y_offset: Some(info.y_offset),
            page_count: Some(info.page_count), inputs: Some(info.inputs.iter().map(SynctexInputDoc::from).collect()),
            ..SynctexDoc::base("info", &a.pdf)
        });
    }
    line(format!("synctex: {}", st_path.display()))?;
    line(format!("version: {}  output: {}  pages: {}  inputs: {}", info.version, info.output, info.page_count, info.inputs.len()))?;
    line(format!("unit: {}  magnification: {}  offset: ({}, {})", info.unit, info.magnification, info.x_offset, info.y_offset))?;
    for inp in &info.inputs { line(format!("  [{:>3}] {}", inp.tag, inp.path.display()))?; }
    Ok(())
}

fn send_ipc_or_launch(req: &Value, pdf: &Path, background: bool) -> Result<Value, Fail> {
    if let Ok(v) = try_send_ipc(req) { return Ok(v); }
    launch_desktop(pdf, background).map_err(|e| Fail::io(format!("desktop app is not running and could not be launched: {e}")).hint(format!("set {} or ensure the desktop binary is installed", brand::env_var("DESKTOP_BIN"))))?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
        if let Ok(v) = try_send_ipc(req) { return Ok(v); }
    }
    Err(Fail::new("internal", 6, "timed out waiting for the desktop app's SyncTeX socket").hint("check that synctex.enabled is not set to false in settings.toml"))
}

fn launch_desktop(pdf: &Path, background: bool) -> std::io::Result<()> {
    let exe_name = if cfg!(windows) { "reader-desktop.exe" } else { "reader-desktop" };
    let mut cands: Vec<PathBuf> = std::env::var_os(brand::env_var("DESKTOP_BIN")).filter(|v| !v.is_empty()).map(PathBuf::from).into_iter().collect();
    if let Ok(exe) = std::env::current_exe() && let Some(dir) = exe.parent() {
        cands.push(dir.join(exe_name));
        #[cfg(target_os = "macos")] cands.push(dir.join(brand::NAME));
    }
    #[cfg(target_os = "macos")] {
        cands.push(PathBuf::from(format!("/Applications/{0}.app/Contents/MacOS/{0}", brand::NAME)));
        if let Some(h) = std::env::var_os("HOME") { cands.push(PathBuf::from(h).join(format!("Applications/{0}.app/Contents/MacOS/{0}", brand::NAME))); }
    }
    if let Some(paths) = std::env::var_os("PATH") { cands.extend(std::env::split_paths(&paths).map(|d| d.join(exe_name))); }
    let bin = cands.into_iter().find(|p| p.is_file()).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "reader-desktop executable not found"))?;
    #[cfg(target_os = "macos")]
    if let Some(bundle) = bin.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")) && std::env::var_os("RUNE_DIRS_ROOT").is_none() {
        let mut cmd = std::process::Command::new("/usr/bin/open");
        if background { cmd.arg("-g"); }
        cmd.arg("-a").arg(bundle).arg(pdf).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn()?;
        return Ok(());
    }
    let mut cmd = std::process::Command::new(bin);
    if background { cmd.arg("--synctex-background"); }
    cmd.arg("--").arg(pdf).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)] unsafe { use std::os::unix::process::CommandExt; cmd.pre_exec(|| { libc::setsid(); Ok(()) }); }
    #[cfg(windows)] { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0000_0008 | 0x0000_0200); }
    cmd.spawn()?;
    Ok(())
}

pub fn mcp_tools() -> Vec<reader_mcp::Tool> {
    let mut root = Cli::command();
    root.build();
    let Some(st) = root.find_subcommand("synctex") else { return Vec::new() };
    const SKIP: &[&str] = &["open", "reload", "background", "no_highlight", "open_editor"];
    st.get_subcommands()
        .map(|s| reader_mcp::Tool::new(format!("synctex_{}", s.get_name()), format!("{} (reader.synctex/1)", s.get_about().map(ToString::to_string).unwrap_or_default()), crate::mcp::input_schema(s, SKIP), false, false))
        .collect()
}

pub fn mcp_call(name: &str, args: &Map<String, Value>) -> Option<reader_mcp::Reply> {
    let sub = name.strip_prefix("synctex_").filter(|s| matches!(*s, "forward" | "inverse" | "info"))?;
    let err = |m: String| reader_mcp::Reply::text(Fail::usage(m).json().to_string()).failed();
    let Some(pdf) = args.get("pdf").or_else(|| args.get("file")).and_then(Value::as_str) else { return Some(err(format!("{name} needs pdf"))); };
    let mut argv = vec!["synctex".into(), sub.into(), "--json".into()];
    let spec: &[(&str, bool)] = match sub { "forward" => &[("source", true), ("line", true), ("column", false)], "inverse" => &[("page", true), ("x", true), ("y", true)], _ => &[] };
    for &(k, req) in spec {
        match args.get(k) {
            Some(Value::String(s)) => argv.push(format!("--{k}={s}")),
            Some(v) if !v.is_null() => argv.push(format!("--{k}={v}")),
            _ if req => return Some(err(format!("{name} needs {k}"))),
            _ => {}
        }
    }
    argv.extend(["--".into(), pdf.into()]);
    crate::out::set_capture_limit(crate::mcp::MAX_RESULT);
    let (code, cap) = crate::run_captured(&argv, &Global::default());
    let mut reply = reader_mcp::Reply { untrusted: true, error: (code != 0 && code != 1) || cap.over_limit, ..Default::default() };
    // Past the limit: only the error, as for every tool (part of a result would read as all of it).
    if let Ok(s) = String::from_utf8(cap.stdout).map(|s| if cap.over_limit { String::new() } else { s }) {
        if let Ok(v @ Value::Object(_)) = serde_json::from_str::<Value>(s.trim()) { reply.structured = Some(v); }
        if !s.is_empty() { reply.content.push(json!({"type": "text", "text": s})); }
    }
    let err_s = String::from_utf8_lossy(&cap.stderr);
    if !err_s.trim().is_empty() { reply.content.push(json!({"type": "text", "text": err_s})); }
    Some(reply)
}
