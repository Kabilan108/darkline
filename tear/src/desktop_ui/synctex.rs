//! SyncTeX in the window (apps/desktop/src/synctex), driven as an editor and a person do. An
//! editor's forward search (the path its request over the socket takes, `forward_search`) lands
//! with the line's box on screen and highlighted where TeX set it. Cmd/Ctrl+Shift+click on a line
//! opens the chosen editor at that line: the editor here is this host, which writes down how it
//! was started (the line, `--`, the source as one whole argument). TeX building again rewrites
//! the PDF, then its `.synctex` (plain, or gzip every other build, the other spelling gone), and
//! the one file watcher brings the new build in when the document has no changes of the person's
//! own: the old build's highlight gone, the next searches on the new index. With changes (a check
//! box ticked) nothing is replaced: the person is asked, what they did is still there, and
//! Discard takes the new build. Save writes the changes, and the watcher doesn't reload its own
//! write (Undo is still there).
//!
//! --plant-bug keeps the old build's highlight once the new build is in (the host puts it back):
//! the checks must fail. By --bug-name, `synctex-editor-menu-offscreen` places the editor menu at
//! an off-screen point as before the scrolled fix; the checks must fail.

use super::{Desktop, FRAME, Pdf, Rt, field_index, settle, stream};
use crate::common;
use reader_desktop::rune::{Key, KeyEvent, Mods, PhysicalInput, Tx};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

const HOST: &str = "desktop-synctex";
const BUG: &str = "synctex-highlight-outlives-rebuild";
const BUG_CHOOSE_OFFSCREEN: &str = "synctex-editor-menu-offscreen";
const PDF: &str = "paper.pdf";
/// The source's name: shell metacharacters where the file system takes them, so an editor started
/// through a shell would run `touch` (the check looks for what it would make).
#[cfg(unix)]
const TEX: &str = "ma$(touch pwned);`touch pwned`|in.tex";
#[cfg(not(unix))]
const TEX: &str = "ma$(touch pwned);&in.tex";
/// Where the editor (this host, `record_editor_launch`) writes down each start.
const LOG: &str = "editor.log";
const SLOTS: u32 = 6;
const SP_PER_BP: f64 = 65536.0 * 72.27 / 72.0;
const PAGE: (f64, f64) = (600.0, 800.0);
/// How long a step waits on real threads (the watcher, a search, the editor starting).
const PATIENCE: Duration = Duration::from_secs(8);

fn pages(build: u8) -> u32 {
    3 + u32::from(build % 2)
}

/// The baseline of slot `k`, from the page's top: each build moves the lines down a little.
fn baseline(build: u8, k: u32) -> f64 {
    120.0 + f64::from(k) * 100.0 + f64::from(build % 4) * 12.0
}

fn line_of(page: u32, k: u32) -> u32 {
    1 + page * 10 + k
}

/// The box TeX set slot `k` in, in page points from the top left.
fn rect(build: u8, k: u32) -> [f64; 4] {
    let b = baseline(build, k);
    [72.0, b - 10.0, 372.0, b + 3.0]
}

fn pdf(build: u8) -> Vec<u8> {
    let n = pages(build) as usize;
    let mut p = Pdf::new();
    let kids = (0..n).map(|i| format!("{} 0 R", 10 + i * 2)).collect::<Vec<_>>().join(" ");
    p.str(1, "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 4 0 R >> >> >> >>");
    p.str(2, format!("<< /Type /Pages /Kids [{kids}] /Count {n} >>"));
    p.str(4, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    p.str(5, "<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /V /Off /Rect [520 760 540 780] /P 10 0 R /F 4 /AS /Off /AP << /N << /Yes 6 0 R /Off 7 0 R >> >> >>");
    p.str(6, stream("0 g 2 2 16 16 re f", "/Type /XObject /Subtype /Form /BBox [0 0 20 20]"));
    p.str(7, stream("", "/Type /XObject /Subtype /Form /BBox [0 0 20 20]"));
    // A size of each build's own, so two builds within one tick of the file clock still differ.
    p.str(8, format!("({})", "#".repeat(8 + usize::from(build) * 5)));
    for i in 0..n {
        let mut body = format!("0.1 0.1 0.1 rg BT /F1 9 Tf 72 780 Td (Build {build} page {}) Tj ET\n", i + 1);
        for k in 0..SLOTS {
            body.push_str(&format!("BT /F1 10 Tf 72 {:.2} Td (Line {} of the source) Tj ET\n", PAGE.1 - baseline(build, k), line_of(i as u32, k)));
        }
        let annots = if i == 0 { " /Annots [5 0 R]" } else { "" };
        p.str(10 + i * 2, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 4 0 R >> >> /Contents {} 0 R{annots} >>", PAGE.0, PAGE.1, 11 + i * 2));
        p.str(11 + i * 2, stream(&body, ""));
    }
    p.finish()
}

fn synctex(build: u8, dir: &Path) -> String {
    let sp = |pt: f64| (pt * SP_PER_BP).round() as i64;
    let mut s = format!("SyncTeX Version:1\nInput:1:{}/./{TEX}\nOutput:pdf\nMagnification:1000\nUnit:1\nX Offset:0\nY Offset:0\nContent:\n", dir.display());
    for page in 0..pages(build) {
        s.push_str(&format!("{{{}\n", page + 1));
        for k in 0..SLOTS {
            let (l, b) = (line_of(page, k), baseline(build, k));
            s.push_str(&format!("(1,{l}:{},{}:{},{},{}\nx1,{l}:{},{}\n)\n", sp(72.0), sp(b), sp(300.0), sp(10.0), sp(3.0), sp(72.0), sp(b)));
        }
        s.push_str(&format!("}}{}\n", page + 1));
    }
    s + "Postamble:\nCount:1\n"
}

/// TeX's run: the PDF first, then its SyncTeX file.
fn build(dir: &Path, b: u8) -> Result<(), String> {
    let w = |p: PathBuf, bytes: &[u8]| std::fs::write(&p, bytes).map_err(|e| format!("{}: {e}", p.display()));
    w(dir.join(PDF), &pdf(b))?;
    let text = synctex(b, dir);
    let (gz, plain) = (dir.join("paper.synctex.gz"), dir.join("paper.synctex"));
    if b % 2 == 1 {
        use std::io::Write;
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        enc.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        w(gz, &enc.finish().map_err(|e| e.to_string())?)?;
        let _ = std::fs::remove_file(plain);
    } else {
        w(plain, text.as_bytes())?;
        let _ = std::fs::remove_file(gz);
    }
    Ok(())
}

/// The editor the suite chooses is this host: started by the app with the source in
/// `READER_SYNCTEX_FILE`, it writes its arguments beside the source and ends. True when it was.
pub fn record_editor_launch() -> bool {
    let Some(file) = std::env::var_os("READER_SYNCTEX_FILE") else { return false };
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if let Some(dir) = Path::new(&file).parent() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(LOG)) {
            let _ = writeln!(f, "{}", args.join("\u{1f}"));
        }
    }
    true
}

fn launches(dir: &Path) -> Vec<Vec<String>> {
    std::fs::read_to_string(dir.join(LOG)).unwrap_or_default().lines().map(|l| l.split('\u{1f}').map(str::to_string).collect()).collect()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Model {
    /// The build on disk, the one the tab shows, and whether the tab has changes of its own.
    disk: u8,
    shown: u8,
    dirty: bool,
    /// The check box as the tab shows it.
    ticked: bool,
    launches: usize,
}

impl Model {
    /// Pages both builds have: a search reads the build on disk, the click lands on the one shown.
    fn common(&self) -> u32 {
        pages(self.disk).min(pages(self.shown))
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Action {
    /// An editor's forward search for `line` of main.tex.
    Forward { line: u32 },
    /// Cmd/Ctrl+Shift+click on slot `slot`'s line on `page`.
    Inverse { page: u32, slot: u32 },
    /// TeX builds again.
    Rebuild,
    /// The check box on page 1 pressed: a change of the person's own.
    Tick,
    /// Cmd/Ctrl+S.
    Save,
    /// Settings > General > SyncTeX: choose an editor from the scrolled TeX Editor row.
    ChooseEditor,
}

/// What the step expects, from the model before it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Expect {
    action: Action,
    disk: u8,
    shown: u8,
    dirty: bool,
    ticked: bool,
    launches: usize,
}

pub(super) struct SyncTex;
pub(super) struct SyncTexHost;

fn viewport(rt: &Rt) -> Result<[f32; 4], String> {
    rt.presented("viewport").map(|r| r.0).ok_or_else(|| "the pages aren't shown".to_string())
}

fn window_at(rt: &Rt, page: usize, pt: [f64; 2]) -> Result<(f32, f32), String> {
    let vp = viewport(rt)?;
    let t = rt.state.tab().ok_or("no tab")?;
    let p = t.view.layout.to_view(page, reader_core::Point::new(pt[0] as f32, pt[1] as f32));
    Ok((vp[0] + p.x - t.view.scroll[0], vp[1] + p.y - t.view.scroll[1]))
}

fn primary() -> Mods {
    if cfg!(target_os = "macos") { Mods { cmd: true, ..Mods::default() } } else { Mods { cmd: true, ctrl: true, ..Mods::default() } }
}

/// Frames until `done`, the frame clock and real threads both moving; how long it took, or why not.
fn wait(rt: &mut Rt, what: &str, mut done: impl FnMut(&Rt) -> bool) -> Result<(), String> {
    let start = Instant::now();
    while !done(rt) {
        if start.elapsed() > PATIENCE {
            return Err(format!("{what}: not after {PATIENCE:?}"));
        }
        rt.invalidate();
        rt.frame(FRAME);
        std::thread::sleep(Duration::from_millis(5));
    }
    settle(rt);
    Ok(())
}

fn page_count(rt: &Rt) -> u32 {
    rt.state.tab().and_then(|t| t.doc.as_ref()).map_or(0, |d| d.page_count() as u32)
}

fn dirty(rt: &Rt) -> bool {
    rt.state.tab().is_some_and(|t| t.edit.dirty())
}

fn ticked(rt: &Rt) -> bool {
    let Some(t) = rt.state.tab() else { return false };
    field_index(&rt.state, "agree").and_then(|i| t.edit.fields.get(i)).is_some_and(|f| format!("{:?}", f.value).contains("Yes"))
}

fn tick(rt: &mut Rt) -> Result<(), String> {
    rt.state.go_to_page(0, None);
    settle(rt);
    let fi = field_index(&rt.state, "agree").ok_or("the check box isn't a field")?;
    rt.try_click(&format!("form-{fi}-0")).map_err(|e| e.to_string())?;
    settle(rt);
    Ok(())
}

fn near(a: f32, b: f64) -> bool {
    (f64::from(a) - b).abs() < 0.05
}

fn apply(rt: &mut Rt, e: &Expect, dir: &Path, bug: Option<&str>) -> Result<(), String> {
    let planted = bug == Some(BUG);
    let source = dir.join(TEX);
    let pdf_path = dir.join(PDF);
    match e.action {
        Action::Forward { line } => {
            // The line asked for, or the nearest line set before it.
            let (page, k) = ((line - 1) / 10, ((line - 1) % 10).min(SLOTS - 1));
            let mut res = Err(String::new());
            rt.update(|s, tx: &mut Tx| res = reader_desktop::synctex::forward_search(s, tx, &pdf_path, &source, line, None));
            res?;
            settle(rt);
            let (hl_page, rects) = rt.state.tab().and_then(|t| t.synctex.highlight.clone()).map(|(p, r, _)| (p, r)).ok_or_else(|| format!("line {line}: nothing highlighted"))?;
            let want = rect(e.disk, k);
            let [r] = rects.as_slice() else { return Err(format!("line {line}: {} boxes highlighted, not 1", rects.len())) };
            if hl_page != page as usize || !(near(r.x0, want[0]) && near(r.y0, want[1]) && near(r.x1, want[2]) && near(r.y1, want[3])) {
                return Err(format!("line {line}: highlighted {r:?} on page {}, TeX set it at {want:?} on page {}", hl_page + 1, page + 1));
            }
            let vp = viewport(rt)?;
            let (x, y) = window_at(rt, page as usize, [want[0], want[1]])?;
            let (x1, y1) = window_at(rt, page as usize, [want[2], want[3]])?;
            if y < vp[1] || y1 > vp[1] + vp[3] || x1 < vp[0] || x > vp[0] + vp[2] {
                return Err(format!("line {line}: its box ({x}, {y})–({x1}, {y1}) isn't in the view {vp:?}"));
            }
        }
        Action::Inverse { page, slot } => {
            let want = rect(e.disk, slot);
            let pt = [(want[0] + want[2]) / 2.0, (want[1] + want[3]) / 2.0];
            rt.state.go_to_page(page as usize, Some((pt[1] - 100.0).max(0.0) as f32));
            settle(rt);
            let (x, y) = window_at(rt, page as usize, pt)?;
            // A click of its own, not the second of a double-click.
            for _ in 0..60 {
                rt.frame(FRAME);
            }
            let mods = Mods { shift: true, ..primary() };
            rt.physical_with_fallback(PhysicalInput::Modifiers(mods), None);
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(FRAME);
            rt.physical_with_fallback(PhysicalInput::Modifiers(Mods::default()), None);
            wait(rt, "the editor's start", |_| launches(dir).len() > e.launches)?;
            let got = launches(dir).pop().unwrap_or_default();
            let file = std::fs::canonicalize(&source).map_err(|e| e.to_string())?.to_string_lossy().into_owned();
            let want_args = vec![line_of(page, slot).to_string(), "--".to_string(), file];
            if got != want_args {
                return Err(format!("Cmd/Ctrl+Shift+click on line {} (page {}): the editor was started with {got:?}, not {want_args:?}", line_of(page, slot), page + 1));
            }
            if rt.state.synctex.notice.is_some() {
                return Err("the editor started, and an error shows".into());
            }
            if dir.join("pwned").exists() || Path::new("pwned").exists() {
                return Err("the source's name ran as a command".into());
            }
        }
        Action::Rebuild => {
            let next = e.disk.wrapping_add(1);
            let old = rt.state.tab().and_then(|t| t.synctex.highlight.clone());
            build(dir, next)?;
            if e.dirty {
                // Nothing replaced: the person is asked, and what they did is still there.
                let id = rt.state.tab().map(|t| t.id);
                wait(rt, "the question about the file changing on disk", |rt| rt.state.recovery.changed.is_some())?;
                if rt.state.recovery.changed != id || page_count(rt) != pages(e.shown) || !dirty(rt) || ticked(rt) != e.ticked {
                    return Err(format!("with changes of the person's own, a new build replaced them or wasn't asked about (pages {}, changed {:?})", page_count(rt), rt.state.recovery.changed));
                }
                rt.try_click("changed-discard").map_err(|e| e.to_string())?;
                settle(rt);
            }
            wait(rt, "the new build in the tab", |rt| page_count(rt) == pages(next) && !dirty(rt))?;
            if planted && let Some(tab) = rt.state.tabs.get_mut(rt.state.active) {
                // The fault: the old build's highlight kept.
                tab.synctex.highlight = old;
            }
            if let Some((p, r, _)) = rt.state.tab().and_then(|t| t.synctex.highlight.as_ref()) {
                return Err(format!("the old build's highlight ({r:?} on page {}) is still on the new build", p + 1));
            }
            if rt.state.recovery.changed.is_some() {
                return Err("a clean document's new build was asked about".into());
            }
        }
        Action::Tick => {
            tick(rt)?;
            if !dirty(rt) || ticked(rt) == e.ticked {
                return Err(format!("the check box pressed: changes {}, ticked {}", dirty(rt), ticked(rt)));
            }
        }
        Action::Save => {
            let n = page_count(rt);
            rt.key(KeyEvent { key: Key::Text("s".into()), mods: primary() });
            settle(rt);
            wait(rt, "the save", |rt| !dirty(rt))?;
            // Long enough for the watcher to have looked at the file twice.
            let until = Instant::now() + Duration::from_millis(800);
            while Instant::now() < until {
                rt.invalidate();
                rt.frame(FRAME);
                std::thread::sleep(Duration::from_millis(10));
            }
            settle(rt);
            let can_undo = rt.state.tab().and_then(|t| t.edit.editor.as_ref()).is_some_and(|ed| ed.doc.can_undo());
            if !can_undo || page_count(rt) != n || ticked(rt) != e.ticked || rt.state.recovery.changed.is_some() {
                return Err(format!("after Save the document was read back from its own write (undo {can_undo}, ticked {}, asked {:?})", ticked(rt), rt.state.recovery.changed));
            }
        }
        Action::ChooseEditor => {
            rt.update(|s, tx| reader_desktop::settings::open_at(s, "general", tx));
            settle(rt);
            rt.update(|_, tx| tx.scroll_into_view("synctex-editor-choice"));
            settle(rt);
            if rt.presented("synctex-editor-choice").is_none() {
                return Err("synctex-editor-choice is not presented after scrolling".into());
            }
            rt.try_click("synctex-editor-choice").map_err(|e| e.to_string())?;
            settle(rt);
            let button = rt
                .presented("synctex-editor-choice")
                .map(|r| r.0)
                .ok_or_else(|| "synctex-editor-choice is not presented with the editor menu open".to_string())?;
            if bug == Some(BUG_CHOOSE_OFFSCREEN) {
                if let Some(m) = rt.state.own_menu.as_mut() {
                    m.at = reader_desktop::own_menu::At::Point(button[0], super::WINDOW.1 + 160.0);
                }
                rt.invalidate();
                settle(rt);
            }
            if rt.state.own_menu.is_none() {
                return Err("clicking synctex-editor-choice opened no menu".into());
            }
            for key in ["own-menu-vscode", "own-menu-cursor", "own-menu-zed", "own-menu-sublime", "own-menu-emacs", "own-menu-vimtex", "own-menu-custom"] {
                let [x, y, w, h] = rt
                    .presented(key)
                    .map(|r| r.0)
                    .ok_or_else(|| format!("{key} is not presented with the editor menu open"))?;
                if x < 0.0 || y < 0.0 || x + w > super::WINDOW.0 || y + h > super::WINDOW.1 {
                    return Err(format!("{key} rect [{x}, {y}, {w}, {h}] is outside window {}x{}", super::WINDOW.0, super::WINDOW.1));
                }
                if y < button[1] + button[3] && button[1] < y + h {
                    return Err(format!("{key} rect [{x}, {y}, {w}, {h}] overlaps synctex-editor-choice {button:?} vertically"));
                }
            }
            rt.try_click("own-menu-zed").map_err(|e| e.to_string())?;
            settle(rt);
            if reader_desktop::config::string("synctex.editor").as_deref() != Some("zed") {
                return Err(format!("picking Zed set synctex.editor to {:?}, not Some(\"zed\")", reader_desktop::config::string("synctex.editor")));
            }
            if rt.state.own_menu.is_some() {
                return Err("the editor menu stayed open after picking Zed".into());
            }
            rt.update(|_, tx| tx.scroll_into_view("synctex-editor-choice"));
            settle(rt);
            rt.try_click("synctex-editor-choice").map_err(|e| e.to_string())?;
            settle(rt);
            rt.try_click("own-menu-custom").map_err(|e| e.to_string())?;
            settle(rt);
            if reader_desktop::config::string("synctex.editor").as_deref() != Some("custom") {
                return Err(format!("picking Other set synctex.editor to {:?}, not Some(\"custom\")", reader_desktop::config::string("synctex.editor")));
            }
            for key in ["synctex-editor-program-input", "synctex-editor-args-input"] {
                if rt.find(key).is_none() {
                    return Err(format!("{key} is not mounted after picking the custom editor"));
                }
            }
            rt.update(reader_desktop::settings::leave);
            settle(rt);
        }
    }
    Ok(())
}

impl Host for SyncTexHost {
    type App = Desktop;
    type Action = Expect;
    type Reply = ();
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        let fail = |e: String| Failure::assert(HOST, e);
        std::fs::write(dir.join(TEX), (1..=50).map(|l| format!("% line {l}\n")).collect::<String>()).map_err(|e| fail(e.to_string()))?;
        build(&dir, 0).map_err(fail)?;
        let app = Desktop::start(dir.clone())?;
        let me = std::env::current_exe().map_err(|e| fail(e.to_string()))?;
        reader_desktop::config::set("synctex.editor", Some("custom"));
        reader_desktop::config::set("synctex.editor-program", Some(me.to_string_lossy().into_owned()));
        reader_desktop::config::set("synctex.editor-args", Some(reader_desktop::config::array(["%line", "%file"])));
        let path = dir.join(PDF);
        app.run(move |rt| {
            rt.state.open_path(path);
            settle(rt);
            wait(rt, "the SyncTeX index", |rt| rt.state.tab().is_some_and(|t| t.doc.is_some() && t.synctex.has_index))?;
            Ok(super::snap(rt))
        })
        .map_err(fail)?;
        Ok(app)
    }

    fn act(&self, app: &mut Desktop, e: Expect, ctx: &HostCtx) -> Result<(), Failure> {
        let bug = ctx.bug.clone();
        let dir = app.dir.clone();
        app.run(move |rt| apply(rt, &e, &dir, bug.as_deref()).map(|()| super::snap(rt))).map(drop).map_err(|e| Failure::assert(HOST, e))
    }
}

impl Test for SyncTex {
    type State = Model;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some("SyncTeX: an editor's forward search, Cmd/Ctrl+Shift+click opening the editor at the line, TeX building again through the one file watcher, changes of the person's own kept and Save not reloaded".into()),
            max_steps: Some(10),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, SyncTexHost)
    }

    fn state(&self) -> Model {
        Model::default()
    }

    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<Action>> {
        let m: &Model = w.state;
        let mut c = vec![Choice::exact(Action::Rebuild).weight(3), Choice::exact(Action::Tick).weight(2), Choice::exact(Action::ChooseEditor).weight(2)];
        if m.dirty {
            c.push(Choice::exact(Action::Save).weight(2));
        }
        for page in 0..m.common() {
            for k in 0..SLOTS {
                c.push(Choice::exact(Action::Forward { line: line_of(page, k) }));
                c.push(Choice::exact(Action::Inverse { page, slot: k }));
            }
            // A line with no box: the one set nearest before it.
            c.push(Choice::exact(Action::Forward { line: line_of(page, 0) + 7 }));
        }
        c
    }

    fn act(&self, w: &mut World<'_, Model>, a: Action) -> Result<(), Failure> {
        let m = &mut *w.state;
        let e = Expect { action: a, disk: m.disk, shown: m.shown, dirty: m.dirty, ticked: m.ticked, launches: m.launches };
        match a {
            Action::Rebuild => {
                m.disk = m.disk.wrapping_add(1);
                m.shown = m.disk;
                m.dirty = false;
                m.ticked = false;
            }
            Action::Tick => {
                m.dirty = true;
                m.ticked = !m.ticked;
            }
            Action::Save => m.dirty = false,
            Action::Inverse { .. } => m.launches += 1,
            Action::Forward { .. } | Action::ChooseEditor => {}
        }
        w.send(HOST, e);
        Ok(())
    }
}