//! SyncTeX in the window: each tab's index (read off the UI thread, kept while the tab is open,
//! read again when TeX rewrites it), forward search from an editor (over `ipc`, or the
//! `--synctex-forward` launch flag) landing on the page with the boxes highlighted, and inverse
//! search (Cmd/Ctrl+Shift+click, or the page's menu) opening the source in the chosen editor.
//! A rebuilt PDF comes in through the one file watcher (`files::watch`, `edit::reload`), which
//! calls `on_doc_reloaded`.

pub mod editor;
pub mod ipc;
pub mod wire;

use crate::app::App;
use crate::edit::reload::Reload;
use crate::files::watch::Stamp;
use crate::tab::Tab;
use reader_core::Rect;
use reader_core::synctex::{self, ForwardMatch, InverseMatch};
use reader_i18n::t;
use rune::time::Instant;
use rune::{El, TextEdit, Tx, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit, Switch, TextInput};
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::mpsc::SyncSender;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

/// How long a forward search's boxes stay highlighted, and their fade as they leave.
const HIGHLIGHT_HOLD: Duration = Duration::from_millis(2000);
const HIGHLIGHT_FADE: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FileStamp {
    pub mtime: Option<SystemTime>,
    pub len: u64,
}

pub fn file_stamp(path: &Path) -> FileStamp {
    std::fs::metadata(path).map_or_else(|_| FileStamp::default(), |m| FileStamp { mtime: m.modified().ok(), len: m.len() })
}

/// Why a jump to the source didn't happen, as its error pill says it.
pub struct Notice {
    title: String,
    /// The fix is choosing an editor in Settings.
    settings: bool,
    why: Option<String>,
}

/// An `Input:` file outside the document's folder, waiting for the person's yes: checked again
/// when it comes, the file there then being the one asked about.
pub struct Confirm {
    pub file: PathBuf,
    pub line: u32,
    pub column: Option<u32>,
    raw: String,
    resolved: PathBuf,
    pdf: PathBuf,
}

#[derive(Default)]
pub struct State {
    pub program_edit: TextEdit,
    pub args_edit: TextEdit,
    last_program: String,
    last_args: String,
    initialized_edits: bool,
    pub notice: Option<Notice>,
    details: bool,
    pub confirm: Option<Confirm>,
    /// Files outside a document's folder the person said yes to, this session only.
    approved: HashSet<PathBuf>,
}

#[derive(Default)]
pub struct TabState {
    pub has_index: bool,
    pub highlight: Option<(usize, Vec<Rect>, Instant)>,
    pub pending_forward: Option<(ForwardMatch, bool)>,
}

struct PendingCli {
    pdf: PathBuf,
    source: PathBuf,
    line: u32,
    column: Option<u32>,
    background: bool,
    reload: bool,
}
static PENDING_CLI: Mutex<Option<PendingCli>> = Mutex::new(None);

pub(crate) enum UiCommand {
    IndexReady { tab_id: u64, has_index: bool },
    Inverse { pdf: PathBuf, found: Result<Option<InverseMatch>, String> },
    Forward { pdf: PathBuf, matched: ForwardMatch, prepared: Option<(Reload, Stamp)>, background: bool, highlight: bool, reply: Option<SyncSender<Result<bool, String>>> },
    Reload { pdf: PathBuf, reload: Reload, stamp: Stamp, has_index: bool, reply: Option<SyncSender<Result<bool, String>>> },
}

fn ui_queue() -> &'static Mutex<Vec<UiCommand>> {
    static Q: OnceLock<Mutex<Vec<UiCommand>>> = OnceLock::new();
    Q.get_or_init(|| Mutex::new(Vec::new()))
}

pub(crate) fn submit_ui(cmd: UiCommand) {
    ui_queue().lock().unwrap_or_else(|e| e.into_inner()).push(cmd);
    crate::boot::wake();
}

pub fn enabled() -> bool {
    crate::config::switch("synctex.enabled").unwrap_or(true)
}

pub fn has_index(tab: &Tab) -> bool {
    enabled() && tab.synctex.has_index
}

pub fn set_enabled(on: bool) {
    crate::config::set("synctex.enabled", (!on).then_some(false));
    if on { ipc::start() } else { ipc::stop() }
}

pub fn start() {
    if enabled() {
        ipc::start();
    }
}

pub fn stop() {
    ipc::stop();
}

pub fn reread(s: &mut App) {
    if enabled() { ipc::start() } else { ipc::stop() }
    settings_opened(s);
}

/// The chosen editor: a preset's id, `editor::CUSTOM`, or none.
fn chosen_editor() -> Option<String> {
    crate::config::string("synctex.editor").filter(|e| e == editor::CUSTOM || editor::PRESETS.iter().any(|(id, _)| id == e))
}

pub fn settings_opened(s: &mut App) {
    let program = crate::config::string("synctex.editor-program").unwrap_or_default();
    let args = crate::config::list("synctex.editor-args").map(|v| editor::format_args_input(&v)).unwrap_or_default();
    (s.synctex.program_edit, s.synctex.args_edit) = (TextEdit::new(program.clone()), TextEdit::new(args.clone()));
    (s.synctex.last_program, s.synctex.last_args, s.synctex.initialized_edits) = (program, args, true);
}

/// `<LINE>[:<COL>]:<SOURCE>`, the source path left as the OS gave it (not necessarily UTF-8).
pub fn parse_forward_spec_os(spec: &OsStr) -> Option<(u32, Option<u32>, PathBuf)> {
    let bytes = spec.as_encoded_bytes();
    let c1 = bytes.iter().position(|&b| b == b':')?;
    let line: u32 = std::str::from_utf8(bytes.get(..c1)?).ok()?.parse().ok().filter(|&l| l >= 1)?;
    let rest = bytes.get(c1 + 1..)?;
    if rest.is_empty() {
        return None;
    }
    let (col, path_bytes) = match rest.iter().position(|&b| b == b':') {
        Some(c2) if c2 > 0 && rest[..c2].iter().all(u8::is_ascii_digit) && c2 + 1 < rest.len() => {
            let col: u32 = std::str::from_utf8(&rest[..c2]).ok()?.parse().ok()?;
            ((col > 0).then_some(col), &rest[c2 + 1..])
        }
        _ => (None, rest),
    };
    // SAFETY: `path_bytes` is a suffix of `spec`'s encoded bytes cut right after an ASCII `:`,
    // which is always a boundary in the platform encoding.
    let path_os = unsafe { OsStr::from_encoded_bytes_unchecked(path_bytes) };
    Some((line, col, PathBuf::from(path_os)))
}

/// `--synctex-forward` on this launch: handed to the window already open (true: this process is
/// done), or kept for the document this launch opens.
pub fn handle_cli_early() -> bool {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(req) = extract_cli_forward(&args, None) else { return false };
    if ipc::try_forward_existing(&req.pdf, &req.source, req.line, req.column, req.reload, req.background) {
        return true;
    }
    *PENDING_CLI.lock().unwrap_or_else(|e| e.into_inner()) = Some(req);
    false
}

/// `--synctex-forward` in a second launch's arguments, forwarded to this window.
#[cfg(any(windows, target_os = "linux"))]
pub fn handle_launch_args(args: &[OsString], cwd: &Path) -> bool {
    let Some(req) = extract_cli_forward(args, Some(cwd)) else { return false };
    let pdf = req.pdf;
    let _ = crate::background::spawn("synctex-cli-fwd", move || {
        let (prepared, idx_res) = if req.reload { ipc::preload_both(&pdf) } else { (None, ipc::get_or_load(&pdf, false)) };
        if let Ok(Some(idx)) = idx_res
            && let Some(matched) = idx.forward(&req.source, req.line, req.column)
        {
            submit_ui(UiCommand::Forward { pdf, matched, prepared, background: req.background, highlight: true, reply: None });
        }
    });
    true
}

/// The forward search a launch asks for. The PDF is the argument naming a `.pdf` (the last, as
/// the window shows the last file opened), else the last bare one: another flag's value
/// (`--size 1100x760`) isn't a file.
fn extract_cli_forward(args: &[OsString], cwd: Option<&Path>) -> Option<PendingCli> {
    let (mut spec, mut background, mut reload, mut after_dd, mut i) = (None::<OsString>, false, false, false, 0);
    let (mut pdf, mut bare) = (None::<PathBuf>, None::<PathBuf>);
    let mut file = |raw: &OsString| {
        if Path::new(raw).extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) {
            pdf = Some(PathBuf::from(raw));
        } else {
            bare = Some(PathBuf::from(raw));
        }
    };
    while let Some(raw) = args.get(i) {
        let bytes = raw.as_encoded_bytes();
        if after_dd {
            file(raw);
        } else if bytes == b"--" {
            after_dd = true;
        } else if bytes == b"--synctex-forward" {
            spec = args.get(i + 1).cloned();
            i += 1;
        } else if let Some(rest) = bytes.strip_prefix(b"--synctex-forward=") {
            // SAFETY: cut right after an ASCII `=`, always a boundary in the platform encoding.
            spec = Some(unsafe { OsStr::from_encoded_bytes_unchecked(rest) }.to_os_string());
        } else if bytes == b"--synctex-background" {
            background = true;
        } else if bytes == b"--synctex-reload" {
            reload = true;
        } else if bytes.starts_with(b"--") {
        } else if bytes.len() >= 2 && bytes[0] == b'-' && bytes[1].is_ascii_uppercase() {
            // AppKit's `-Key value`.
            i += 1;
        } else {
            file(raw);
        }
        i += 1;
    }
    let (line, column, mut source) = parse_forward_spec_os(spec.as_deref()?)?;
    let mut pdf = pdf.or(bare)?;
    if let Some(dir) = cwd {
        if pdf.is_relative() {
            pdf = dir.join(&pdf);
        }
        if source.is_relative() {
            source = dir.join(&source);
        }
    }
    Some(PendingCli { pdf: ipc::canonical_pdf(&pdf), source, line, column, background, reload })
}

/// SyncTeX switched on: the open tabs' indexes, read as on opening.
fn load_open_tabs(s: &mut App) {
    let ids: Vec<u64> = s.tabs.iter().map(|t| t.id).collect();
    for id in ids {
        on_doc_opened(s, id);
    }
}

pub fn on_doc_opened(s: &mut App, tab_id: u64) {
    let Some(i) = s.tabs.iter().position(|t| t.id == tab_id) else { return };
    let path = ipc::canonical_pdf(&s.tabs[i].path);
    let untitled = s.tabs[i].edit.untitled;
    if let Some((matched, hl)) = s.tabs[i].synctex.pending_forward.take() {
        apply_forward_jump(s, i, &matched, hl);
    }
    let cli = PENDING_CLI.lock().unwrap_or_else(|e| e.into_inner()).take_if(|p| p.pdf == path);
    if untitled || !enabled() {
        return;
    }
    let _ = crate::background::spawn("synctex-load", move || {
        let idx = ipc::get_or_load(&path, true).ok().flatten();
        submit_ui(UiCommand::IndexReady { tab_id, has_index: idx.is_some() });
        if let (Some(cli), Some(idx)) = (cli, idx)
            && let Some(matched) = idx.forward(&cli.source, cli.line, cli.column)
        {
            submit_ui(UiCommand::Forward { pdf: path, matched, prepared: None, background: cli.background, highlight: true, reply: None });
        }
    });
}

/// The one file watcher replaced the tab's document with the file's new bytes (TeX built it
/// again): the highlight's boxes are the old build's, and the index is read again if TeX has
/// rewritten it (it is, at the latest, by the next search: every search checks its stamp).
pub fn on_doc_reloaded(s: &mut App, tab_id: u64) {
    let Some(tab) = s.tabs.iter_mut().find(|t| t.id == tab_id) else { return };
    tab.synctex.highlight = None;
    if tab.edit.untitled || !enabled() {
        return;
    }
    let path = ipc::canonical_pdf(&tab.path);
    let _ = crate::background::spawn("synctex-load", move || {
        let idx = ipc::get_or_load(&path, true).ok().flatten();
        // While TeX is still writing it, the old one stands until the next look.
        if idx.is_some() || !synctex::is_busy(&path) {
            submit_ui(UiCommand::IndexReady { tab_id, has_index: idx.is_some() });
        }
    });
}

pub fn on_tab_closed(path: &Path, still_open: bool) {
    if !still_open {
        ipc::evict(path);
    }
}

pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = false;
    if s.synctex.initialized_edits {
        if s.synctex.program_edit.text != s.synctex.last_program {
            s.synctex.last_program = s.synctex.program_edit.text.clone();
            let v = s.synctex.last_program.trim().to_string();
            crate::config::set("synctex.editor-program", (!v.is_empty()).then_some(v));
        }
        if s.synctex.args_edit.text != s.synctex.last_args {
            s.synctex.last_args = s.synctex.args_edit.text.clone();
            let toks = editor::split_args_input(&s.synctex.last_args);
            crate::config::set("synctex.editor-args", (!toks.is_empty()).then(|| crate::config::array(toks.iter().map(String::as_str))));
        }
    }
    for cmd in std::mem::take(&mut *ui_queue().lock().unwrap_or_else(|e| e.into_inner())) {
        changed = true;
        match cmd {
            UiCommand::IndexReady { tab_id, has_index } => {
                if let Some(t) = s.tabs.iter_mut().find(|t| t.id == tab_id) {
                    t.synctex.has_index = has_index;
                }
            }
            UiCommand::Inverse { pdf, found } => match found {
                Ok(Some(m)) => open_source(s, &pdf, &m),
                Ok(None) => notice(s, t::synctex_no_match(), false, None),
                Err(why) => notice(s, t::synctex_no_match(), false, Some(why)),
            },
            UiCommand::Forward { pdf, matched, prepared, background, highlight, reply } => {
                let res = handle_ui_forward(s, tx, pdf, matched, prepared, background, highlight);
                if let Some(r) = reply {
                    let _ = r.send(res);
                }
            }
            UiCommand::Reload { pdf, reload, stamp, has_index, reply } => {
                let ok = find_tab(s, &pdf).is_some_and(|i| {
                    let applied = crate::files::watch::apply_external(s, tx, i, reload, stamp);
                    if let Some(tab) = s.tabs.get_mut(i) {
                        tab.synctex.has_index |= has_index;
                    }
                    applied
                });
                if let Some(r) = reply {
                    let _ = r.send(Ok(ok));
                }
            }
        }
    }
    let total = HIGHLIGHT_HOLD + HIGHLIGHT_FADE;
    for tab in &mut s.tabs {
        if let Some((_, _, at)) = &tab.synctex.highlight {
            let elapsed = at.elapsed();
            if elapsed >= total {
                tab.synctex.highlight = None;
                changed = true;
            } else if elapsed >= HIGHLIGHT_HOLD {
                tx.wake_after(Duration::from_millis(16));
                changed = true;
            } else {
                tx.wake_after(HIGHLIGHT_HOLD.saturating_sub(elapsed));
            }
        }
    }
    changed
}

fn notice(s: &mut App, title: &str, settings: bool, why: Option<String>) {
    s.synctex.notice = Some(Notice { title: title.to_string(), settings, why });
    s.synctex.details = false;
    s.mark_dirty();
}

fn find_tab(s: &App, pdf: &Path) -> Option<usize> {
    s.tabs.iter().position(|t| t.path == pdf || ipc::canonical_pdf(&t.path) == pdf)
}

/// Forward search as an editor asks for it over `ipc`: `line` of `source` shown in `pdf`'s tab
/// (opened if it isn't), its boxes highlighted. True when the tab took a new build on the way.
pub fn forward_search(s: &mut App, tx: &mut Tx, pdf: &Path, source: &Path, line: u32, column: Option<u32>) -> Result<bool, String> {
    let pdf = ipc::canonical_pdf(pdf);
    let idx = ipc::get_or_load(&pdf, false)?.ok_or_else(|| format!("no SyncTeX file beside {}", pdf.display()))?;
    let matched = idx.forward(source, line, column).ok_or_else(|| format!("no SyncTeX match for {}:{line}", source.display()))?;
    handle_ui_forward(s, tx, pdf, matched, None, false, true)
}

fn handle_ui_forward(s: &mut App, tx: &mut Tx, pdf: PathBuf, matched: ForwardMatch, prepared: Option<(Reload, Stamp)>, background: bool, highlight: bool) -> Result<bool, String> {
    if crate::present::is_active(s) {
        crate::present::exit(s, tx);
    }
    let mut reloaded = false;
    let idx = if let Some(i) = find_tab(s, &pdf) {
        s.activate(i);
        // Land on the build TeX just wrote, through the watcher's own guards: a document with
        // changes of the person's own isn't replaced (they're asked, as for any change on disk).
        reloaded = match prepared {
            Some((reload, stamp)) => crate::files::watch::apply_external(s, tx, i, reload, stamp),
            None => crate::files::watch::drain_ready(s, tx, i),
        };
        find_tab(s, &pdf)
    } else {
        if !pdf.is_file() {
            return Err(format!("no file at {}", pdf.display()));
        }
        s.open_path(pdf.clone());
        find_tab(s, &pdf)
    };
    if let Some(i) = idx {
        s.tabs[i].synctex.has_index = true;
        if s.tabs[i].doc.is_some() {
            apply_forward_jump(s, i, &matched, highlight);
        } else {
            s.tabs[i].synctex.pending_forward = Some((matched, highlight));
        }
    }
    if !background {
        tx.focus_window("main");
    }
    Ok(reloaded)
}

fn apply_forward_jump(s: &mut App, i: usize, matched: &ForwardMatch, highlight: bool) {
    let Some(doc) = s.tabs.get(i).and_then(|t| t.doc.as_ref()) else { return };
    if doc.page_count() == 0 {
        return;
    }
    let page = matched.page.min(doc.page_count() - 1);
    // The tab the search is for, wherever the person was by the time it opened.
    if s.active != i {
        s.activate(i);
    }
    // An inch of the page above the line, so what leads to it shows too.
    let top_y = matched.rects.iter().map(|r| r.y0).reduce(f32::min).unwrap_or(matched.point.y);
    crate::nav::jump(s, |s| s.go_to_page(page, Some((top_y - 72.0).max(0.0))));
    if let Some(tab) = s.tabs.get_mut(i) {
        tab.synctex.highlight = highlight.then(|| {
            let rects = if matched.rects.is_empty() { vec![Rect::from_xywh(matched.point.x - 4.0, matched.point.y - 10.0, 24.0, 14.0)] } else { matched.rects.clone() };
            (page, rects, Instant::now())
        });
    }
    s.synctex.notice = None;
}

/// Inverse search at (`x`, `y`) on `page` of the active tab: looked up off the UI thread, then
/// opened in the editor (`poll`). False when the tab has no SyncTeX file.
pub fn inverse_click(s: &mut App, page: usize, x: f32, y: f32) -> bool {
    let Some(tab) = s.tab().filter(|t| has_index(t)) else { return false };
    let pdf = tab.path.clone();
    let _ = crate::background::spawn("synctex-inverse", move || {
        let found = ipc::get_or_load(&pdf, true).map(|idx| idx.and_then(|i| i.inverse(page, x, y)));
        submit_ui(UiCommand::Inverse { pdf, found });
    });
    true
}

fn open_source(s: &mut App, pdf: &Path, m: &InverseMatch) {
    if chosen_editor().is_none() {
        return notice(s, t::synctex_no_editor(), true, None);
    }
    match editor::check_source(&m.raw_file, &m.file, pdf) {
        Ok(editor::Source::Inside(file)) => launch(s, &file, m.line, m.column),
        Ok(editor::Source::Outside(file)) if s.synctex.approved.contains(&file) => launch(s, &file, m.line, m.column),
        Ok(editor::Source::Outside(file)) => {
            s.synctex.confirm = Some(Confirm { file, line: m.line, column: m.column, raw: m.raw_file.clone(), resolved: m.file.clone(), pdf: pdf.to_path_buf() });
            s.mark_dirty();
        }
        Err(why) => notice(s, t::synctex_editor_failed(), false, Some(why)),
    }
}

fn launch(s: &mut App, file: &Path, line: u32, column: Option<u32>) {
    let editor = chosen_editor().unwrap_or_default();
    let program = crate::config::string("synctex.editor-program").unwrap_or_default();
    let template = crate::config::list("synctex.editor-args").unwrap_or_default();
    match editor::launch(&editor, &program, &template, file, line, column) {
        Ok(()) => s.synctex.notice = None,
        Err(why) => notice(s, t::synctex_editor_failed(), true, Some(why)),
    }
}

/// The confirmation's Open: this file, asked about once a session.
pub fn confirm_open(s: &mut App, _tx: &mut Tx) {
    let Some(c) = s.synctex.confirm.take() else { return };
    match editor::check_source(&c.raw, &c.resolved, &c.pdf) {
        Ok(found) if found.path() == c.file => {
            s.synctex.approved.insert(c.file.clone());
            launch(s, &c.file, c.line, c.column);
        }
        Ok(_) => notice(s, t::synctex_editor_failed(), false, Some(format!("{} changed while you were asked", c.file.display()))),
        Err(why) => notice(s, t::synctex_editor_failed(), false, Some(why)),
    }
}

pub fn cancel_confirm(s: &mut App) {
    s.synctex.confirm = None;
    s.mark_dirty();
}

pub fn dialog_open(s: &App) -> bool {
    s.synctex.confirm.is_some()
}

/// Opening an `Input:` file outside the document's folder, asked as GoToR's links are: its path
/// under the question, cut in the middle.
pub fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(c) = &s.synctex.confirm else { return };
    let name = c.file.file_name().map_or_else(|| c.file.display().to_string(), |n| n.to_string_lossy().into_owned());
    let path = text(c.file.display().to_string()).font(k.ty.small).color(k.c.text_muted).truncate_middle().grow(1.0).shrink().min_w(0.0).key("synctex-confirm-path");
    let open = Button::new(t::synctex_confirm_open()).variant(ButtonVariant::Submit).shortcut("↩").on_press(confirm_open).build(k).key("synctex-confirm-open").default_button();
    let actions = row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .child(el().grow(1.0))
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(cancel_confirm).build(k).key("synctex-confirm-cancel"))
        .child(open);
    rune_kit::Dialog::new("synctex-confirm", t::synctex_confirm_title(&name))
        .close_button(false)
        .description(t::synctex_confirm_body(&name))
        .width(440.0)
        .fit()
        .open(true)
        .on_close(cancel_confirm)
        .child(row().w_full().px(16.0).child(path))
        .child(actions)
        .build(k, layer);
}

pub fn overlay(s: &App, page: usize, z: f32, k: &Kit, mut e: El) -> El {
    let Some((hl_page, rects, at)) = s.tab().and_then(|t| t.synctex.highlight.as_ref()) else { return e };
    if *hl_page != page {
        return e;
    }
    let elapsed = at.elapsed();
    // Shown complete at once; leaving, it fades (DESIGN.md: Motion).
    let alpha = if elapsed < HIGHLIGHT_HOLD { 1.0 } else { (1.0 - elapsed.saturating_sub(HIGHLIGHT_HOLD).as_secs_f32() / HIGHLIGHT_FADE.as_secs_f32()).clamp(0.0, 1.0) };
    if alpha <= 0.0 {
        return e;
    }
    let accent = k.c.bg_accent;
    for (n, r) in rects.iter().enumerate() {
        e = e.child(
            el().key(format!("synctex-hl-{n}"))
                .absolute(r.x0 * z - 3.0, r.y0 * z - 2.0)
                .size((r.width() * z).max(8.0) + 6.0, (r.height() * z).max(10.0) + 4.0)
                .radius(k.radius.sm)
                .fill(accent.alpha(0.18 * alpha))
                .border(1.5, accent.alpha(0.75 * alpha)),
        );
    }
    e
}

pub fn error_pill(s: &App, k: &Kit) -> Option<El> {
    let n = s.synctex.notice.as_ref()?;
    let fix = n.settings.then(|| {
        crate::chrome::fix(
            "synctex-open-settings",
            t::synctex_choose_editor(),
            |s, tx| {
                s.synctex.notice = None;
                crate::settings::open_at(s, "general", tx);
            },
            k,
        )
    });
    let details = n.why.clone().map(|why| crate::chrome::Details { why, shown: s.synctex.details, toggle: |s: &mut App| s.synctex.details = !s.synctex.details });
    Some(crate::chrome::error_pill(crate::chrome::Failed { key: "synctex-error", title: n.title.clone(), about: None, fix, details, close: |s| s.synctex.notice = None }, k))
}

/// What the editor button says: the preset's name, a custom program's file name (Other… until
/// there is one), or Choose….
fn editor_name() -> String {
    match chosen_editor() {
        Some(e) if e == editor::CUSTOM => crate::config::string("synctex.editor-program")
            .and_then(|p| Path::new(p.trim()).file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| t::synctex_editor_other().to_string()),
        Some(e) => editor::PRESETS.iter().find(|(id, _)| *id == e).map_or_else(String::new, |(_, name)| name.to_string()),
        None => t::synctex_editor_choose().to_string(),
    }
}

fn editor_menu(s: &mut App, _tx: &mut Tx) {
    use crate::own_menu::{At, Item, Rows};
    let chosen = chosen_editor();
    let mut rows = Rows::new();
    for (id, name) in editor::PRESETS {
        rows = rows.item(Item::new(*id, *name).checked(chosen.as_deref() == Some(id)));
    }
    rows = rows.group().item(Item::new(editor::CUSTOM, t::synctex_editor_other()).checked(chosen.as_deref() == Some(editor::CUSTOM)));
    crate::own_menu::open(s, t::synctex_editor(), rows.done(), At::Under("synctex-editor-choice".into()), |s, picked, _| {
        crate::config::set("synctex.editor", Some(picked.to_string()));
        s.synctex.notice = None;
        s.mark_dirty();
    });
}

pub fn settings(s: &App, k: &Kit) -> Option<El> {
    use crate::settings::{section, setting};
    let on = enabled();
    let switch = Switch::new(on).label(t::synctex_enabled()).hide_label().on_toggle(move |s: &mut App| {
            set_enabled(!on);
            if !on {
                load_open_tabs(s);
            }
        }).build(crate::chrome::switch_kit(k.dark)).key("synctex-enabled-switch");
    let mut rows = vec![setting(k, "synctex-enabled", t::synctex_enabled(), Some(t::synctex_enabled_about()), Some(switch))];
    if on {
        let choice = Button::new(editor_name()).variant(ButtonVariant::Neutral).control_size(ControlSize::Regular).on_press(editor_menu).build(k).key("synctex-editor-choice");
        rows.push(setting(k, "synctex-editor", t::synctex_editor(), Some(t::synctex_editor_about()), Some(choice)));
        if chosen_editor().as_deref() == Some(editor::CUSTOM) {
            let input = |ed: &TextEdit, ph: &str, label: &str, key: &'static str, f: fn(&mut App) -> &mut TextEdit| TextInput::new(ed).placeholder(ph).label(label).width(Some(220.0)).on_edit(f).build(k).key(key);
            rows.push(setting(k, "synctex-editor-program", t::synctex_editor_program(), Some(t::synctex_editor_program_about()), Some(input(&s.synctex.program_edit, "", t::synctex_editor_program(), "synctex-editor-program-input", |s| &mut s.synctex.program_edit))));
            rows.push(setting(k, "synctex-editor-args", t::synctex_editor_args(), Some(t::synctex_editor_args_about()), Some(input(&s.synctex.args_edit, "+%line %file", t::synctex_editor_args(), "synctex-editor-args-input", |s| &mut s.synctex.args_edit))));
        }
    }
    Some(section(k, "synctex", Some(t::synctex_section()), rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Security review of #550 (H7): `env::args()` panicked on a path that isn't UTF-8.
    #[test]
    fn forward_spec_and_launch_args_take_any_path() {
        assert_eq!(parse_forward_spec_os(OsStr::new("42:/proj/main.tex")), Some((42, None, PathBuf::from("/proj/main.tex"))));
        assert_eq!(parse_forward_spec_os(OsStr::new("42:0:/proj/main.tex")), Some((42, None, PathBuf::from("/proj/main.tex"))));
        assert_eq!(parse_forward_spec_os(OsStr::new("42:15:/proj/main.tex")), Some((42, Some(15), PathBuf::from("/proj/main.tex"))));
        assert_eq!(parse_forward_spec_os(OsStr::new(r"42:C:\proj\main.tex")), Some((42, None, PathBuf::from(r"C:\proj\main.tex"))));
        assert_eq!(parse_forward_spec_os(OsStr::new(r"42:7:C:\proj\main.tex")), Some((42, Some(7), PathBuf::from(r"C:\proj\main.tex"))));
        assert_eq!(parse_forward_spec_os(OsStr::new("0:/proj/main.tex")), None);
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let (line, col, path) = parse_forward_spec_os(OsStr::from_bytes(b"12:3:/tmp/\xffbad.tex")).unwrap();
            assert_eq!((line, col, path.as_os_str().as_bytes()), (12, Some(3), &b"/tmp/\xffbad.tex"[..]));
            let args = [OsString::from("--synctex-forward"), OsStr::from_bytes(b"3:/tmp/\xfe.tex").to_os_string(), OsStr::from_bytes(b"/tmp/\xffdoc.pdf").to_os_string()];
            let req = extract_cli_forward(&args, None).unwrap();
            assert_eq!((req.line, req.source.as_os_str().as_bytes()), (3, &b"/tmp/\xfe.tex"[..]));
            let args = ["/tmp/a.pdf", "--synctex-forward", "3:/tmp/a.tex", "--size", "1100x760", "--duration", "3"].map(OsString::from);
            assert_eq!(extract_cli_forward(&args, None).unwrap().pdf, ipc::canonical_pdf(Path::new("/tmp/a.pdf")));
        }
    }

    #[test]
    fn settings_choose_editor_menu_opens_on_screen_when_scrolled() {
        const ITEMS: &[&str] = &["own-menu-vscode", "own-menu-cursor", "own-menu-zed", "own-menu-sublime", "own-menu-emacs", "own-menu-vimtex", "own-menu-custom"];
        let mut all = Vec::new();
        for &(win_w, win_h) in &[crate::WINDOW, (1100.0, 760.0), (560.0, 700.0)] {
            let mut failures: Vec<String> = Vec::new();
            crate::config::with_test("version = 1\n", || {
                let mut app = crate::app::init_headless();
                app.dirs = None;
                app.settings.open = true;
                settings_opened(&mut app);
                let mut rt = rune::Runtime::new(app, crate::view, (win_w, win_h), rune::Env::new(false, 1.0));
                rt.frame(0.0);
                rt.frame(1.0 / 60.0);
                for _ in 0..4 {
                    rt.frame(1.0 / 60.0);
                }
                rt.update(|_, tx| tx.scroll_into_view("synctex-editor-choice"));
                for _ in 0..4 {
                    rt.frame(1.0 / 60.0);
                }
                if rt.presented("synctex-editor-choice").is_none() {
                    failures.push("synctex-editor-choice is not presented after scrolling".into());
                    return;
                }
                if let Err(err) = rt.try_click("synctex-editor-choice") {
                    failures.push(format!("cannot click synctex-editor-choice: {err}"));
                    return;
                }
                if rt.state.own_menu.is_none() {
                    failures.push("own_menu is not open after clicking synctex-editor-choice".into());
                }
                for _ in 0..2 {
                    rt.frame(1.0 / 60.0);
                }
                let Some((button, _)) = rt.presented("synctex-editor-choice") else {
                    failures.push("synctex-editor-choice is not presented with the editor menu open".into());
                    return;
                };
                let (mut top, mut bottom) = (f32::INFINITY, f32::NEG_INFINITY);
                for key in ITEMS {
                    match rt.presented(key) {
                        Some(([x, y, w, h], _)) if x >= 0.0 && y >= 0.0 && x + w <= win_w && y + h <= win_h => {
                            top = top.min(y);
                            bottom = bottom.max(y + h);
                        }
                        Some(([x, y, w, h], _)) => failures.push(format!("{key} rect [{x}, {y}, {w}, {h}] is outside window {win_w}x{win_h}")),
                        None => failures.push(format!("{key} is not presented")),
                    }
                }
                if top <= bottom && win_w >= 600.0 && button[1] < bottom && top < button[1] + button[3] {
                    failures.push(format!("own-menu rows [{top}..{bottom}] overlap synctex-editor-choice {button:?} vertically"));
                }
                if let Err(err) = rt.try_click("own-menu-zed") {
                    failures.push(format!("cannot click own-menu-zed: {err}"));
                }
                if rt.state.own_menu.is_some() {
                    failures.push("own_menu is still open after picking Zed".into());
                }
                if crate::config::string("synctex.editor").as_deref() != Some("zed") {
                    failures.push(format!("synctex.editor is {:?}, expected Some(\"zed\")", crate::config::string("synctex.editor")));
                }
                if editor_name() != "Zed" {
                    failures.push(format!("editor_name() is {:?}, expected \"Zed\"", editor_name()));
                }

                // Re-open the menu and pick the custom editor: its program and args fields appear.
                rt.update(|_, tx| tx.scroll_into_view("synctex-editor-choice"));
                for _ in 0..4 {
                    rt.frame(1.0 / 60.0);
                }
                if let Err(err) = rt.try_click("synctex-editor-choice") {
                    failures.push(format!("cannot click synctex-editor-choice again: {err}"));
                }
                for _ in 0..2 {
                    rt.frame(1.0 / 60.0);
                }
                if let Err(err) = rt.try_click("own-menu-custom") {
                    failures.push(format!("cannot click own-menu-custom: {err}"));
                }
                if crate::config::string("synctex.editor").as_deref() != Some("custom") {
                    failures.push(format!("synctex.editor is {:?}, expected Some(\"custom\")", crate::config::string("synctex.editor")));
                }
                for key in ["synctex-editor-program-input", "synctex-editor-args-input"] {
                    if rt.find(key).is_none() {
                        failures.push(format!("{key} is not mounted after picking the custom editor"));
                    }
                }
            });
            if !failures.is_empty() {
                all.push(format!("win=({win_w}, {win_h}): {}", failures.join("; ")));
            }
        }
        assert!(all.is_empty(), "#671 failures: {}", all.join(" | "));
    }
}
