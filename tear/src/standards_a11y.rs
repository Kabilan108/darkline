//! Standards and accessibility suites: the Inspector's standards report and accessibility
//! repair on an untagged two-page fixture and a falsely tagged PDF/UA-1 claim, plus the real
//! desktop app's Properties Standards row, Findings, Repair and Undo through Rune's headless
//! runtime.

use crate::common;
use reader_core::{CancelToken, Document};
use reader_desktop::app::App;
use reader_desktop::edit::accessibility::{self, Pane};
use reader_desktop::edit::document::{self, PropsTab, Which};
use reader_desktop::rune::{Env, Runtime, Tx};
use reader_ops::Bytes;
use reader_ops::edit::accessibility::{AccessibilityRepairSpec, FigureAltFix, FigureFix};
use reader_ops::edit::{self, EditDoc, Op, SaveOptions};
use reader_ops::inspect::{CheckStatus, Inspector, StandardsReport};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World, expect_eq};

const A11Y_HOST: &str = "standards-a11y";
const A11Y_BUG: &str = "a11y-skip-mark-tagged";
const UI_HOST: &str = "standards-desktop-ui";
const WINDOW: (f32, f32) = (1180.0, 860.0);
const FRAME: f64 = 1.0 / 60.0;
const ALT_TEXT: &str = "Chart showing growth";

// ---- Synthetic PDF fixtures ---------------------------------------------------------------------

struct Pdf {
    objs: Vec<Vec<u8>>,
}

impl Pdf {
    fn new() -> Pdf {
        Pdf { objs: Vec::new() }
    }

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

fn stream_bytes(dict: &str, body: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", body.len()).into_bytes();
    out.extend_from_slice(body);
    out.extend_from_slice(b"\nendstream");
    out
}

/// Two untagged pages with text, a painted rectangle, a link and an image; no /MarkInfo,
/// /StructTreeRoot, /Tabs, /Lang or /Title.
fn untagged_fixture() -> Vec<u8> {
    let page_one = b"BT /F1 12 Tf 20 350 Td (Annual Report Page One) Tj ET 20 200 80 40 re S";
    let page_two = b"BT /F1 12 Tf 20 350 Td (Page Two Content) Tj ET q 20 0 0 20 30 60 cm /Im1 Do Q";
    let mut p = Pdf::new();
    p.str(1, "<< /Type /Catalog /Pages 2 0 R >>");
    p.str(2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 300 400] >>");
    p.str(
        3,
        "<< /Type /Page /Parent 2 0 R /Contents 5 0 R /Resources << /Font << /F1 9 0 R >> >> /Annots [8 0 R] >>",
    );
    p.str(
        4,
        "<< /Type /Page /Parent 2 0 R /Contents 6 0 R /Resources << /Font << /F1 9 0 R >> /XObject << /Im1 10 0 R >> >> >>",
    );
    p.set(5, stream_bytes("", page_one));
    p.set(6, stream_bytes("", page_two));
    p.str(
        8,
        "<< /Type /Annot /Subtype /Link /Rect [20 300 200 320] /P 3 0 R /Border [0 0 0] /A << /S /URI /URI (https://example.com/report) >> >>",
    );
    p.str(9, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    p.set(
        10,
        stream_bytes(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8",
            &[128],
        ),
    );
    p.finish()
}

/// A PDF/UA-1 claim with /MarkInfo /Marked true and a structure tree, carrying unmarked content
/// outside /Artifact or MCID, a /Figure without /Alt and a skipped H1 -> H3 heading.
fn trap_fixture() -> Vec<u8> {
    let content = b"/P << /MCID 0 >> BDC\nBT /F1 12 Tf 20 350 Td (Top Heading) Tj ET\nEMC\n/P << /MCID 1 >> BDC\nBT /F1 12 Tf 20 320 Td (Sub Heading) Tj ET\nEMC\n/Figure << /MCID 2 >> BDC\n20 150 80 60 re S\nEMC\nBT /F1 12 Tf 20 50 Td (Unmarked text) Tj ET\n10 10 20 20 re f";
    let xmp = b"<?xpacket begin=\"\xEF\xBB\xBF\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n<rdf:Description rdf:about=\"\" xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\">\n<pdfuaid:part>1</pdfuaid:part>\n</rdf:Description>\n</rdf:RDF>\n<?xpacket end=\"w\"?>";
    let mut p = Pdf::new();
    p.str(
        1,
        "<< /Type /Catalog /Pages 2 0 R /MarkInfo << /Marked true >> /StructTreeRoot 6 0 R /Metadata 11 0 R /Lang (en-US) /ViewerPreferences << /DisplayDocTitle true >> >>",
    );
    p.str(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>");
    p.str(
        3,
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Tabs /S /Resources << /Font << /F1 5 0 R >> >> >>",
    );
    p.set(4, stream_bytes("", content));
    p.str(5, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    p.str(6, "<< /Type /StructTreeRoot /K [7 0 R] >>");
    p.str(7, "<< /Type /StructElem /S /Document /P 6 0 R /K [8 0 R 9 0 R 10 0 R] >>");
    p.str(8, "<< /Type /StructElem /S /H1 /P 7 0 R /Pg 3 0 R /K 0 >>");
    p.str(9, "<< /Type /StructElem /S /H3 /P 7 0 R /Pg 3 0 R /K 1 >>");
    p.str(10, "<< /Type /StructElem /S /Figure /P 7 0 R /Pg 3 0 R /K 2 >>");
    p.set(11, stream_bytes("/Type /Metadata /Subtype /XML", xmp));
    p.finish()
}

// ---- Standards report observation -------------------------------------------------------------

fn status_name(status: CheckStatus) -> String {
    match status {
        CheckStatus::Pass => "pass",
        CheckStatus::Fail => "fail",
        CheckStatus::Warn => "warn",
        CheckStatus::Info => "info",
        CheckStatus::NotApplicable => "not_applicable",
        CheckStatus::Review => "review",
    }
    .to_string()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReportObs {
    pub pass_count: usize,
    pub fail_count: usize,
    pub warn_count: usize,
    pub review_count: usize,
    pub checks: Vec<(String, String)>,
    pub tagged_marked: bool,
    pub has_struct_tree: bool,
    pub display_doc_title: bool,
    pub doc_title: Option<String>,
    pub catalog_lang: Option<String>,
    pub lang_coverage_pct: u8,
    pub output_intent: Option<String>,
    pub accessibility_permitted: bool,
    pub unembedded_fonts: usize,
    pub missing_tounicode_fonts: usize,
    pub pages_bad_tabs: Vec<usize>,
    pub untagged_content_pages: Vec<usize>,
    pub untagged_text_runs: usize,
    pub untagged_artifact_ops: usize,
    pub orphan_mcid_count: usize,
    pub headings: Vec<(u8, Option<u8>)>,
    pub skipped_heading_count: usize,
    pub figures_total: usize,
    pub figures_missing_alt: usize,
    pub tables_total: usize,
    pub tables_without_th: usize,
    pub lists_total: usize,
    pub links_total: usize,
    pub links_missing_desc: usize,
    pub links_unlinked: usize,
    pub forms_total: usize,
    pub forms_missing_tu: usize,
    pub forms_unlinked: usize,
    pub claims_pdfua: Option<String>,
    pub claims_pdfa: Option<String>,
    pub xmp_present: bool,
    pub pdf_version: String,
}

impl ReportObs {
    fn from_report(report: &StandardsReport) -> ReportObs {
        ReportObs {
            pass_count: report.pass_count,
            fail_count: report.fail_count,
            warn_count: report.warn_count,
            review_count: report.review_count,
            checks: report.checks.iter().map(|c| (c.id.clone(), status_name(c.status))).collect(),
            tagged_marked: report.tagged_marked,
            has_struct_tree: report.has_struct_tree,
            display_doc_title: report.display_doc_title,
            doc_title: report.doc_title.clone(),
            catalog_lang: report.catalog_lang.clone(),
            lang_coverage_pct: report.lang_coverage_pct,
            output_intent: report.output_intent.clone(),
            accessibility_permitted: report.accessibility_permitted,
            unembedded_fonts: report.unembedded_fonts,
            missing_tounicode_fonts: report.missing_tounicode_fonts,
            pages_bad_tabs: report.pages_bad_tabs.clone(),
            untagged_content_pages: report.untagged_content_pages.clone(),
            untagged_text_runs: report.untagged_text_runs,
            untagged_artifact_ops: report.untagged_artifact_ops,
            orphan_mcid_count: report.orphan_mcid_count,
            headings: report.headings.iter().map(|h| (h.level, h.skipped_from)).collect(),
            skipped_heading_count: report.skipped_heading_count,
            figures_total: report.figures_total,
            figures_missing_alt: report.figures_missing_alt.len(),
            tables_total: report.tables_total,
            tables_without_th: report.tables_without_th,
            lists_total: report.lists_total,
            links_total: report.links_total,
            links_missing_desc: report.links_missing_desc,
            links_unlinked: report.links_unlinked,
            forms_total: report.forms_total,
            forms_missing_tu: report.forms_missing_tu,
            forms_unlinked: report.forms_unlinked,
            claims_pdfua: report.claims.pdfua.clone(),
            claims_pdfa: report.claims.pdfa.clone(),
            xmp_present: report.claims.xmp_present,
            pdf_version: report.claims.pdf_version.clone(),
        }
    }
}

fn report_of(insp: &Inspector) -> Result<StandardsReport, Failure> {
    let report = common::ok("a11y-standards", insp.standards(&CancelToken::new()))?
        .ok_or_else(|| Failure::assert("a11y-standards", "Inspector::standards returned None (cancelled)"))?;
    Ok(report)
}

fn save_bytes(doc: &EditDoc) -> Result<Vec<u8>, Failure> {
    common::ok("a11y-save", doc.to_bytes(&SaveOptions::default()))
}

fn report_from_bytes(bytes: Vec<u8>) -> Result<StandardsReport, Failure> {
    let insp = common::ok("a11y-inspector-open", Inspector::open(Arc::new(Bytes::Owned(bytes)), None))?;
    report_of(&insp)
}

fn saved_report(doc: &EditDoc) -> Result<StandardsReport, Failure> {
    report_from_bytes(save_bytes(doc)?)
}

fn live_report(doc: &EditDoc) -> Result<StandardsReport, Failure> {
    let base = common::ok("a11y-live-base", doc.engine_document(0))?;
    let live = if doc.has_overlay() {
        let overlay = common::ok("a11y-live-overlay", doc.overlay())?;
        common::ok("a11y-live-apply", base.with_overlay(overlay))?
    } else {
        base
    };
    let insp = Inspector::from_document(&live)
        .ok_or_else(|| Failure::assert("a11y-live-inspector", "live overlay document has no engine PDF"))?;
    report_of(&insp)
}

fn selectable_pages(bytes: Vec<u8>) -> Result<Vec<String>, Failure> {
    let doc = common::ok("a11y-text-open", Document::from_bytes(bytes, None))?;
    let count = doc.page_count();
    let mut pages = Vec::with_capacity(count);
    for i in 0..count {
        let page = common::ok("a11y-text-page", doc.text_page(i))?;
        pages.push(page.text());
    }
    Ok(pages)
}

fn strip_volatile(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.remove("elapsed_ms");
            map.remove("elem_ref");
            for child in map.values_mut() {
                strip_volatile(child);
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                strip_volatile(child);
            }
        }
        _ => {}
    }
}

fn report_json(report: &StandardsReport) -> serde_json::Value {
    let mut value = serde_json::to_value(report).expect("standards report serializes");
    strip_volatile(&mut value);
    value
}

fn fail_on(name: &str, cond: bool, message: impl Into<String>) -> Result<(), Failure> {
    if cond { Err(Failure::assert(name, message)) } else { Ok(()) }
}

fn assert_repair_invariants(label: &str, report: &StandardsReport) -> Result<(), Failure> {
    fail_on(
        "a11y-tagged-marked",
        !report.tagged_marked,
        format!("{label}: /MarkInfo /Marked is not true after accessibility auto-repair"),
    )?;
    fail_on(
        "a11y-struct-tree",
        !report.has_struct_tree,
        format!("{label}: /StructTreeRoot is missing after accessibility auto-repair"),
    )?;
    fail_on(
        "a11y-display-title",
        !report.display_doc_title,
        format!("{label}: ViewerPreferences /DisplayDocTitle is not true after accessibility auto-repair"),
    )?;
    fail_on(
        "a11y-bad-tabs",
        !report.pages_bad_tabs.is_empty(),
        format!("{label}: pages still lack /Tabs /S: {:?}", report.pages_bad_tabs),
    )?;
    fail_on(
        "a11y-untagged-content",
        !report.untagged_content_pages.is_empty(),
        format!(
            "{label}: untagged content remains on pages {:?} (text runs {}, graphics {})",
            report.untagged_content_pages, report.untagged_text_runs, report.untagged_artifact_ops
        ),
    )?;
    fail_on(
        "a11y-orphan-mcid",
        report.orphan_mcid_count != 0,
        format!("{label}: {} MCIDs are not referenced by the structure tree", report.orphan_mcid_count),
    )?;
    Ok(())
}

// ---- Standards engine host --------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    InspectStandards,
    AutoRepair { title: Option<String>, lang: Option<String> },
    GuidedFigureAlt { decorative: bool },
    SaveAndReopen,
    Undo,
    Redo,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reply {
    pub untagged: ReportObs,
    pub trap: ReportObs,
}

pub struct A11yApp {
    untagged: EditDoc,
    trap: EditDoc,
}

fn open_edits(ctx: &HostCtx) -> Result<A11yApp, Failure> {
    let _dir = common::trial_dir(ctx, A11Y_HOST)?;
    let untagged = common::ok("a11y-open-untagged", edit::open(Arc::new(Bytes::Owned(untagged_fixture())), None, None))?;
    let trap = common::ok("a11y-open-trap", edit::open(Arc::new(Bytes::Owned(trap_fixture())), None, None))?;
    Ok(A11yApp { untagged, trap })
}

fn reply_from_saved(app: &A11yApp) -> Result<Reply, Failure> {
    Ok(Reply {
        untagged: ReportObs::from_report(&saved_report(&app.untagged)?),
        trap: ReportObs::from_report(&saved_report(&app.trap)?),
    })
}

fn repair_one(
    doc: &mut EditDoc,
    label: &str,
    auto_fix: bool,
    title: Option<String>,
    lang: Option<String>,
) -> Result<StandardsReport, Failure> {
    let before_text = selectable_pages(save_bytes(doc)?)?;
    let spec = AccessibilityRepairSpec {
        auto_fix,
        title,
        lang,
        figures: vec![],
    };
    common::ok("a11y-auto-repair", doc.apply(Op::RepairAccessibility { spec }))?;
    let bytes = save_bytes(doc)?;
    let after_report = report_from_bytes(bytes.clone())?;
    assert_repair_invariants(label, &after_report)?;
    let after_text = selectable_pages(bytes)?;
    fail_on(
        "a11y-selectable-text",
        before_text != after_text,
        format!("{label}: selectable text changed across accessibility auto-repair: before={before_text:?} after={after_text:?}"),
    )?;
    Ok(after_report)
}

fn guided_one(doc: &mut EditDoc, decorative: bool) -> Result<(), Failure> {
    let report = live_report(doc)?;
    let fixes: Vec<FigureFix> = report
        .figures_missing_alt
        .iter()
        .map(|f| FigureFix {
            page: f.page.saturating_sub(1),
            index: f.index,
            elem_ref: f.elem_ref.clone(),
            fix: if decorative {
                FigureAltFix::Decorative
            } else {
                FigureAltFix::Text(ALT_TEXT.to_string())
            },
        })
        .collect();
    let spec = AccessibilityRepairSpec {
        auto_fix: false,
        title: None,
        lang: None,
        figures: fixes,
    };
    common::ok("a11y-guided-alt", doc.apply(Op::RepairAccessibility { spec }))?;
    Ok(())
}

// Zero-sized host so the app lives in Host::App.
pub struct A11yHost;

impl Host for A11yHost {
    type App = A11yApp;
    type Action = Action;
    type Reply = Reply;
    type Snap = Reply;

    fn open(&self, ctx: &HostCtx) -> Result<A11yApp, Failure> {
        open_edits(ctx)
    }

    fn act(&self, app: &mut A11yApp, action: Action, ctx: &HostCtx) -> Result<Reply, Failure> {
        match action {
            Action::InspectStandards => Ok(Reply {
                untagged: ReportObs::from_report(&live_report(&app.untagged)?),
                trap: ReportObs::from_report(&live_report(&app.trap)?),
            }),
            Action::AutoRepair { title, lang } => {
                let bug = ctx.bug.as_deref() == Some(A11Y_BUG);
                repair_one(&mut app.untagged, "untagged", !bug, title.clone(), lang.clone())?;
                repair_one(&mut app.trap, "trap", true, title, lang)?;
                reply_from_saved(app)
            }
            Action::GuidedFigureAlt { decorative } => {
                let before = saved_report(&app.untagged)?.figures_missing_alt.len()
                    + saved_report(&app.trap)?.figures_missing_alt.len();
                guided_one(&mut app.untagged, decorative)?;
                guided_one(&mut app.trap, decorative)?;
                let after_untagged = saved_report(&app.untagged)?;
                let after_trap = saved_report(&app.trap)?;
                let after = after_untagged.figures_missing_alt.len() + after_trap.figures_missing_alt.len();
                fail_on(
                    "a11y-figure-alt-decreases",
                    after >= before,
                    format!("figures_missing_alt did not decrease strictly: {before} -> {after}"),
                )?;
                Ok(Reply {
                    untagged: ReportObs::from_report(&after_untagged),
                    trap: ReportObs::from_report(&after_trap),
                })
            }
            Action::SaveAndReopen => {
                for (label, doc) in [("untagged", &app.untagged), ("trap", &app.trap)] {
                    let reopened = report_from_bytes(save_bytes(doc)?)?;
                    let live = live_report(doc)?;
                    let saved_value = report_json(&reopened);
                    let live_value = report_json(&live);
                    fail_on(
                        "a11y-save-reopen-match",
                        saved_value != live_value,
                        format!("{label}: reopened standards report differs from live overlay: saved={saved_value} live={live_value}"),
                    )?;
                }
                reply_from_saved(app)
            }
            Action::Undo => {
                if app.untagged.can_undo() {
                    common::ok("a11y-undo-untagged", app.untagged.undo())?;
                }
                if app.trap.can_undo() {
                    common::ok("a11y-undo-trap", app.trap.undo())?;
                }
                reply_from_saved(app)
            }
            Action::Redo => {
                if app.untagged.can_redo() {
                    common::ok("a11y-redo-untagged", app.untagged.redo())?;
                }
                if app.trap.can_redo() {
                    common::ok("a11y-redo-trap", app.trap.redo())?;
                }
                reply_from_saved(app)
            }
        }
    }

    fn observe(&self, app: &A11yApp, _ctx: &HostCtx) -> Option<Reply> {
        reply_from_saved(app).ok()
    }
}

// ---- Standards engine model and test ----------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum FixtureKind {
    Untagged,
    Trap,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct DocModel {
    kind: FixtureKind,
    title: Option<String>,
    lang: Option<String>,
    tagged: bool,
    struct_tree: bool,
    display_title: bool,
    has_annots: bool,
    pages_bad_tabs: Vec<usize>,
    untagged_pages: Vec<usize>,
    untagged_text_runs: usize,
    untagged_artifact_ops: usize,
    orphan_mcids: usize,
    parent_tree_ok: bool,
    headings: Vec<(u8, Option<u8>)>,
    figures_total: usize,
    figures_missing_alt: usize,
    links_total: usize,
    links_missing_desc: usize,
    links_unlinked: usize,
    xmp_present: bool,
    xmp_title: bool,
    pdfua: bool,
    pdfa: bool,
    unembedded_fonts: usize,
    missing_tounicode_fonts: usize,
    output_intent: Option<String>,
}

impl DocModel {
    fn untagged() -> DocModel {
        DocModel {
            kind: FixtureKind::Untagged,
            title: None,
            lang: None,
            tagged: false,
            struct_tree: false,
            display_title: false,
            has_annots: true,
            pages_bad_tabs: vec![1],
            untagged_pages: vec![1, 2],
            untagged_text_runs: 2,
            untagged_artifact_ops: 2,
            orphan_mcids: 0,
            parent_tree_ok: true,
            headings: Vec::new(),
            figures_total: 0,
            figures_missing_alt: 0,
            links_total: 1,
            links_missing_desc: 1,
            links_unlinked: 1,
            xmp_present: false,
            xmp_title: false,
            pdfua: false,
            pdfa: false,
            unembedded_fonts: 0,
            missing_tounicode_fonts: 0,
            output_intent: None,
        }
    }

    fn trap() -> DocModel {
        DocModel {
            kind: FixtureKind::Trap,
            title: None,
            lang: Some("en-US".into()),
            tagged: true,
            struct_tree: true,
            display_title: true,
            has_annots: false,
            pages_bad_tabs: Vec::new(),
            untagged_pages: vec![1],
            untagged_text_runs: 1,
            untagged_artifact_ops: 1,
            orphan_mcids: 0,
            parent_tree_ok: false,
            headings: vec![(1, None), (3, Some(1))],
            figures_total: 1,
            figures_missing_alt: 1,
            links_total: 0,
            links_missing_desc: 0,
            links_unlinked: 0,
            xmp_present: true,
            xmp_title: false,
            pdfua: true,
            pdfa: false,
            unembedded_fonts: 1,
            missing_tounicode_fonts: 0,
            output_intent: None,
        }
    }

    fn repair(&mut self, title: &Option<String>, lang: &Option<String>) {
        let title_set = title.as_ref().filter(|t| !t.trim().is_empty()).cloned();
        if let Some(t) = &title_set {
            self.title = Some(t.clone());
        }
        if let Some(l) = lang {
            self.lang = Some(l.clone());
        }
        let first_tree_build = self.kind == FixtureKind::Untagged && !self.struct_tree;
        self.tagged = true;
        self.struct_tree = true;
        self.display_title = true;
        self.pages_bad_tabs.clear();
        self.untagged_pages.clear();
        self.untagged_text_runs = 0;
        self.untagged_artifact_ops = 0;
        self.orphan_mcids = 0;
        self.parent_tree_ok = true;
        let mut prev: Option<u8> = None;
        let mut normalized = Vec::with_capacity(self.headings.len());
        for (level, _) in self.headings.clone() {
            let level = match prev {
                Some(p) if level > p.saturating_add(1) => p + 1,
                _ => level,
            };
            normalized.push((level, None));
            prev = Some(level);
        }
        self.headings = normalized;
        if self.kind == FixtureKind::Untagged {
            self.xmp_present = true;
        }
        if title_set.is_some() && self.xmp_present {
            self.xmp_title = true;
        }
        if first_tree_build {
            self.figures_total = 1;
            self.figures_missing_alt = 1;
            self.links_missing_desc = 0;
            self.links_unlinked = 0;
        }
    }

    fn guided(&mut self, decorative: bool) {
        if self.figures_missing_alt == 0 {
            return;
        }
        if decorative {
            self.figures_total = self.figures_total.saturating_sub(self.figures_missing_alt);
        }
        self.figures_missing_alt = 0;
    }

    fn expected_obs(&self) -> ReportObs {
        let mut checks: Vec<(String, String)> = Vec::new();
        let mut push = |id: &str, status: &str| checks.push((id.to_string(), status.to_string()));
        push("pdfa-claim", if self.pdfa { "info" } else { "not_applicable" });
        push("pdfua-claim", if self.pdfua { "info" } else { "not_applicable" });
        push("tagged", if self.tagged { "pass" } else { "fail" });
        push("structure-tree", if self.struct_tree { "pass" } else { "fail" });
        push("display-title", if self.display_title { "pass" } else { "fail" });
        push("document-title", if self.title.is_some() { "pass" } else { "fail" });
        push("document-language", if self.lang.is_some() { "pass" } else { "fail" });
        let output_status = if self.output_intent.is_some() {
            "pass"
        } else if self.pdfa {
            "fail"
        } else {
            "not_applicable"
        };
        push("output-intent", output_status);
        push("pdfa-no-encryption", if self.pdfa { "pass" } else { "not_applicable" });
        push("pdfa-no-javascript", if self.pdfa { "pass" } else { "not_applicable" });
        push("xmp-metadata", if self.xmp_present && self.xmp_title { "pass" } else { "fail" });
        push("accessibility-permissions", "pass");
        push("fonts-embedded", if self.unembedded_fonts == 0 { "pass" } else { "fail" });
        push("fonts-tounicode", if self.missing_tounicode_fonts == 0 { "pass" } else { "fail" });
        let tab_status = if !self.has_annots {
            "not_applicable"
        } else if self.pages_bad_tabs.is_empty() {
            "pass"
        } else {
            "fail"
        };
        push("page-tab-order", tab_status);
        push("content-tagged", if self.untagged_text_runs == 0 { "pass" } else { "fail" });
        push("content-artifacts", if self.untagged_artifact_ops == 0 { "pass" } else { "fail" });
        let skipped = self.headings.iter().filter(|(_, s)| s.is_some()).count();
        let heading_status = if skipped > 0 {
            "fail"
        } else if self.headings.is_empty() {
            "not_applicable"
        } else {
            "pass"
        };
        push("headings", heading_status);
        let figure_status = if self.figures_missing_alt > 0 {
            "fail"
        } else if self.figures_total == 0 {
            "not_applicable"
        } else {
            "pass"
        };
        push("figures-alt", figure_status);
        push("tables-headers", "not_applicable");
        push("lists", "not_applicable");
        push("parent-tree", if self.orphan_mcids == 0 && self.parent_tree_ok { "pass" } else { "fail" });
        let link_desc = if self.links_total == 0 {
            "not_applicable"
        } else if self.links_missing_desc > 0 {
            "warn"
        } else {
            "pass"
        };
        push("links-description", link_desc);
        let link_struct = if self.links_total == 0 {
            "not_applicable"
        } else if self.links_unlinked > 0 {
            "fail"
        } else {
            "pass"
        };
        push("links-structure", link_struct);
        push("forms-tooltip", "not_applicable");
        push("forms-structure", "not_applicable");
        for id in [
            "review-reading-order",
            "review-alt-text",
            "review-headings",
            "review-tables",
            "review-links-forms",
            "review-language-title",
        ] {
            push(id, "review");
        }
        let (mut pass_count, mut fail_count, mut warn_count, mut review_count) = (0usize, 0usize, 0usize, 0usize);
        for (_, status) in &checks {
            match status.as_str() {
                "pass" => pass_count += 1,
                "fail" => fail_count += 1,
                "warn" => warn_count += 1,
                "review" => review_count += 1,
                _ => {}
            }
        }
        ReportObs {
            pass_count,
            fail_count,
            warn_count,
            review_count,
            checks,
            tagged_marked: self.tagged,
            has_struct_tree: self.struct_tree,
            display_doc_title: self.display_title,
            doc_title: self.title.clone(),
            catalog_lang: self.lang.clone(),
            lang_coverage_pct: if self.lang.is_some() { 100 } else { 0 },
            output_intent: self.output_intent.clone(),
            accessibility_permitted: true,
            unembedded_fonts: self.unembedded_fonts,
            missing_tounicode_fonts: self.missing_tounicode_fonts,
            pages_bad_tabs: self.pages_bad_tabs.clone(),
            untagged_content_pages: self.untagged_pages.clone(),
            untagged_text_runs: self.untagged_text_runs,
            untagged_artifact_ops: self.untagged_artifact_ops,
            orphan_mcid_count: self.orphan_mcids,
            headings: self.headings.clone(),
            skipped_heading_count: skipped,
            figures_total: self.figures_total,
            figures_missing_alt: self.figures_missing_alt,
            tables_total: 0,
            tables_without_th: 0,
            lists_total: 0,
            links_total: self.links_total,
            links_missing_desc: self.links_missing_desc,
            links_unlinked: self.links_unlinked,
            forms_total: 0,
            forms_missing_tu: 0,
            forms_unlinked: 0,
            claims_pdfua: if self.pdfua { Some("PDF/UA-1".into()) } else { None },
            claims_pdfa: if self.pdfa { Some("1B".into()) } else { None },
            xmp_present: self.xmp_present,
            pdf_version: "1.7".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Model {
    untagged: DocModel,
    trap: DocModel,
    untagged_undo: Vec<DocModel>,
    untagged_redo: Vec<DocModel>,
    trap_undo: Vec<DocModel>,
    trap_redo: Vec<DocModel>,
}

impl Model {
    fn new() -> Model {
        Model {
            untagged: DocModel::untagged(),
            trap: DocModel::trap(),
            untagged_undo: Vec::new(),
            untagged_redo: Vec::new(),
            trap_undo: Vec::new(),
            trap_redo: Vec::new(),
        }
    }

    fn expected_reply(&self) -> Reply {
        Reply {
            untagged: self.untagged.expected_obs(),
            trap: self.trap.expected_obs(),
        }
    }

    fn record(&mut self, action: &Action) {
        match action {
            Action::InspectStandards | Action::SaveAndReopen => {}
            Action::AutoRepair { title, lang } => {
                self.untagged_undo.push(self.untagged.clone());
                self.untagged_redo.clear();
                self.untagged.repair(title, lang);
                self.trap_undo.push(self.trap.clone());
                self.trap_redo.clear();
                self.trap.repair(title, lang);
            }
            Action::GuidedFigureAlt { decorative } => {
                self.untagged_undo.push(self.untagged.clone());
                self.untagged_redo.clear();
                self.untagged.guided(*decorative);
                self.trap_undo.push(self.trap.clone());
                self.trap_redo.clear();
                self.trap.guided(*decorative);
            }
            Action::Undo => {
                if let Some(prev) = self.untagged_undo.pop() {
                    let now = std::mem::replace(&mut self.untagged, prev);
                    self.untagged_redo.push(now);
                }
                if let Some(prev) = self.trap_undo.pop() {
                    let now = std::mem::replace(&mut self.trap, prev);
                    self.trap_redo.push(now);
                }
            }
            Action::Redo => {
                if let Some(next) = self.untagged_redo.pop() {
                    let now = std::mem::replace(&mut self.untagged, next);
                    self.untagged_undo.push(now);
                }
                if let Some(next) = self.trap_redo.pop() {
                    let now = std::mem::replace(&mut self.trap, next);
                    self.trap_undo.push(now);
                }
            }
        }
    }
}

pub struct StandardsA11yTest;

impl Test for StandardsA11yTest {
    type State = Model;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: A11Y_HOST.into(),
            description: Some(
                "Standards and accessibility: Inspector standards counts, auto-repair, guided figure alt, save/reopen overlay parity and undo/redo on an untagged two-page PDF and a falsely tagged PDF/UA-1 claim"
                    .into(),
            ),
            max_steps: Some(16),
            bug: Some(A11Y_BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(A11Y_HOST, A11yHost)
    }

    fn state(&self) -> Model {
        Model::new()
    }

    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<Action>> {
        let m = &*w.state;
        let mut c = Vec::new();
        c.push(Choice::exact(Action::InspectStandards).weight(4));
        c.push(Choice::exact(Action::AutoRepair {
            title: Some("Reader Accessibility Report".into()),
            lang: Some("en-US".into()),
        }).weight(3));
        c.push(Choice::exact(Action::AutoRepair {
            title: Some("Reader Standards Fixture".into()),
            lang: None,
        }).weight(1));
        c.push(Choice::exact(Action::AutoRepair {
            title: None,
            lang: Some("en-US".into()),
        }).weight(1));
        c.push(Choice::exact(Action::AutoRepair {
            title: None,
            lang: None,
        }).weight(1));
        if m.untagged.figures_missing_alt + m.trap.figures_missing_alt > 0 {
            c.push(Choice::exact(Action::GuidedFigureAlt { decorative: false }).weight(2));
            c.push(Choice::exact(Action::GuidedFigureAlt { decorative: true }).weight(2));
        }
        c.push(Choice::exact(Action::SaveAndReopen).weight(3));
        if !m.untagged_undo.is_empty() || !m.trap_undo.is_empty() {
            c.push(Choice::exact(Action::Undo).weight(4));
        }
        if !m.untagged_redo.is_empty() || !m.trap_redo.is_empty() {
            c.push(Choice::exact(Action::Redo).weight(3));
        }
        c
    }

    fn act(&self, w: &mut World<'_, Model>, action: Action) -> Result<(), Failure> {
        w.state.record(&action);
        w.send(A11Y_HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, Model>, sent: &Sent, reply: serde_json::Value) -> Result<(), Failure> {
        let reply: Reply = serde_json::from_value(reply).map_err(|e| Failure::assert("a11y-reply", e.to_string()))?;
        expect_eq!("a11y-reply", reply, w.state.expected_reply());
        let action = sent.decode::<Action>()?;
        if matches!(action, Action::InspectStandards) && w.state.trap.untagged_text_runs > 0 {
            let content_status = reply
                .trap
                .checks
                .iter()
                .find(|(id, _)| id == "content-tagged")
                .map(|(_, s)| s.as_str());
            expect_eq!("trap-catches-unmarked-text", content_status, Some("fail"));
        }
        if matches!(action, Action::InspectStandards) && w.state.trap.figures_missing_alt > 0 {
            let alt_status = reply
                .trap
                .checks
                .iter()
                .find(|(id, _)| id == "figures-alt")
                .map(|(_, s)| s.as_str());
            expect_eq!("trap-catches-missing-alt", alt_status, Some("fail"));
        }
        let trap_skipped = w.state.trap.headings.iter().filter(|(_, s)| s.is_some()).count();
        if matches!(action, Action::InspectStandards) && trap_skipped > 0 {
            let heading_status = reply
                .trap
                .checks
                .iter()
                .find(|(id, _)| id == "headings")
                .map(|(_, s)| s.as_str());
            expect_eq!("trap-catches-skipped-heading", heading_status, Some("fail"));
        }
        Ok(())
    }

    fn check(&self, w: &World<'_, Model>) -> Result<(), Failure> {
        let raw = w
            .snapshot(A11Y_HOST)
            .cloned()
            .ok_or_else(|| Failure::assert("a11y-check", "standards host has no snapshot"))?;
        let snap: Reply = serde_json::from_value(raw).map_err(|e| Failure::assert("a11y-check", e.to_string()))?;
        expect_eq!("a11y-snapshot", snap, w.state.expected_reply());
        Ok(())
    }
}

// ---- Desktop UI host and test -----------------------------------------------------------------

type UiRt = Runtime<App>;
type UiJob = Box<dyn FnOnce(&mut UiRt) -> Result<UiSnap, String> + Send>;

enum UiCmd {
    Run(UiJob, Sender<Result<UiSnap, String>>),
    Close(Sender<()>),
}

pub struct Desktop {
    tx: Sender<UiCmd>,
    join: Option<std::thread::JoinHandle<()>>,
    dir: PathBuf,
}

impl Desktop {
    fn start(dir: PathBuf) -> Result<Desktop, Failure> {
        let (tx, rx) = channel();
        let (ready, built) = channel();
        let owner_dir = dir.clone();
        let join = std::thread::Builder::new()
            .name(UI_HOST.into())
            .spawn(move || ui_owner(owner_dir, rx, ready))
            .map_err(|e| Failure::assert("standards-ui-thread", e.to_string()))?;
        built.recv().map_err(|_| Failure::assert("standards-ui-open", "the app thread stopped while starting"))??;
        Ok(Desktop { tx, join: Some(join), dir })
    }

    fn run<F>(&self, f: F) -> Result<UiSnap, String>
    where
        F: FnOnce(&mut UiRt) -> Result<UiSnap, String> + Send + 'static,
    {
        let (out, reply) = channel();
        self.tx.send(UiCmd::Run(Box::new(f), out)).map_err(|_| "the app thread is gone".to_string())?;
        reply.recv().map_err(|_| "the app thread stopped".to_string())?
    }

    fn close(&mut self) {
        if let Some(join) = self.join.take() {
            let (out, ack) = channel();
            let _ = self.tx.send(UiCmd::Close(out));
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

fn ui_owner(dir: PathBuf, rx: Receiver<UiCmd>, ready: Sender<Result<(), Failure>>) {
    // SAFETY: tear runs one trial at a time in this process, and this thread is it.
    unsafe {
        std::env::set_var("RUNE_DIRS_ROOT", dir.join("dirs"));
        std::env::set_var("READER_GPU", "0");
    }
    reader_desktop::init_headless_process();
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let app = reader_desktop::build_headless_app(WINDOW);
        let mut rt = app.headless_runtime(WINDOW, Env::new(false, 1.0));
        rt.frame(FRAME);
        rt
    }));
    let mut rt = match built {
        Ok(rt) => rt,
        Err(payload) => {
            let _ = ready.send(Err(Failure::assert("standards-ui-start", panic_text(payload))));
            return;
        }
    };
    if ready.send(Ok(())).is_err() {
        return;
    }
    while let Ok(cmd) = rx.recv() {
        match cmd {
            UiCmd::Run(job, out) => {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut rt)))
                    .unwrap_or_else(|p| Err(panic_text(p)));
                let _ = out.send(result);
            }
            UiCmd::Close(out) => {
                drop(rt);
                let _ = out.send(());
                return;
            }
        }
    }
}

fn settle_ui(rt: &mut UiRt) {
    rt.invalidate();
    for _ in 0..4 {
        rt.frame(FRAME);
        rt.settle_all();
    }
}

fn wait_cached(rt: &mut UiRt) -> Result<(), String> {
    for _ in 0..1200 {
        rt.invalidate();
        rt.frame(FRAME);
        rt.settle_all();
        if accessibility::cached_report(&rt.state).is_some() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    Err("the standards check did not finish".into())
}

/// Wait for figure `key`'s preview, rendered once its row nears the Repair pane's view.
fn wait_preview(rt: &mut UiRt, key: &str) -> Result<(), String> {
    for _ in 0..1200 {
        rt.invalidate();
        rt.frame(FRAME);
        rt.settle_all();
        if accessibility::has_figure_preview(&rt.state, key) {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    Err(format!("figure {key} in view got no preview"))
}

fn props_tab_index(tab: PropsTab) -> u8 {
    match tab {
        PropsTab::Info => 0,
        PropsTab::Security => 1,
        PropsTab::Fonts => 2,
        PropsTab::Attachments => 3,
        PropsTab::PageBoxes => 4,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiSnap {
    pub tabs: usize,
    pub pages: usize,
    pub props_open: bool,
    pub props_tab: Option<u8>,
    pub standards_row: bool,
    pub standards_cached: bool,
    pub standards_fail: Option<usize>,
    pub standards_pass: Option<usize>,
    pub a11y_open: bool,
    pub pane: Option<u8>,
    pub pane_switch: bool,
    pub findings_body: bool,
    pub repair_body: bool,
    pub apply_key: bool,
    pub undo_key: bool,
    pub before_fails: Option<usize>,
    pub fixed_ids: usize,
    pub undone_banner: bool,
    pub has_done_pill: bool,
    pub figures_missing_alt: Option<usize>,
    pub history: usize,
    pub a11y_error: Option<String>,
    pub edit_error: Option<String>,
}

fn snap_ui(rt: &UiRt) -> UiSnap {
    let s = &rt.state;
    let props_open = s.edit.dc.open == Some(Which::Properties);
    let cached = accessibility::cached_report(s);
    UiSnap {
        tabs: s.tabs.len(),
        pages: s.tab().and_then(|t| t.doc.as_ref()).map_or(0, |d| d.page_count()),
        props_open,
        props_tab: props_open.then(|| props_tab_index(s.edit.dc.props_tab)),
        standards_row: rt.find("props-standards-check").is_some(),
        standards_cached: cached.is_some(),
        standards_fail: cached.map(|r| r.fail_count),
        standards_pass: cached.map(|r| r.pass_count),
        a11y_open: s.edit.a11y.open,
        pane: s.edit.a11y.open.then(|| match s.edit.a11y.pane {
            Pane::Findings => 0,
            Pane::Repair => 1,
        }),
        pane_switch: rt.find("a11y-pane").is_some(),
        findings_body: rt.find("a11y-findings-body").is_some(),
        repair_body: rt.find("a11y-repair-body").is_some(),
        apply_key: rt.find("a11y-apply").is_some(),
        undo_key: rt.find("a11y-head-undo").is_some(),
        before_fails: s.edit.a11y.before_fails,
        fixed_ids: s.edit.a11y.fixed_ids.len(),
        undone_banner: s.edit.a11y.undone_banner,
        has_done_pill: s.edit.a11y.done_pill.is_some(),
        figures_missing_alt: cached.map(|r| r.figures_missing_alt.len()),
        history: s.tab().and_then(|t| t.edit.editor.as_ref()).map_or(0, |e| e.doc.history().len()),
        a11y_error: s.edit.a11y.error.clone(),
        edit_error: s.edit.error.clone(),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum UiAction {
    OpenFixture,
    PropsInfo,
    OpenStandards,
    SwitchRepair,
    ApplyRepair,
    ApplyGuidedFigureAlt,
    GlobalUndo,
    UndoRepair,
}

fn apply_ui(rt: &mut UiRt, action: &UiAction, dir: &Path) -> Result<UiSnap, String> {
    let mut tx = Tx::default();
    match action {
        UiAction::OpenFixture => {
            rt.state.open_path(dir.join("fixture.pdf"));
            settle_ui(rt);
            let pages = rt.state.tab().and_then(|t| t.doc.as_ref()).map(|d| d.page_count()).unwrap_or(0);
            if pages != 2 {
                return Err(format!("fixture opened with {pages} pages, expected 2"));
            }
        }
        UiAction::PropsInfo => {
            document::open_properties_tab(&mut rt.state, PropsTab::Info, false, &mut tx);
            accessibility::ensure_cached(&mut rt.state);
            settle_ui(rt);
            wait_cached(rt)?;
            settle_ui(rt);
            if rt.state.edit.dc.open != Some(Which::Properties) {
                return Err("Properties did not open".into());
            }
            if rt.find("doc-facts").is_none() {
                return Err("Properties Info facts are missing".into());
            }
            if rt.find("props-standards-check").is_none() {
                return Err("Properties Info Standards row is missing".into());
            }
        }
        UiAction::OpenStandards => {
            rt.try_click("props-standards-check").map_err(|e| format!("props-standards-check: {e}"))?;
            settle_ui(rt);
            wait_cached(rt)?;
            settle_ui(rt);
            if !rt.state.edit.a11y.open {
                return Err("Check standards and accessibility dialog did not open".into());
            }
            if rt.state.edit.a11y.pane != Pane::Findings {
                return Err(format!("standards dialog opened on {:?}, expected Findings", rt.state.edit.a11y.pane));
            }
            if rt.find("a11y-pane").is_none() {
                return Err("Findings/Repair pane switch is missing".into());
            }
            if rt.find("a11y-findings-body").is_none() {
                return Err("Findings body is missing".into());
            }
            if accessibility::cached_report(&rt.state).is_none() {
                return Err("Findings pane has no report".into());
            }
        }
        UiAction::SwitchRepair => {
            if rt.find("a11y-pane").is_none() {
                return Err("standards dialog is not open".into());
            }
            if rt.try_click_by_role("radio", "Repair").is_err() {
                rt.try_click("segment1").map_err(|e| format!("Repair segment: {e}"))?;
            }
            settle_ui(rt);
            if rt.state.edit.a11y.pane != Pane::Repair {
                return Err(format!("pane did not switch to Repair: {:?}", rt.state.edit.a11y.pane));
            }
            if rt.find("a11y-repair-body").is_none() {
                return Err("Repair body is missing".into());
            }
            if rt.find("a11y-apply").is_none() {
                return Err("Apply button is missing in the Repair pane".into());
            }
        }
        UiAction::ApplyRepair => {
            let before = accessibility::cached_report(&rt.state)
                .map(|r| r.fail_count)
                .ok_or_else(|| "no cached report before repair".to_string())?;
            rt.try_click("a11y-apply").map_err(|e| format!("a11y-apply: {e}"))?;
            settle_ui(rt);
            wait_cached(rt)?;
            settle_ui(rt);
            let report = accessibility::cached_report(&rt.state)
                .ok_or_else(|| "no cached report after repair".to_string())?
                .clone();
            let st = &rt.state.edit.a11y;
            if st.pane != Pane::Findings {
                return Err(format!("apply did not return to Findings: {:?}", st.pane));
            }
            if st.before_fails != Some(before) {
                return Err(format!("before_fails expected {before}, got {:?}", st.before_fails));
            }
            if st.fixed_ids.is_empty() {
                return Err("no Findings rows flipped to fixed".into());
            }
            if st.undone_banner {
                return Err("undo banner is showing before undo".into());
            }
            if report.fail_count >= before {
                return Err(format!("fail count did not drop: {before} -> {}", report.fail_count));
            }
            if rt.find("a11y-head-undo").is_none() {
                return Err("Undo button is missing after repair".into());
            }
            if rt.find("a11y-findings-body").is_none() {
                return Err("Findings body is missing after repair".into());
            }
        }
        UiAction::ApplyGuidedFigureAlt => {
            // Two-step Desktop workflow: switch back to Repair after Auto-Repair, enter alt text
            // for the newly tagged figure (whose live overlay carries a remapped elem_ref), apply!
            if rt.try_click_by_role("radio", "Repair").is_err() {
                rt.try_click("segment1").map_err(|e| format!("Repair segment: {e}"))?;
            }
            settle_ui(rt);
            let fig_key = accessibility::cached_report(&rt.state)
                .and_then(|r| r.figures_missing_alt.first())
                .map(|f| format!("{}:{}", f.page, f.index))
                .ok_or_else(|| "expected a missing-alt figure after auto-repair".to_string())?;
            // Its tile is in view, so it asks for its crop.
            wait_preview(rt, &fig_key)?;
            rt.state
                .edit
                .a11y
                .figure_alts
                .insert(fig_key, reader_desktop::rune::TextEdit::new(ALT_TEXT));
            settle_ui(rt);
            rt.try_click("a11y-apply").map_err(|e| format!("a11y-apply guided alt: {e}"))?;
            settle_ui(rt);
            wait_cached(rt)?;
            settle_ui(rt);
            let report = accessibility::cached_report(&rt.state)
                .ok_or_else(|| "no cached report after guided alt".to_string())?
                .clone();
            if !report.figures_missing_alt.is_empty() {
                return Err(format!(
                    "guided figure alt via live overlay elem_ref did not clear missing figures: {:?}",
                    report.figures_missing_alt
                ));
            }
            if rt.find("a11y-head-undo").is_none() {
                return Err("Undo button is missing after guided alt".into());
            }
        }
        UiAction::GlobalUndo => {
            // Simulate global Cmd+Z / Ctrl+Z: must auto-clear before_fails, fixed_ids, done_pill
            // and re-check the reverted state without red-Fail + green-"Fixed now" desync.
            reader_desktop::edit::undo(&mut rt.state);
            settle_ui(rt);
            wait_cached(rt)?;
            settle_ui(rt);
            let st = &rt.state.edit.a11y;
            if st.before_fails.is_some() || !st.fixed_ids.is_empty() || st.done_pill.is_some() {
                return Err("global Undo left stale repair markers or done_pill".into());
            }
            if rt.find("a11y-head-undo").is_some() {
                return Err("a11y-head-undo remained visible after global Undo".into());
            }
        }
        UiAction::UndoRepair => {
            // Undo the initial Auto-Repair step as well via edit::undo or a11y-head-undo:
            // here we verify full round-trip back to the original unrepaired fixture.
            reader_desktop::edit::undo(&mut rt.state);
            settle_ui(rt);
            wait_cached(rt)?;
            settle_ui(rt);
            let report = accessibility::cached_report(&rt.state)
                .ok_or_else(|| "no cached report after full undo".to_string())?
                .clone();
            let st = &rt.state.edit.a11y;
            if st.before_fails.is_some() || !st.fixed_ids.is_empty() {
                return Err("fixed-state markers survived Undo".into());
            }
            if report.fail_count != 10 {
                return Err(format!("Undo did not restore original 10 fails: got {}", report.fail_count));
            }
            if rt.find("a11y-findings-body").is_none() {
                return Err("Findings body is missing after Undo".into());
            }
        }
    }
    let snap = snap_ui(rt);
    if snap.a11y_error.is_some() || snap.edit_error.is_some() {
        return Err(format!("app reported an error: a11y={:?} edit={:?}", snap.a11y_error, snap.edit_error));
    }
    Ok(snap)
}

pub struct StandardsUiHost;

impl Host for StandardsUiHost {
    type App = Desktop;
    type Action = UiAction;
    type Reply = UiSnap;
    type Snap = UiSnap;

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, UI_HOST)?;
        std::fs::write(dir.join("fixture.pdf"), untagged_fixture())
            .map_err(|e| Failure::assert("standards-ui-fixture", e.to_string()))?;
        Desktop::start(dir)
    }

    fn act(&self, app: &mut Desktop, action: UiAction, _ctx: &HostCtx) -> Result<UiSnap, Failure> {
        let dir = app.dir.clone();
        app.run(move |rt| apply_ui(rt, &action, &dir))
            .map_err(|e| Failure::assert("standards-ui", e))
    }

    fn observe(&self, app: &Desktop, _ctx: &HostCtx) -> Option<UiSnap> {
        app.run(|rt| Ok(snap_ui(rt))).ok()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct UiModel {
    stage: u8,
}

const STAGE_UNOPENED: u8 = 0;
const STAGE_OPENED: u8 = 1;
const STAGE_PROPS: u8 = 2;
const STAGE_FINDINGS: u8 = 3;
const STAGE_REPAIR: u8 = 4;
const STAGE_REPAIRED: u8 = 5;
const STAGE_GUIDED_ALT: u8 = 6;
const STAGE_GLOBAL_UNDONE: u8 = 7;
const STAGE_UNDONE: u8 = 8;

pub struct StandardsUiTest;

impl Test for StandardsUiTest {
    type State = UiModel;
    type Action = UiAction;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: UI_HOST.into(),
            description: Some(
                "The real desktop app through Rune's headless runtime: Properties Info Standards row, Check standards and accessibility Findings, Repair pane, auto-repair and Undo"
                    .into(),
            ),
            max_steps: Some(10),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(UI_HOST, StandardsUiHost)
    }

    fn state(&self) -> UiModel {
        UiModel::default()
    }

    fn choices(&self, w: &World<'_, UiModel>) -> Vec<Choice<UiAction>> {
        match w.state.stage {
            STAGE_UNOPENED => vec![Choice::exact(UiAction::OpenFixture).weight(1)],
            STAGE_OPENED => vec![Choice::exact(UiAction::PropsInfo).weight(1)],
            STAGE_PROPS => vec![Choice::exact(UiAction::OpenStandards).weight(1)],
            STAGE_FINDINGS => vec![Choice::exact(UiAction::SwitchRepair).weight(1)],
            STAGE_REPAIR => vec![Choice::exact(UiAction::ApplyRepair).weight(1)],
            STAGE_REPAIRED => vec![Choice::exact(UiAction::ApplyGuidedFigureAlt).weight(1)],
            STAGE_GUIDED_ALT => vec![Choice::exact(UiAction::GlobalUndo).weight(1)],
            STAGE_GLOBAL_UNDONE => vec![Choice::exact(UiAction::UndoRepair).weight(1)],
            _ => Vec::new(),
        }
    }

    fn act(&self, w: &mut World<'_, UiModel>, action: UiAction) -> Result<(), Failure> {
        w.state.stage = match (&action, w.state.stage) {
            (UiAction::OpenFixture, STAGE_UNOPENED) => STAGE_OPENED,
            (UiAction::PropsInfo, STAGE_OPENED) => STAGE_PROPS,
            (UiAction::OpenStandards, STAGE_PROPS) => STAGE_FINDINGS,
            (UiAction::SwitchRepair, STAGE_FINDINGS) => STAGE_REPAIR,
            (UiAction::ApplyRepair, STAGE_REPAIR) => STAGE_REPAIRED,
            (UiAction::ApplyGuidedFigureAlt, STAGE_REPAIRED) => STAGE_GUIDED_ALT,
            (UiAction::GlobalUndo, STAGE_GUIDED_ALT) => STAGE_GLOBAL_UNDONE,
            (UiAction::UndoRepair, STAGE_GLOBAL_UNDONE) => STAGE_UNDONE,
            _ => return Err(Failure::assert("standards-ui-stage", format!("action {action:?} is out of order at stage {}", w.state.stage))),
        };
        w.send(UI_HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, UiModel>, sent: &Sent, reply: serde_json::Value) -> Result<(), Failure> {
        let snap: UiSnap = serde_json::from_value(reply).map_err(|e| Failure::assert("standards-ui-reply", e.to_string()))?;
        expect_eq!("standards-ui-error", snap.a11y_error, None::<String>);
        expect_eq!("standards-ui-edit-error", snap.edit_error, None::<String>);
        match sent.decode::<UiAction>()? {
            UiAction::OpenFixture => {
                expect_eq!("standards-ui-open-tabs", snap.tabs, 1);
                expect_eq!("standards-ui-open-pages", snap.pages, 2);
            }
            UiAction::PropsInfo => {
                expect_eq!("standards-ui-props-open", snap.props_open, true);
                expect_eq!("standards-ui-props-tab", snap.props_tab, Some(0));
                expect_eq!("standards-ui-standards-row", snap.standards_row, true);
                expect_eq!("standards-ui-standards-cached", snap.standards_cached, true);
                expect_eq!("standards-ui-standards-fail", snap.standards_fail, Some(10));
                expect_eq!("standards-ui-standards-pass", snap.standards_pass, Some(4));
            }
            UiAction::OpenStandards => {
                expect_eq!("standards-ui-a11y-open", snap.a11y_open, true);
                expect_eq!("standards-ui-pane-findings", snap.pane, Some(0));
                expect_eq!("standards-ui-pane-switch", snap.pane_switch, true);
                expect_eq!("standards-ui-findings-body", snap.findings_body, true);
                expect_eq!("standards-ui-standards-cached", snap.standards_cached, true);
            }
            UiAction::SwitchRepair => {
                expect_eq!("standards-ui-pane-repair", snap.pane, Some(1));
                expect_eq!("standards-ui-repair-body", snap.repair_body, true);
                expect_eq!("standards-ui-apply-key", snap.apply_key, true);
            }
            UiAction::ApplyRepair => {
                expect_eq!("standards-ui-pane-findings-after", snap.pane, Some(0));
                expect_eq!("standards-ui-before-fails", snap.before_fails, Some(10));
                expect_eq!("standards-ui-fixed-flipped", snap.fixed_ids > 0, true);
                expect_eq!("standards-ui-undo-key", snap.undo_key, true);
                expect_eq!("standards-ui-findings-body-after", snap.findings_body, true);
                expect_eq!("standards-ui-fail-dropped", snap.standards_fail, Some(4));
                expect_eq!("standards-ui-pass-raised", snap.standards_pass, Some(12));
                expect_eq!("standards-ui-missing-alt-after-auto", snap.figures_missing_alt, Some(1));
            }
            UiAction::ApplyGuidedFigureAlt => {
                expect_eq!("standards-ui-guided-alt-cleared", snap.figures_missing_alt, Some(0));
                expect_eq!("standards-ui-guided-fail-dropped", snap.standards_fail, Some(3));
                expect_eq!("standards-ui-guided-pass-raised", snap.standards_pass, Some(13));
                expect_eq!("standards-ui-guided-undo-key", snap.undo_key, true);
            }
            UiAction::GlobalUndo => {
                expect_eq!("standards-ui-global-undo-before-cleared", snap.before_fails, None::<usize>);
                expect_eq!("standards-ui-global-undo-fixed-cleared", snap.fixed_ids, 0);
                expect_eq!("standards-ui-global-undo-pill-cleared", snap.has_done_pill, false);
                expect_eq!("standards-ui-global-undo-fail", snap.standards_fail, Some(4));
                expect_eq!("standards-ui-global-undo-pass", snap.standards_pass, Some(12));
            }
            UiAction::UndoRepair => {
                expect_eq!("standards-ui-before-fails-cleared", snap.before_fails, None::<usize>);
                expect_eq!("standards-ui-fixed-cleared", snap.fixed_ids, 0);
                expect_eq!("standards-ui-fail-restored", snap.standards_fail, Some(10));
                expect_eq!("standards-ui-pass-restored", snap.standards_pass, Some(4));
            }
        }
        expect_eq!("standards-ui-stage", w.state.stage > STAGE_UNOPENED, snap.tabs > 0);
        Ok(())
    }

    fn check(&self, w: &World<'_, UiModel>) -> Result<(), Failure> {
        let raw = w
            .snapshot(UI_HOST)
            .cloned()
            .ok_or_else(|| Failure::assert("standards-ui-check", "desktop host has no snapshot"))?;
        let snap: UiSnap = serde_json::from_value(raw).map_err(|e| Failure::assert("standards-ui-check", e.to_string()))?;
        expect_eq!("standards-ui-check-a11y-error", snap.a11y_error, None::<String>);
        expect_eq!("standards-ui-check-edit-error", snap.edit_error, None::<String>);
        expect_eq!("standards-ui-check-tabs", snap.tabs, if w.state.stage >= STAGE_OPENED { 1 } else { 0 });
        Ok(())
    }
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(StandardsA11yTest), Box::new(StandardsUiTest)]
}
