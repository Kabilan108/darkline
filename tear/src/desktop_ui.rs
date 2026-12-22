//! The desktop app, driven as a window is: the real reader_desktop App through Rune's headless
//! Runtime. Every trial builds four self-contained PDFs (a book with outlines, links and a named
//! destination, a scripted form, a layered drawing and a presentation deck with a 3D annotation),
//! opens them in tabs and takes seeded, shrinkable sequences of the things a person does: tabs,
//! zoom, scroll, page moves and Back/Forward, the sidebar's panels and the notes, the layers, the
//! forms (typing, validation, calculation, undo and redo, a script's alert), keys, and closing a
//! tab with unsaved changes.
//!
//! The App is not Send: a Runtime is not. Each trial's Runtime lives on a thread of its own, and
//! the host talks to it over a channel, so the tests see a live window and the app sees its own
//! thread. Everything checked here is read from the app after each step: no bridge, no mock.
//!
//! Start tabs (`+` and ⌘T, a group chip's `+`): one at most, the start screen in it, a file opened
//! from it (a recent file's card, Open…, a drop) taking its place and group, never in the session.
//! Idle time on the frame clock: with Auto-save at its default (off) no file is written unasked.
//! Save as's and New tab's chords on every platform, in the app and the browser: none the system,
//! AltGr or another command keeps, and in the browser off macOS none Edge's Web Capture takes.
//! Large icons, from the toolbar's right-click menu: the bar 56 tall and its buttons 44 (40 and 28
//! without), every button inside the bar, and the setting kept only while it's on. The toolbar's
//! Undo and Redo pressed while a field is typed in (the press keeps the focus there): the field
//! left as a click away leaves it, what's typed kept first, or refused and nothing undone.
//!
//! --plant-bug moves a layer's state without telling the view (state, links and render work are
//! left as they were); the checks that pass clean runs must fail. The other planted bugs, by
//! --bug-name: `desktop-ui-start-tab-kept` (a file picked on a Start tab opens beside it),
//! `desktop-ui-autosave-unasked` (Auto-save on by default), `desktop-ui-save-as-web-capture`
//! (the browser's Save as first on Ctrl+Shift+S), `desktop-ui-large-icons-unsaved` (Large icons
//! switched without the setting kept) and `desktop-ui-history-drops-field-typing` (the toolbar's
//! Undo or Redo drops what's typed in a field).

use crate::common;
use reader_core::layers::FlatLayerKind;
use reader_core::Document;
use reader_desktop::app::App;
use reader_desktop::edit::{self, Closing, Panel};
use reader_desktop::rune::{Env, Key, KeyEvent, Mods, Runtime, Tx, rune_json};
use reader_desktop::tab::Fit;
use reader_desktop::{js, layers as layers_ui, nav};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World};

/// Planted in this host, not in the app: a layer moves without the view being told.
const BUG: &str = "desktop-ui-layer-invalidation";
const BUG_START_KEPT: &str = "desktop-ui-start-tab-kept";
const BUG_AUTOSAVE: &str = "desktop-ui-autosave-unasked";
const BUG_WEB_CAPTURE: &str = "desktop-ui-save-as-web-capture";
const BUG_LARGE_UNSAVED: &str = "desktop-ui-large-icons-unsaved";
const BUG_HISTORY_TYPING: &str = "desktop-ui-history-drops-field-typing";
const HOST: &str = "desktop-ui";
/// Steps after the first two opens. Small on purpose: 1000 runs stay inside a few minutes.
const MAX_STEPS: usize = 20;
/// The window the app opens at (src/lib.rs's WINDOW).
const WINDOW: (f32, f32) = (1180.0, 860.0);
const FRAME: f64 = 1.0 / 60.0;

const MULTI: u8 = 0;
const FORMS: u8 = 1;
const LAYERS: u8 = 2;
const DECK: u8 = 3;
const NAMES: [&str; 4] = ["multi.pdf", "forms_js.pdf", "layers.pdf", "deck.pdf"];
const PAGES: [usize; 4] = [5, 2, 1, 3];
/// The shortest page of each fixture, in points: page moves can only bring a page to the top
/// when every page is taller than the view.
const SHORTEST: [f32; 4] = [300.0, 700.0, 500.0, 800.0];
/// The page each of multi.pdf's outline entries goes to (Intro, Middle, Aside, End); the other
/// fixtures have no outline.
const OUTLINE_PAGES: [usize; 4] = [0, 2, 2, 4];

/// The outline entry the sidebar highlights for `page`: the latest one at or before it.
fn section(page: usize) -> Option<usize> {
    OUTLINE_PAGES.iter().rposition(|p| *p <= page)
}

fn name(f: u8) -> &'static str { NAMES[f as usize] }
fn pages(f: u8) -> usize { PAGES[f as usize] }

// ---- The fixtures ------------------------------------------------------------------------------

/// A PDF assembled from raw object bodies, with its cross-reference table.
struct Pdf {
    objs: Vec<Vec<u8>>,
}

impl Pdf {
    fn new() -> Pdf {
        Pdf { objs: Vec::new() }
    }
    /// Put a body at object number at (1-based), filling any gaps with null.
    fn set(&mut self, at: usize, body: impl Into<Vec<u8>>) {
        while self.objs.len() < at {
            self.objs.push(b"null".to_vec());
        }
        self.objs[at - 1] = body.into();
    }
    fn str(&mut self, at: usize, body: impl Into<String>) {
        self.set(at, body.into().into_bytes());
    }
    fn finish(self) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offs = Vec::with_capacity(self.objs.len());
        for (i, body) in self.objs.iter().enumerate() {
            offs.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
        }
        let x = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f\r\n", self.objs.len() + 1).as_bytes());
        for o in offs {
            out.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", self.objs.len() + 1).as_bytes());
        out
    }
}

fn stream(body: &str, extra: &str) -> String {
    format!("<< {extra} /Length {} >>\nstream\n{body}\nendstream", body.len())
}

fn page(w: f64, h: f64, font: usize, contents: usize, annots: &[usize]) -> String {
    let a = if annots.is_empty() { String::new() } else { format!(" /Annots [{}]", annots.iter().map(|r| format!("{r} 0 R")).collect::<Vec<_>>().join(" ")) };
    format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /Font << /F1 {font} 0 R >> >> /Contents {contents} 0 R{a} >>")
}

fn page_text(words: &str) -> String {
    format!("0.95 0.96 0.98 rg 0 0 600 800 re f\n0.2 0.3 0.5 rg\nBT /F1 28 Tf 40 700 Td ({words}) Tj ET\n0.8 0.2 0.2 rg 40 80 120 30 re f\n")
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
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

/// Five pages of different sizes, real outlines, an internal GoTo, a named action and a GoToR
/// link to this same file.
fn multi_pdf() -> Vec<u8> {
    let mut p = Pdf::new();
    p.str(1, "<< /Type /Catalog /Pages 2 0 R /Outlines 14 0 R /Names << /Dests 18 0 R >> /PageMode /UseOutlines >>");
    p.str(2, "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R 7 0 R] /Count 5 >>");
    let sizes = [(400.0, 500.0), (500.0, 400.0), (350.0, 550.0), (300.0, 300.0), (600.0, 800.0)];
    for (i, (w, h)) in sizes.iter().enumerate() {
        let annots: &[usize] = if i == 0 { &[19, 20, 21] } else { &[] };
        p.str(3 + i, page(*w, *h, 13, 8 + i, annots));
    }
    for i in 0..5 {
        p.str(8 + i, stream(&page_text(&format!("Cover page {}", i + 1)), ""));
    }
    p.str(13, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    // Middle and Aside share page 3: a click on Middle must stay picked while the view is on
    // that page, though Aside is the later entry there (OUTLINE_PAGES).
    p.str(14, "<< /Type /Outlines /First 15 0 R /Last 17 0 R /Count 4 >>");
    p.str(15, "<< /Title (Intro) /Parent 14 0 R /Dest [3 0 R /Fit] /Next 16 0 R >>");
    p.str(16, "<< /Title (Middle) /Parent 14 0 R /Dest [5 0 R /Fit] /Prev 15 0 R /Next 22 0 R >>");
    p.str(22, "<< /Title (Aside) /Parent 14 0 R /Dest [5 0 R /Fit] /Prev 16 0 R /Next 17 0 R >>");
    p.str(17, "<< /Title (End) /Parent 14 0 R /Dest [7 0 R /Fit] /Prev 22 0 R >>");
    p.str(18, "<< /Names [(intro) [3 0 R /Fit] (mid) [5 0 R /XYZ 0 400 0]] >>");
    // The first page's links: another page in this file, a named action, and the same file by
    // name (a GoToR: the app opens or goes to it, never silently).
    p.str(19, "<< /Type /Annot /Subtype /Link /Rect [60 380 320 430] /Border [0 0 0] /Dest [6 0 R /Fit] >>");
    p.str(20, "<< /Type /Annot /Subtype /Link /Rect [60 320 320 370] /Border [0 0 0] /A << /S /Named /N /NextPage >> >>");
    p.str(21, "<< /Type /Annot /Subtype /Link /Rect [60 260 320 310] /Border [0 0 0] /A << /S /GoToR /F (multi.pdf) /D [7 0 R /Fit] >> >>");
    p.finish()
}

/// A scripted form: qty is validated to 0..100 and total calculates from it; agree is a check
/// box; Go is a push button whose script opens a dialog.
fn forms_pdf() -> Vec<u8> {
    let mut p = Pdf::new();
    p.str(1, "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [8 0 R 9 0 R 10 0 R 11 0 R 14 0 R] /CO [11 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> /NeedAppearances false >> >>");
    p.str(2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>");
    p.str(3, page(600.0, 700.0, 7, 5, &[8, 9, 10, 11, 14]));
    p.str(4, page(600.0, 700.0, 7, 6, &[]));
    p.str(5, stream(&page_text("Order form"), ""));
    p.str(6, stream("0.1 0.1 0.1 rg BT /Helv 11 Tf 40 600 Td (Quantity) Tj ET", ""));
    p.str(7, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    let validate = action("AFRange_Validate(true, 0, true, 100);");
    p.str(8, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T (qty) /V (2) /Rect [40 560 260 594] /P 3 0 R /F 4 /DA (/Helv 12 Tf 0 g) /AA << /V {validate} >> >>"));
    p.str(9, "<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /V /Off /Rect [40 505 62 527] /P 3 0 R /F 4 /AS /Off /AP << /N << /Yes 12 0 R /Off 13 0 R >> >> >>");
    let alert = action("app.alert(\"Form\", \"Hello from the form\", 2);");
    p.str(10, format!("<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (go) /Rect [40 445 180 478] /P 3 0 R /F 4 /DA (/Helv 12 Tf 0 g) /MK << /CA (Go) >> /AA << /U {alert} >> >>"));
    let calc = action("event.value = Number(this.getField(\"qty\").value) * 2;");
    p.str(11, format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T (total) /V (4) /Rect [40 620 260 654] /P 3 0 R /F 4 /DA (/Helv 12 Tf 0 g) /AA << /C {calc} >> >>"));
    let ask = action("app.response(\"Continue?\", \"Form\", \"yes\", false);");
    p.str(14, format!("<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (ask) /Rect [200 445 340 478] /P 3 0 R /F 4 /DA (/Helv 12 Tf 0 g) /MK << /CA (Ask) >> /AA << /U {ask} >> >>"));
    p.str(12, stream("0 g 2 2 18 18 re f", "/Type /XObject /Subtype /Form /BBox [0 0 22 22]"));
    p.str(13, stream("", "/Type /XObject /Subtype /Form /BBox [0 0 22 22]"));
    p.finish()
}

/// One sheet of five optional-content groups: Alpha on, Beta off, Locked locked, Round and
/// Square a radio pair.
fn layers_pdf() -> Vec<u8> {
    let mut p = Pdf::new();
    p.str(1, "<< /Type /Catalog /Pages 2 0 R /OCProperties 20 0 R >>");
    p.str(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>");
    p.str(3, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 500 500] /Resources << /Font << /F1 12 0 R >> /Properties << /A 10 0 R /B 11 0 R /C 12 0 R /D 13 0 R /E 14 0 R >> >> /Contents 5 0 R /Annots [41 0 R] >>");
    let mut c = String::from("0.98 0.98 0.98 rg 0 0 500 500 re f\n");
    for (tag, color, x) in [("A", "0.85 0.2 0.2", 20), ("B", "0.2 0.7 0.25", 110), ("C", "0.2 0.3 0.85", 200), ("D", "0.9 0.75 0.1", 290), ("E", "0.55 0.2 0.7", 380)] {
        c.push_str(&format!("/OC /{tag} BDC {color} rg {x} 340 80 120 re f EMC\n"));
        c.push_str(&format!("0.1 0.1 0.1 rg BT /F1 16 Tf {x} 300 Td ({tag}) Tj ET\n"));
    }
    p.str(5, stream(&c, ""));
    p.str(12, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    for (i, n) in ["Alpha", "Beta", "Locked", "Round", "Square"].iter().enumerate() {
        p.str(10 + i, format!("<< /Type /OCG /Name ({n}) >>"));
    }
    p.str(20, "<< /OCGs [10 0 R 11 0 R 12 0 R 13 0 R 14 0 R] /D << /BaseState /ON /OFF [11 0 R] /Locked [12 0 R] /RBGroups [[13 0 R 14 0 R]] /Order [ (Layers) [10 0 R [11 0 R] 12 0 R] (Group) [13 0 R 14 0 R] ] /ListMode /AllPages >> >>");
    // A real link over the whole sheet: the host moves the pointer onto it to have the page's
    // links read, so a layer change can be checked to throw them away.
    p.str(41, "<< /Type /Annot /Subtype /Link /Rect [0 0 500 500] /Border [0 0 0] /A << /S /GoTo /D [3 0 R /Fit] >> >>");
    p.finish()
}

/// Three pages with transitions and durations; the second carries a 3D annotation.
fn deck_pdf() -> Vec<u8> {
    let mut p = Pdf::new();
    p.str(1, "<< /Type /Catalog /Pages 2 0 R >>");
    p.str(2, "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>");
    for i in 0..3 {
        let trans = match i {
            0 => " /Trans << /S /Fade /D 0.5 >> /Dur 2",
            1 => " /Trans << /S /Wipe /D 0.3 /Di 90 >> /Dur 3",
            _ => " /Trans << /S /Push /D 0.4 /Di 180 >> /Dur 1",
        };
        let annots = if i == 1 { " /Annots [10 0 R]" } else { "" };
        p.str(3 + i, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Resources << /Font << /F1 9 0 R >> >> /Contents {} 0 R{annots}{trans} >>", 6 + i));
    }
    for i in 0..3 {
        p.str(6 + i, stream(&page_text(&format!("Slide {}", i + 1)), ""));
    }
    p.str(9, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    p.str(10, "<< /Type /Annot /Subtype /3D /Rect [100 300 400 600] /P 4 0 R /F 4 /3DD 11 0 R /3DV 0 >>");
    p.str(11, "<< /Type /3D /Subtype /U3D /Length 0 >>\nstream\n\nendstream");
    p.finish()
}

fn write_fixtures(dir: &Path) -> Result<(), Failure> {
    let all = [(MULTI, multi_pdf()), (FORMS, forms_pdf()), (LAYERS, layers_pdf()), (DECK, deck_pdf())];
    for (f, bytes) in all {
        let p = dir.join(name(f));
        std::fs::write(&p, bytes).map_err(|e| Failure::assert("fixture", format!("{}: {e}", p.display())))?;
    }
    Ok(())
}

// ---- The snapshots the host reads from the app ------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Snap {
    pub tabs: Vec<TabSnap>,
    pub viewport: [f32; 2],
    pub active: usize,
    pub sidebar: bool,
    pub panel: String,
    /// The outline entry the sidebar highlights for the tab in view.
    pub outline_target: Option<usize>,
    pub notes: bool,
    pub closing: Option<String>,
    pub script: Option<String>,
    /// The focused form field of the tab in view (tab id, field, widget).
    pub form_focus: Option<[u64; 3]>,
    /// The focused form field whatever tab it names (a tab switched or closed under it).
    pub form_focus_raw: Option<[u64; 3]>,
    pub form_error: Option<String>,
    pub popup: bool,
    pub ui: Option<Ui>,
    pub burger_menu: Option<BurgerMenuSnap>,
    /// Alt+Tab and a tap of Alt (`Action::AltTab`): a menu was open before it, the ≡ menu after
    /// Alt+Tab away, after coming back with Alt down, and after a tap of Alt alone.
    pub alt_tab: Option<[bool; 4]>,
    /// The start screen is in view (no tab, or a Start tab).
    pub start_view: bool,
    /// The files the session keeps, in order.
    pub session: Vec<String>,
    /// The tab groups, in order: id and folded.
    pub groups: Vec<(u64, bool)>,
    pub vertical: bool,
    /// The window has room for one side panel (`edit::notes::cramped`): opening the sidebar
    /// closes the notes.
    pub cramped: bool,
    /// forms_js.pdf's bytes on disk, hashed: written only when the person saves.
    pub forms_disk: u64,
    /// `Action::Shortcuts`: what's wrong with Save as's and New tab's chords.
    pub shortcuts: Option<Vec<String>>,
    /// The auto-save test's own (autosave.rs).
    pub auto: Option<autosave::AutoSnap>,
    #[serde(default)]
    pub icons: IconsSnap,
}

/// The toolbar's icons: Large icons on, its setting, the bar's height (none: no toolbar shown),
/// and the bar's buttons not as tall as its icons' buttons or reaching outside it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IconsSnap {
    pub large: bool,
    pub setting: Option<bool>,
    pub bar: Option<f32>,
    pub off: Vec<String>,
}

fn icons_snap(rt: &Runtime<App>) -> IconsSnap {
    let large = rt.state.large_icons;
    let bar = rt.presented("toolbar").map(|r| r.0);
    let side = if large { 44.0 } else { 28.0 };
    let mut off = Vec::new();
    if let Some(b) = bar {
        let keys: Vec<String> = rt.elements().iter().filter_map(|e| e.key.clone()).filter(|k| ["sidebar", "zoom-out", "zoom-in", "undo", "redo"].contains(&k.as_str()) || (k.starts_with("tool-") && !k.starts_with("tool-group") && !k.starts_with("tool-wrap")) || k.ends_with("-arrow")).collect();
        for k in keys {
            let Some((r, ..)) = rt.presented(&k) else { continue };
            // Folded into ⋯, off the bar, or another element of that key (the sidebar's panel): not
            // the toolbar's.
            if r[1] > b[1] + b[3] || r[1] + r[3] < b[1] || r[0] + r[2] <= b[0] || r[0] >= b[0] + b[2] || r[3] > 2.0 * b[3] {
                continue;
            }
            if (r[3] - side).abs() > 0.5 || r[1] < b[1] - 0.5 || r[1] + r[3] > b[1] + b[3] + 0.5 {
                off.push(format!("{k} {r:?} in the bar {b:?}"));
            }
        }
    }
    IconsSnap { large, setting: reader_desktop::config::switch("toolbar.large-icons"), bar: bar.map(|b| b[3]), off }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BurgerMenuSnap {
    pub top_keys: Vec<String>,
    pub after_file_keys: Vec<String>,
    pub save_clickable: bool,
    pub save_as_clickable: bool,
    pub edit_error: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TabSnap {
    pub id: u64,
    pub path: String,
    pub start: bool,
    pub group: Option<u64>,
    pub pages: usize,
    pub current: usize,
    pub zoom: f32,
    pub fit: String,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub fields: Vec<FieldSnap>,
    pub layers: Option<LayerSnap>,
    pub links_cached: usize,
    pub outline: usize,
    /// Pages per row, and whether the reader locked the count (Auto otherwise).
    pub per_row: u8,
    pub per_row_locked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FieldSnap {
    pub name: String,
    pub kind: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LayerSnap {
    pub generation: u64,
    pub is_default: bool,
    pub rows: Vec<RowSnap>,
    pub rb: Vec<Vec<String>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RowSnap {
    pub depth: usize,
    pub label: String,
    pub id: Option<String>,
    pub on: bool,
    pub locked: bool,
    pub radio: bool,
    pub default_on: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ui {
    pub find: Vec<String>,
    pub a11y: Vec<String>,
}

fn panel_name(p: Panel) -> String {
    match p {
        Panel::Pages => "pages",
        Panel::Outline => "outline",
        Panel::Changes => "changes",
        Panel::Layers => "layers",
        Panel::Plugins => "plugins",
    }
    .to_string()
}

fn closing_name(c: Closing) -> String {
    match c {
        Closing::Tab(id) => format!("tab:{id}"),
        Closing::Window => "window".to_string(),
        Closing::Quit => "quit".to_string(),
    }
}

fn kind_name(k: &reader_ops::edit::forms::Kind) -> String {
    use reader_ops::edit::forms::Kind;
    match k {
        Kind::Text { .. } => "text",
        Kind::Check => "check",
        Kind::Radio => "radio",
        Kind::Combo { .. } => "combo",
        Kind::List { .. } => "list",
        Kind::PushButton => "button",
        Kind::Signature => "signature",
        Kind::Unknown => "unknown",
    }
    .to_string()
}

fn value_text(v: &reader_ops::edit::forms::Value) -> String {
    use reader_ops::edit::forms::Value;
    match v {
        Value::Text(t) => t.clone(),
        Value::On(Some(s)) => s.clone(),
        Value::On(None) => String::new(),
        Value::Choice(c) => c.join(","),
    }
}

fn layer_snap(doc: &Document) -> Option<LayerSnap> {
    let snap = doc.layer_snapshot()?;
    let groups = &snap.catalog.groups;
    let at: BTreeMap<String, usize> = groups.iter().enumerate().map(|(i, g)| (g.id.to_string(), i)).collect();
    let rows = snap
        .flatten()
        .into_iter()
        .map(|r| match r.kind {
            FlatLayerKind::Label(label) => RowSnap { depth: r.depth, label, ..RowSnap::default() },
            FlatLayerKind::Group(id) => {
                let g = &groups[at[&id.to_string()]];
                RowSnap { depth: r.depth, label: g.name.clone(), id: Some(id.to_string()), on: snap.is_visible(id), locked: g.locked, radio: !g.radio_groups.is_empty(), default_on: g.default_visible }
            }
        })
        .collect();
    let rb = snap.catalog.rb_groups.iter().map(|g| g.iter().map(|id| id.to_string()).collect()).collect();
    Some(LayerSnap { generation: snap.generation, is_default: snap.is_default, rows, rb })
}

fn tab_snap(s: &App, t: &reader_desktop::tab::Tab) -> TabSnap {
    let pages = t.doc.as_ref().map_or(0, |d| d.page_count());
    let current = if t.view.layout.is_empty() { 0 } else { t.view.current_page(s.viewport) };
    let (can_undo, can_redo) = t.edit.editor.as_ref().map_or((false, false), |e| (e.doc.can_undo(), e.doc.can_redo()));
    TabSnap {
        id: t.id,
        path: t.path.to_string_lossy().into_owned(),
        start: t.start,
        group: t.group,
        pages,
        current,
        zoom: t.view.zoom(),
        fit: t.view.fit.as_str().to_string(),
        dirty: t.edit.dirty(),
        can_undo,
        can_redo,
        fields: t.edit.fields.iter().map(|f| FieldSnap { name: f.name.clone(), kind: kind_name(&f.kind), value: value_text(&f.value) }).collect(),
        layers: t.doc.as_ref().and_then(layer_snap),
        links_cached: t.view.nav.links_cached(),
        outline: t.outline.len(),
        per_row: t.view.layout.arrange.per_row,
        per_row_locked: t.view.per_row_locked,
    }
}

fn snap(rt: &Runtime<App>) -> Snap {
    let s = &rt.state;
    Snap {
        tabs: s.tabs.iter().map(|t| tab_snap(s, t)).collect(),
        viewport: s.viewport,
        active: s.active,
        sidebar: s.sidebar,
        panel: panel_name(s.edit.panel),
        outline_target: edit::bookmarks::target(s),
        notes: s.edit.nt.open,
        closing: s.edit.closing.map(closing_name),
        script: js::waiting(s).map(str::to_string),
        form_focus: s.edit.fm.focus.filter(|f| s.tabs.get(s.active).is_some_and(|t| t.id == f.0)).map(|f| [f.0, f.1 as u64, f.2 as u64]),
        form_focus_raw: s.edit.fm.focus.map(|f| [f.0, f.1 as u64, f.2 as u64]),
        form_error: s.tab().and_then(|t| t.js.error.as_ref()).map(|e| format!("{}: {}", e.field, e.words)),
        popup: s.popup.is_some() || s.own_menu.is_some() || s.custom.menu.is_some() || s.layout_open,
        ui: None,
        burger_menu: None,
        alt_tab: None,
        start_view: rt.find("empty").is_some(),
        session: s.session().tabs.iter().map(|t| t.path.to_string_lossy().into_owned()).collect(),
        groups: s.tab_groups.iter().map(|g| (g.id, g.collapsed)).collect(),
        vertical: s.tab_layout.vertical,
        cramped: edit::notes::cramped(s),
        forms_disk: TRIAL.with(|d| disk_hash(&d.borrow().join(name(FORMS)))),
        shortcuts: None,
        auto: None,
        icons: icons_snap(rt),
    }
}

thread_local! {
    /// The trial's folder, on the app's thread (`owner`): its fixtures.
    static TRIAL: std::cell::RefCell<PathBuf> = const { std::cell::RefCell::new(PathBuf::new()) };
}

fn disk_hash(path: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::fs::read(path).unwrap_or_default().hash(&mut h);
    h.finish()
}

/// What's wrong with Save as's and New tab's default chords, on every platform, in the app and
/// in the browser (`commands::save_as_keys`): one the system or AltGr keeps, one another command
/// hears at the same time, and in a browser off macOS a first chord Edge's Web Capture takes
/// (Ctrl+Shift+S). Open stays ⌘O, the Open dialog's, apart from New tab.
fn shortcut_problems(bug: Option<&str>) -> Vec<String> {
    use reader_desktop::commands::{self, save_as_keys};
    use reader_desktop::keymap;
    use reader_desktop::rune::{Chord, KeyPlatform};
    let mut out = Vec::new();
    let (Some(save_as), Some(new_tab), Some(open)) = (commands::by_id("save-as"), commands::by_id("new-tab"), commands::by_id("open")) else {
        return vec!["save-as, new-tab or open is missing".into()];
    };
    let capture: Chord = "ctrl+shift+s".parse().expect("a chord");
    for web in [false, true] {
        for p in [KeyPlatform::Mac, KeyPlatform::Windows, KeyPlatform::Linux] {
            let keys = if web && bug == Some(BUG_WEB_CAPTURE) { save_as_keys(false) } else { save_as_keys(web) };
            let chords = keymap::parse(keys.on(p)).unwrap_or_default();
            let at = format!("{p:?}{}", if web { " (browser)" } else { "" });
            let Some(first) = chords.first() else {
                out.push(format!("{at}: Save as has no chord"));
                continue;
            };
            if p == KeyPlatform::Mac && first.to_string() != "mod+shift+s" {
                out.push(format!("{at}: Save as is {first}, not ⇧⌘S"));
            }
            if web && p != KeyPlatform::Mac && first.same_keys(&capture, p) {
                out.push(format!("{at}: Save as shows {first} first, which Edge's Web Capture takes"));
            }
            let new_chords = keymap::defaults(new_tab, p);
            if new_chords.first().map(|c| c.to_string()).as_deref() != Some("mod+t") {
                out.push(format!("{at}: New tab is {new_chords:?}, not mod+t"));
            }
            if keymap::defaults(open, p).first().map(|c| c.to_string()).as_deref() != Some("mod+o") {
                out.push(format!("{at}: Open isn't mod+o"));
            }
            for (cmd, list) in [(save_as, &chords), (new_tab, &new_chords)] {
                for ch in list {
                    if let Some(who) = keymap::reserved(ch, p) {
                        out.push(format!("{at}: {} {ch} is the system's ({who})", cmd.id()));
                    }
                    if let Some(why) = keymap::types_instead(ch, p) {
                        out.push(format!("{at}: {} {ch} types ({why})", cmd.id()));
                    }
                    for other in commands::all().iter().filter(|c| c.is_command() && c.id() != cmd.id()) {
                        if keymap::defaults(other, p).iter().any(|k| k.same_keys(ch, p)) && keymap::clash(other, cmd, ch, p) {
                            out.push(format!("{at}: {} {ch} is also {}'s", cmd.id(), other.id()));
                        }
                    }
                }
            }
        }
    }
    out
}

const UI_KEYS: [&str; 15] = ["tabs", "toolbar", "document", "thumbs", "outline", "layers", "notes", "notes-head", "l0", "l1", "l2", "l3", "l4", "app-menu", "layers-reset"];

fn collect_keys(v: &rune_json::Value, out: &mut Vec<String>) {
    use rune_json::Value;
    match v {
        Value::Object(map) => {
            if let Some(Value::String(k)) = v.get("key") {
                out.push(k.clone());
            }
            for (_, x) in map {
                collect_keys(x, out);
            }
        }
        Value::Array(a) => {
            for x in a {
                collect_keys(x, out);
            }
        }
        _ => {}
    }
}

fn ui(rt: &Runtime<App>) -> Ui {
    let find = UI_KEYS.iter().filter(|k| rt.find(k).is_some()).map(|k| k.to_string()).collect();
    let mut a11y = Vec::new();
    collect_keys(&rt.accessibility_json(), &mut a11y);
    a11y.sort();
    a11y.dedup();
    Ui { find, a11y }
}

// ---- The app on its own thread -----------------------------------------------------------------

type Rt = Runtime<App>;
type Job = Box<dyn FnOnce(&mut Rt) -> Result<Snap, String> + Send>;

enum Cmd {
    Run(Job, Sender<Result<Snap, String>>),
    Close(Sender<()>),
}

/// A live app: its Runtime on a thread of its own (a Runtime is not Send), reached by channel.
pub struct Desktop {
    tx: Sender<Cmd>,
    join: Option<std::thread::JoinHandle<()>>,
    dir: PathBuf,
}

impl Desktop {
    fn start(dir: PathBuf) -> Result<Desktop, Failure> {
        let (tx, rx) = channel();
        let (ready, built) = channel();
        let owner_dir = dir.clone();
        let join = std::thread::Builder::new()
            .name("desktop-ui".into())
            .spawn(move || owner(owner_dir, rx, ready))
            .map_err(|e| Failure::assert("desktop-ui/thread", e.to_string()))?;
        built.recv().map_err(|_| Failure::assert("desktop-ui/open", "the app's thread stopped while starting"))??;
        Ok(Desktop { tx, join: Some(join), dir })
    }

    fn run<F>(&self, f: F) -> Result<Snap, String>
    where
        F: FnOnce(&mut Rt) -> Result<Snap, String> + Send + 'static,
    {
        let (out, reply) = channel();
        self.tx.send(Cmd::Run(Box::new(f), out)).map_err(|_| "the app's thread is gone".to_string())?;
        reply.recv().map_err(|_| "the app's thread stopped".to_string())?
    }

    fn close(&mut self) {
        if let Some(join) = self.join.take() {
            let (out, ack) = channel();
            let _ = self.tx.send(Cmd::Close(out));
            let _ = ack.recv();
            let _ = join.join();
        }
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.close();
    }
}

fn panic_text(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "a panic in the app".to_string()
    }
}

/// Text recognition's model files, empty, as crates/ocr/scripts/fetch-models.sh names them: the
/// app finds them in place and fetches nothing (a trial never touches the network), and none
/// loads, so on Linux there's no recogniser (macOS has Vision).
fn placeholder_models(dir: &Path) -> PathBuf {
    let models = dir.join("ocr-models");
    for line in include_str!("../../crates/ocr/scripts/fetch-models.sh").lines() {
        let mut w = line.strip_prefix("fetch PP-OCRv6_small_").unwrap_or_default().split_whitespace();
        if let (Some(kind), Some(file)) = (w.next(), w.next()) {
            let folder = models.join(format!("PP-OCRv6_small_{kind}"));
            let _ = std::fs::create_dir_all(&folder);
            let _ = std::fs::write(folder.join(file), b"");
        }
    }
    models
}

fn owner(dir: PathBuf, rx: Receiver<Cmd>, ready: Sender<Result<(), Failure>>) {
    TRIAL.with(|d| *d.borrow_mut() = dir.clone());
    // Rune's folders (config, data, cache, state, logs) under this trial's own root, and pages on
    // the CPU. Both are read by the app while it starts, on this thread.
    // SAFETY: tear runs one trial at a time in this process, and this thread is it.
    unsafe {
        std::env::set_var("RUNE_DIRS_ROOT", dir.join("dirs"));
        std::env::set_var("READER_GPU", "0");
        std::env::set_var("READER_OCR_MODELS", placeholder_models(&dir));
    }
    reader_desktop::init_headless_process();
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let app = reader_desktop::build_headless_app(WINDOW);
        let mut rt = app.headless_runtime(WINDOW, Env::new(false, 1.0));
        rt.frame(FRAME);
        rt
    }));
    // Settings are the process's, read once: every trial starts from the defaults it checks
    // (another suite may have switched these in this process).
    for key in [reader_desktop::edit::autosave::SETTING, "recent-files", "reopen-documents", "toolbar.large-icons"] {
        reader_desktop::config::set(key, None::<bool>);
    }
    for key in ["synctex.editor", "synctex.editor-program", "synctex.editor-args"] {
        reader_desktop::config::set(key, None::<bool>);
    }
    let mut rt = match built {
        Ok(rt) => rt,
        Err(payload) => {
            let _ = ready.send(Err(Failure::assert("desktop-ui/start", panic_text(payload))));
            return;
        }
    };
    // Read with the settings at start: another trial's Large icons may have been on.
    rt.state.large_icons = false;
    rt.invalidate();
    rt.frame(FRAME);
    if ready.send(Ok(())).is_err() {
        return;
    }
    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::Run(job, out) => {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut rt))).unwrap_or_else(|p| Err(panic_text(p)));
                let _ = out.send(result);
            }
            Cmd::Close(out) => {
                drop(rt);
                let _ = out.send(());
                return;
            }
        }
    }
}

// ---- Actions ----------------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    Open { fixture: u8 },
    Activate { index: u8 },
    ClickTab { index: u8 },
    Close { index: u8 },
    Closing { dont_save: bool },
    Zoom { up: bool },
    Fit { page: bool },
    Wheel { dy: f32 },
    Scroll { dy: f32 },
    GoTo { page: u8 },
    /// Next, previous, first, last: the document's keys.
    Page { which: u8 },
    /// The page layout's count: Auto (`None`) or a locked 1, 2, 4, 8 or 16.
    PagesPerRow { count: Option<u8> },
    /// A jump through nav (a link or an outline entry): where the view was is kept for Back.
    Jump { page: u8 },
    /// A click on one of multi.pdf's first page real links: 0 the internal /GoTo to page 4,
    /// 1 the /Named /NextPage, 2 the /GoToR to this same file.
    ClickLink { kind: u8 },
    Back,
    Forward,
    Sidebar,
    Panel { panel: u8 },
    /// A click on multi.pdf's outline entry `row` in the sidebar.
    Outline { row: u8 },
    Notes,
    Layer { row: u8 },
    LayersReset,
    Field { name: String },
    Type { text: String },
    Commit,
    Check,
    Undo,
    Redo,
    Trigger,
    Ask,
    ScriptOk,
    ScriptCancel,
    Ui,
    BurgerMenu,
    /// Alt+Tab away and back the way Windows reports it, then a tap of Alt alone (#561).
    AltTab,
    Escape,
    /// The tab strip's `+` (or ⌘T, `key`): a Start tab.
    NewTab { key: bool },
    /// On a Start tab: a fixture opened as Open… and a drop open it, or (`card`) the first recent
    /// file's card pressed.
    StartOpen { fixture: u8, card: bool },
    /// The tab in view put in a group (a new one, if it has none), the group folded, then its
    /// chip's `+` pressed: a Start tab in it, the group unfolded.
    GroupNewTab,
    /// Tabs across the top or down the side (⌘⇧V).
    Vertical,
    /// Five seconds of the frame clock with no input.
    Idle,
    /// Save as's and New tab's chords checked (`shortcut_problems`).
    Shortcuts,
    /// The toolbar's right-click menu: Large icons.
    LargeIcons,
    /// The toolbar's Undo (or Redo) button.
    HistoryButton { redo: bool },
}

fn settle(rt: &mut Rt) {
    // App methods called straight on the state (a tab opened, a panel shown, a fit) don't go
    // through a Rune handler, so the runtime hasn't seen the change: tell it before the frame.
    rt.invalidate();
    for _ in 0..3 {
        rt.frame(FRAME);
    }
}

fn key(rt: &mut Rt, k: Key, mods: Mods) {
    rt.key(KeyEvent { key: k, mods });
    rt.frame(FRAME);
}

/// The platform's primary shortcut modifier (⌘ on macOS, Ctrl elsewhere): the same chords
/// apps/desktop/src/commands.rs offers, so these keys are the app's on every platform.
fn primary_mod() -> Mods {
    #[cfg(target_os = "macos")]
    {
        Mods { cmd: true, ..Mods::default() }
    }
    #[cfg(not(target_os = "macos"))]
    {
        Mods { ctrl: true, ..Mods::default() }
    }
}

fn mod_key(rt: &mut Rt, ch: char) {
    key(rt, Key::Text(ch.to_string()), primary_mod());
}

/// Press `k`, first letting a folded tab rail peek open when it's there and not `k` (the rail
/// draws its `+` and groups' `+` only open).
fn press(rt: &mut Rt, k: &str) -> Result<(), String> {
    if rt.find(k).is_none() && rt.state.tab_layout.vertical {
        rt.state.rail.peek = true;
        settle(rt);
    }
    rt.try_click(k).map_err(|e| e.to_string())?;
    settle(rt);
    rt.state.rail.peek = false;
    settle(rt);
    Ok(())
}

fn field_index(app: &App, name: &str) -> Option<usize> {
    app.tab()?.edit.fields.iter().position(|f| f.name == name)
}

/// The view point at the middle of multi.pdf's first page link of `kind` (0 /GoTo, 1 /Named,
/// 2 /GoToR), with the page laid out and scrolled to the top as the click leaves it.
fn link_point(rt: &Rt, kind: u8) -> Result<(f32, f32), String> {
    let tab = rt.state.tab().ok_or("no tab")?;
    let doc = tab.doc.clone().ok_or("no document")?;
    let wanted = |t: &reader_core::LinkTarget| match kind {
        0 => matches!(t, reader_core::LinkTarget::Page { .. }),
        1 => matches!(t, reader_core::LinkTarget::Named(_)),
        _ => matches!(t, reader_core::LinkTarget::GoToR { .. }),
    };
    let r = doc.links(0).into_iter().find(|l| wanted(&l.target)).ok_or("the first page has no such link")?.rect;
    let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
    let l = &tab.view.layout;
    if l.is_empty() {
        return Err("the first page is not laid out".into());
    }
    let p = l.to_view(0, reader_core::Point::new(cx, cy));
    Ok((p.x - tab.view.scroll[0], p.y - tab.view.scroll[1]))
}

/// Move the pointer over the sheet's link, so the page's links are read and cached: a layer
/// change must throw them away.
fn prime_links(rt: &mut Rt) -> Result<usize, String> {
    let (x, y) = rt.find("page-0").ok_or("the sheet's page is not presented")?;
    // A wheel's short hover hold is for a view still coasting; this one is at rest.
    if let Some(t) = rt.state.tab_mut() {
        t.view.wheel_at = None;
    }
    rt.pointer_move(x, y);
    rt.frame(FRAME);
    Ok(rt.state.tab().map_or(0, |t| t.view.nav.links_cached()))
}

fn apply(rt: &mut Rt, action: &Action, bug: Option<&str>, dir: &Path) -> Result<Snap, String> {
    match action {
        Action::Open { fixture } => {
            // A second launch sends its caller's directory and file, including for a tab
            // that's already open. The same model checks both opening and reactivation.
            #[cfg(any(windows, target_os = "linux"))]
            {
                let launch = reader_desktop::rune::LaunchArgs::new(vec!["--".into(), name(*fixture).into()], Some(dir.to_owned()));
                reader_desktop::boot::open_args(&mut rt.state, launch);
            }
            #[cfg(not(any(windows, target_os = "linux")))]
            rt.state.open_path(dir.join(name(*fixture)));
            settle(rt);
        }
        Action::Activate { index } => {
            rt.state.activate(*index as usize);
            settle(rt);
        }
        Action::ClickTab { index } => {
            let id = rt.state.tabs.get(*index as usize).ok_or("no such tab")?.id;
            rt.try_click(&format!("t-{id}")).map_err(|e| e.to_string())?;
            settle(rt);
        }
        Action::Close { index } => {
            rt.state.close_tab(*index as usize);
            settle(rt);
        }
        Action::Closing { dont_save } => {
            let key = if *dont_save { "dont-save" } else { "cancel" };
            rt.try_click(key).map_err(|e| e.to_string())?;
            settle(rt);
        }
        Action::Zoom { up } => {
            mod_key(rt, if *up { '+' } else { '-' });
            settle(rt);
        }
        Action::Fit { page } => {
            rt.state.fit(if *page { Fit::Page } else { Fit::Width });
            settle(rt);
        }
        Action::PagesPerRow { count } => {
            match count {
                Some(n) => reader_desktop::arrange::set(&mut rt.state, *n),
                None => reader_desktop::arrange::set_auto(&mut rt.state),
            }
            settle(rt);
        }
        Action::Wheel { dy } => {
            rt.wheel(600.0, 430.0, *dy);
            rt.wheel_ended();
            settle(rt);
        }
        Action::Scroll { dy } => {
            rt.state.scroll_by(0.0, *dy);
            settle(rt);
        }
        Action::GoTo { page } => {
            rt.state.go_to_page(*page as usize, None);
            settle(rt);
        }
        Action::Page { which } => {
            // The document's page keys differ by platform (commands.rs): alt+up and alt+down
            // with Home and End on macOS, Ctrl+Page Up and Down with Ctrl+Home and End elsewhere.
            #[cfg(target_os = "macos")]
            match *which {
                0 => key(rt, Key::Down, Mods { alt: true, ..Mods::default() }),
                1 => key(rt, Key::Up, Mods { alt: true, ..Mods::default() }),
                2 => key(rt, Key::Up, primary_mod()),
                _ => key(rt, Key::Down, primary_mod()),
            }
            #[cfg(not(target_os = "macos"))]
            match *which {
                0 => key(rt, Key::PageDown, primary_mod()),
                1 => key(rt, Key::PageUp, primary_mod()),
                2 => key(rt, Key::Home, primary_mod()),
                _ => key(rt, Key::End, primary_mod()),
            }
            settle(rt);
        }
        Action::Jump { page } => {
            let page = *page as usize;
            nav::jump(&mut rt.state, |s| s.go_to_page(page, None));
            settle(rt);
        }
        Action::ClickLink { kind } => {
            rt.state.fit(Fit::Width);
            rt.state.go_to_page(0, None);
            settle(rt);
            let (x, y) = link_point(rt, *kind)?;
            let followed = nav::follow(&mut rt.state, &mut Tx::default(), x, y);
            if *kind == 0 && !followed {
                return Err("the /GoTo link was not followed".into());
            }
            settle(rt);
        }
        Action::Back => {
            nav::back(&mut rt.state);
            settle(rt);
        }
        Action::Forward => {
            nav::forward(&mut rt.state);
            settle(rt);
        }
        Action::Sidebar => {
            // Its key: the same toggle the toolbar's button and View menu use (cmd+alt+1 on
            // macOS, F4 on Windows, F9 elsewhere).
            #[cfg(target_os = "macos")]
            key(rt, Key::Text("1".into()), Mods { cmd: true, alt: true, ..Mods::default() });
            #[cfg(windows)]
            key(rt, Key::Function(4), Mods::default());
            #[cfg(all(unix, not(target_os = "macos")))]
            key(rt, Key::Function(9), Mods::default());
            settle(rt);
        }
        Action::Panel { panel } => {
            let p = match panel {
                0 => Panel::Pages,
                1 => Panel::Outline,
                _ => Panel::Layers,
            };
            edit::show_panel(&mut rt.state, p);
            settle(rt);
        }
        Action::Outline { row } => {
            reader_desktop::outline::activate(&mut rt.state, *row as usize);
            settle(rt);
        }
        Action::Notes => {
            edit::notes::toggle(&mut rt.state);
            settle(rt);
        }
        Action::Layer { row } => {
            let row = *row as usize;
            // The link the layer change must invalidate is only on screen at the sheet's top
            // left; bring it back before reading it.
            rt.state.fit(Fit::Width);
            rt.state.go_to_page(0, None);
            settle(rt);
            if prime_links(rt)? == 0 {
                return Err("the sheet's link was not read from the pointer".into());
            }
            if bug == Some(BUG) {
                // The planted fault: the document's state moves, the view is never told.
                let tab = rt.state.tab().ok_or("no tab")?;
                let doc = tab.doc.clone().ok_or("no document")?;
                let id = match tab.layers_ui.rows.get(row).map(|r| &r.kind) {
                    Some(FlatLayerKind::Group(id)) => *id,
                    _ => return Err("the row is not a group".into()),
                };
                let visible = doc.layer_snapshot().is_some_and(|s| s.is_visible(id));
                let _ = doc.set_layer_visible(id, !visible);
            } else {
                layers_ui::toggle(&mut rt.state, row);
            }
            settle(rt);
        }
        Action::LayersReset => {
            rt.state.fit(Fit::Width);
            rt.state.go_to_page(0, None);
            settle(rt);
            if prime_links(rt)? == 0 {
                return Err("the sheet's link was not read from the pointer".into());
            }
            layers_ui::reset(&mut rt.state);
            settle(rt);
        }
        Action::Field { name } => {
            // The fields are on the form's first page, laid out to fit the window: bring both
            // back before clicking one.
            rt.state.fit(Fit::Width);
            rt.state.go_to_page(0, None);
            settle(rt);
            let fi = field_index(&rt.state, name).ok_or("no such field")?;
            rt.try_click(&format!("form-{fi}-0")).map_err(|e| e.to_string())?;
            settle(rt);
        }
        Action::Type { text } => {
            for ch in text.chars() {
                rt.key(KeyEvent { key: Key::Text(ch.to_string()), mods: Mods::default() });
            }
            settle(rt);
        }
        Action::Commit => {
            let _ = edit::forms::commit(&mut rt.state);
            settle(rt);
        }
        Action::Check => {
            rt.state.fit(Fit::Width);
            rt.state.go_to_page(0, None);
            settle(rt);
            let fi = field_index(&rt.state, "agree").ok_or("no agree field")?;
            rt.try_click(&format!("form-{fi}-0")).map_err(|e| e.to_string())?;
            settle(rt);
        }
        Action::Undo => {
            mod_key(rt, 'z');
            settle(rt);
        }
        Action::Redo => {
            // mod+shift+z on macOS; off it a second chord to Ctrl+Y (commands.rs offers both).
            let mut m = primary_mod();
            m.shift = true;
            key(rt, Key::Text("z".into()), m);
            settle(rt);
        }
        Action::Trigger => {
            rt.state.fit(Fit::Width);
            rt.state.go_to_page(0, None);
            settle(rt);
            let fi = field_index(&rt.state, "go").ok_or("no go button")?;
            rt.try_click(&format!("form-{fi}-0")).map_err(|e| e.to_string())?;
            settle(rt);
        }
        Action::Ask => {
            rt.state.fit(Fit::Width);
            rt.state.go_to_page(0, None);
            settle(rt);
            let fi = field_index(&rt.state, "ask").ok_or("no ask button")?;
            rt.try_click(&format!("form-{fi}-0")).map_err(|e| e.to_string())?;
            settle(rt);
        }
        Action::ScriptOk => {
            rt.try_click("script-ok").map_err(|e| e.to_string())?;
            settle(rt);
        }
        Action::ScriptCancel => {
            rt.try_click("script-cancel").map_err(|e| e.to_string())?;
            settle(rt);
        }
        Action::Ui => {
            rt.frame(FRAME);
        }
        Action::BurgerMenu => {
            let cmd_key = |id: &str| {
                reader_desktop::commands::all()
                    .iter()
                    .enumerate()
                    .find(|(_, c)| c.is_command() && c.id() == id)
                    .map(|(i, _)| format!("own-menu-{i}"))
            };
            let save_key = cmd_key("save").ok_or("no save command")?;
            let save_as_key = cmd_key("save-as").ok_or("no save-as command")?;
            rt.try_click("app-menu").map_err(|e| e.to_string())?;
            settle(rt);
            let mut top_keys = Vec::new();
            collect_keys(&rt.accessibility_json(), &mut top_keys);
            top_keys.retain(|k| k.starts_with("own-menu-"));
            let save_clickable = rt.find(&save_key).is_some();
            let save_as_clickable = rt.find(&save_as_key).is_some();
            let mut after_file_keys = Vec::new();
            if !cfg!(target_os = "macos") && rt.find("own-menu-File").is_some() {
                reader_desktop::own_menu::show_sub(&mut rt.state, "File");
                settle(rt);
                collect_keys(&rt.accessibility_json(), &mut after_file_keys);
                after_file_keys.retain(|k| k.starts_with("own-menu-"));
                // Re-open clean top-level menu before clicking Save directly.
                rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
                settle(rt);
                rt.try_click("app-menu").map_err(|e| e.to_string())?;
                settle(rt);
            }
            let dirty = rt.state.tab().is_some_and(|t| t.edit.dirty());
            if !dirty && save_clickable {
                rt.try_click(&save_key).map_err(|e| e.to_string())?;
            } else {
                rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
            }
            settle(rt);
            let mut out = snap(rt);
            out.burger_menu = Some(BurgerMenuSnap {
                top_keys,
                after_file_keys,
                save_clickable,
                save_as_clickable,
                edit_error: rt.state.edit.error.clone(),
            });
            return Ok(out);
        }
        Action::AltTab => {
            use reader_desktop::rune::{PhysicalInput, PhysicalKeyCode};
            let (alt, none) = (Mods { alt: true, ..Mods::default() }, Mods::default());
            let alt_key = |pressed: bool| PhysicalInput::Key { key: PhysicalKeyCode::AltLeft, mods: if pressed { alt } else { none }, pressed, repeat: false, text: None, consumed_mods: Default::default() };
            let before = snap(rt).popup;
            let focus = rt.core().focused_key().map(|k| k.to_string());
            rt.window_focus(true);
            rt.frame(FRAME);
            // Away: Alt down, the switcher takes the Tab, Windows clears the modifiers, then the
            // window hears it lost focus.
            rt.physical_with_fallback(PhysicalInput::Modifiers(alt), None);
            rt.physical_with_fallback(alt_key(true), None);
            rt.frame(FRAME);
            rt.physical_with_fallback(PhysicalInput::Modifiers(none), None);
            rt.window_focus(false);
            settle(rt);
            let mut away = rt.state.own_menu.is_some();
            // The same within one frame, the view waiting to be built: Rune queues the modifiers
            // for the frame, after the window heard it lost focus.
            rt.window_focus(true);
            settle(rt);
            rt.invalidate();
            rt.physical_with_fallback(PhysicalInput::Modifiers(alt), None);
            rt.physical_with_fallback(alt_key(true), None);
            rt.physical_with_fallback(PhysicalInput::Modifiers(none), None);
            rt.window_focus(false);
            settle(rt);
            away |= rt.state.own_menu.is_some();
            // Back with Alt still down from the switcher, then its release.
            rt.physical_with_fallback(PhysicalInput::Modifiers(alt), None);
            rt.window_focus(true);
            rt.frame(FRAME);
            rt.physical_with_fallback(PhysicalInput::Modifiers(none), None);
            rt.physical_with_fallback(alt_key(false), None);
            settle(rt);
            let back = rt.state.own_menu.is_some();
            // A tap of Alt alone, in Windows' order: the ≡ menu, which Escape closes.
            let mut tap = false;
            if !before && !away && !back {
                for pressed in [true, false] {
                    rt.physical_with_fallback(PhysicalInput::Modifiers(if pressed { alt } else { none }), None);
                    rt.physical_with_fallback(alt_key(pressed), None);
                    rt.frame(FRAME);
                }
                settle(rt);
                tap = rt.state.own_menu.is_some();
                if tap {
                    rt.key(KeyEvent { key: Key::Escape, mods: none });
                    settle(rt);
                }
            }
            // The keys back where they were, as the menu's button took them.
            rt.update(|_, tx| match focus {
                Some(k) => tx.focus(k, false),
                None => tx.blur(),
            });
            settle(rt);
            let mut out = snap(rt);
            out.alt_tab = Some([before, away, back, tap]);
            return Ok(out);
        }
        Action::Escape => {
            rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
            settle(rt);
        }
        Action::NewTab { key: true } => {
            mod_key(rt, 't');
            settle(rt);
        }
        Action::NewTab { key: false } => press(rt, "new-tab")?,
        Action::StartOpen { fixture, card } => {
            if bug == Some(BUG_START_KEPT) {
                // The planted fault: the file opens with another tab in view, the Start tab left.
                if let Some(i) = rt.state.tabs.iter().position(|t| !t.start) {
                    rt.state.activate(i);
                }
            }
            if *card {
                rt.try_click("recent-0").map_err(|e| e.to_string())?;
            } else {
                rt.state.open_path(dir.join(name(*fixture)));
            }
            settle(rt);
        }
        Action::GroupNewTab => {
            let id = rt.state.tab().ok_or("no tab")?.id;
            if rt.state.tab().is_some_and(|t| t.group.is_none()) {
                reader_desktop::groups::new_group(&mut rt.state, id);
                settle(rt);
            }
            let gid = rt.state.tab().and_then(|t| t.group).ok_or("no group")?;
            if !rt.state.tab_groups.iter().any(|g| g.id == gid && g.collapsed) {
                reader_desktop::groups::toggle_group(&mut rt.state, gid);
                settle(rt);
            }
            press(rt, &format!("open-in-{gid}"))?;
        }
        Action::Vertical => {
            let mut m = primary_mod();
            m.shift = true;
            key(rt, Key::Text("v".into()), m);
            settle(rt);
        }
        Action::Idle => {
            let planted = bug == Some(BUG_AUTOSAVE);
            if planted {
                // The planted fault: Auto-save on without the person turning it on.
                reader_desktop::config::set(reader_desktop::edit::autosave::SETTING, Some(true));
            }
            for _ in 0..5 {
                rt.frame(1.0);
            }
            settle(rt);
            if planted {
                reader_desktop::config::set(reader_desktop::edit::autosave::SETTING, None::<bool>);
            }
        }
        Action::Shortcuts => {
            let mut out = snap(rt);
            out.shortcuts = Some(shortcut_problems(bug));
            return Ok(out);
        }
        Action::HistoryButton { redo } => {
            if bug == Some(BUG_HISTORY_TYPING) {
                // The planted fault: the field's typing dropped, the field let go of.
                rt.state.edit.fm.focus = None;
            }
            rt.try_click(if *redo { "redo" } else { "undo" }).map_err(|e| format!("the toolbar's history: {e}"))?;
            settle(rt);
        }
        Action::LargeIcons => {
            if bug == Some(BUG_LARGE_UNSAVED) {
                // The planted fault: the icons change size, the setting isn't kept.
                rt.state.large_icons = !rt.state.large_icons;
            } else {
                // Empty space in the bar, just before the tools.
                let row = rt.presented("toolbar-row").map(|r| r.0).ok_or("no toolbar")?;
                let x = rt.presented("tool-group").map_or(row[0] + row[2] / 2.0, |g| g.0[0] - 4.0);
                let y = row[1] + row[3] / 2.0;
                rt.button_down(x, y, reader_desktop::rune::PointerButton::Secondary);
                rt.frame(FRAME);
                rt.button_up(x, y, reader_desktop::rune::PointerButton::Secondary);
                settle(rt);
                rt.try_click("own-menu-large-icons").map_err(|e| format!("the toolbar's menu: {e}"))?;
            }
            settle(rt);
        }
    }
    let mut out = snap(rt);
    if matches!(action, Action::Ui) {
        out.ui = Some(ui(rt));
    }
    Ok(out)
}

// ---- The reference model ----------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Model {
    pub booted: bool,
    pub next_id: u64,
    pub tabs: Vec<TabM>,
    pub active: usize,
    pub sidebar: bool,
    pub panel: String,
    /// The panel the reader last picked: kept across tabs, shown wherever the document has it.
    pub preferred: String,
    /// The tab the reader picked Outline on: it stays there, outline or not, until another tab
    /// is in view.
    pub override_tab: Option<u64>,
    /// The outline entry clicked: its tab, its row, and the page the click landed on.
    pub pin: Option<(u64, usize, Option<usize>)>,
    pub notes: bool,
    pub closing: Option<String>,
    pub script: Option<String>,
    /// Script dialogs this trial opened: the app pauses a script that asks more than three times
    /// in five seconds, and a trial is far shorter than that.
    pub script_count: u8,
    pub form_focus: Option<[u64; 3]>,
    pub error: bool,
    pub values: BTreeMap<String, String>,
    pub undo: Vec<BTreeMap<String, String>>,
    pub redo: Vec<BTreeMap<String, String>>,
    pub typing: String,
    pub fresh: bool,
    pub layers: Option<LayerM>,
    pub link_expect: Option<usize>,
    pub page_expect: Option<usize>,
    pub zoom_dir: i8,
    pub fit_expect: Option<String>,
    /// Pages per row the app must show after the step, and whether it is locked.
    pub per_row_expect: Option<u8>,
    pub lock_expect: Option<bool>,
    pub steps: u32,
    pub last: Snap,
    /// The fixtures closed, latest first (the start screen's recent files).
    pub recent: Vec<u8>,
    /// The tab groups, in order: id and folded.
    pub groups: Vec<(u64, bool)>,
    pub vertical: bool,
    /// Large icons on (the toolbar's right-click menu).
    #[serde(default)]
    pub large_icons: bool,
    /// forms_js.pdf's bytes as the trial wrote them, hashed (first seen).
    pub forms_disk: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TabM {
    pub id: u64,
    pub path: String,
    /// A Start tab: no file (`path` empty).
    pub start: bool,
    pub group: Option<u64>,
    pub pages: usize,
    pub back: Vec<usize>,
    pub forward: Vec<usize>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LayerM {
    pub generation: u64,
    pub is_default: bool,
    pub rows: Vec<RowSnap>,
    pub rb: Vec<Vec<String>>,
}

impl LayerM {
    fn from(s: &LayerSnap) -> LayerM {
        LayerM { generation: s.generation, is_default: s.is_default, rows: s.rows.clone(), rb: s.rb.clone() }
    }

    fn rb_of(&self, id: &str) -> Option<&Vec<String>> {
        self.rb.iter().find(|g| g.iter().any(|x| x == id))
    }

    /// The state after turning row r's eye: on or off, with a radio group's siblings off as it
    /// comes on; a locked row and a heading don't move.
    fn toggle(&mut self, r: usize) -> bool {
        let Some(row) = self.rows.get(r).cloned() else { return false };
        let (Some(id), false) = (row.id.clone(), row.locked) else { return false };
        let on = !row.on;
        let group = self.rb_of(&id).cloned();
        for x in &mut self.rows {
            if x.id.as_deref() == Some(id.as_str()) {
                x.on = on;
            } else if on && let (Some(other), Some(group)) = (x.id.clone(), &group) && group.contains(&other) {
                x.on = false;
            }
        }
        self.generation += 1;
        self.is_default = self.rows.iter().filter(|r| r.id.is_some()).all(|r| r.on == r.default_on);
        true
    }

    fn reset(&mut self) -> bool {
        if self.is_default {
            return false;
        }
        for r in &mut self.rows {
            r.on = r.default_on;
        }
        self.generation += 1;
        self.is_default = true;
        true
    }
}

fn fixture_of(path: &str) -> Option<u8> {
    (0..4).find(|&f| path.ends_with(name(f)))
}

fn form_values(s: &TabSnap) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for f in &s.fields {
        if f.kind == "text" || f.kind == "check" || f.kind == "radio" {
            out.insert(f.name.clone(), f.value.clone());
        }
    }
    out
}

fn same_number(a: &str, b: &str) -> bool {
    match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
        (Ok(x), Ok(y)) => (x - y).abs() < 1e-9,
        _ => a == b,
    }
}

fn same_values(a: &BTreeMap<String, String>, b: &BTreeMap<String, String>) -> bool {
    a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same_number(v, w) || v == w))
}

impl Model {
    fn active_tab(&self) -> Option<&TabM> {
        self.tabs.get(self.active)
    }

    fn active_fixture(&self) -> Option<u8> {
        self.active_tab().and_then(|t| fixture_of(&t.path))
    }

    fn current_page(&self) -> usize {
        self.last.tabs.get(self.active).map_or(0, |t| t.current)
    }

    fn forms_dirty(&self) -> bool {
        !self.undo.is_empty()
    }

    fn record(&mut self, next: BTreeMap<String, String>) {
        self.undo.push(std::mem::replace(&mut self.values, next));
        self.redo.clear();
    }

    /// The qty field's typing kept, if the field's script takes it (a number from 0 to 100).
    fn commit_typing(&mut self) -> bool {
        let n: f64 = self.typing.trim().parse().unwrap_or(f64::NAN);
        if n.is_finite() && (0.0..=100.0).contains(&n) {
            if self.values.get("qty").cloned().unwrap_or_default() != self.typing {
                let mut next = self.values.clone();
                next.insert("qty".into(), self.typing.clone());
                next.insert("total".into(), format!("{}", n * 2.0));
                self.record(next);
            }
            self.error = false;
            true
        } else {
            self.error = true;
            false
        }
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.values, prev));
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.values, next));
        }
    }
}

// ---- The test ---------------------------------------------------------------------------------

pub struct DesktopUi;

fn predict(m: &mut Model, a: &Action) -> Result<(), Failure> {
    m.page_expect = None;
    m.zoom_dir = 0;
    m.fit_expect = None;
    m.link_expect = None;
    m.per_row_expect = None;
    m.lock_expect = None;
    match a {
        Action::Open { fixture } | Action::StartOpen { fixture, .. } => {
            let f = *fixture;
            if f > DECK {
                return Err(Failure::assert("open", "no such fixture"));
            }
            if let Action::StartOpen { card: true, .. } = a
                && m.recent.first() != Some(&f)
            {
                return Err(Failure::assert("open", "the first recent file's card is another"));
            }
            // From a Start tab the file takes it, in its place and group; one already open comes
            // forward and the Start tab goes.
            let start = m.active_tab().filter(|t| t.start).map(|t| t.id);
            if let Some(i) = m.tabs.iter().position(|t| !t.start && t.path.ends_with(name(f))) {
                m.active = i;
                if let Some(j) = start.and_then(|id| m.tabs.iter().position(|t| t.id == id)) {
                    remove_tab(m, j);
                }
            } else {
                let tab = |id, group| TabM { id, group, path: name(f).to_string(), pages: pages(f), ..TabM::default() };
                match start.and_then(|id| m.tabs.iter().position(|t| t.id == id)) {
                    Some(j) => {
                        m.tabs[j] = tab(m.tabs[j].id, m.tabs[j].group);
                        m.active = j;
                        // The id counter moves on as a new tab's would (untitled cache files).
                        m.next_id += 1;
                    }
                    None => {
                        let id = m.next_id;
                        m.next_id += 1;
                        m.tabs.push(tab(id, None));
                        m.active = m.tabs.len() - 1;
                    }
                }
                if f == FORMS && m.values.is_empty() {
                    m.values.insert("qty".into(), "2".into());
                    m.values.insert("agree".into(), String::new());
                    m.values.insert("total".into(), "4".into());
                }
            }
        }
        Action::NewTab { .. } => new_start_tab(m, None),
        Action::GroupNewTab => {
            let a = m.active;
            let gid = match m.tabs.get(a).ok_or_else(|| Failure::assert("group", "no tab"))?.group {
                Some(g) => g,
                None => {
                    let g = (1..).find(|g| !m.groups.iter().any(|x| x.0 == *g)).unwrap_or(1);
                    m.tabs[a].group = Some(g);
                    m.groups.push((g, false));
                    g
                }
            };
            new_start_tab(m, Some(gid));
        }
        Action::Vertical => m.vertical = !m.vertical,
        Action::LargeIcons => m.large_icons = !m.large_icons,
        // Auto-save is off by default: idle time writes nothing.
        Action::Idle | Action::Shortcuts => {}
        Action::Activate { index } | Action::ClickTab { index } => m.active = *index as usize,
        Action::Close { index } => {
            let i = *index as usize;
            if i >= m.tabs.len() {
                return Err(Failure::assert("close", "no such tab"));
            }
            let dirty = fixture_of(&m.tabs[i].path) == Some(FORMS) && m.forms_dirty();
            if dirty {
                m.closing = Some(format!("tab:{}", m.tabs[i].id));
                m.active = i;
                // The question takes focus: the field leaves, and its edit goes with it.
                m.form_focus = None;
                m.error = false;
                m.typing.clear();
            } else {
                remove_tab(m, i);
            }
        }
        Action::Closing { dont_save } => {
            let Some(c) = m.closing.take() else { return Err(Failure::assert("closing", "no question is open")) };
            if *dont_save {
                let id: u64 = c.strip_prefix("tab:").and_then(|s| s.parse().ok()).ok_or_else(|| Failure::assert("closing", "not a tab's question"))?;
                let i = m.tabs.iter().position(|t| t.id == id).ok_or_else(|| Failure::assert("closing", "no such tab"))?;
                remove_tab(m, i);
            }
        }
        Action::Sidebar => {
            // A narrow window (the tab rail beside it) has room for one side panel.
            if !m.sidebar && m.last.cramped {
                m.notes = false;
            }
            m.sidebar = !m.sidebar;
        }
        Action::Panel { panel } => {
            if !m.sidebar && m.last.cramped {
                m.notes = false;
            }
            m.sidebar = true;
            m.panel = match *panel {
                0 => "pages",
                1 => "outline",
                _ => "layers",
            }
            .into();
            m.preferred = m.panel.clone();
            m.override_tab = if *panel == 1 { m.active_tab().map(|t| t.id) } else { None };
        }
        Action::Outline { row } => {
            let r = *row as usize;
            let p = *OUTLINE_PAGES.get(r).ok_or_else(|| Failure::assert("outline", "no such entry"))?;
            if m.active_fixture() != Some(MULTI) {
                return Err(Failure::assert("outline", "only multi.pdf has an outline"));
            }
            let now = m.current_page();
            let t = m.tabs.get_mut(m.active).ok_or_else(|| Failure::assert("outline", "no tab"))?;
            // Through nav::jump, as Jump.
            if p != now {
                t.back.push(now);
                t.forward.clear();
            }
            m.pin = Some((t.id, r, None));
            m.page_expect = Some(p);
        }
        Action::Notes => {
            m.notes = !m.notes;
            // As the sidebar's: one side panel where the window is narrow.
            if m.notes && m.last.cramped {
                m.sidebar = false;
            }
        }
        Action::Layer { row } => {
            let row = *row as usize;
            let Some(l) = m.layers.as_mut() else { return Err(Failure::assert("layer", "no layers read")) };
            let changed = l.toggle(row);
            // The host lays the sheet's top left out and reads its one link first.
            m.link_expect = Some(if changed { 0 } else { 1 });
            m.fit_expect = Some("width".into());
            m.page_expect = Some(0);
        }
        Action::LayersReset => {
            let Some(l) = m.layers.as_mut() else { return Err(Failure::assert("layers", "no layers read")) };
            let changed = l.reset();
            m.link_expect = Some(if changed { 0 } else { 1 });
            m.fit_expect = Some("width".into());
            m.page_expect = Some(0);
        }
        Action::Field { name } => {
            let id = m.active_tab().ok_or_else(|| Failure::assert("field", "no tab"))?.id;
            let fi = m.last.tabs.get(m.active).and_then(|t| t.fields.iter().position(|f| &f.name == name)).ok_or_else(|| Failure::assert("field", "no such field"))?;
            m.form_focus = Some([id, fi as u64, 0]);
            m.typing = m.values.get(name).cloned().unwrap_or_default();
            m.fresh = true;
            m.error = false;
            m.page_expect = Some(0);
            m.fit_expect = Some("width".into());
        }
        Action::Type { text } => {
            if m.form_focus.is_none() {
                return Err(Failure::assert("type", "no field is focused"));
            }
            if m.fresh {
                m.typing = text.clone();
                m.fresh = false;
            } else {
                m.typing.push_str(text);
            }
        }
        Action::Commit => {
            if m.form_focus.is_none() {
                return Err(Failure::assert("commit", "no field is focused"));
            }
            m.commit_typing();
        }
        // The field being typed in is left first, as a click away leaves it: what's typed kept
        // (a step of its own, which leaves nothing to redo), or refused, the field kept and
        // nothing undone or redone.
        Action::HistoryButton { redo } => {
            if m.form_focus.is_some() {
                if !m.commit_typing() {
                    return Ok(());
                }
                m.form_focus = None;
                m.typing.clear();
            }
            if *redo {
                m.redo();
            } else {
                m.undo();
            }
        }
        Action::Check => {
            let id = m.active_tab().ok_or_else(|| Failure::assert("check", "no tab"))?.id;
            let fi = m.last.tabs.get(m.active).and_then(|t| t.fields.iter().position(|f| f.name == "agree")).ok_or_else(|| Failure::assert("check", "no agree field"))?;
            let mut next = m.values.clone();
            let on = next.get("agree").map(|v| v == "Yes").unwrap_or(false);
            next.insert("agree".into(), if on { String::new() } else { "Yes".into() });
            m.record(next);
            m.form_focus = Some([id, fi as u64, 0]);
            m.error = false;
            m.page_expect = Some(0);
            m.fit_expect = Some("width".into());
        }
        Action::Undo => m.undo(),
        Action::Redo => m.redo(),
        Action::Trigger => {
            m.script_count += 1;
            m.script = Some("alert".into());
            m.page_expect = Some(0);
            m.fit_expect = Some("width".into());
        }
        Action::Ask => {
            m.script_count += 1;
            m.script = Some("response".into());
            m.page_expect = Some(0);
            m.fit_expect = Some("width".into());
        }
        Action::ScriptOk | Action::ScriptCancel => m.script = None,
        Action::Escape => {
            if m.closing.is_some() {
                m.closing = None;
            } else if m.script.is_some() {
                m.script = None;
            } else if m.form_focus.take().is_some() {
                m.error = false;
                m.typing.clear();
            }
        }
        Action::GoTo { page } => {
            let p = *page as usize;
            let n = m.active_tab().map_or(0, |t| t.pages);
            if p >= n {
                return Err(Failure::assert("goto", "no such page"));
            }
            m.page_expect = Some(p);
        }
        Action::Page { which } => {
            let n = m.active_tab().map_or(0, |t| t.pages);
            let now = m.current_page();
            let p = match *which {
                0 => (now + 1).min(n.saturating_sub(1)),
                1 => now.saturating_sub(1),
                2 => 0,
                _ => n.saturating_sub(1),
            };
            m.page_expect = Some(p);
        }
        Action::Jump { page } => {
            let p = *page as usize;
            if p >= m.active_tab().map_or(0, |t| t.pages) {
                return Err(Failure::assert("jump", "no such page"));
            }
            let now = m.current_page();
            let t = m.tabs.get_mut(m.active).ok_or_else(|| Failure::assert("jump", "no tab"))?;
            // nav::jump keeps a place only when the view moved.
            if p != now {
                t.back.push(now);
                t.forward.clear();
            }
            m.page_expect = Some(p);
        }
        Action::ClickLink { kind } => {
            if m.active_fixture() != Some(MULTI) {
                return Err(Failure::assert("link", "only multi.pdf carries these links"));
            }
            m.fit_expect = Some("width".into());
            match kind {
                0 => {
                    // The click fits the page's width and puts page 0 at the top before the
                    // link: the /GoTo leaves that place for Back.
                    let t = m.tabs.get_mut(m.active).ok_or_else(|| Failure::assert("link", "no tab"))?;
                    t.back.push(0);
                    t.forward.clear();
                    m.page_expect = Some(3);
                }
                1 => {
                    // /Named /NextPage from page 0 jumps to page 1 and leaves page 0 for Back.
                    let t = m.tabs.get_mut(m.active).ok_or_else(|| Failure::assert("link", "no tab"))?;
                    t.back.push(0);
                    t.forward.clear();
                    m.page_expect = Some(1);
                }
                // A /GoToR opens the target document only after confirmation: page stays at 0.
                _ => m.page_expect = Some(0),
            }
        }
        Action::Back => {
            let now = m.current_page();
            let t = m.tabs.get_mut(m.active).ok_or_else(|| Failure::assert("back", "no tab"))?;
            let Some(p) = t.back.pop() else { return Err(Failure::assert("back", "no place to go back to")) };
            t.forward.push(now);
            m.page_expect = Some(p);
        }
        Action::Forward => {
            let now = m.current_page();
            let t = m.tabs.get_mut(m.active).ok_or_else(|| Failure::assert("forward", "no tab"))?;
            let Some(p) = t.forward.pop() else { return Err(Failure::assert("forward", "no place to go forward to")) };
            t.back.push(now);
            m.page_expect = Some(p);
        }
        Action::Zoom { up } => {
            if let Some(t) = m.last.tabs.get(m.active).filter(|t| t.per_row_locked) {
                // The reader's count: a zoom never changes it. A locked grid keeps its zoom too,
                // so only a locked column or spread has a direction to check.
                m.per_row_expect = Some(t.per_row);
                m.lock_expect = Some(true);
                if t.per_row < 4 {
                    // At 0.25, the last step, a zoom out has nowhere to go: no direction, and
                    // it must never spring back up to fit page.
                    m.zoom_dir = match (*up, t.zoom > 0.26) {
                        (true, _) => 1,
                        (false, true) => -1,
                        (false, false) => 0,
                    };
                }
            } else if *up || !m.last.tabs.get(m.active).is_some_and(|t| t.per_row == 16) {
                // Auto: a zoom out at 16 per row has no larger count to step to and does nothing.
                m.zoom_dir = if *up { 1 } else { -1 };
            }
        }
        Action::PagesPerRow { count } => match count {
            Some(n) => {
                if !reader_desktop::layout::Arrange::COUNTS.contains(n) {
                    return Err(Failure::assert("pages-per-row", format!("no such count: {n}")));
                }
                m.per_row_expect = Some(*n);
                m.lock_expect = Some(true);
            }
            // Auto keeps the count it shows; only the lock lifts.
            None => m.lock_expect = Some(false),
        },
        Action::Fit { page } => m.fit_expect = Some(if *page { "page" } else { "width" }.into()),
        Action::Wheel { .. } | Action::Scroll { .. } | Action::Ui | Action::BurgerMenu | Action::AltTab => {}
    }
    // A group none of the tabs is in goes (`App::prune_tab_groups`).
    let used: Vec<u64> = m.tabs.iter().filter_map(|t| t.group).collect();
    m.groups.retain(|g| used.contains(&g.0));
    resolve_panel(m);
    Ok(())
}

/// The sidebar panel for the tab in view (edit::sync_panel): the reader's preferred one where the
/// document has it, Pages where it doesn't, the preference kept for the next document that does.
/// Layers is only for a document with layers; Outline picked on a tab stays there.
fn resolve_panel(m: &mut Model) {
    let Some(id) = m.active_tab().map(|t| t.id) else { return };
    if m.override_tab.is_some_and(|t| t != id) {
        m.override_tab = None;
    }
    // A Start tab has no document: the panel stays as it was (`edit::sync_panel`).
    if m.active_tab().is_some_and(|t| t.start) {
        return;
    }
    let f = m.active_fixture();
    if m.panel == "layers" && f != Some(LAYERS) {
        m.panel = "pages".into();
        if m.override_tab == Some(id) {
            m.override_tab = None;
        }
        return;
    }
    if m.override_tab == Some(id) {
        return;
    }
    m.panel = match m.preferred.as_str() {
        "layers" if f == Some(LAYERS) => "layers",
        "outline" if f == Some(MULTI) => "outline",
        _ => "pages",
    }
    .into();
}

/// `+`, ⌘T or a group's `+` (`App::new_start_tab`): the one Start tab, made at the end if there's
/// none, joined to `group` (`groups::set_group`, to the end of its run of tabs), unfolded, shown.
fn new_start_tab(m: &mut Model, group: Option<u64>) {
    let id = match m.tabs.iter().find(|t| t.start) {
        Some(t) => t.id,
        None => {
            let id = m.next_id;
            m.next_id += 1;
            m.tabs.push(TabM { id, start: true, ..TabM::default() });
            id
        }
    };
    if let Some(g) = group {
        let i = m.tabs.iter().position(|t| t.id == id).unwrap_or(0);
        if m.tabs[i].group != Some(g) {
            let n = m.tabs.len();
            let end = m.tabs.iter().position(|t| t.group == Some(g)).map_or(n.saturating_sub(1), |start| {
                let end = start + m.tabs[start..].iter().take_while(|t| t.group == Some(g)).count();
                end - usize::from(i < end)
            });
            if n > 1 {
                let tab = m.tabs.remove(i);
                m.tabs.insert(end.min(n - 1), tab);
            }
            if let Some(t) = m.tabs.iter_mut().find(|t| t.id == id) {
                t.group = Some(g);
            }
        }
        if let Some(x) = m.groups.iter_mut().find(|x| x.0 == g) {
            x.1 = false;
        }
    }
    m.active = m.tabs.iter().position(|t| t.id == id).unwrap_or(0);
}

fn remove_tab(m: &mut Model, i: usize) {
    let forms = fixture_of(&m.tabs[i].path) == Some(FORMS);
    // A file's tab closed goes first among the recent files; a Start tab has none.
    if let Some(f) = fixture_of(&m.tabs[i].path).filter(|_| !m.tabs[i].start) {
        m.recent.retain(|r| *r != f);
        m.recent.insert(0, f);
        m.recent.truncate(5);
    }
    m.tabs.remove(i);
    if m.active >= m.tabs.len() {
        m.active = m.tabs.len().saturating_sub(1);
    } else if i < m.active {
        m.active -= 1;
    }
    if forms {
        m.values.clear();
        m.undo.clear();
        m.redo.clear();
        m.form_focus = None;
        m.error = false;
        m.typing.clear();
    }
    if m.tabs.iter().all(|t| fixture_of(&t.path) != Some(LAYERS)) {
        m.layers = None;
    }
}

fn tab_of<'a>(_m: &Model, s: &'a Snap, f: u8) -> Option<&'a TabSnap> {
    s.tabs.iter().find(|t| fixture_of(&t.path) == Some(f))
}

fn unfold(v: &[String]) -> String {
    v.join(", ")
}

fn fail(name: &str, msg: impl std::fmt::Display) -> Failure {
    Failure::assert(name, msg.to_string())
}

fn verify_state(m: &Model, s: &Snap) -> Result<(), Failure> {
    let i = &s.icons;
    if i.large != m.large_icons || i.setting != m.large_icons.then_some(true) {
        return Err(fail("icons/setting", format!("Large icons {} with the setting {:?}, the model has {}", i.large, i.setting, m.large_icons)));
    }
    let bar = if m.large_icons { 56.0 } else { 40.0 };
    if i.bar.is_some_and(|h| (h - bar).abs() > 0.5) || !i.off.is_empty() {
        return Err(fail("icons/toolbar", format!("the bar {:?} tall (the model {bar}), buttons off: {:?}", i.bar, i.off)));
    }
    if m.tabs.is_empty() {
        if s.active != 0 {
            return Err(fail("state/active", format!("active {} with no tabs", s.active)));
        }
    } else if s.active >= s.tabs.len() {
        return Err(fail("state/active", format!("active {} of {}", s.active, s.tabs.len())));
    }
    if s.tabs.len() != m.tabs.len() {
        return Err(fail("state/tabs", format!("{} tabs, the model has {}", s.tabs.len(), m.tabs.len())));
    }
    for (got, want) in s.tabs.iter().zip(&m.tabs) {
        if got.id != want.id || !got.path.ends_with(&want.path) {
            return Err(fail("state/tabs", format!("{}, the model has {} {}", got.path, want.id, want.path)));
        }
        if got.start != want.start || got.group != want.group {
            return Err(fail("start/tab", format!("tab {} start {} group {:?}, the model start {} group {:?}", got.id, got.start, got.group, want.start, want.group)));
        }
        if want.start {
            if got.pages != 0 || !got.path.is_empty() || got.dirty {
                return Err(fail("start/tab", format!("Start tab {} has {} pages at {:?} (dirty {})", got.id, got.pages, got.path, got.dirty)));
            }
            continue;
        }
        if got.pages != want.pages {
            return Err(fail("state/pages", format!("{} has {} pages, the model {}", want.path, got.pages, want.pages)));
        }
        if got.pages == 0 {
            return Err(fail("state/pages", format!("{} opened with no pages", want.path)));
        }
        if got.current >= got.pages {
            return Err(fail("state/page", format!("{} at page {} of {}", want.path, got.current, got.pages)));
        }
        if !got.zoom.is_finite() || got.zoom <= 0.0 {
            return Err(fail("state/zoom", format!("{} zoom {}", want.path, got.zoom)));
        }
        let dirty = want.path.ends_with(name(FORMS)) && m.forms_dirty();
        if got.dirty != dirty {
            return Err(fail("state/dirty", format!("{} dirty {}, the model says {dirty}", want.path, got.dirty)));
        }
    }
    if m.active != s.active {
        return Err(fail("state/active", format!("active {}, the model {}", s.active, m.active)));
    }
    if m.tabs.iter().filter(|t| t.start).count() > 1 {
        return Err(fail("start/one", "more than one Start tab"));
    }
    let start_now = m.tabs.get(m.active).is_none_or(|t| t.start);
    if s.start_view != start_now {
        return Err(fail("start/view", format!("start screen shown {}, the model {start_now}", s.start_view)));
    }
    // The session keeps the files open, never a Start tab.
    let kept: Vec<&str> = m.tabs.iter().filter(|t| !t.start).map(|t| t.path.as_str()).collect();
    if s.session.len() != kept.len() || s.session.iter().zip(&kept).any(|(got, want)| !got.ends_with(want)) {
        return Err(fail("start/session", format!("session [{}], the model [{}]", unfold(&s.session), kept.join(", "))));
    }
    if s.groups != m.groups || s.vertical != m.vertical {
        return Err(fail("groups/state", format!("groups {:?} vertical {}, the model {:?} {}", s.groups, s.vertical, m.groups, m.vertical)));
    }
    // Auto-save is off unless switched on: nothing writes the form's file but a save.
    if let Some(h) = m.forms_disk
        && s.forms_disk != h
    {
        return Err(fail("autosave/unasked", "forms_js.pdf was written though nobody saved it"));
    }
    if s.sidebar != m.sidebar || s.panel != m.panel || s.notes != m.notes {
        return Err(fail("state/panels", format!("sidebar {} {} notes {}, the model {} {} {}", s.sidebar, s.panel, s.notes, m.sidebar, m.panel, m.notes)));
    }
    // The outline's highlight follows the page in view: the latest entry at or before it, or the
    // entry clicked while the view is still on the page the click landed on.
    let multi = s.tabs.get(s.active).filter(|t| t.path.ends_with(name(MULTI)));
    match multi {
        Some(t) if t.outline == OUTLINE_PAGES.len() => {
            let tracked = section(t.current);
            let pinned = m.pin.filter(|(id, _, at)| *id == t.id && at.is_none_or(|p| p == t.current)).map(|(_, r, _)| r);
            if s.outline_target != tracked && (pinned.is_none() || s.outline_target != pinned) {
                return Err(fail("state/outline", format!("entry {:?} highlighted on page {}, the model expected {tracked:?} (or the click {pinned:?})", s.outline_target, t.current)));
            }
        }
        Some(_) => {}
        None if !s.tabs.is_empty() && s.outline_target.is_some() => {
            return Err(fail("state/outline", format!("entry {:?} highlighted in a document without an outline", s.outline_target)));
        }
        None => {}
    }
    if s.closing != m.closing {
        return Err(fail("state/closing", format!("{:?}, the model {:?}", s.closing, m.closing)));
    }
    if s.script != m.script {
        return Err(fail("state/script", format!("{:?}, the model {:?}", s.script, m.script)));
    }
    if s.form_focus != m.form_focus {
        return Err(fail("state/focus", format!("{:?}, the model {:?}", s.form_focus, m.form_focus)));
    }
    if let Some([id, _, _]) = s.form_focus_raw
        && !s.tabs.iter().any(|t| t.id == id)
    {
        return Err(fail("state/focus", format!("focus left on tab {id}, which is not open")));
    }
    if s.form_error.is_some() != m.error {
        return Err(fail("state/form-error", format!("{:?}, the model says {}", s.form_error, m.error)));
    }
    if let Some(t) = tab_of(m, s, FORMS) {
        let got = form_values(t);
        if !same_values(&got, &m.values) {
            return Err(fail("state/values", format!("{:?}, the model {:?}", got, m.values)));
        }
        if t.can_undo != !m.undo.is_empty() || t.can_redo != !m.redo.is_empty() {
            return Err(fail("state/history", format!("undo {} redo {}, the model {} {}", t.can_undo, t.can_redo, !m.undo.is_empty(), !m.redo.is_empty())));
        }
    }
    if let Some(l) = &m.layers
        && let Some(t) = tab_of(m, s, LAYERS)
        && let Some(got) = &t.layers
        && (got.generation != l.generation || got.is_default != l.is_default || got.rows != l.rows)
    {
        return Err(fail("state/layers", format!("generation {} default {} rows [{}], the model {} {} [{}]", got.generation, got.is_default, got.rows.iter().map(|r| format!("{}={}", r.label, r.on)).collect::<Vec<_>>().join(" "), l.generation, l.is_default, l.rows.iter().map(|r| format!("{}={}", r.label, r.on)).collect::<Vec<_>>().join(" "))));
    }
    Ok(())
}

fn verify(m: &mut Model, a: &Action, s: &Snap) -> Result<(), Failure> {
    verify_state(m, s)?;
    // A click picks its own entry, even where another shares its page.
    if let Action::Outline { row } = a
        && s.outline_target != Some(*row as usize)
    {
        return Err(fail("outline/click", format!("entry {:?} highlighted after a click on {row}", s.outline_target)));
    }
    if let Some(p) = m.page_expect
        && s.tabs.get(s.active).map(|t| t.current) != Some(p)
    {
        return Err(fail("page", format!("page {:?}, the model expected {p}", s.tabs.get(s.active).map(|t| t.current))));
    }
    if m.zoom_dir != 0 {
        let (now, before) = (s.tabs.get(s.active).map(|t| t.zoom), m.last.tabs.get(m.active).map(|t| t.zoom));
        if let (Some(now), Some(before)) = (now, before)
            && (m.zoom_dir > 0 && now <= before || m.zoom_dir < 0 && now >= before)
        {
            return Err(fail("zoom", format!("{now} from {before}, the model expected {:+}", m.zoom_dir)));
        }
    }
    if let Some(f) = &m.fit_expect
        && s.tabs.get(s.active).map(|t| t.fit.as_str()) != Some(f.as_str())
    {
        return Err(fail("fit", format!("{:?}, the model expected {f}", s.tabs.get(s.active).map(|t| t.fit.clone()))));
    }
    if let Some(n) = m.per_row_expect
        && s.tabs.get(s.active).map(|t| t.per_row) != Some(n)
    {
        return Err(fail("pages-per-row", format!("{:?} per row, the model expected {n}", s.tabs.get(s.active).map(|t| t.per_row))));
    }
    if let Some(locked) = m.lock_expect
        && s.tabs.get(s.active).map(|t| t.per_row_locked) != Some(locked)
    {
        return Err(fail("pages-per-row", format!("locked {:?}, the model expected {locked}", s.tabs.get(s.active).map(|t| t.per_row_locked))));
    }
    if let Some(n) = m.link_expect
        && s.tabs.get(s.active).map(|t| t.links_cached) != Some(n)
    {
        return Err(fail("layers/links", format!("{:?} links cached, the model expected {n}: a layer change must reread them", s.tabs.get(s.active).map(|t| t.links_cached))));
    }
    if let (Action::Ui, Some(ui)) = (a, &s.ui) {
        let has = |k: &str| ui.find.iter().any(|x| x == k) && ui.a11y.iter().any(|x| x == k);
        for k in ["tabs", "toolbar", "document"] {
            if !has(k) {
                return Err(fail("ui", format!("{k:?} missing from the tree: find [{}], a11y [{}]", unfold(&ui.find), unfold(&ui.a11y))));
            }
        }
        let panel_key = match m.panel.as_str() {
            "outline" => "outline",
            "layers" => "layers",
            _ => "thumbs",
        };
        if m.sidebar != has(panel_key) {
            return Err(fail("ui/sidebar", format!("{panel_key:?} present {}, the model sidebar {}", has(panel_key), m.sidebar)));
        }
        if has("notes-head") != m.notes {
            return Err(fail("ui/notes", format!("notes panel {}, the model {}", has("notes-head"), m.notes)));
        }
        if m.sidebar && m.panel == "layers" && !has("l0") {
            return Err(fail("ui/layers", format!("the first layer row is missing: find [{}]", unfold(&ui.find))));
        }
    }
    // Alt+Tab away or back never opens the ≡ menu; a tap of Alt alone does, off macOS (#561).
    if let (Action::AltTab, Some([false, away, back, tap])) = (a, s.alt_tab) {
        if away || back {
            return Err(fail("alt-tab/menu", format!("the ≡ menu opened on Alt+Tab (away {away}, back {back})")));
        }
        if tap == cfg!(target_os = "macos") {
            return Err(fail("alt-tap/menu", format!("a tap of Alt alone: menu {tap}")));
        }
        if s.popup {
            return Err(fail("alt-tap/close", "Escape left the ≡ menu open"));
        }
    }
    if let (Action::Shortcuts, Some(p)) = (a, &s.shortcuts)
        && !p.is_empty()
    {
        return Err(fail("shortcuts/save-as", unfold(p)));
    }
    if let (Action::BurgerMenu, Some(bm)) = (a, &s.burger_menu) {
        let cmd_key = |id: &str| {
            reader_desktop::commands::all()
                .iter()
                .enumerate()
                .find(|(_, c)| c.is_command() && c.id() == id)
                .map(|(i, _)| format!("own-menu-{i}"))
                .unwrap_or_default()
        };
        let open_key = cmd_key("open");
        let save_key = cmd_key("save");
        let save_as_key = cmd_key("save-as");
        let close_tab_key = cmd_key("close-tab");
        if s.popup {
            return Err(fail("burger-menu/close", "burger menu stayed open after pick/escape"));
        }
        if let Some(err) = &bm.edit_error {
            return Err(fail("burger-menu/save", format!("save from burger menu failed: {err}")));
        }
        let has_doc = !m.tabs.is_empty();
        let top_save = bm.top_keys.iter().filter(|k| **k == save_key).count();
        let top_save_as = bm.top_keys.iter().filter(|k| **k == save_as_key).count();
        if has_doc {
            if top_save != 1 || top_save_as != 1 || !bm.save_clickable || !bm.save_as_clickable {
                return Err(fail("burger-menu/top", format!("expected Save ({save_key}) and Save as ({save_as_key}) once and clickable at top level: top [{}]", unfold(&bm.top_keys))));
            }
            let pos = |k: &str| bm.top_keys.iter().position(|x| x == k);
            let (Some(p_open), Some(p_save), Some(p_save_as)) = (pos(&open_key), pos(&save_key), pos(&save_as_key)) else {
                return Err(fail("burger-menu/order", format!("missing open/save/save-as in top [{}]", unfold(&bm.top_keys))));
            };
            if !(p_open < p_save && p_save < p_save_as) {
                return Err(fail("burger-menu/order", format!("expected Open < Save < Save as, got top [{}]", unfold(&bm.top_keys))));
            }
            if !cfg!(target_os = "macos") {
                let Some(p_file) = pos("own-menu-File") else {
                    return Err(fail("burger-menu/file", format!("File submenu missing from top [{}]", unfold(&bm.top_keys))));
                };
                if p_save_as >= p_file {
                    return Err(fail("burger-menu/order", format!("Save actions must appear above File submenu: top [{}]", unfold(&bm.top_keys))));
                }
                if !bm.after_file_keys.iter().any(|k| k == &close_tab_key) {
                    return Err(fail("burger-menu/file", format!("Close tab ({close_tab_key}) missing from File submenu: [{}]", unfold(&bm.after_file_keys))));
                }
                let file_save = bm.after_file_keys.iter().filter(|k| **k == save_key).count();
                let file_save_as = bm.after_file_keys.iter().filter(|k| **k == save_as_key).count();
                if file_save != 1 || file_save_as != 1 {
                    return Err(fail("burger-menu/dup", format!("Save/Save as duplicated inside File submenu: [{}]", unfold(&bm.after_file_keys))));
                }
            }
        } else if top_save != 0 || top_save_as != 0 {
            return Err(fail("burger-menu/empty", format!("Save actions shown with no document open: top [{}]", unfold(&bm.top_keys))));
        }
    }
    m.page_expect = None;
    m.zoom_dir = 0;
    m.fit_expect = None;
    m.link_expect = None;
    m.per_row_expect = None;
    m.lock_expect = None;
    Ok(())
}

impl Test for DesktopUi {
    type State = Model;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: "desktop-ui".into(),
            description: Some("The desktop app through Rune's headless runtime: tabs, zoom, scroll, page moves and Back, sidebar panels and notes, layers with their links and generation, scripted forms with validation, calculation, undo/redo and an alert, keys, and closing tabs with unsaved changes; Start tabs (+, the key, a group's +) and the file that takes one's place, never in the session; idle time writing nothing with Auto-save off; Save as's and New tab's chords".into()),
            max_steps: Some(MAX_STEPS as u32),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, DesktopHost)
    }

    fn state(&self) -> Model {
        // The app opens on the Pages panel, sidebar closed, its first tab numbered 1.
        Model { panel: "pages".into(), preferred: "pages".into(), next_id: 1, ..Model::default() }
    }

    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<Action>> {
        let m: &Model = w.state;
        use Action::*;
        if !m.booted {
            return vec![Choice::exact(Open { fixture: (w.seed % 4) as u8 })];
        }
        if m.closing.is_some() {
            return vec![Choice::exact(Closing { dont_save: true }).weight(2), Choice::exact(Closing { dont_save: false }).weight(1)];
        }
        if let Some(kind) = &m.script {
            return if kind == "alert" {
                vec![Choice::exact(ScriptOk)]
            } else {
                vec![Choice::exact(ScriptOk).weight(2), Choice::exact(ScriptCancel)]
            };
        }
        if m.tabs.len() < 2 {
            let first = m.active_tab().and_then(|t| fixture_of(&t.path)).unwrap_or(0);
            let second = ((w.seed / 4 + 1) % 4) as u8;
            let second = if second == first { (second + 1) % 4 } else { second };
            return vec![Choice::exact(Open { fixture: second })];
        }
        let active = m.active_fixture();
        let mut c = Vec::new();
        // A Start tab: a file opened from it (Open…, a drop, a recent file's card), the tabs, or
        // another `+`, which keeps the one.
        if m.active_tab().is_some_and(|t| t.start) {
            for f in 0..4u8 {
                c.push(Choice::exact(StartOpen { fixture: f, card: false }).weight(4));
                c.push(Choice::exact(Open { fixture: f }).weight(1));
            }
            if let Some(&f) = m.recent.first() {
                c.push(Choice::exact(StartOpen { fixture: f, card: true }).weight(6));
            }
            c.push(Choice::exact(NewTab { key: true }).weight(1));
            c.push(Choice::exact(NewTab { key: false }).weight(1));
            if m.tabs.len() > 1 {
                let other = (m.active + 1) % m.tabs.len();
                c.push(Choice::exact(Activate { index: other as u8 }).weight(3));
                c.push(Choice::exact(ClickTab { index: other as u8 }).weight(2));
            }
            c.push(Choice::exact(Close { index: m.active as u8 }).weight(3));
            c.push(Choice::exact(Vertical).weight(1));
            c.push(Choice::exact(Idle).weight(1));
            c.push(Choice::exact(Shortcuts).weight(1));
            c.push(Choice::exact(AltTab).weight(1));
            return c;
        }
        // Opening a file that's already open brings its tab forward; it must not open a second.
        if let Some(f) = active {
            c.push(Choice::exact(Open { fixture: f }).weight(2));
        }
        // A field is being filled: type and commit, or leave it.
        if let Some(f) = m.form_focus {
            let field = m.last.tabs.get(m.active).and_then(|t| t.fields.get(f[1] as usize));
            let text = field.is_some_and(|f| f.kind == "text");
            if text {
                for t in ["7", "42", "150", "0"] {
                    c.push(Choice::exact(Type { text: t.into() }).weight(3));
                }
                c.push(Choice::exact(Commit).weight(8));
            } else {
                c.push(Choice::exact(Check).weight(6));
            }
            c.push(Choice::exact(Escape).weight(5));
            // The toolbar's Undo and Redo, pressed with the keys still in the field.
            if text && !m.undo.is_empty() {
                c.push(Choice::exact(HistoryButton { redo: false }).weight(4));
            }
            if text && !m.redo.is_empty() {
                c.push(Choice::exact(HistoryButton { redo: true }).weight(4));
            }
            // Closing a tab while a field has the keys: its value is unchanged, so it closes clean.
            if m.typing == m.values.get("qty").cloned().unwrap_or_default() {
                c.push(Choice::exact(Close { index: m.active as u8 }).weight(3));
            }
            return c;
        }
        // Tabs.
        if m.tabs.len() < 4 {
            for f in 0..4u8 {
                if m.tabs.iter().all(|t| fixture_of(&t.path) != Some(f)) {
                    c.push(Choice::exact(Open { fixture: f }).weight(4));
                }
            }
        }
        if m.tabs.len() > 1 {
            let other = (m.active + 1) % m.tabs.len();
            c.push(Choice::exact(Activate { index: other as u8 }).weight(5));
            c.push(Choice::exact(ClickTab { index: other as u8 }).weight(3));
            // With unsaved form changes in a tab behind, come back to it.
            if m.forms_dirty()
                && let Some(i) = m.tabs.iter().position(|t| fixture_of(&t.path) == Some(FORMS))
                && i != m.active
            {
                c.push(Choice::exact(Activate { index: i as u8 }).weight(8));
            }
        }
        let closing_now = active == Some(FORMS) && m.forms_dirty();
        c.push(Choice::exact(Close { index: m.active as u8 }).weight(if closing_now { 12 } else { 2 }));
        // The window's parts.
        if m.closing.is_none() && m.script.is_none() && !m.last.popup {
            c.push(Choice::exact(LargeIcons).weight(2));
        }
        c.push(Choice::exact(Sidebar).weight(3));
        c.push(Choice::exact(Panel { panel: 0 }).weight(3));
        c.push(Choice::exact(Panel { panel: 1 }).weight(3));
        c.push(Choice::exact(Notes).weight(3));
        c.push(Choice::exact(Ui).weight(5));
        c.push(Choice::exact(BurgerMenu).weight(4));
        c.push(Choice::exact(AltTab).weight(3));
        // Start tabs, the tab rail, idle time and the chords.
        c.push(Choice::exact(NewTab { key: true }).weight(3));
        c.push(Choice::exact(NewTab { key: false }).weight(3));
        c.push(Choice::exact(GroupNewTab).weight(2));
        c.push(Choice::exact(Vertical).weight(2));
        c.push(Choice::exact(Idle).weight(if m.forms_dirty() { 4 } else { 1 }));
        c.push(Choice::exact(Shortcuts).weight(1));
        if active == Some(LAYERS) {
            c.push(Choice::exact(Panel { panel: 2 }).weight(5));
            if m.last.tabs.get(m.active).is_some_and(|t| t.per_row == 1) {
                let rows = m.layers.as_ref().map(|l| l.rows.as_slice()).unwrap_or(&[]);
                for (i, row) in rows.iter().enumerate() {
                    if row.id.is_some() {
                        c.push(Choice::exact(Layer { row: i as u8 }).weight(if row.locked { 3 } else { 8 }));
                    }
                }
                c.push(Choice::exact(LayersReset).weight(4));
            }
        }
        if let Some(t) = m.last.tabs.get(m.active) {
            let n = t.pages.max(1);
            if t.zoom < 8.0 {
                c.push(Choice::exact(Zoom { up: true }).weight(3));
            }
            // Out at fit page lands back on fit page: only ask when a step can go down. A
            // locked column or spread zooms below its fit page.
            if t.zoom > 0.3 && (t.fit != "page" || (t.per_row_locked && t.per_row <= 2)) {
                c.push(Choice::exact(Zoom { up: false }).weight(3));
            }
            // The page layout's count: Auto, or a count the reader locks.
            c.push(Choice::exact(PagesPerRow { count: None }).weight(2));
            for count in [1u8, 2, 4, 8, 16] {
                c.push(Choice::exact(PagesPerRow { count: Some(count) }).weight(3));
            }
            c.push(Choice::exact(Fit { page: false }).weight(2));
            c.push(Choice::exact(Fit { page: true }).weight(2));
            c.push(Choice::exact(Wheel { dy: -180.0 }).weight(3));
            c.push(Choice::exact(Wheel { dy: 180.0 }).weight(3));
            c.push(Choice::exact(Scroll { dy: 240.0 }).weight(2));
            c.push(Choice::exact(Scroll { dy: -240.0 }).weight(2));
            let target = ((w.seed.wrapping_add(m.steps as u64)) % n as u64) as u8;
            // Pages shorter than the view can't be scrolled to the top one by one: Fit Page, or
            // a narrow column of small pages, shows several at once and Go to Page stays put.
            let movable = active.is_some_and(|f| t.zoom * SHORTEST[f as usize] > m.last.viewport[1]);
            if t.fit != "page" && movable && t.per_row == 1 {
                c.push(Choice::exact(GoTo { page: target }).weight(4));
                for which in 0..4u8 {
                    c.push(Choice::exact(Page { which }).weight(3));
                }
                c.push(Choice::exact(Jump { page: target }).weight(3));
                // multi.pdf's first page: an internal /GoTo, a /Named action and a /GoToR.
                // Clicking reads each, and the /GoTo is a page move Back can return from.
                if active == Some(MULTI) {
                    for kind in 0..3u8 {
                        c.push(Choice::exact(ClickLink { kind }).weight(3));
                    }
                    for row in 0..OUTLINE_PAGES.len() as u8 {
                        c.push(Choice::exact(Outline { row }).weight(3));
                    }
                }
            }
            if m.tabs.get(m.active).is_some_and(|t| !t.back.is_empty()) {
                c.push(Choice::exact(Back).weight(4));
            }
            if m.tabs.get(m.active).is_some_and(|t| !t.forward.is_empty()) {
                c.push(Choice::exact(Forward).weight(3));
            }
        }
        // The form.
        if active == Some(FORMS) {
            if m.last.tabs.get(m.active).is_some_and(|t| !t.fields.is_empty() && t.per_row < 4) {
                c.push(Choice::exact(Field { name: "qty".into() }).weight(6));
                c.push(Choice::exact(Check).weight(4));
                if m.script_count < 3 {
                    c.push(Choice::exact(Trigger).weight(4));
                    c.push(Choice::exact(Ask).weight(3));
                }
            }
            if !m.undo.is_empty() {
                c.push(Choice::exact(Undo).weight(10));
                if m.script.is_none() && m.closing.is_none() {
                    c.push(Choice::exact(HistoryButton { redo: false }).weight(6));
                }
            }
            if !m.redo.is_empty() {
                c.push(Choice::exact(Redo).weight(10));
                if m.script.is_none() && m.closing.is_none() {
                    c.push(Choice::exact(HistoryButton { redo: true }).weight(6));
                }
            }
        }
        c
    }

    fn act(&self, w: &mut World<'_, Model>, action: Action) -> Result<(), Failure> {
        w.state.steps = w.state.steps.wrapping_add(1);
        predict(w.state, &action)?;
        w.send(HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, Model>, sent: &Sent, reply: Value) -> Result<(), Failure> {
        let a: Action = sent.decode()?;
        let s: Snap = serde_json::from_value(reply).map_err(|e| fail("reply", e))?;
        // A click's pin holds on the page it landed on.
        if let (Action::Outline { .. }, Some((_, _, at))) = (&a, w.state.pin.as_mut()) {
            *at = s.tabs.get(s.active).map(|t| t.current);
        }
        // The first sight of a document's own data seeds the model.
        if let Some(l) = tab_of(w.state, &s, LAYERS).and_then(|t| t.layers.as_ref())
            && w.state.layers.is_none()
        {
            w.state.layers = Some(LayerM::from(l));
        }
        // The form's file as the trial wrote it, first seen.
        w.state.forms_disk.get_or_insert(s.forms_disk);
        verify(w.state, &a, &s)?;
        // Another tab or another page lets the pin go: the highlight follows the page again.
        if let Some((id, _, at)) = w.state.pin
            && s.tabs.get(s.active).is_none_or(|t| t.id != id || at != Some(t.current))
        {
            w.state.pin = None;
        }
        w.state.booted = true;
        w.state.last = s;
        Ok(())
    }

    fn check(&self, w: &World<'_, Model>) -> Result<(), Failure> {
        let live = w.snapshot(HOST).ok_or_else(|| fail("check", "the app has no snapshot"))?;
        let s: Snap = serde_json::from_value(live.clone()).map_err(|e| fail("check", e))?;
        verify_state(w.state, &s)?;
        Ok(())
    }
}

// ---- The host ---------------------------------------------------------------------------------

pub struct DesktopHost;

impl Host for DesktopHost {
    type App = Desktop;
    type Action = Action;
    type Reply = Snap;
    type Snap = Snap;

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, "desktop-ui")?;
        write_fixtures(&dir)?;
        Desktop::start(dir)
    }

    fn act(&self, app: &mut Desktop, action: Action, ctx: &HostCtx) -> Result<Snap, Failure> {
        let bug = ctx.bug.clone();
        let dir = app.dir.clone();
        app.run(move |rt| apply(rt, &action, bug.as_deref(), &dir)).map_err(|e| Failure::assert("desktop-ui", e))
    }

    fn observe(&self, app: &Desktop, _ctx: &HostCtx) -> Option<Snap> {
        app.run(|rt| Ok(snap(rt))).ok()
    }
}

// ---- A tab opened while another's pages move --------------------------------------------------

/// The layout a tab is opened into must not take a page's place from the tab it left
/// (`desktop-ui-tab-switch`): 8 pages per row on the deck, then the form opened and its first
/// field clicked at once, while the deck's pages are still moving to the grid. A page whose
/// subtree is keyed without its tab is the same element in the new view, and takes the moving
/// page's scale.
pub struct TabSwitch;

const HOST_SWITCH: &str = "desktop-ui-tab-switch";

impl Test for TabSwitch {
    type State = u8;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST_SWITCH.into(),
            description: Some("A tab opened while another tab's pages still move to a new layout: the new tab's page is drawn, and its field clicked, where the layout puts it".into()),
            max_steps: Some(4),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST_SWITCH, TabSwitchHost)
    }

    fn state(&self) -> u8 {
        0
    }

    fn choices(&self, w: &World<'_, u8>) -> Vec<Choice<Action>> {
        use Action::*;
        match *w.state {
            0 => vec![Choice::exact(Open { fixture: DECK })],
            1 => vec![Choice::exact(PagesPerRow { count: Some(8) })],
            2 => vec![Choice::exact(Open { fixture: FORMS })],
            3 => vec![Choice::exact(Field { name: "qty".into() })],
            _ => Vec::new(),
        }
    }

    fn act(&self, w: &mut World<'_, u8>, action: Action) -> Result<(), Failure> {
        w.send(HOST_SWITCH, action);
        *w.state += 1;
        Ok(())
    }
}

/// The switch test's own folder, so it never shares a trial's with `desktop-ui`.
pub struct TabSwitchHost;

impl Host for TabSwitchHost {
    type App = Desktop;
    type Action = Action;
    type Reply = Snap;
    type Snap = Snap;

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST_SWITCH)?;
        write_fixtures(&dir)?;
        Desktop::start(dir)
    }

    fn act(&self, app: &mut Desktop, action: Action, ctx: &HostCtx) -> Result<Snap, Failure> {
        DesktopHost.act(app, action, ctx)
    }

    fn observe(&self, app: &Desktop, ctx: &HostCtx) -> Option<Snap> {
        DesktopHost.observe(app, ctx)
    }
}

// ---- Reading mode Serif / Sans font resolution and switching -----------------------------------

const HOST_READING_FONTS: &str = "desktop-ui-reading-fonts";
const BUG_READING_FONTS: &str = "reading-fonts-no-serif-fallback";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ReadingFontAction {
    EnterRead,
    ExitRead,
    TogglePopover,
    SetFace { sans: bool },
    Resize { bigger: bool },
    SetTheme { theme: u8 },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ReadingFontSnap {
    reading: bool,
    aa_open: bool,
    sans: bool,
    step: i8,
    theme: u8,
    serif_gen: u8,
    resolved_body: String,
    resolved_sans: String,
    resolved_no_sys_body: String,
    resolved_no_sys_sans: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ReadingFontModel {
    reading: bool,
    aa_open: bool,
    sans: bool,
    step: i8,
    theme: u8,
    steps: usize,
}

pub struct ReadingFonts;

fn reading_font_snap(rt: &mut Rt, skip_bundled_serif: bool) -> Result<ReadingFontSnap, String> {
    let s = &rt.state;
    let st = reader_desktop::reading::style(s);
    let body_style = reader_desktop::reading::view::body(&st);
    let sans_style = reader_desktop::reading::view::body(&reader_desktop::reading::Style { sans: true, ..st });

    let mut live_ts = reader_desktop::rune::text::TextSystem::default();
    live_ts.follow_full_faces();
    let resolved_body = live_ts.resolved_family(body_style.family).ok_or("live body family unresolved")?;
    let resolved_sans = live_ts.resolved_family(sans_style.family).ok_or("live sans family unresolved")?;

    let mut no_sys_ts = reader_desktop::rune::text::TextSystem::with_config(
        reader_desktop::rune::text::FontConfig::new().system_fonts(false),
    );
    if !skip_bundled_serif && reader_desktop::reading::serif_gen() > 0 {
        for bytes in reader_ops::edit::text::bundled_serif_faces().into_iter().flatten() {
            no_sys_ts.add_font_bytes(bytes);
        }
    }
    let resolved_no_sys_body = no_sys_ts.resolved_family(body_style.family).ok_or("no-sys body family unresolved")?;
    let resolved_no_sys_sans = no_sys_ts.resolved_family(sans_style.family).ok_or("no-sys sans family unresolved")?;

    Ok(ReadingFontSnap {
        reading: reader_desktop::reading::active(s),
        aa_open: s.aa_open,
        sans: st.sans,
        step: st.step,
        theme: reader_desktop::reading::Theme::ALL.iter().position(|t| *t == st.theme).unwrap_or(0) as u8,
        serif_gen: if skip_bundled_serif { 0 } else { reader_desktop::reading::serif_gen() },
        resolved_body,
        resolved_sans,
        resolved_no_sys_body,
        resolved_no_sys_sans,
    })
}

fn apply_reading_font(rt: &mut Rt, action: &ReadingFontAction, skip_bundled_serif: bool) -> Result<ReadingFontSnap, String> {
    match action {
        ReadingFontAction::EnterRead => {
            if !reader_desktop::reading::active(&rt.state) {
                reader_desktop::reading::toggle(&mut rt.state);
            }
            settle(rt);
        }
        ReadingFontAction::ExitRead => {
            if reader_desktop::reading::active(&rt.state) {
                reader_desktop::reading::toggle(&mut rt.state);
            }
            rt.state.aa_open = false;
            settle(rt);
        }
        ReadingFontAction::TogglePopover => {
            rt.state.aa_open = !rt.state.aa_open;
            settle(rt);
        }
        ReadingFontAction::SetFace { sans } => {
            reader_desktop::reading::set_sans(&mut rt.state, *sans);
            settle(rt);
        }
        ReadingFontAction::Resize { bigger } => {
            if *bigger {
                reader_desktop::reading::bigger(&mut rt.state);
            } else {
                reader_desktop::reading::smaller(&mut rt.state);
            }
            settle(rt);
        }
        ReadingFontAction::SetTheme { theme } => {
            let t = reader_desktop::reading::Theme::ALL[(*theme as usize).min(3)];
            reader_desktop::reading::set_theme(&mut rt.state, t);
            settle(rt);
        }
    }
    reading_font_snap(rt, skip_bundled_serif)
}

pub struct ReadingFontsHost;

impl Host for ReadingFontsHost {
    type App = Desktop;
    type Action = ReadingFontAction;
    type Reply = ReadingFontSnap;
    type Snap = ReadingFontSnap;

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST_READING_FONTS)?;
        write_fixtures(&dir)?;
        let desktop = Desktop::start(dir.clone())?;
        let path = dir.join(name(MULTI));
        desktop.run(move |rt| {
            // Reset process-wide reading prefs between trials so every trial starts from defaults.
            reader_desktop::reading::set_sans(&mut rt.state, false);
            reader_desktop::reading::set_theme(&mut rt.state, reader_desktop::reading::Theme::Auto);
            while reader_desktop::reading::style(&rt.state).step > 0 {
                reader_desktop::reading::smaller(&mut rt.state);
            }
            while reader_desktop::reading::style(&rt.state).step < 0 {
                reader_desktop::reading::bigger(&mut rt.state);
            }
            rt.state.open_path(path);
            settle(rt);
            Ok(snap(rt))
        }).map_err(|e| Failure::assert(HOST_READING_FONTS, e))?;
        Ok(desktop)
    }

    fn act(&self, app: &mut Desktop, action: ReadingFontAction, ctx: &HostCtx) -> Result<ReadingFontSnap, Failure> {
        let skip = ctx.bug.as_deref() == Some(BUG_READING_FONTS);
        app.run(move |rt| {
            apply_reading_font(rt, &action, skip)?;
            Ok(snap(rt))
        }).map_err(|e| Failure::assert(HOST_READING_FONTS, e))?;
        let (tx, rx) = channel();
        app.tx.send(Cmd::Run(Box::new(move |rt| {
            let _ = tx.send(reading_font_snap(rt, skip));
            Ok(snap(rt))
        }), channel().0)).map_err(|_| Failure::assert(HOST_READING_FONTS, "thread gone"))?;
        rx.recv().map_err(|_| Failure::assert(HOST_READING_FONTS, "reply dropped"))?
            .map_err(|e| Failure::assert(HOST_READING_FONTS, e))
    }

    fn observe(&self, app: &Desktop, ctx: &HostCtx) -> Option<ReadingFontSnap> {
        let skip = ctx.bug.as_deref() == Some(BUG_READING_FONTS);
        let (tx, rx) = channel();
        app.tx.send(Cmd::Run(Box::new(move |rt| {
            let _ = tx.send(reading_font_snap(rt, skip));
            Ok(snap(rt))
        }), channel().0)).ok()?;
        rx.recv().ok()?.ok()
    }
}

impl Test for ReadingFonts {
    type State = ReadingFontModel;
    type Action = ReadingFontAction;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST_READING_FONTS.into(),
            description: Some("Reading mode toggles cleanly between distinct Serif and Sans faces, including without OS system fonts (browser build)".into()),
            max_steps: Some(16),
            bug: Some(BUG_READING_FONTS.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST_READING_FONTS, ReadingFontsHost)
    }

    fn state(&self) -> ReadingFontModel {
        ReadingFontModel::default()
    }

    fn choices(&self, w: &World<'_, ReadingFontModel>) -> Vec<Choice<ReadingFontAction>> {
        use ReadingFontAction::*;
        let m = &*w.state;
        if !m.reading {
            return vec![Choice::exact(EnterRead)];
        }
        let mut c = vec![
            Choice::exact(SetFace { sans: false }).weight(6),
            Choice::exact(SetFace { sans: true }).weight(6),
            Choice::exact(TogglePopover).weight(3),
            Choice::exact(Resize { bigger: true }).weight(2),
            Choice::exact(Resize { bigger: false }).weight(2),
            Choice::exact(ExitRead).weight(2),
        ];
        for theme in 0..4u8 {
            c.push(Choice::exact(SetTheme { theme }).weight(1));
        }
        c
    }

    fn act(&self, w: &mut World<'_, ReadingFontModel>, action: ReadingFontAction) -> Result<(), Failure> {
        let m = &mut *w.state;
        m.steps += 1;
        match &action {
            ReadingFontAction::EnterRead => m.reading = true,
            ReadingFontAction::ExitRead => {
                m.reading = false;
                m.aa_open = false;
            }
            ReadingFontAction::TogglePopover => m.aa_open = !m.aa_open,
            ReadingFontAction::SetFace { sans } => m.sans = *sans,
            ReadingFontAction::Resize { bigger } => {
                let d = if *bigger { 1 } else { -1 };
                m.step = (m.step + d).clamp(*reader_desktop::reading::STEPS.start(), *reader_desktop::reading::STEPS.end());
            }
            ReadingFontAction::SetTheme { theme } => m.theme = *theme,
        }
        w.send(HOST_READING_FONTS, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, ReadingFontModel>, _sent: &Sent, reply: Value) -> Result<(), Failure> {
        let s: ReadingFontSnap = serde_json::from_value(reply).map_err(|e| fail("reading-fonts/reply", e))?;
        let m = &*w.state;
        if s.reading != m.reading || s.aa_open != m.aa_open || s.sans != m.sans || s.step != m.step || s.theme != m.theme {
            return Err(fail("reading-fonts/state", format!("model={m:?} got={s:?}")));
        }
        if s.reading {
            if s.sans {
                if s.resolved_body != "Inter" || s.resolved_no_sys_body != "Inter" {
                    return Err(fail("reading-fonts/sans", format!("Sans must resolve to Inter, got live={} no_sys={}", s.resolved_body, s.resolved_no_sys_body)));
                }
            } else {
                if s.serif_gen < 4 {
                    return Err(fail("reading-fonts/serif-register", format!("expected 4 bundled serif faces registered, got {}", s.serif_gen)));
                }
                if s.resolved_body == s.resolved_sans {
                    return Err(fail("reading-fonts/live-distinct", format!("Serif collapsed into Sans ({})", s.resolved_body)));
                }
                if s.resolved_no_sys_body != "Caladea" || s.resolved_no_sys_body == s.resolved_no_sys_sans {
                    return Err(fail("reading-fonts/no-sys-serif", format!("Without system fonts, Serif must resolve to Caladea (got {}, sans={})", s.resolved_no_sys_body, s.resolved_no_sys_sans)));
                }
            }
        }
        Ok(())
    }
}

// The CPU pages a browser uses. Observe Rune texture identities both immediately
// after an edit (before the renderer drains) and once the exact DPR tiles land.
const HOST_TILES: &str = "desktop-ui-tiles";
const BUG_TILES: &str = "desktop-ui-tiles-drop";
pub struct TilePreservation;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum TileAction { Highlight, Underline, Strike, Ink, Note }

fn visible_tiles(s: &App, page: usize, settled: bool) -> Result<Vec<Option<(u64, u64)>>, String> {
    let tab = s.tab().ok_or("missing tab")?;
    let doc = tab.doc.as_ref().ok_or("missing document")?;
    let v = &tab.view;
    let view = reader_core::Rect::from_xywh(v.scroll[0], v.scroll[1], s.viewport[0], s.viewport[1]);
    let plan = reader_desktop::tiles::plan(doc, &v.layout, v.scroll, s.viewport, s.scale);
    let mut out = Vec::new();
    let mut provisional = None;
    for k in plan.tiles.iter().filter(|k| k.page as usize == page && reader_desktop::tiles::meets(k, v.layout.page_rect(page), &view, s.scale)) {
        let tile = s.tiles.get(k).ok_or_else(|| format!("page {page} (settled={settled}) lost visible tile {k:?}"))?;
        if settled && tile.provisional {
            return Err(format!("page {page} never reached target resolution"));
        }
        if provisional.replace(tile.provisional).is_some_and(|old| old != tile.provisional) {
            return Err(format!("page {page} mixed two revisions"));
        }
        out.push(tile.px.as_ref().map(|p| p.signature()));
    }
    if out.is_empty() {
        return Err(format!("fixture page {page} outside viewport"));
    }
    Ok(out)
}

fn finish_tiles(s: &mut App) -> Result<(), String> {
    reader_desktop::tiles::sync(s);
    if !s.renderer.wait_idle(std::time::Duration::from_secs(10)) {
        return Err("renderer did not drain".into());
    }
    reader_desktop::tiles::sync(s);
    Ok(())
}

impl Host for TilePreservation {
    type App = Desktop;
    type Action = TileAction;
    type Reply = ();
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST_TILES)?;
        write_fixtures(&dir)?;
        let app = Desktop::start(dir.clone())?;
        app.run(move |rt| {
            rt.set_viewport(WINDOW, 2.);
            rt.state.open_path(dir.join(name(MULTI)));
            settle(rt);
            rt.state.set_zoom(0.78, None);
            rt.state.scroll_by(0., -10000.);
            settle(rt);
            finish_tiles(&mut rt.state)?;
            // Observe each edit before its replacement pixels are available.
            rt.state.settle = true;
            Ok(snap(rt))
        }).map_err(|e| Failure::assert(HOST_TILES, e))?;
        Ok(app)
    }

    fn act(&self, app: &mut Desktop, action: TileAction, ctx: &HostCtx) -> Result<(), Failure> {
        use reader_ops::edit::{Op, annots::{self, Markup, Shape}};
        let planted = ctx.bug.as_deref() == Some(BUG_TILES);
        app.run(move |rt| {
            let rect = vec![[30., 255., 376., 285.]];
            let shape = match action {
                TileAction::Highlight => Shape::Highlight(rect),
                TileAction::Underline => Shape::Underline(rect),
                TileAction::Strike => Shape::StrikeOut(rect),
                TileAction::Ink => Shape::Ink(vec![vec![[32., 270.], [367., 280.]]]),
                TileAction::Note => Shape::Note([140., 140.]),
            };
            let s = &mut rt.state;
            let other = visible_tiles(s, 1, true)?;
            visible_tiles(s, 0, true)?;
            let (id, date) = annots::stamp();
            let markup = Markup { shape, contents: Some("Remark".into()), ..Default::default() };
            edit::apply(s, Op::AddMarkup { page: 0, markup, id, date }).ok_or("markup failed")?;
            if planted {
                s.tiles.retain(|k, _| k.page != 1);
            }
            for op in 0..3 {
                match op {
                    1 => edit::undo(s),
                    2 => edit::redo(s),
                    _ => {}
                }
                for settled in [false, true] {
                    if settled {
                        finish_tiles(s)?;
                    }
                    visible_tiles(s, 0, settled)?;
                    if visible_tiles(s, 1, true).map_err(|e| format!("step {op} settled={settled}: {e}"))? != other {
                        return Err(format!("{action:?} step {op}: untouched page reuploaded"));
                    }
                }
            }
            Ok(snap(rt))
        }).map(drop).map_err(|e| Failure::assert(HOST_TILES, e))
    }
}

impl Test for TilePreservation {
    type State = usize;
    type Action = TileAction;

    fn info(&self) -> TestInfo {
        TestInfo { id: HOST_TILES.into(), max_steps: Some(4), bug: Some(BUG_TILES.into()), ..Default::default() }
    }
    fn hosts(&self) -> Hosts { Hosts::new().host(HOST_TILES, TilePreservation) }
    fn state(&self) -> usize { 0 }
    fn choices(&self, _: &World<'_, usize>) -> Vec<Choice<TileAction>> {
        use TileAction::*;
        [Highlight, Underline, Strike, Ink, Note].into_iter().map(Choice::exact).collect()
    }
    fn act(&self, w: &mut World<'_, usize>, action: TileAction) -> Result<(), Failure> {
        *w.state += 1;
        w.send(HOST_TILES, action);
        Ok(())
    }
}

// Split-screen zoom & scroll clipping invariant across side-by-side and stacked layouts,
// synced and unsynced scrolling, both panes zoomed, and mixed Light/Night page themes.
const HOST_SPLIT_CLIP: &str = "desktop-split-clip";
const BUG_SPLIT_CLIP: &str = "desktop-split-clip-leak";
pub struct SplitClip;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum SplitClipAction {
    ToggleStacked,
    Focus(u8),
    ToggleSync,
    ZoomIn,
    ZoomOut,
    Pan(i16, i16),
    ToggleNight,
    SwapSides,
    SetScale(u8),
    SetRatio(u8),
    SameDocSplit,
}

fn rect_contains(outer: [f32; 4], inner: [f32; 4]) -> bool {
    const TOL: f32 = 1.0;
    inner[0] >= outer[0] - TOL
        && inner[1] >= outer[1] - TOL
        && inner[2] <= outer[2] + TOL
        && inner[3] <= outer[3] + TOL
}

fn rect_approx_eq(a: [f32; 4], b: [f32; 4]) -> bool {
    (0..4).all(|i| (a[i] - b[i]).abs() <= 2.0)
}

fn check_split_clip(rt: &Rt, planted: bool) -> Result<(), String> {
    let sp = rt.state.split.as_ref().ok_or("split closed unexpectedly")?;
    let stacked = sp.stacked;
    let vp0 = rt.presented("viewport-0").ok_or("missing viewport-0")?.0;
    let vp1 = rt.presented("viewport-1").ok_or("missing viewport-1")?.0;
    let line = rt.presented("split-line").ok_or("missing split-line")?.0;
    let head0 = rt.presented("pane-head-0").ok_or("missing pane-head-0")?.0;
    let head1 = rt.presented("pane-head-1").ok_or("missing pane-head-1")?.0;
    if vp0[2] <= 0.0 || vp0[3] <= 0.0 || vp1[2] <= 0.0 || vp1[3] <= 0.0 {
        return Err(format!("degenerate split viewports: vp0={vp0:?} vp1={vp1:?}"));
    }
    if stacked {
        if vp0[1] < head0[1] + head0[3] - 0.5 || vp0[1] + vp0[3] > line[1] + 0.5 {
            return Err(format!("stacked viewport-0 {vp0:?} overlaps header {head0:?} or divider {line:?}"));
        }
        if head1[1] < line[1] + line[3] - 0.5 || vp1[1] < head1[1] + head1[3] - 0.5 {
            return Err(format!("stacked viewport-1 {vp1:?} overlaps header {head1:?} or divider {line:?}"));
        }
    } else {
        if vp0[0] + vp0[2] > line[0] + 0.5 || vp1[0] < line[0] + line[2] - 0.5 {
            return Err(format!("side-by-side viewports vp0={vp0:?} vp1={vp1:?} cross divider {line:?}"));
        }
        if vp0[1] < head0[1] + head0[3] - 0.5 || vp1[1] < head1[1] + head1[3] - 0.5 {
            return Err(format!("side-by-side viewports overlap pane headers head0={head0:?} head1={head1:?}"));
        }
    }
    let scale = rt.state.scale;
    let to_px = |r: [f32; 4]| [r[0] * scale, r[1] * scale, (r[0] + r[2]) * scale, (r[1] + r[3]) * scale];
    let b0 = to_px(vp0);
    let b1 = to_px(vp1);
    let vp0_rect = [b0[0], b0[1], b0[2] - b0[0], b0[3] - b0[1]];
    let vp1_rect = [b1[0], b1[1], b1[2] - b1[0], b1[3] - b1[1]];
    // Rounded pixel partitions matching Placement::visible and Presenter must be strictly disjoint.
    let p0 = b0.map(f32::round);
    let p1 = b1.map(f32::round);
    if !(p0[2] <= p1[0] || p1[2] <= p0[0] || p0[3] <= p1[1] || p1[3] <= p0[1]) {
        return Err(format!("rounded GPU clip partitions overlap: p0={p0:?} p1={p1:?}"));
    }
    let first_vp_idx = rt
        .instances
        .iter()
        .position(|inst| {
            inst.params[1] == reader_desktop::rune::render::KIND_RECT
                && (rect_approx_eq(inst.rect, vp0_rect) || rect_approx_eq(inst.rect, vp1_rect))
        })
        .ok_or("missing viewport backdrop instance")?;
    let mut page_instances = 0usize;
    for (idx, inst) in rt.instances.iter().enumerate() {
        let kind = inst.params[1];
        let is_media = kind == reader_desktop::rune::render::KIND_IMAGE || kind == reader_desktop::rune::render::KIND_EFFECT;
        // Identify page/solid-tile KIND_RECTs purely by paint order after the first viewport
        // backdrop and geometry (never pre-filtering on inst.clip, so an unclipped page rect
        // still fails the containment check below).
        let is_vp_backdrop = rect_approx_eq(inst.rect, vp0_rect) || rect_approx_eq(inst.rect, vp1_rect);
        let in_y0 = inst.rect[1] + inst.rect[3] > b0[1] && inst.rect[1] < b0[3];
        let in_y1 = inst.rect[1] + inst.rect[3] > b1[1] && inst.rect[1] < b1[3];
        let in_x0 = inst.rect[0] + inst.rect[2] > b0[0] && inst.rect[0] < b0[2];
        let in_x1 = inst.rect[0] + inst.rect[2] > b1[0] && inst.rect[0] < b1[2];
        let hits_viewport = (in_x0 && in_y0) || (in_x1 && in_y1);
        let is_page_rect = idx > first_vp_idx
            && kind == reader_desktop::rune::render::KIND_RECT
            && !is_vp_backdrop
            && hits_viewport
            && inst.rect[2] > 64.0
            && inst.rect[3] > 64.0;
        if (!is_media && !is_page_rect) || !hits_viewport {
            continue;
        }
        let clip = if planted { [-1e6, -1e6, 1e6, 1e6] } else { inst.clip };
        page_instances += 1;
        let inside_0 = rect_contains(b0, clip);
        let inside_1 = rect_contains(b1, clip);
        if !inside_0 && !inside_1 {
            return Err(format!("instance kind={kind} rect={:?} clip={clip:?} escaped both split viewports b0={b0:?} b1={b1:?}", inst.rect));
        }
        if inside_0 && inside_1 {
            return Err(format!("clip {clip:?} matched both disjoint split viewports b0={b0:?} b1={b1:?}"));
        }
    }
    if page_instances == 0 {
        return Err("expected page instances in split view".into());
    }
    Ok(())
}

impl Host for SplitClip {
    type App = Desktop;
    type Action = SplitClipAction;
    type Reply = ();
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST_SPLIT_CLIP)?;
        write_fixtures(&dir)?;
        let app = Desktop::start(dir.clone())?;
        let planted = ctx.bug.as_deref() == Some(BUG_SPLIT_CLIP);
        app.run(move |rt| {
            rt.set_viewport(WINDOW, 2.0);
            rt.state.scale = 2.0;
            rt.state.open_path(dir.join(name(MULTI)));
            rt.state.open_path(dir.join(name(DECK)));
            settle(rt);
            let left_id = rt.state.tabs[0].id;
            reader_desktop::split::open_with(&mut rt.state, left_id);
            settle(rt);
            rt.state.set_zoom(3.0, None);
            settle(rt);
            finish_tiles(&mut rt.state)?;
            settle(rt);
            check_split_clip(rt, planted)?;
            Ok(snap(rt))
        })
        .map_err(|e| Failure::assert(HOST_SPLIT_CLIP, e))?;
        Ok(app)
    }

    fn act(&self, app: &mut Desktop, action: SplitClipAction, ctx: &HostCtx) -> Result<(), Failure> {
        let planted = ctx.bug.as_deref() == Some(BUG_SPLIT_CLIP);
        app.run(move |rt| {
            match action {
                SplitClipAction::ToggleStacked => reader_desktop::split::toggle_stacked(&mut rt.state),
                SplitClipAction::Focus(side) => reader_desktop::split::focus(&mut rt.state, side as usize),
                SplitClipAction::ToggleSync => reader_desktop::split::toggle_sync(&mut rt.state),
                SplitClipAction::ZoomIn => {
                    let z = rt.state.tab().map_or(1.0, |t| t.view.zoom());
                    rt.state.set_zoom((z * 1.5).min(6.0), None);
                }
                SplitClipAction::ZoomOut => {
                    let z = rt.state.tab().map_or(1.0, |t| t.view.zoom());
                    rt.state.set_zoom((z / 1.5).max(0.5), None);
                }
                SplitClipAction::Pan(dx, dy) => {
                    let _ = rt.state.pan(dx as f32, dy as f32);
                }
                SplitClipAction::ToggleNight => {
                    let active = rt.state.active;
                    let dark = !rt.state.dark_pages();
                    rt.state.set_dark_pages(active, dark);
                }
                SplitClipAction::SwapSides => reader_desktop::split::swap_sides(&mut rt.state),
                SplitClipAction::SetScale(which) => {
                    let scale = [1.0, 1.25, 1.5, 1.75, 2.0][(which as usize) % 5];
                    rt.set_viewport(WINDOW, scale);
                    rt.state.scale = scale;
                    rt.state.relayout();
                }
                SplitClipAction::SetRatio(which) => {
                    let ratio = [0.35, 0.5, 0.65][(which as usize) % 3];
                    if let Some(sp) = &mut rt.state.split {
                        sp.ratio = ratio;
                    }
                    reader_desktop::split::arrange(&mut rt.state);
                }
                SplitClipAction::SameDocSplit => {
                    reader_desktop::split::separate(&mut rt.state);
                    reader_desktop::split::toggle(&mut rt.state);
                    reader_desktop::split::pick_this(&mut rt.state);
                }
            }
            settle(rt);
            finish_tiles(&mut rt.state)?;
            settle(rt);
            check_split_clip(rt, planted)?;
            Ok(snap(rt))
        })
        .map(drop)
        .map_err(|e| Failure::assert(HOST_SPLIT_CLIP, e))
    }
}

impl Test for SplitClip {
    type State = usize;
    type Action = SplitClipAction;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST_SPLIT_CLIP.into(),
            description: Some("Split-screen zoom and pan stay strictly clipped to each pane in side-by-side and stacked layouts, synced and unsynced, across Light and Night themes".into()),
            max_steps: Some(12),
            bug: Some(BUG_SPLIT_CLIP.into()),
            ..Default::default()
        }
    }
    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST_SPLIT_CLIP, SplitClip)
    }
    fn state(&self) -> usize {
        0
    }
    fn choices(&self, _: &World<'_, usize>) -> Vec<Choice<SplitClipAction>> {
        use SplitClipAction::*;
        vec![
            Choice::exact(ToggleStacked).weight(3),
            Choice::exact(Focus(0)).weight(2),
            Choice::exact(Focus(1)).weight(2),
            Choice::exact(ToggleSync).weight(3),
            Choice::exact(ZoomIn).weight(5),
            Choice::exact(ZoomOut).weight(2),
            Choice::exact(Pan(1, 1)).weight(4),
            Choice::exact(Pan(-80, 40)).weight(4),
            Choice::exact(Pan(80, -40)).weight(4),
            Choice::exact(ToggleNight).weight(3),
            Choice::exact(SwapSides).weight(2),
            Choice::exact(SetScale(0)).weight(1),
            Choice::exact(SetScale(1)).weight(2),
            Choice::exact(SetScale(2)).weight(2),
            Choice::exact(SetScale(3)).weight(2),
            Choice::exact(SetScale(4)).weight(1),
            Choice::exact(SetRatio(0)).weight(2),
            Choice::exact(SetRatio(1)).weight(2),
            Choice::exact(SetRatio(2)).weight(2),
            Choice::exact(SameDocSplit).weight(2),
        ]
    }
    fn act(&self, w: &mut World<'_, usize>, action: SplitClipAction) -> Result<(), Failure> {
        *w.state += 1;
        w.send(HOST_SPLIT_CLIP, action);
        Ok(())
    }
}

mod autosave;
mod image_paste;
mod launch_prefs;
mod markup_ux;
mod ocr_page;
mod outline_picks;
mod page_frames;
mod print_orientation;
mod page_output;
mod present_frame;
mod scripted_tabs;
mod signatures;
pub mod synctex;
mod wheel_glide;

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(DesktopUi), Box::new(ocr_page::OcrPage), Box::new(print_orientation::Printing), Box::new(page_output::Output), Box::new(page_frames::PageFrames), Box::new(present_frame::PresentFrame), Box::new(signatures::Signatures), Box::new(TabSwitch), Box::new(ReadingFonts), Box::new(TilePreservation), Box::new(SplitClip), Box::new(image_paste::ImagePaste), Box::new(launch_prefs::LaunchPrefs), Box::new(outline_picks::OutlinePicks), Box::new(wheel_glide::WheelGlide), Box::new(autosave::AutoSave), Box::new(markup_ux::MarkupUx), Box::new(scripted_tabs::ScriptedTabs), Box::new(synctex::SyncTex)]
}
