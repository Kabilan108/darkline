//! P1 vector tools suites: engine capabilities on a rich 4-page synthetic PDF, and the real
//! desktop app driven through Rune's headless runtime.

use crate::common;
use reader_core::{CancelToken, Document};
use reader_desktop::app::App;
use reader_desktop::edit::crop;
use reader_desktop::edit::document::{self, PropsSection, PropsTab, Which};
use reader_desktop::edit::greyscale;
use reader_desktop::edit::impose;
use reader_desktop::edit::pdfa as desktop_pdfa;
use reader_desktop::edit::stamps;
use reader_desktop::edit::watermarks as desktop_watermarks;
use reader_desktop::rune::{Env, Runtime, Tx, rune_json};
use reader_ops::Bytes;
use reader_ops::edit::impose::{ImposeLayout, ImposeSpec, NUpOrder};
use reader_ops::edit::pdfa;
use reader_ops::edit::watermarks::{self, WatermarkKind};
use reader_ops::edit::{
    Anchor, EditDoc, FontSpec, HeaderFooterSlot, HeaderFooterSpec, Op, SaveMode, SaveOptions, StampFont, StampSpec,
};
use reader_ops::inspect::Inspector;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use tear_host::{Choice, ErasedTest, Failure, Host, HostCtx, Hosts, Sent, Test, TestInfo, World, expect_eq};

const VEC_BUG: &str = "p1-skip-pdfa-xmp";
const VEC_HOST: &str = "p1-vector-tools";
const UI_HOST: &str = "p1-desktop-ui";
const WINDOW: (f32, f32) = (1180.0, 860.0);
const FRAME: f64 = 1.0 / 60.0;
const PAGE_WORDS: [&str; 4] = ["Vector page one", "Vector page two", "Vector page three", "Vector page four"];
const FIXTURE_TITLE: &str = "Reader P1 Fixture";

// ---- Synthetic PDF fixture ---------------------------------------------------------------------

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

    fn finish(self, info: Option<usize>) -> Vec<u8> {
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
        let info_part = info.map(|i| format!(" /Info {i} 0 R")).unwrap_or_default();
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R{info_part} >>\nstartxref\n{x}\n%%EOF\n",
                self.objs.len() + 1
            )
            .as_bytes(),
        );
        out
    }
}

fn stream_bytes(dict: &str, body: &[u8]) -> Vec<u8> {
    let mut out = format!("<< {dict} /Length {} >>\nstream\n", body.len()).into_bytes();
    out.extend_from_slice(body);
    out.extend_from_slice(b"\nendstream");
    out
}

fn test_jpeg() -> Vec<u8> {
    let (w, h) = (64u16, 64u16);
    let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
    for y in 0..h {
        for x in 0..w {
            rgb.push((x * 4) as u8);
            rgb.push((y * 4) as u8);
            rgb.push(128);
        }
    }
    let mut out = Vec::new();
    let encoder = jpeg_encoder::Encoder::new(&mut out, 85);
    encoder.encode(&rgb, w, h, jpeg_encoder::ColorType::Rgb).expect("encode fixture jpeg");
    out
}

fn rich_pdf(jpeg: &[u8]) -> Vec<u8> {
    let mut p = Pdf::new();
    p.str(
        1,
        "<< /Type /Catalog /Pages 2 0 R /OpenAction 9 0 R /Metadata 18 0 R >>",
    );
    p.str(2, "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R] /Count 4 >>");
    p.str(
        3,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 420 560] /CropBox [0 0 420 560] /Resources << /Font << /F1 7 0 R >> >> /Contents 14 0 R /Annots [10 0 R 11 0 R] >>",
    );
    p.str(
        4,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 540 380] /CropBox [0 0 540 380] /Resources << /Font << /F1 7 0 R >> /XObject << /Im1 8 0 R >> >> /Contents 15 0 R >>",
    );
    p.str(
        5,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 640] /CropBox [0 0 320 640] /Resources << /Font << /F1 7 0 R >> >> /Contents 16 0 R >>",
    );
    p.str(
        6,
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 480 480] /CropBox [0 0 480 480] /Resources << /Font << /F1 7 0 R >> >> /Contents 17 0 R >>",
    );
    p.str(7, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    p.set(
        8,
        stream_bytes(
            "/Type /XObject /Subtype /Image /Width 64 /Height 64 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode",
            jpeg,
        ),
    );
    p.str(9, "<< /S /JavaScript /JS (var vectorFixture = 1;) >>");
    p.str(
        10,
        "<< /Type /Annot /Subtype /Watermark /Rect [80 250 340 310] /Contents (Fixture watermark) /Name /Draft /P 3 0 R /F 4 /AP << /N 12 0 R >> >>",
    );
    p.str(
        11,
        "<< /Type /Annot /Subtype /Highlight /Rect [40 300 260 330] /Contents (Marked passage) /T (Reviewer) /P 3 0 R /F 4 /C [1 0.9 0.2] /AP << /N 13 0 R >> >>",
    );
    p.set(
        12,
        stream_bytes(
            "/Type /XObject /Subtype /Form /BBox [0 0 260 60] /Resources << /Font << /F1 7 0 R >> >>",
            b"0.7 0.1 0.1 rg BT /F1 24 Tf 8 18 Td (DRAFT) Tj ET",
        ),
    );
    p.set(
        13,
        stream_bytes(
            "/Type /XObject /Subtype /Form /BBox [0 0 220 30] /Resources << >>",
            b"1 0.9 0.2 rg 0 0 220 30 re f",
        ),
    );
    p.set(
        14,
        stream_bytes(
            "",
            b"0.9 0.2 0.1 rg 40 70 140 36 re f\nBT /F1 20 Tf 40 470 Td (Vector page one) Tj ET\n0.1 0.8 0.2 0.0 k 40 130 90 30 re f\n",
        ),
    );
    p.set(
        15,
        stream_bytes(
            "",
            b"BT /F1 18 Tf 60 330 Td (Vector page two) Tj ET\nq 160 0 0 120 80 140 cm /Im1 Do Q\n0.9 0.2 0.1 rg 300 60 120 40 re f\n",
        ),
    );
    p.set(
        16,
        stream_bytes(
            "",
            b"0.1 0.8 0.2 0.0 k 40 80 110 40 re f\nBT /F1 16 Tf 40 560 Td (Vector page three) Tj ET\n",
        ),
    );
    p.set(
        17,
        stream_bytes(
            "",
            b"0.9 0.2 0.1 rg 60 60 160 50 re f\n0.1 0.8 0.2 0.0 k 60 140 80 30 re f\nBT /F1 18 Tf 50 380 Td (Vector page four) Tj ET\n",
        ),
    );
    let xmp = b"<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?><x:xmpmeta xmlns:x=\"urn:fixture:meta\"><rdf:RDF xmlns:rdf=\"urn:fixture:rdf\"><rdf:Description rdf:about=\"\" xmlns:dc=\"urn:fixture:dc\"><dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">Reader P1 Fixture</rdf:li></rdf:Alt></dc:title></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>";
    p.set(18, stream_bytes("/Type /Metadata /Subtype /XML", xmp));
    p.str(
        19,
        "<< /Title (Reader P1 Fixture) /Author (Tear Suite) /Subject (Vector Tools) /Keywords (p1, vector, tools) /Creator (Reader Tear) /Producer (Tear Harness) /CreationDate (D:20261218000000Z) >>",
    );
    p.finish(Some(19))
}

fn fixture_bytes() -> Vec<u8> {
    let jpeg = test_jpeg();
    rich_pdf(&jpeg)
}

// ---- Shared helpers ----------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocSig {
    pub pages: usize,
    pub dims: Vec<[u32; 2]>,
    pub texts: Vec<String>,
}

fn fail_on(name: &str, cond: bool, message: impl Into<String>) -> Result<(), Failure> {
    if cond { Err(Failure::assert(name, message)) } else { Ok(()) }
}

fn doc_bytes(doc: &EditDoc) -> Result<Vec<u8>, Failure> {
    common::ok("to-bytes", doc.to_bytes(&SaveOptions { new_file: true, ..Default::default() }))
}

fn open_inspector(bytes: Vec<u8>) -> Result<Inspector, Failure> {
    common::ok("inspector-open", Inspector::open(Arc::new(Bytes::Owned(bytes)), None))
}

fn sig_from_bytes(bytes: Vec<u8>) -> Result<DocSig, Failure> {
    let doc = common::ok("doc-open", Document::from_bytes(bytes, None))?;
    let pages = doc.page_count();
    let dims: Vec<[u32; 2]> = doc.page_sizes().into_iter().map(|s| [s.w.round() as u32, s.h.round() as u32]).collect();
    let mut texts = Vec::with_capacity(pages);
    for i in 0..pages {
        let tp = common::ok("text-page", doc.text_page(i))?;
        texts.push(tp.text());
    }
    Ok(DocSig { pages, dims, texts })
}

fn sig_of(doc: &EditDoc) -> Result<DocSig, Failure> {
    let bytes = doc_bytes(doc)?;
    sig_from_bytes(bytes)
}

fn fixture_sig() -> DocSig {
    sig_from_bytes(fixture_bytes()).expect("fixture PDF opens and reads")
}

fn ensure_restored(doc: &mut EditDoc, before: &DocSig, name: &'static str) -> Result<(), Failure> {
    fail_on(name, !doc.can_undo(), "expected an undo step after the edit")?;
    common::ok("undo", doc.undo())?;
    let after = sig_of(doc)?;
    fail_on(
        name,
        after != *before,
        format!("undo did not restore pages, sizes and text: before {before:?}, after {after:?}"),
    )
}

fn undo_redo_check(doc: &mut EditDoc, before: &DocSig, add: [f64; 4], redo: bool) -> Result<(), Failure> {
    let pages = doc.page_count();
    common::ok("undo-redo-apply", doc.apply(Op::ExpandPages { pages: (0..pages).collect(), add, centre: false }))?;
    let changed = sig_of(doc)?;
    fail_on("undo-redo-changed", changed == *before, "expand pages edit did not change the document")?;
    common::ok("undo-redo-undo", doc.undo())?;
    let undone = sig_of(doc)?;
    fail_on(
        "undo-redo-undo-restores",
        undone != *before,
        format!(" undo did not restore exact page count, dimensions and text: before {before:?}, undone {undone:?}"),
    )?;
    if redo {
        common::ok("undo-redo-redo", doc.redo())?;
        let redone = sig_of(doc)?;
        fail_on(
            "undo-redo-redo-matches",
            redone != changed,
            format!("redo did not restore the edited document: changed {changed:?}, redone {redone:?}"),
        )?;
        common::ok("undo-redo-undo2", doc.undo())?;
        let restored = sig_of(doc)?;
        fail_on(
            "undo-redo-restores",
            restored != *before,
            format!("second undo did not restore exact page count, dimensions and text: before {before:?}, restored {restored:?}"),
        )?;
    }
    Ok(())
}

fn combined_texts(texts: &[String]) -> String {
    texts.join("\n")
}

fn stamp_spec(anchor: Anchor, artifact_subtype: Option<String>) -> StampSpec {
    StampSpec {
        font: StampFont::Helvetica,
        size: 42.0,
        color: [0.8, 0.2, 0.1],
        opacity: 0.35,
        rotate: 0.0,
        anchor,
        margin: 36.0,
        offset: (0.0, 0.0),
        under: false,
        face: None,
        origin: None,
        invisible: false,
        letter_spacing: 0.0,
        ocg: None,
        artifact_subtype,
    }
}

fn hf_stamp_spec() -> StampSpec {
    let mut spec = stamp_spec(Anchor::TopLeft, None);
    spec.size = 9.0;
    spec.opacity = 1.0;
    spec.color = [0.05, 0.05, 0.05];
    spec.face = Some(FontSpec::Standard(reader_ops::edit::StandardFont::Helvetica));
    spec
}

fn count_annot_subtype(insp: &Inspector, subtype: &str) -> usize {
    insp.annotation_counts().into_iter().filter(|a| a.subtype == subtype).map(|a| a.count).sum()
}

// ---- Engine host -------------------------------------------------------------------------------

pub struct EngineApp {
    doc: EditDoc,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    ImposeNUp { per_sheet: u8 },
    ImposeBooklet { rtl: bool },
    AddMargins { add: [f64; 4], centre: bool },
    SizeAnalyzer,
    WatermarkStampAndRemove,
    HeaderFooterUnicode { skip_first: bool },
    ColorInventoryAndGreyscale,
    LinearizeAndPdfA,
    Undo,
    Redo,
}

pub struct EngineHost;

impl Host for EngineHost {
    type App = EngineApp;
    type Action = Action;
    type Reply = DocSig;
    type Snap = DocSig;

    fn open(&self, _ctx: &HostCtx) -> Result<EngineApp, Failure> {
        let pdf = fixture_bytes();
        let doc = common::ok("open-fixture", reader_ops::edit::open(Arc::new(Bytes::Owned(pdf)), None, None))?;
        Ok(EngineApp { doc })
    }

    fn act(&self, app: &mut EngineApp, action: Action, ctx: &HostCtx) -> Result<DocSig, Failure> {
        let before = sig_of(&app.doc)?;
        match &action {
            Action::ImposeNUp { per_sheet } => {
                let per = usize::from(*per_sheet);
                let pages = app.doc.page_count();
                let spec = ImposeSpec {
                    pages: None,
                    layout: ImposeLayout::NUp { per_sheet: *per_sheet, order: NUpOrder::RowLtr, auto_rotate: false },
                    sheet: [792.0, 612.0],
                    gutter: 4.0,
                    margin: 10.0,
                };
                common::ok("impose-nup", app.doc.apply(Op::Impose { spec }))?;
                let expected = pages.div_ceil(per);
                fail_on(
                    "impose-nup-sheets",
                    app.doc.page_count() != expected,
                    format!("N-up {per}-up produced {} sheets for {pages} pages, expected {expected}", app.doc.page_count()),
                )?;
                let after = sig_of(&app.doc)?;
                let joined = combined_texts(&after.texts);
                for words in PAGE_WORDS {
                    fail_on(
                        "impose-nup-text",
                        !joined.contains(words),
                        format!("selectable text {words:?} is missing after N-up imposition: {joined:?}"),
                    )?;
                }
                fail_on(
                    "impose-nup-dims",
                    after.dims.iter().any(|d| *d != [792, 612]),
                    format!("N-up sheet dimensions {:?} are not 792x612", after.dims),
                )?;
                ensure_restored(&mut app.doc, &before, "impose-nup-undo")?;
            }
            Action::ImposeBooklet { rtl } => {
                let pages = app.doc.page_count();
                let spec = ImposeSpec {
                    pages: None,
                    layout: ImposeLayout::Booklet { rtl_binding: *rtl },
                    sheet: [792.0, 612.0],
                    gutter: 4.0,
                    margin: 10.0,
                };
                common::ok("impose-booklet", app.doc.apply(Op::Impose { spec }))?;
                let expected = pages.div_ceil(4) * 2;
                fail_on(
                    "impose-booklet-sheets",
                    app.doc.page_count() != expected,
                    format!(
                        "booklet produced {} sides for {pages} pages, expected {expected}",
                        app.doc.page_count()
                    ),
                )?;
                let after = sig_of(&app.doc)?;
                let joined = combined_texts(&after.texts);
                for words in PAGE_WORDS {
                    fail_on(
                        "impose-booklet-text",
                        !joined.contains(words),
                        format!("selectable text {words:?} is missing after booklet imposition: {joined:?}"),
                    )?;
                }
                ensure_restored(&mut app.doc, &before, "impose-booklet-undo")?;
            }
            Action::AddMargins { add, centre } => {
                let pages = app.doc.page_count();
                common::ok("expand-pages", app.doc.apply(Op::ExpandPages { pages: (0..pages).collect(), add: *add, centre: *centre }))?;
                let after = sig_of(&app.doc)?;
                let [top, right, bottom, left] = *add;
                let dw = (left + right).round() as u32;
                let dh = (top + bottom).round() as u32;
                let expected: Vec<[u32; 2]> = before.dims.iter().map(|[w, h]| [w + dw, h + dh]).collect();
                fail_on(
                    "margins-dims",
                    after.dims != expected,
                    format!("expanded dimensions {:?}, expected {expected:?} for add {add:?}", after.dims),
                )?;
                let joined = combined_texts(&after.texts);
                for words in PAGE_WORDS {
                    fail_on(
                        "margins-text",
                        !joined.contains(words),
                        format!("selectable text {words:?} is missing after adding margins: {joined:?}"),
                    )?;
                }
                ensure_restored(&mut app.doc, &before, "margins-undo")?;
            }
            Action::SizeAnalyzer => {
                let bytes = doc_bytes(&app.doc)?;
                let insp = open_inspector(bytes.clone())?;
                let breakdown = common::ok("size-breakdown", insp.size_breakdown(&CancelToken::new()))?
                    .ok_or_else(|| Failure::assert("size-breakdown", "size breakdown was cancelled"))?;
                let sum: u64 = breakdown.by_category.iter().sum();
                fail_on(
                    "size-breakdown-total",
                    sum != breakdown.total_bytes,
                    format!("size categories sum to {sum}, total bytes is {}", breakdown.total_bytes),
                )?;
                fail_on(
                    "size-breakdown-file",
                    breakdown.total_bytes != bytes.len() as u64,
                    format!("size breakdown total {} differs from file length {}", breakdown.total_bytes, bytes.len()),
                )?;
                let shares: u32 = breakdown.shares_percent().iter().map(|&x| x as u32).sum();
                fail_on("size-breakdown-shares", shares != 100, format!("size shares sum to {shares}, expected 100"))?;
                let after = sig_of(&app.doc)?;
                fail_on("size-unchanged", after != before, "size analysis changed the document")?;
            }
            Action::WatermarkStampAndRemove => {
                let spec = stamp_spec(Anchor::Center, Some("Watermark".into()));
                common::ok(
                    "stamp-watermark",
                    app.doc.apply(Op::Stamp { items: vec![(0, "Draft copy".into())], spec }),
                )?;
                let scan_before = common::ok("scan-watermarks", watermarks::scan_watermarks(&app.doc, &CancelToken::new()))?;
                fail_on(
                    "watermark-detected",
                    scan_before.is_empty(),
                    format!("no watermark detected after adding a structured watermark stamp and fixture annotation: {scan_before:?}"),
                )?;
                let has_marked = scan_before.iter().any(|w| w.kind == WatermarkKind::MarkedContent);
                let has_annot = scan_before.iter().any(|w| w.kind == WatermarkKind::Annotation);
                fail_on(
                    "watermark-kinds",
                    !(has_marked || has_annot),
                    format!("watermark scan found neither marked watermark nor annotation: {scan_before:?}"),
                )?;
                let ids: Vec<String> = scan_before.iter().map(|w| w.id.clone()).collect();
                common::ok("remove-watermarks", app.doc.apply(Op::RemoveWatermarks { ids }))?;
                let scan_after = common::ok("scan-watermarks-after", watermarks::scan_watermarks(&app.doc, &CancelToken::new()))?;
                fail_on(
                    "watermark-count-drops",
                    scan_after.len() >= scan_before.len(),
                    format!("watermark count did not drop: before {}, after {}", scan_before.len(), scan_after.len()),
                )?;
                let after_text = sig_of(&app.doc)?;
                let joined = combined_texts(&after_text.texts);
                for words in PAGE_WORDS {
                    fail_on(
                        "watermark-body-text",
                        !joined.contains(words),
                        format!("body text {words:?} disappeared when watermarks were removed: {joined:?}"),
                    )?;
                }
                common::ok("watermark-undo-remove", app.doc.undo())?;
                let scan_restored = common::ok("scan-watermarks-restored", watermarks::scan_watermarks(&app.doc, &CancelToken::new()))?;
                fail_on(
                    "watermark-undo-count",
                    scan_restored.len() != scan_before.len(),
                    format!(
                        "undoing watermark removal restored {} watermarks, expected {}",
                        scan_restored.len(),
                        scan_before.len()
                    ),
                )?;
                common::ok("watermark-undo-stamp", app.doc.undo())?;
                let restored = sig_of(&app.doc)?;
                fail_on(
                    "watermark-undo-restores",
                    restored != before,
                    format!("undo did not restore the document before the watermark stamp: before {before:?}, restored {restored:?}"),
                )?;
            }
            Action::HeaderFooterUnicode { skip_first } => {
                let slots = vec![
                    HeaderFooterSlot { anchor: Anchor::TopLeft, text: "Date {date}".into() },
                    HeaderFooterSlot { anchor: Anchor::Top, text: "Page {page} of {pages}".into() },
                    HeaderFooterSlot { anchor: Anchor::TopRight, text: "Title {title}".into() },
                    HeaderFooterSlot { anchor: Anchor::BottomLeft, text: "File {filename}".into() },
                    HeaderFooterSlot { anchor: Anchor::Bottom, text: "Café {page}".into() },
                    HeaderFooterSlot { anchor: Anchor::BottomRight, text: "End {pages}".into() },
                ];
                let spec = HeaderFooterSpec {
                    slots,
                    spec: hf_stamp_spec(),
                    date: "2026-12-18".into(),
                    file: "fixture.pdf".into(),
                    title: FIXTURE_TITLE.into(),
                    skip_first: *skip_first,
                    pages: None,
                };
                common::ok("header-footer", app.doc.apply(Op::HeaderFooter { spec }))?;
                let after = sig_of(&app.doc)?;
                let total = after.texts.len();
                for (i, text) in after.texts.iter().enumerate() {
                    if *skip_first && i == 0 {
                        for needle in ["Date 2026-12-18", "Page 1 of", "Café 1", "End "] {
                            fail_on(
                                "header-footer-skip-first",
                                text.contains(needle),
                                format!("page 1 should have been skipped but contains {needle:?}: {text:?}"),
                            )?;
                        }
                        fail_on(
                            "header-footer-skip-first-text",
                            text != &before.texts[0],
                            format!("page 1 body text changed when skip_first was set: before {:?}, after {text:?}", before.texts[0]),
                        )?;
                    } else {
                        let expected = [
                            "Date 2026-12-18".to_string(),
                            format!("Page {} of {total}", i + 1),
                            format!("Title {FIXTURE_TITLE}"),
                            "File fixture.pdf".to_string(),
                            format!("Café {}", i + 1),
                            format!("End {total}"),
                        ];
                        for needle in expected {
                            fail_on(
                                "header-footer-text",
                                !text.contains(&needle),
                                format!("page {} is missing expanded header/footer text {needle:?}: {text:?}", i + 1),
                            )?;
                        }
                    }
                }
                ensure_restored(&mut app.doc, &before, "header-footer-undo")?;
            }
            Action::ColorInventoryAndGreyscale => {
                let bytes = doc_bytes(&app.doc)?;
                let insp = open_inspector(bytes)?;
                let inv = common::ok("color-inventory", insp.color_inventory(&CancelToken::new()))?
                    .ok_or_else(|| Failure::assert("color-inventory", "colour inventory was cancelled"))?;
                fail_on("color-fixture-non-gray", !inv.has_non_gray, "fixture colour inventory reports no colour")?;
                fail_on(
                    "color-fixture-images",
                    inv.total_images == 0 || inv.non_gray_images == 0,
                    format!("fixture image inventory total={} non_gray={}", inv.total_images, inv.non_gray_images),
                )?;
                let families: BTreeSet<&str> = inv.entries.iter().map(|e| e.family.as_str()).collect();
                fail_on(
                    "color-fixture-spaces",
                    !families.contains("RGB") || !families.contains("CMYK"),
                    format!("fixture colour spaces {families:?} lack RGB or CMYK"),
                )?;
                let annots = insp.annotation_counts();
                let has_watermark = annots.iter().any(|a| a.subtype == "Watermark" && a.count >= 1);
                let has_highlight = annots.iter().any(|a| a.subtype == "Highlight" && a.count >= 1);
                fail_on(
                    "annotation-counts",
                    !has_watermark || !has_highlight,
                    format!("annotation counts missing fixture watermark/highlight: {annots:?}"),
                )?;
                common::ok(
                    "greyscale",
                    app.doc.apply(Op::Greyscale { pages: None, include_markup: true }),
                )?;
                let after_bytes = doc_bytes(&app.doc)?;
                let after_sig = sig_from_bytes(after_bytes.clone())?;
                fail_on(
                    "greyscale-text",
                    after_sig.texts != before.texts,
                    format!("greyscale changed selectable text: before {:?}, after {:?}", before.texts, after_sig.texts),
                )?;
                let after_insp = open_inspector(after_bytes)?;
                let after_inv = common::ok("color-inventory-after", after_insp.color_inventory(&CancelToken::new()))?
                    .ok_or_else(|| Failure::assert("color-inventory-after", "colour inventory was cancelled"))?;
                fail_on(
                    "greyscale-non-gray",
                    after_inv.has_non_gray,
                    format!("greyscale output still has non-grey colour: {:?}", after_inv.entries),
                )?;
                fail_on(
                    "greyscale-images",
                    after_inv.non_gray_images != 0,
                    format!("{} non-grey images remain after greyscale", after_inv.non_gray_images),
                )?;
                ensure_restored(&mut app.doc, &before, "greyscale-undo")?;
            }
            Action::LinearizeAndPdfA => {
                let linear = common::ok(
                    "linearize-save",
                    app.doc.to_bytes(&SaveOptions { linearize: true, ..Default::default() }),
                )?;
                let linear_sig = sig_from_bytes(linear.clone())?;
                fail_on(
                    "linearize-pages",
                    linear_sig.pages != before.pages || linear_sig.texts != before.texts,
                    format!("linearized copy changed pages/text: before {before:?}, after {linear_sig:?}"),
                )?;
                let linear_insp = open_inspector(linear)?;
                fail_on(
                    "linearize-flag",
                    !linear_insp.summary().linearized,
                    "Inspector::summary().linearized is false for a fast web view save",
                )?;
                let planted = ctx.bug.as_deref() == Some(VEC_BUG);
                let pre = pdfa::preflight(&app.doc);
                fail_on(
                    "pdfa-preflight-scripts",
                    pre.scripts_count == 0,
                    "fixture was expected to have at least one script before PDF/A preparation",
                )?;
                let pdfa_bytes = if planted {
                    common::ok(
                        "planted-plain-save",
                        app.doc.to_bytes(&SaveOptions { mode: SaveMode::Rewrite, ..Default::default() }),
                    )?
                } else {
                    let (prepared, _warnings) = common::ok("pdfa-prepare", pdfa::prepare_pdfa_2b(&app.doc))?;
                    let after_pre = pdfa::preflight(&prepared);
                    fail_on(
                        "pdfa-scripts-stripped",
                        after_pre.scripts_count != 0,
                        format!("prepared PDF/A still has {} script(s)", after_pre.scripts_count),
                    )?;
                    let (bytes, _warnings) = common::ok("pdfa-save", pdfa::save_pdfa_2b_bytes(&app.doc))?;
                    bytes
                };
                let pdfa_sig = sig_from_bytes(pdfa_bytes.clone())?;
                fail_on(
                    "pdfa-pages",
                    pdfa_sig.pages != before.pages || pdfa_sig.texts != before.texts,
                    format!("PDF/A copy changed pages/text: before {before:?}, after {pdfa_sig:?}"),
                )?;
                let pdfa_insp = open_inspector(pdfa_bytes)?;
                let summary = pdfa_insp.summary();
                fail_on(
                    "pdfa-claim",
                    summary.pdfa.as_deref() != Some("2B"),
                    format!("PDF/A summary claim is {:?}, expected Some(\"2B\")", summary.pdfa),
                )?;
                fail_on(
                    "pdfa-scripts",
                    summary.javascript,
                    "PDF/A output still reports JavaScript",
                )?;
                let pdfa_inv = common::ok("pdfa-colors", pdfa_insp.color_inventory(&CancelToken::new()))?
                    .ok_or_else(|| Failure::assert("pdfa-colors", "colour inventory was cancelled"))?;
                fail_on(
                    "pdfa-output-intent",
                    pdfa_inv.output_intent.is_none(),
                    "PDF/A output has no colour output intent",
                )?;
                let after = sig_of(&app.doc)?;
                fail_on("pdfa-source-unchanged", after != before, "PDF/A save modified the source document")?;
            }
            Action::Undo => {
                undo_redo_check(&mut app.doc, &before, [12.0, 18.0, 8.0, 10.0], false)?;
            }
            Action::Redo => {
                undo_redo_check(&mut app.doc, &before, [16.0, 4.0, 12.0, 6.0], true)?;
            }
        }
        sig_of(&app.doc)
    }

    fn observe(&self, app: &EngineApp, _ctx: &HostCtx) -> Option<DocSig> {
        sig_of(&app.doc).ok()
    }
}

// ---- Engine test -------------------------------------------------------------------------------

pub struct VectorToolsTest;

impl Test for VectorToolsTest {
    type State = DocSig;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: VEC_HOST.into(),
            description: Some(
                "P1 vector tools on a rich 4-page synthetic PDF: N-up and booklet imposition, added margins, size breakdown, structured watermarks, 6-slot header/footer expansion, colour inventory and greyscale, linearisation and PDF/A, with undo/redo invariants"
                    .into(),
            ),
            max_steps: Some(16),
            bug: Some(VEC_BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(VEC_HOST, EngineHost)
    }

    fn state(&self) -> DocSig {
        fixture_sig()
    }

    fn choices(&self, _w: &World<'_, DocSig>) -> Vec<Choice<Action>> {
        let mut c = Vec::new();
        c.push(Choice::exact(Action::ImposeNUp { per_sheet: 2 }).weight(2));
        c.push(Choice::exact(Action::ImposeNUp { per_sheet: 4 }).weight(2));
        c.push(Choice::exact(Action::ImposeBooklet { rtl: false }).weight(2));
        c.push(Choice::exact(Action::ImposeBooklet { rtl: true }).weight(2));
        c.push(Choice::exact(Action::AddMargins { add: [12.0, 18.0, 8.0, 10.0], centre: false }).weight(2));
        c.push(Choice::exact(Action::AddMargins { add: [16.0, 4.0, 12.0, 6.0], centre: true }).weight(2));
        c.push(Choice::exact(Action::SizeAnalyzer).weight(2));
        c.push(Choice::exact(Action::WatermarkStampAndRemove).weight(2));
        c.push(Choice::exact(Action::HeaderFooterUnicode { skip_first: false }).weight(2));
        c.push(Choice::exact(Action::HeaderFooterUnicode { skip_first: true }).weight(2));
        c.push(Choice::exact(Action::ColorInventoryAndGreyscale).weight(2));
        c.push(Choice::exact(Action::LinearizeAndPdfA).weight(3));
        c.push(Choice::exact(Action::Undo).weight(2));
        c.push(Choice::exact(Action::Redo).weight(2));
        c
    }

    fn act(&self, w: &mut World<'_, DocSig>, action: Action) -> Result<(), Failure> {
        w.send(VEC_HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, DocSig>, _sent: &Sent, reply: Value) -> Result<(), Failure> {
        let observed: DocSig = serde_json::from_value(reply).map_err(|e| Failure::assert("reply", e.to_string()))?;
        expect_eq!("state", observed, w.state.clone());
        Ok(())
    }

    fn check(&self, w: &World<'_, DocSig>) -> Result<(), Failure> {
        let snap = w.snapshot(VEC_HOST).cloned().ok_or_else(|| Failure::assert("check", "vector host has no snapshot"))?;
        let observed: DocSig = serde_json::from_value(snap).map_err(|e| Failure::assert("check", e.to_string()))?;
        expect_eq!("state", observed, w.state.clone());
        Ok(())
    }
}

// ---- Desktop UI host and test ------------------------------------------------------------------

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
            .name("p1-desktop-ui".into())
            .spawn(move || ui_owner(owner_dir, rx, ready))
            .map_err(|e| Failure::assert("p1-ui/thread", e.to_string()))?;
        built.recv().map_err(|_| Failure::assert("p1-ui/open", "the app thread stopped while starting"))??;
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
            let _ = ready.send(Err(Failure::assert("p1-ui/start", panic_text(payload))));
            return;
        }
    };
    if ready.send(Ok(())).is_err() {
        return;
    }
    while let Ok(cmd) = rx.recv() {
        match cmd {
            UiCmd::Run(job, out) => {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut rt))).unwrap_or_else(|p| Err(panic_text(p)));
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum UiAction {
    OpenFixture,
    ArrangeNUp,
    ArrangeBooklet,
    PageMargins,
    ReduceFileSize,
    RemoveWatermarks,
    HeaderFooter6Slots,
    PropertiesPages,
    SavePdfA,
    ConvertGreyscale,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiSnap {
    pub tabs: usize,
    pub pages: usize,
    pub error: Option<String>,
    pub non_gray: bool,
}

fn props_tab_index(tab: PropsTab) -> u8 {
    match tab {
        PropsTab::Info => 0,
        PropsTab::Security => 1,
        PropsTab::Fonts => 2,
        PropsTab::Attachments => 3,
        PropsTab::Pages => 4,
    }
}

fn collect_keys(v: &rune_json::Value, out: &mut BTreeSet<String>) {
    use rune_json::Value;
    match v {
        Value::Object(map) => {
            if let Some(Value::String(k)) = v.get("key") {
                out.insert(k.clone());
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

fn page_keys(rt: &UiRt) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    collect_keys(&rt.accessibility_json(), &mut out);
    out
}

fn has_key(rt: &UiRt, key: &str) -> bool {
    page_keys(rt).contains(key)
}

fn require_keys(rt: &UiRt, keys: &[&str]) -> Result<(), String> {
    let present = page_keys(rt);
    for key in keys {
        if !present.contains(*key) {
            return Err(format!("UI key {key:?} is missing after action"));
        }
    }
    Ok(())
}

fn settle_ui(rt: &mut UiRt) {
    rt.invalidate();
    for _ in 0..3 {
        rt.frame(FRAME);
    }
}

fn wait_for_key(rt: &mut UiRt, key: &str, millis: u64) -> Result<(), String> {
    let start = std::time::Instant::now();
    loop {
        let _ = reader_desktop::edit::poll(&mut rt.state, &mut Tx::default());
        rt.invalidate();
        rt.frame(FRAME);
        if has_key(rt, key) {
            return Ok(());
        }
        if start.elapsed() >= std::time::Duration::from_millis(millis) {
            return Err(format!("timed out waiting for UI key {key:?}"));
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn app_bytes(s: &App) -> Result<Vec<u8>, String> {
    if let Some(ed) = s.tab().and_then(|t| t.edit.editor.as_ref()) {
        return ed
            .doc
            .to_bytes(&SaveOptions { new_file: true, ..Default::default() })
            .map_err(|e| e.to_string());
    }
    let path = s.tab().ok_or_else(|| "no active tab".to_string())?.path.clone();
    std::fs::read(path).map_err(|e| e.to_string())
}

fn app_texts(s: &App) -> Result<Vec<String>, String> {
    let bytes = app_bytes(s)?;
    let doc = Document::from_bytes(bytes, None).map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(doc.page_count());
    for i in 0..doc.page_count() {
        let tp = doc.text_page(i).map_err(|e| e.to_string())?;
        out.push(tp.text());
    }
    Ok(out)
}

fn app_inspector(s: &App) -> Result<Inspector, String> {
    let bytes = app_bytes(s)?;
    Inspector::open(Arc::new(Bytes::Owned(bytes)), None).map_err(|e| e.to_string())
}

fn app_has_non_gray(s: &App) -> bool {
    let Ok(insp) = app_inspector(s) else { return false };
    insp.color_inventory(&CancelToken::new()).ok().flatten().is_some_and(|inv| inv.has_non_gray)
}

fn snap_ui(rt: &UiRt) -> UiSnap {
    let s = &rt.state;
    let tab = s.tab();
    let pages = tab.and_then(|t| t.doc.as_ref()).map_or(0, |d| d.page_count());
    UiSnap {
        tabs: s.tabs.len(),
        pages,
        error: s.edit.error.clone(),
        non_gray: app_has_non_gray(s),
    }
}

fn page_dims_ui(rt: &UiRt) -> Result<Vec<[u32; 2]>, String> {
    let tab = rt.state.tab().ok_or_else(|| "no active tab".to_string())?;
    let doc = tab.doc.as_ref().ok_or_else(|| "no document".to_string())?;
    Ok(doc.page_sizes().into_iter().map(|s| [s.w.round() as u32, s.h.round() as u32]).collect())
}

fn history_ui(rt: &UiRt) -> usize {
    rt.state.tab().and_then(|t| t.edit.editor.as_ref()).map_or(0, |e| e.doc.history().len())
}

fn apply_ui(rt: &mut UiRt, action: &UiAction, dir: &Path) -> Result<UiSnap, String> {
    let mut tx = Tx::default();
    match action {
        UiAction::OpenFixture => {
            rt.state.open_path(dir.join("rich.pdf"));
            settle_ui(rt);
        }
        UiAction::ArrangeNUp => {
            let before_pages = page_dims_ui(rt)?.len();
            let before_history = history_ui(rt);
            impose::open(&mut rt.state, impose::Mode::NUp, &mut tx);
            settle_ui(rt);
            require_keys(rt, &["impose-mode", "impose-n", "impose-sheet", "impose-ok"])?;
            rt.try_click("impose-ok").map_err(|e| e.to_string())?;
            settle_ui(rt);
            let after_pages = page_dims_ui(rt)?.len();
            let expected = before_pages.div_ceil(4);
            if after_pages != expected {
                return Err(format!("N-up 4-up produced {after_pages} pages, expected {expected}"));
            }
            if history_ui(rt) <= before_history {
                return Err("N-up imposition did not record an edit".into());
            }
            if !app_texts(&rt.state)?.iter().any(|t| t.contains("Vector page")) {
                return Err("N-up imposition lost selectable text".into());
            }
            reader_desktop::edit::undo(&mut rt.state);
            settle_ui(rt);
            if page_dims_ui(rt)?.len() != before_pages {
                return Err("undoing N-up did not restore the page count".into());
            }
        }
        UiAction::ArrangeBooklet => {
            let before_pages = page_dims_ui(rt)?.len();
            let before_history = history_ui(rt);
            impose::open(&mut rt.state, impose::Mode::Booklet, &mut tx);
            settle_ui(rt);
            require_keys(rt, &["impose-mode", "impose-binding", "impose-ok"])?;
            rt.try_click("impose-ok").map_err(|e| e.to_string())?;
            settle_ui(rt);
            let after_pages = page_dims_ui(rt)?.len();
            let expected = before_pages.div_ceil(4) * 2;
            if after_pages != expected {
                return Err(format!("Booklet produced {after_pages} pages, expected {expected}"));
            }
            if history_ui(rt) <= before_history {
                return Err("Booklet imposition did not record an edit".into());
            }
            reader_desktop::edit::undo(&mut rt.state);
            settle_ui(rt);
            if page_dims_ui(rt)?.len() != before_pages {
                return Err("undoing Booklet did not restore the page count".into());
            }
        }
        UiAction::PageMargins => {
            let before_dims = page_dims_ui(rt)?;
            let before_history = history_ui(rt);
            crop::open_margins(&mut rt.state, &mut tx);
            settle_ui(rt);
            require_keys(
                rt,
                &["size-mode", "margin-top", "margin-right", "margin-bottom", "margin-left", "margin-fit", "margin-ok"],
            )?;
            if rt.state.edit.cr.size_mode != 1 {
                return Err("Page size dialog did not open in Margins mode".into());
            }
            rt.try_click("margin-ok").map_err(|e| e.to_string())?;
            settle_ui(rt);
            let after_dims = page_dims_ui(rt)?;
            if after_dims.len() != before_dims.len() || after_dims == before_dims {
                return Err(format!("Add margins changed dimensions from {before_dims:?} to {after_dims:?}"));
            }
            let mut changed = false;
            for (before, after) in before_dims.iter().zip(&after_dims) {
                if after != before {
                    changed = true;
                    if after[0] < before[0] || after[1] < before[1] {
                        return Err(format!("Add margins shrank a page: {before:?} -> {after:?}"));
                    }
                }
            }
            if !changed {
                return Err("Add margins did not change any page dimension".into());
            }
            if history_ui(rt) <= before_history {
                return Err("Add margins did not record an edit".into());
            }
            let after_texts = app_texts(&rt.state)?;
            if !after_texts.iter().any(|t| t.contains("Vector page")) {
                return Err("Add margins lost selectable text".into());
            }
            reader_desktop::edit::undo(&mut rt.state);
            settle_ui(rt);
            if page_dims_ui(rt)? != before_dims {
                return Err("undoing Add margins did not restore page dimensions".into());
            }
        }
        UiAction::ReduceFileSize => {
            document::open_reduce(&mut rt.state, 0, false, &mut tx);
            settle_ui(rt);
            require_keys(rt, &["compress-level", "compress-size", "reduce-linearize", "size-breakdown", "size-table"])?;
            if rt.state.edit.dc.linearize {
                return Err("Reduce file size did not start with Fast web view off".into());
            }
            rt.try_click("reduce-linearize").map_err(|e| e.to_string())?;
            settle_ui(rt);
            if !rt.state.edit.dc.linearize {
                return Err("Fast web view toggle did not turn on".into());
            }
            rt.try_click("reduce-linearize").map_err(|e| e.to_string())?;
            settle_ui(rt);
            if rt.state.edit.dc.linearize {
                return Err("Fast web view toggle did not turn off".into());
            }
            rt.try_click("doc-cancel").map_err(|e| e.to_string())?;
            settle_ui(rt);
            if rt.state.edit.dc.open.is_some() {
                return Err("Reduce file size dialog did not close".into());
            }
        }
        UiAction::RemoveWatermarks => {
            let before_pages = page_dims_ui(rt)?.len();
            let before_history = history_ui(rt);
            let before_insp = app_inspector(&rt.state)?;
            let before_wms = count_annot_subtype(&before_insp, "Watermark");
            if before_wms == 0 {
                return Err("fixture has no Watermark annotation to find".into());
            }
            desktop_watermarks::open(&mut rt.state, &mut tx);
            settle_ui(rt);
            wait_for_key(rt, "wm-ok", 3000)?;
            require_keys(rt, &["wm-list", "wm-ok", "wm-cancel"])?;
            rt.try_click("wm-ok").map_err(|e| e.to_string())?;
            settle_ui(rt);
            if rt.state.edit.wm.open {
                return Err("Remove watermarks dialog did not close after applying".into());
            }
            if history_ui(rt) <= before_history {
                return Err("Remove watermarks did not record an edit".into());
            }
            let after_insp = app_inspector(&rt.state)?;
            let after_wms = count_annot_subtype(&after_insp, "Watermark");
            if after_wms >= before_wms {
                return Err(format!("Watermark count did not drop: {before_wms} -> {after_wms}"));
            }
            let texts = app_texts(&rt.state)?;
            if !texts.iter().any(|t| t.contains("Vector page")) {
                return Err("Removing watermarks lost body text".into());
            }
            reader_desktop::edit::undo(&mut rt.state);
            settle_ui(rt);
            let restored_insp = app_inspector(&rt.state)?;
            if count_annot_subtype(&restored_insp, "Watermark") != before_wms {
                return Err("undoing watermark removal did not restore the Watermark annotation".into());
            }
            if page_dims_ui(rt)?.len() != before_pages {
                return Err("undoing watermark removal changed the page count".into());
            }
        }
        UiAction::HeaderFooter6Slots => {
            let before_texts = app_texts(&rt.state)?;
            let before_history = history_ui(rt);
            let slot_texts = [
                "TL-{page}",
                "TC-{pages}",
                "TR-{title}",
                "BL-{filename}",
                "BC-{date}",
                "BR-{page}/{pages}",
            ];
            for (i, words) in slot_texts.iter().enumerate() {
                rt.state.edit.st.hf_slots[i].replace_text(*words);
            }
            rt.state.edit.st.hf_skip_first = false;
            stamps::open(&mut rt.state, stamps::Kind::HeaderFooter, &mut tx);
            settle_ui(rt);
            require_keys(
                rt,
                &[
                    "hf-spot-0",
                    "hf-spot-1",
                    "hf-spot-2",
                    "hf-spot-3",
                    "hf-spot-4",
                    "hf-spot-5",
                    "hf-text",
                    "hf-chip-date",
                    "hf-chip-page",
                    "hf-chip-pages",
                    "hf-chip-title",
                    "hf-chip-filename",
                    "hf-ok",
                ],
            )?;
            rt.try_click("hf-ok").map_err(|e| e.to_string())?;
            settle_ui(rt);
            if rt.state.edit.st.open.is_some() {
                return Err("Header and Footer dialog did not close after applying".into());
            }
            if history_ui(rt) <= before_history {
                return Err("Header and Footer did not record an edit".into());
            }
            let texts = app_texts(&rt.state)?;
            for (i, text) in texts.iter().enumerate() {
                let needles = [
                    format!("TL-{}", i + 1),
                    "TC-4".to_string(),
                    format!("TR-{FIXTURE_TITLE}"),
                    "BL-rich".to_string(),
                    "BC-".to_string(),
                    format!("BR-{}/4", i + 1),
                ];
                for needle in needles {
                    if !text.contains(&needle) {
                        return Err(format!("page {} is missing header/footer slot text {needle:?}: {text:?}", i + 1));
                    }
                }
            }
            reader_desktop::edit::undo(&mut rt.state);
            settle_ui(rt);
            if app_texts(&rt.state)? != before_texts {
                return Err("undoing Header and Footer did not restore page text".into());
            }
        }
        UiAction::PropertiesPages => {
            document::open_properties_section(&mut rt.state, PropsTab::Pages, PropsSection::Colour, &mut tx);
            settle_ui(rt);
            wait_for_key(rt, "props-colour-table", 3000)?;
            wait_for_key(rt, "props-annots-table", 3000)?;
            require_keys(
                rt,
                &[
                    "props-tabs",
                    "props-colour",
                    "props-colour-table",
                    "props-colour-row-0",
                    "props-colour-convert",
                    "props-annots",
                    "props-annots-table",
                    "props-annots-row-0",
                    "properties-close",
                ],
            )?;
            if rt.state.edit.dc.open != Some(Which::Properties) {
                return Err("Properties dialog did not open".into());
            }
            if rt.state.edit.dc.props_tab != PropsTab::Pages || props_tab_index(rt.state.edit.dc.props_tab) != 4 {
                return Err("Properties did not open on the Pages tab".into());
            }
            rt.try_click("properties-close").map_err(|e| e.to_string())?;
            settle_ui(rt);
            if rt.state.edit.dc.open.is_some() {
                return Err("Properties dialog did not close".into());
            }
        }
        UiAction::SavePdfA => {
            desktop_pdfa::open(&mut rt.state, &mut tx);
            settle_ui(rt);
            if !rt.state.edit.pa.open {
                return Err("Save as PDF/A dialog did not open".into());
            }
            require_keys(
                rt,
                &[
                    "pdfa-standard",
                    "pdfa-checklist",
                    "pdfa-row-fonts",
                    "pdfa-row-colour",
                    "pdfa-row-scripts",
                    "pdfa-row-attachments",
                    "pdfa-row-metadata",
                    "pdfa-cancel",
                ],
            )?;
            if !has_key(rt, "pdfa-ok") && !has_key(rt, "pdfa-check-again") {
                return Err("Save as PDF/A dialog has neither a save button nor a check-again button".into());
            }
            rt.try_click("pdfa-cancel").map_err(|e| e.to_string())?;
            settle_ui(rt);
            if rt.state.edit.pa.open {
                return Err("Save as PDF/A dialog did not close".into());
            }
        }
        UiAction::ConvertGreyscale => {
            let before_texts = app_texts(&rt.state)?;
            let before_history = history_ui(rt);
            if !app_has_non_gray(&rt.state) {
                return Err("fixture has no colour before greyscale conversion".into());
            }
            greyscale::open(&mut rt.state, &mut tx);
            settle_ui(rt);
            if !greyscale::is_open() {
                return Err("Convert to greyscale dialog did not open".into());
            }
            require_keys(rt, &["grey-scope", "grey-markup", "grey-summary", "grey-ok", "grey-cancel"])?;
            rt.try_click("grey-ok").map_err(|e| e.to_string())?;
            settle_ui(rt);
            if greyscale::is_open() {
                return Err("Convert to greyscale dialog did not close after applying".into());
            }
            if history_ui(rt) <= before_history {
                return Err("Convert to greyscale did not record an edit".into());
            }
            if app_texts(&rt.state)? != before_texts {
                return Err("Convert to greyscale changed selectable text".into());
            }
            if app_has_non_gray(&rt.state) {
                return Err("Convert to greyscale left colour in the document".into());
            }
            reader_desktop::edit::undo(&mut rt.state);
            settle_ui(rt);
            if !app_has_non_gray(&rt.state) {
                return Err("undoing Convert to greyscale did not restore colour".into());
            }
            if app_texts(&rt.state)? != before_texts {
                return Err("undoing Convert to greyscale did not restore page text".into());
            }
        }
    }
    let snap = snap_ui(rt);
    if snap.error.is_some() {
        return Err(format!("app reported an edit error: {:?}", snap.error));
    }
    Ok(snap)
}

pub struct DesktopUiHost;

impl Host for DesktopUiHost {
    type App = Desktop;
    type Action = UiAction;
    type Reply = UiSnap;
    type Snap = UiSnap;

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, UI_HOST)?;
        let pdf = fixture_bytes();
        std::fs::write(dir.join("rich.pdf"), pdf).map_err(|e| Failure::assert("p1-ui/fixture", e.to_string()))?;
        Desktop::start(dir)
    }

    fn act(&self, app: &mut Desktop, action: UiAction, _ctx: &HostCtx) -> Result<UiSnap, Failure> {
        let dir = app.dir.clone();
        app.run(move |rt| apply_ui(rt, &action, &dir)).map_err(|e| Failure::assert("p1-ui", e))
    }

    fn observe(&self, app: &Desktop, _ctx: &HostCtx) -> Option<UiSnap> {
        app.run(|rt| Ok(snap_ui(rt))).ok()
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct UiModel {
    booted: bool,
}

pub struct DesktopUiTest;

impl Test for DesktopUiTest {
    type State = UiModel;
    type Action = UiAction;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: UI_HOST.into(),
            description: Some(
                "The real desktop app through Rune's headless runtime: Arrange on sheets N-up and Booklet, Page size Margins mode, Reduce file size size breakdown and Fast web view toggle, Remove watermarks, six-slot Header and Footer, Properties Pages tab colour and annotations, Save as PDF/A, and Convert to greyscale"
                    .into(),
            ),
            max_steps: Some(12),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(UI_HOST, DesktopUiHost)
    }

    fn state(&self) -> UiModel {
        UiModel::default()
    }

    fn choices(&self, w: &World<'_, UiModel>) -> Vec<Choice<UiAction>> {
        use UiAction::*;
        if !w.state.booted {
            return vec![Choice::exact(OpenFixture)];
        }
        vec![
            Choice::exact(ArrangeNUp).weight(2),
            Choice::exact(ArrangeBooklet).weight(2),
            Choice::exact(PageMargins).weight(2),
            Choice::exact(ReduceFileSize).weight(2),
            Choice::exact(RemoveWatermarks).weight(2),
            Choice::exact(HeaderFooter6Slots).weight(2),
            Choice::exact(PropertiesPages).weight(2),
            Choice::exact(SavePdfA).weight(2),
            Choice::exact(ConvertGreyscale).weight(2),
        ]
    }

    fn act(&self, w: &mut World<'_, UiModel>, action: UiAction) -> Result<(), Failure> {
        if matches!(action, UiAction::OpenFixture) {
            w.state.booted = true;
        }
        w.send(UI_HOST, action);
        Ok(())
    }

    fn reply(&self, w: &mut World<'_, UiModel>, _sent: &Sent, reply: Value) -> Result<(), Failure> {
        let snap: UiSnap = serde_json::from_value(reply).map_err(|e| Failure::assert("ui-reply", e.to_string()))?;
        let booted = w.state.booted;
        expect_eq!("ui-tabs", snap.tabs, if booted { 1 } else { 0 });
        expect_eq!("ui-pages", snap.pages, if booted { 4 } else { 0 });
        expect_eq!("ui-non-gray", snap.non_gray, booted);
        expect_eq!("ui-error", snap.error, None::<String>);
        Ok(())
    }

    fn check(&self, w: &World<'_, UiModel>) -> Result<(), Failure> {
        let raw = w.snapshot(UI_HOST).cloned().ok_or_else(|| Failure::assert("ui-check", "desktop host has no snapshot"))?;
        let snap: UiSnap = serde_json::from_value(raw).map_err(|e| Failure::assert("ui-check", e.to_string()))?;
        let booted = w.state.booted;
        expect_eq!("ui-tabs", snap.tabs, if booted { 1 } else { 0 });
        expect_eq!("ui-pages", snap.pages, if booted { 4 } else { 0 });
        expect_eq!("ui-non-gray", snap.non_gray, booted);
        expect_eq!("ui-error", snap.error, None::<String>);
        Ok(())
    }
}

pub fn tests() -> Vec<Box<dyn ErasedTest>> {
    vec![Box::new(VectorToolsTest), Box::new(DesktopUiTest)]
}
