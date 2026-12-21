//! How OCR words join a page's own text (no OCR engine needed), and, on Apple platforms with
//! the `ocr` feature, recognition of a real scan.

use reader_core::{Granularity, OcrLine, OcrPage, OcrWord, Point, Quad, Rect, SearchOptions, Selection, Size, TextPage, TextPos};

fn word(text: &str, x0: f32, y0: f32, x1: f32, y1: f32) -> OcrWord {
    OcrWord { text: text.into(), quad: Quad::from_rect(Rect::new(x0, y0, x1, y1)), confidence: 0.99 }
}

fn scan() -> OcrPage {
    OcrPage {
        lines: vec![
            OcrLine { words: vec![word("NATIONAL", 60.0, 60.0, 150.0, 75.0), word("GLORY.", 155.0, 60.0, 240.0, 75.0)], block: 0, ..Default::default() },
            OcrLine { words: vec![word("illustrious", 20.0, 120.0, 120.0, 132.0), word("achieve-", 125.0, 120.0, 200.0, 132.0)], hyphenated: true, block: 1, ..Default::default() },
            OcrLine { words: vec![word("ments,", 20.0, 135.0, 80.0, 147.0), word("and", 85.0, 135.0, 110.0, 147.0)], block: 1, ..Default::default() },
        ],
        engine: "test".into(),
        ..Default::default()
    }
}

#[test]
fn ocr_words_select_copy_and_search_like_text() {
    let tp = TextPage::from_ocr(0, Size::new(300.0, 400.0), &scan());
    assert_eq!(tp.text(), "NATIONAL GLORY.\nillustrious achievements, and");
    assert!(tp.lines.iter().all(|l| l.ocr));
    // Search sees through the hyphenation.
    assert_eq!(tp.find("achievements", SearchOptions::default()).len(), 1);
    // A double-click selects a word, a triple-click a line.
    let i = tp.char_near(Point::new(100.0, 67.0)).unwrap();
    let w = Selection::start(&tp, i, Granularity::Word);
    assert_eq!(tp.text_range(w.anchor_start.index..w.anchor_end.index), "NATIONAL");
    let l = Selection::start(&tp, tp.char_near(Point::new(30.0, 140.0)).unwrap(), Granularity::Line);
    assert_eq!(tp.text_range(l.anchor_start.index..l.anchor_end.index), "ments, and");
    let _ = TextPos::default();
}

#[test]
fn cjk_ocr_words_join_without_synthetic_spaces() {
    let page = OcrPage {
        lines: vec![
            OcrLine { words: vec![word("東京", 60.0, 60.0, 100.0, 75.0), word("都", 100.0, 60.0, 120.0, 75.0)], block: 0, ..Default::default() },
            OcrLine { words: vec![word("東京", 60.0, 90.0, 100.0, 105.0), word("2026", 105.0, 90.0, 145.0, 105.0)], block: 0, ..Default::default() },
        ],
        engine: "test".into(),
        ..Default::default()
    };
    let tp = TextPage::from_ocr(0, Size::new(300.0, 400.0), &page);
    assert_eq!(tp.text(), "東京都\n東京 2026", "CJK characters gained a synthetic space");
    assert_eq!(tp.find("東京都", SearchOptions::default()).len(), 1);
    assert_eq!(tp.find("東京 2026", SearchOptions::default()).len(), 1);
}

/// A one-page scan: a page-sized picture with `layer` drawn over it invisibly (render mode 3), in
/// Helvetica, or with `private_use` through a ToUnicode map that gives every glyph a private-use
/// code point (a scanner's font without a usable map).
fn scan_pdf(layer: &str, private_use: bool) -> Vec<u8> {
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /Broken def /CMapType 2 def 1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfrange <20> <7E> <E020> endbfrange endcmap CMapName currentdict /CMap defineresource pop end end";
    let content = format!("q 300 0 0 300 0 0 cm /Im1 Do Q\nBT 3 Tr /F1 14 Tf 30 140 Td ({layer}) Tj ET");
    let to_unicode = if private_use { " /ToUnicode 7 0 R" } else { "" };
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /Im1 6 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        format!("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding{to_unicode} >>"),
        format!("<< /Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray /BitsPerComponent 8 /Length 64 >>\nstream\n{}\nendstream", "~".repeat(64)),
        format!("<< /Length {} >>\nstream\n{cmap}\nendstream", cmap.len()),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
    for o in offs {
        out.extend(format!("{o:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).bytes());
    out
}

/// Reads the words where the scan's layer is drawn.
struct Reads;

impl reader_core::Recognizer for Reads {
    fn recognize(&self, _: &reader_core::Bitmap, _: &reader_core::CancelToken) -> reader_core::Result<OcrPage> {
        Ok(OcrPage { lines: vec![OcrLine { words: vec![word("Invoice", 30.0, 148.0, 90.0, 162.0), word("1234.56", 95.0, 148.0, 160.0, 162.0)], ..Default::default() }], engine: "test".into(), ..Default::default() })
    }
}

/// A scanner's OCR layer is used as it is, but one whose glyphs are broken (private-use code
/// points from a font without a usable ToUnicode map) or a stamp of a few characters isn't: the
/// page is recognised, and the words join its text where the broken glyphs are.
#[test]
fn only_a_readable_ocr_layer_keeps_a_scan_from_being_recognised() {
    let open = |layer: &str, private_use: bool| reader_core::Document::from_bytes(scan_pdf(layer, private_use), None).unwrap();
    let words = "Invoice total 1234.56 paid in full by transfer";
    assert!(open(words, false).ocr_regions(0).unwrap().is_empty(), "a readable layer is the page's text");
    // A stamp's readable glyphs keep the word over them ("Invoice"); broken ones keep none.
    for (layer, private_use, what, joined) in [("Page 1", false, "a stamp", "1234.56"), ("Scanned", false, "a stamp", "1234.56"), (words, true, "a private-use layer", "Invoice 1234.56")] {
        let doc = open(layer, private_use);
        assert!(doc.ocr_regions(0).unwrap().iter().any(|r| r.whole_page), "{what} ({layer:?}) kept the scan from being recognised");
        doc.recognize(0, &Reads, reader_core::OcrParams::default(), &reader_core::CancelToken::new()).unwrap();
        let text = doc.text_page(0).unwrap().text();
        assert!(text.contains(joined), "{what}: the recognised words didn't join the text: {text:?}");
    }
}
