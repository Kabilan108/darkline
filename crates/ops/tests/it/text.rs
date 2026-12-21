//! Text edits: three real bugs' guards (the edit check compared a page with itself on a document's
//! first edit, e6f4d78e; text kept between two changes lost its style, 00bc688c; a standard font
//! other than Helvetica and Courier without its widths blocked the edit) and the old text gone from the
//! file once page text edits are saved.

use reader_ops::Bytes;
use reader_ops::edit::{EditDoc, LayerWord, text};
use reader_ops::pdf::Source;
use skrifa::raw::TableProvider;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::sync::Arc;

const FONT: &[u8] = include_bytes!("../../../../apps/desktop/assets/DancingScript.ttf");

/// The font index's cache folder is the process's: tests that look for fonts take turns.
static FONTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn pdf(objs: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let x = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f\r\n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut v = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    v.extend_from_slice(data);
    v.extend_from_slice(b"\nendstream");
    v
}

/// A glyph's id and advance (thousandths of an em).
fn glyph(c: char) -> (u32, f64) {
    let f = FontRef::new(FONT).unwrap();
    let g: GlyphId = f.charmap().map(c).unwrap();
    let upem = f.head().unwrap().units_per_em() as f64;
    let adv = f.glyph_metrics(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default()).advance_width(g).unwrap() as f64;
    (g.to_u32(), (adv * 1000.0 / upem).round())
}

/// "ab" in a simple TrueType font named ArialMT whose program (DancingScript's, whole) has more
/// glyphs than its widths say: only a and b have widths, so é isn't to be had from it.
fn simple_doc() -> Vec<u8> {
    simple_doc_with("<< /Type /Catalog /Pages 2 0 R >>")
}

/// [`simple_doc`] with `catalog` its catalog.
fn simple_doc_with(catalog: &str) -> Vec<u8> {
    let (a, b) = (glyph('a').1, glyph('b').1);
    pdf(&[
        catalog.as_bytes().to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        stream("", b"BT /F1 24 Tf 20 100 Td (ab) Tj ET"),
        format!("<< /Type /Font /Subtype /TrueType /BaseFont /AAAAAA+ArialMT /Encoding /WinAnsiEncoding /FirstChar 97 /LastChar 98 /Widths [{a} {b}] /FontDescriptor 6 0 R >>").into_bytes(),
        b"<< /Type /FontDescriptor /FontName /AAAAAA+ArialMT /Flags 32 /FontBBox [-200 -300 1200 1000] /ItalicAngle 0 /Ascent 900 /Descent -300 /CapHeight 700 /StemV 80 /FontFile2 7 0 R >>".to_vec(),
        stream(&format!("/Length1 {}", FONT.len()), FONT),
    ])
}

/// [`paragraph_doc`], and `next` as a line of its own a line and a third below it: a link and
/// a highlight on it (objects 8 and 9), and a link far from both (10); then an annotation of each
/// kind `on` names over the words it lists (one quad a line; a link's a point past them each side,
/// as LaTeX's are); and `after` drawn after its text.
fn paragraph_doc_with(words: &[&str], next: Option<&str>, on: &[(&str, &[usize])], after: &str) -> (Vec<u8>, Vec<[f64; 4]>) {
    let w = |s: &str| s.chars().map(|c| glyph(c).1).sum::<f64>() * 12.0 / 1000.0;
    let (space, measure) = (w(" "), 110.0);
    let mut lines: Vec<Vec<&str>> = vec![Vec::new()];
    for word in words {
        let line = lines.last_mut().unwrap();
        let with = line.iter().map(|x| w(x)).sum::<f64>() + line.len() as f64 * space + w(word);
        if !line.is_empty() && with > measure {
            lines.push(vec![word]);
        } else {
            line.push(word);
        }
    }
    let mut content = String::from("BT /F1 12 Tf 20 150 Td");
    let mut rects = Vec::new();
    // Each word's line, and where along it it starts and ends.
    let mut spots = Vec::new();
    for (k, l) in lines.iter().enumerate() {
        let text = l.join(" ");
        for j in 0..l.len() {
            let x0 = 20.0 + w(&l[..j].join(" ")) + if j > 0 { space } else { 0.0 };
            spots.push((k, x0, x0 + w(l[j])));
        }
        if k > 0 {
            content.push_str(" 0 -14 Td");
        }
        content.push_str(&format!(" ({text}) Tj"));
        let base = 200.0 - (150.0 - 14.0 * k as f64);
        rects.push([20.0, base - 10.8, 20.0 + w(&text), base + 3.6]);
    }
    if let Some(t) = next {
        content.push_str(&format!(" 0 -18.7 Td ({t}) Tj"));
    }
    content.push_str(" ET ");
    content.push_str(after);
    let widths: Vec<String> = (32..=98).map(|c| match c as u8 as char { ' ' | 'a' | 'b' => glyph(c as u8 as char).1.to_string(), _ => "0".into() }).collect();
    let mut objs = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        Vec::new(),
        stream("", content.as_bytes()),
        format!("<< /Type /Font /Subtype /TrueType /BaseFont /DancingScript /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 98 /Widths [{}] /FontDescriptor 6 0 R >>", widths.join(" ")).into_bytes(),
        b"<< /Type /FontDescriptor /FontName /DancingScript /Flags 32 /FontBBox [-200 -300 1200 1000] /ItalicAngle 0 /Ascent 900 /Descent -300 /CapHeight 700 /StemV 80 /FontFile2 7 0 R >>".to_vec(),
        stream(&format!("/Length1 {}", FONT.len()), FONT),
    ];
    if let Some(t) = next {
        let (y, x1) = (150.0 - 14.0 * (lines.len() - 1) as f64 - 18.7, 20.0 + w(t));
        objs.push(format!("<< /Type /Annot /Subtype /Link /Rect [20 {} {x1} {}] /Border [0 0 0] /A << /S /URI /URI (https://example.org) >> >>", y - 3.0, y + 10.0).into_bytes());
        objs.push(format!("<< /Type /Annot /Subtype /Highlight /Rect [20 {} {x1} {}] /QuadPoints [20 {} {x1} {} 20 {} {x1} {}] /C [1 1 0] >>", y - 3.0, y + 10.0, y + 10.0, y + 10.0, y - 3.0, y - 3.0).into_bytes());
        objs.push(b"<< /Type /Annot /Subtype /Link /Rect [250 180 290 195] /Border [0 0 0] /A << /S /URI /URI (https://example.org) >> >>".to_vec());
    }
    for (kind, which) in on {
        let mut quads: Vec<[f64; 4]> = Vec::new();
        for &i in *which {
            let (k, x0, x1) = spots[i];
            let base = 150.0 - 14.0 * k as f64;
            match quads.last_mut() {
                Some(q) if q[1] == base - 3.0 => q[2] = x1,
                _ => quads.push([x0, base - 3.0, x1, base + 10.0]),
            }
        }
        let out = if *kind == "Link" { 1.0 } else { 0.0 };
        let quads: Vec<[f64; 4]> = quads.iter().map(|q| [q[0] - out, q[1], q[2] + out, q[3]]).collect();
        let rect = quads.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |r, q| [r[0].min(q[0]), r[1].min(q[1]), r[2].max(q[2]), r[3].max(q[3])]);
        let points: Vec<String> = quads.iter().map(|q| format!("{} {} {} {} {} {} {} {}", q[0], q[3], q[2], q[3], q[0], q[1], q[2], q[1])).collect();
        let extra = if *kind == "Link" { " /Border [0 0 0] /A << /S /URI /URI (https://example.org) >>" } else { " /C [1 1 0]" };
        objs.push(format!("<< /Type /Annot /Subtype /{kind} /Rect [{} {} {} {}] /QuadPoints [{}]{extra} >>", rect[0], rect[1], rect[2], rect[3], points.join(" ")).into_bytes());
    }
    let annots: Vec<String> = (8..=objs.len()).map(|n| format!("{n} 0 R")).collect();
    objs[2] = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >>{} >>", if annots.is_empty() { String::new() } else { format!(" /Annots [{}]", annots.join(" ")) }).into_bytes();
    (pdf(&objs), rects)
}


#[test]
fn the_space_a_shorter_paragraph_leaves_closes_up_with_the_text_below_and_its_marks() {
    let _turn = FONTS.lock().unwrap_or_else(|e| e.into_inner());
    let words = ["ab", "ba", "aab", "abb", "bab", "aba", "ab", "bba", "aab", "ba", "abab", "ab", "bab", "ba", "aab", "abba", "ab"];
    let below = |d: &EditDoc| text::runs(d, 0).unwrap().into_iter().find(|r| r.text == "ab ba").unwrap().rect;
    let marks = |d: &EditDoc| reader_ops::edit::annots::list(d, 0).unwrap().into_iter().map(|a| a.rect).collect::<Vec<_>>();
    // Its last line's words gone: a line's space left, and closing it up offered.
    let (bytes, lines) = paragraph_doc_with(&words, Some("ab ba"), &[], "");
    assert_eq!(lines.len(), 3);
    let mut d = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(bytes)), None, 0).unwrap()));
    let (was, marked) = (below(&d), marks(&d));
    let s = text::edit_block(&mut d, 0, &lines, &words[..13].join(" "), text::Grow::Push).unwrap();
    let c = s.close_up.expect("closing up isn't offered");
    assert!((c.by - 14.0).abs() < 0.01, "it'd close up {}", c.by);
    assert_eq!(below(&d), was, "the line below moved with the edit");
    // The line below comes up that far, and its link and highlight with it; the far link stays.
    d.apply(reader_ops::edit::Op::CloseUp { page: 0, lines: c.lines, by: c.by, leading: c.leading }).unwrap();
    let now = below(&d);
    assert!((was[1] - now[1] - 14.0).abs() < 0.01 && (now[0] - was[0]).abs() < 0.01, "the line below went from {was:?} to {now:?}");
    let marked_now = marks(&d);
    for k in 0..2 {
        assert!((marked[k][1] - marked_now[k][1] - 14.0).abs() < 0.01, "annotation {k} went from {:?} to {:?}", marked[k], marked_now[k]);
    }
    assert_eq!(marked_now[2], marked[2], "the link far from it moved");
    // Set close above a rule (a signature line's label, a caption): not parted from it.
    let (bytes, lines) = paragraph_doc_with(&words, Some("ab ba"), &[], "0.5 w 20 97 m 200 97 l S");
    let mut d = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(bytes)), None, 0).unwrap()));
    let s = text::edit_block(&mut d, 0, &lines, &words[..13].join(" "), text::Grow::Push).unwrap();
    assert_eq!(s.close_up, None, "closing up would part the line below from its rule");
    // Ink a little past its last line's box, as an italic's lean leaves: its own, no obstacle.
    let x = lines[1][2] + 2.0;
    let (bytes, lines) = paragraph_doc_with(&words, Some("ab ba"), &[], &format!("{x} {} 1 1 re f", 200.0 - lines[1][3] - 1.5));
    let mut d = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(bytes)), None, 0).unwrap()));
    let s = text::edit_block(&mut d, 0, &lines, &words[..13].join(" "), text::Grow::Push).unwrap();
    assert!(s.close_up.is_some(), "ink beside its last line stopped closing up");
}

#[test]
fn a_paragraph_whose_last_line_has_a_descender_grows_into_the_blank_space_below_it() {
    // A paragraph in Helvetica whose last line has a g, nothing below it.
    let para = ["When the cat sat on the mat, the dog", "lay by the door and watched the rain", "fall on the garden all day long until", "night came."];
    let content: String = para.iter().enumerate().map(|(k, t)| format!("BT /F1 12 Tf 72 {} Td ({t}) Tj ET\n", 700 - 14 * k)).collect();
    let bytes = pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        stream("", content.as_bytes()),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
    ]);
    let mut d = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(bytes)), None, 0).unwrap()));
    let lines: Vec<[f64; 4]> = text::runs(&d, 0).unwrap().into_iter().map(|r| r.rect).collect();
    assert_eq!(lines.len(), 4);
    let longer = format!("{} Then the cat went in and the dog followed it.", para.join(" "));
    text::edit_block(&mut d, 0, &lines, &longer, text::Grow::Push).unwrap();
}

#[test]
fn text_kept_between_two_changes_keeps_its_style() {
    let _turn = FONTS.lock().unwrap_or_else(|e| e.into_inner());
    let w = |s: &str| s.chars().map(|c| glyph(c).1).sum::<f64>() * 12.0 / 1000.0;
    // A paragraph whose middle line has a word in red.
    let said = ["ab ba aab abb", "bab aba ab bba", "aab ba abab"];
    let content = "BT /F1 12 Tf 20 150 Td (ab ba aab abb) Tj 0 -14 Td (bab ) Tj 1 0 0 rg (aba) Tj 0 g ( ab bba) Tj 0 -14 Td (aab ba abab) Tj ET";
    let lines: Vec<[f64; 4]> = said.iter().enumerate().map(|(k, t)| [20.0, 50.0 + 14.0 * k as f64 - 10.8, 20.0 + w(t), 50.0 + 14.0 * k as f64 + 3.6]).collect();
    let widths: Vec<String> = (32..=98).map(|c| match c as u8 as char { ' ' | 'a' | 'b' => glyph(c as u8 as char).1.to_string(), _ => "0".into() }).collect();
    let bytes = pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        stream("", content.as_bytes()),
        format!("<< /Type /Font /Subtype /TrueType /BaseFont /DancingScript /Encoding /WinAnsiEncoding /FirstChar 32 /LastChar 98 /Widths [{}] /FontDescriptor 6 0 R >>", widths.join(" ")).into_bytes(),
        b"<< /Type /FontDescriptor /FontName /DancingScript /Flags 32 /FontBBox [-200 -300 1200 1000] /ItalicAngle 0 /Ascent 900 /Descent -300 /CapHeight 700 /StemV 80 /FontFile2 7 0 R >>".to_vec(),
        stream(&format!("/Length1 {}", FONT.len()), FONT),
    ]);
    let d = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(bytes)), None, 0).unwrap()));
    // Words typed at its start and at its end in one go: the red word between them stays red.
    let mut e = text::Editing::block(&d, 0, &lines, 1.0).unwrap();
    let from = e.text();
    let p = e.preview(&format!("ab {from} ba"), text::Search::Full).unwrap();
    let red = p.colors.iter().filter(|c| **c == [1.0, 0.0, 0.0]).count();
    assert_eq!(red, 3, "{} glyphs in red, of {}", red, p.colors.len());
}

#[test]
fn a_line_in_times_without_its_widths_is_measured_by_its_metrics_and_edits() {
    let _turn = FONTS.lock().unwrap_or_else(|e| e.into_inner());
    let bytes = pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        stream("", b"BT /F1 13 Tf 20 100 Td (Lorem ipsum) Tj ET"),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding /WinAnsiEncoding >>".to_vec(),
    ]);
    let mut d = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(bytes)), None, 0).unwrap()));
    let r = text::runs(&d, 0).unwrap().remove(0);
    assert_eq!(r.blocked, None);
    // Times-Roman's AFM: "Lorem ipsum" is 5361 thousandths of an em.
    assert!((r.rect[2] - r.rect[0] - 5.361 * 13.0).abs() < 0.01, "{:?}", r.rect);
    d.apply(reader_ops::edit::Op::EditText { page: 0, index: 0, text: "Caf\u{e9} cr\u{e8}me".into(), font: None }).unwrap();
    assert_eq!(text::runs(&d, 0).unwrap()[0].text, "Caf\u{e9} cr\u{e8}me");
}

#[test]
fn saving_after_page_text_edits_rewrites_the_file_so_the_old_text_is_gone() {
    let _turn = FONTS.lock().unwrap_or_else(|e| e.into_inner());
    let mut d = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(simple_doc())), None, 0).unwrap()));
    d.apply(reader_ops::edit::Op::EditText { page: 0, index: 0, text: "ba".into(), font: None }).unwrap();
    let mut out = Vec::new();
    let report = d.save_to(&mut out, &reader_ops::pdf::SaveOptions::default()).unwrap();
    assert_eq!(report.mode, "rewrite", "{}", report.reason);
    assert!(!out.windows(7).any(|w| w == b"(ab) Tj"), "the old text is still in the file");
    // A signature does not make a content change safe to append.
    let signed = simple_doc_with("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [<< /FT /Sig /T (s) /V << /Type /Sig /ByteRange [0 10 20 10] /Contents <0102> >> >>] >> >>");
    let mut d = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(signed)), None, 0).unwrap()));
    d.apply(reader_ops::edit::Op::EditText { page: 0, index: 0, text: "ba".into(), font: None }).unwrap();
    assert!(d.requires_signed_copy());
    let mut copy = Vec::new();
    let report = d.save_to(&mut copy, &Default::default()).unwrap();
    assert_eq!(report.mode, "rewrite");
    assert_eq!(report.signatures, 1);
    assert!(report.reason.contains("invalidates existing digital signatures"));
    assert!(!copy.windows(7).any(|w| w == b"(ab) Tj"));
    let forced = reader_ops::pdf::SaveOptions { mode: reader_ops::pdf::SaveMode::Incremental, ..Default::default() };
    let mut out = Vec::new();
    assert!(d.save_to(&mut out, &forced).is_err());
    assert!(out.is_empty());
    d.undo().unwrap();
    assert!(!d.requires_signed_copy());
}

#[test]
fn signed_page_image_removal_requires_a_rewritten_copy() {
    let bytes = pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] >> >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << /XObject << /Im 5 0 R >> >> >>".to_vec(),
        stream("", b"q 50 0 0 50 0 0 cm /Im Do Q"),
        stream("/Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceRGB /BitsPerComponent 8", &[255, 0, 0]),
        b"<< /FT /Sig /T (Signed) /V << /Type /Sig /SubFilter /ETSI.CAdES.detached /ByteRange [0 10 20 10] /Contents <0102> >> >>".to_vec(),
    ]);
    let mut d = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(bytes)), None, 0).unwrap()));
    d.apply(reader_ops::edit::Op::RemovePageImage { page: 0, index: 0 }).unwrap();
    assert!(d.requires_signed_copy());
    let mut out = Vec::new();
    let report = d.save_to(&mut out, &Default::default()).unwrap();
    assert_eq!(report.mode, "rewrite");
    assert!(report.reason.contains("invalidates existing digital signatures"));
    assert!(!out.windows(6).any(|w| w == b"/Im Do"));
    let reopened = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(out)), None, 0).unwrap()));
    assert_eq!(reopened.signatures(), 0);
}

#[test]
fn an_ocr_text_layer_keeps_arabic_words_their_spaces_and_their_order() {
    // Boxes from the top of the page, clockwise from the top-left, the line read right to left:
    // Arabic (one pair 0.01 pt apart), Latin and CJK without spaces.
    let quad = |x0: f64, x1: f64, y0: f64, y1: f64| [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    let word = |text: &str, quad: [[f64; 2]; 4]| LayerWord { text: text.into(), quad };
    let words = vec![
        word("النص", quad(200.0, 260.0, 90.0, 110.0)),
        word("العربي", quad(140.0, 199.99, 90.0, 110.0)),
        word("للاختبار", quad(60.0, 135.0, 90.0, 110.0)),
        word("٣٢١", quad(30.0, 55.0, 90.0, 110.0)),
        word("Hello", quad(20.0, 70.0, 60.0, 72.0)),
        word("world", quad(75.0, 130.0, 60.0, 72.0)),
        word("東京", quad(20.0, 60.0, 30.0, 42.0)),
        word("都", quad(60.0, 80.0, 30.0, 42.0)),
    ];
    let mut d = reader_ops::edit::new_blank(1, [300.0, 200.0]).unwrap();
    d.apply(reader_ops::edit::Op::AddTextLayer { page: 0, words }).unwrap();
    let doc = reader_core::Document::from_bytes(d.to_bytes(&reader_ops::pdf::SaveOptions::default()).unwrap(), None).unwrap();
    let tp = doc.text_page(0).unwrap();
    let text = tp.text();
    assert!(text.contains("النص العربي للاختبار ٣٢١"), "{text:?}");
    assert_eq!(tp.find("النص", reader_core::SearchOptions::default()).len(), 1);
    assert_eq!(tp.find("للاختبار", reader_core::SearchOptions::default()).len(), 1);
    assert_eq!(tp.find("٣٢١", reader_core::SearchOptions::default()).len(), 1);
    assert!(text.contains("Hello world"), "{text:?}");
    assert!(text.contains("東京都"), "{text:?}");
    assert!(doc.ocr_regions(0).unwrap().is_empty());
}

#[test]
fn editing_latin_text_to_cyrillic_keeps_the_line_as_one_unbroken_run() {
    let _turn = FONTS.lock().unwrap_or_else(|e| e.into_inner());
    let content = concat!(
        "BT
",
        "/F1 11 Tf 1 0 0 1 64 680 Tm (Search finds any word in the document.) Tj
",
        "/F1 11 Tf 1 0 0 1 64 652 Tm (Page 2 has a small form to fill in and sign.) Tj
",
        "ET
",
    );
    let bytes = pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        stream("", content.as_bytes()),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
    ]);
    let mut d = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(bytes)), None, 0).unwrap()));
    assert_eq!(text::runs(&d, 0).unwrap().len(), 2);

    // Swap a multi-word middle span to Russian Cyrillic (as a keyboard layout switcher does).
    let mixed = "Search f\u{0448}\u{0442}\u{0432}\u{044b} \u{0444}\u{0442}\u{043d} \u{0446}\u{0449}\u{043a}\u{0432} \u{0448}\u{0442} \u{0435}\u{0440}\u{0443} document.";
    let res = d.apply(reader_ops::edit::Op::EditText { page: 0, index: 0, text: mixed.into(), font: None }).unwrap();
    let reader_ops::edit::OpResult::Text(setting) = res else { panic!("expected OpResult::Text") };
    assert!(setting.fallbacks.iter().all(|f| !f.chars.contains(&' ')), "spaces must not be reported as missing glyphs: {:?}", setting.fallbacks);

    // The edited line stays ONE unbroken run (never cut into per-word or per-font pieces).
    let runs = text::runs(&d, 0).unwrap();
    assert_eq!(runs.len(), 2, "expected 2 runs on the page, got {runs:?}");
    assert_eq!(runs[0].text, mixed);
    assert_eq!(runs[0].font, "Helvetica");
    assert_eq!(runs[1].text, "Page 2 has a small form to fill in and sign.");

    // Re-editing the mixed Latin+Cyrillic run (both preview and commit) still edits the whole line.
    let updated = "Search f\u{043f}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442} \u{043c}\u{0438}\u{0440} document.";
    let pv = text::Editing::run(&d, 0, 0, 1.0).unwrap().preview(updated, text::Search::Full).unwrap();
    assert_eq!(pv.carets.len(), updated.chars().count() + 1);
    d.apply(reader_ops::edit::Op::EditText { page: 0, index: 0, text: updated.into(), font: None }).unwrap();
    let runs = text::runs(&d, 0).unwrap();
    assert_eq!(runs.len(), 2, "re-editing mixed line must keep 1 run: {runs:?}");
    assert_eq!(runs[0].text, updated);

    // Save and reopen: extracted text is intact and the line is still one unbroken run.
    let saved = d.to_bytes(&reader_ops::pdf::SaveOptions::default()).unwrap();
    let view = reader_core::Document::from_bytes(saved.clone(), None).unwrap();
    assert!(view.text_page(0).unwrap().text().contains(updated));
    let reopened = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(saved)), None, 0).unwrap()));
    let runs = text::runs(&reopened, 0).unwrap();
    assert_eq!(runs.len(), 2, "reopened mixed line must stay 1 run: {runs:?}");
    assert_eq!(runs[0].text, updated);

    // Swapping back to pure Latin heals cleanly and undo/redo restores each step.
    let original = "Search finds any word in the document.";
    d.apply(reader_ops::edit::Op::EditText { page: 0, index: 0, text: original.into(), font: None }).unwrap();
    assert_eq!(text::runs(&d, 0).unwrap()[0].text, original);
    d.undo().unwrap();
    assert_eq!(text::runs(&d, 0).unwrap()[0].text, updated);
    d.undo().unwrap();
    assert_eq!(text::runs(&d, 0).unwrap()[0].text, mixed);
    d.undo().unwrap();
    assert_eq!(text::runs(&d, 0).unwrap()[0].text, original);
}

#[test]
fn pressing_return_during_text_edit_creates_a_new_line_in_runs_and_paragraphs() {
    let _turn = FONTS.lock().unwrap_or_else(|e| e.into_inner());
    // 1. Single-line run split with Return (using relative Td for the line below to verify tlm is restored).
    let content = "BT /F1 11 Tf 64 680 Td (Search finds any word in the document.) Tj 0 -32 Td (Page 2 has a small form.) Tj ET";
    let bytes = pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        stream("", content.as_bytes()),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
    ]);
    let mut d = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(bytes)), None, 0).unwrap()));
    let below_before = text::runs(&d, 0).unwrap()[1].rect;

    // Live preview on a trailing newline places the caret on the new baseline below.
    let mut editing = text::Editing::run(&d, 0, 0, 1.0).unwrap();
    let pv = editing.preview("Search finds\n", text::Search::Full).unwrap();
    assert_eq!(pv.carets.len(), "Search finds\n".chars().count() + 1);
    assert!(*pv.baselines.last().unwrap() > pv.baselines[0] + 10.0, "caret after Enter must move to the next line: {:?}", pv.baselines);

    // Committing a multiline edit creates two lines (including Cyrillic) without moving text below.
    let split = "Search finds any word\n\u{0432} \u{0434}\u{043e}\u{043a}\u{0443}\u{043c}\u{0435}\u{043d}\u{0442}\u{0435}.";
    d.apply(reader_ops::edit::Op::EditText { page: 0, index: 0, text: split.into(), font: None }).unwrap();
    let runs = text::runs(&d, 0).unwrap();
    assert_eq!(runs.len(), 3, "expected 2 split lines + 1 untouched line below: {runs:?}");
    assert_eq!(runs[0].text, "Search finds any word");
    assert_eq!(runs[1].text, "\u{0432} \u{0434}\u{043e}\u{043a}\u{0443}\u{043c}\u{0435}\u{043d}\u{0442}\u{0435}.");
    assert!(runs[1].rect[1] > runs[0].rect[1] + 10.0, "second line must sit below first: {:?} vs {:?}", runs[0].rect, runs[1].rect);
    assert_eq!(runs[2].text, "Page 2 has a small form.");
    assert!((runs[2].rect[1] - below_before[1]).abs() < 0.05, "line below must stay put: {:?} vs {:?}", runs[2].rect, below_before);

    // Undo restores the original single run.
    d.undo().unwrap();
    assert_eq!(text::runs(&d, 0).unwrap().len(), 2);

    // 2. Paragraph edit with an explicit Return creates a real hard line break.
    let para = ["When the cat sat on the mat, the dog", "lay by the door and watched the rain", "fall on the garden all day long until", "night came."];
    let pcontent: String = para.iter().enumerate().map(|(k, t)| format!("BT /F1 12 Tf 72 {} Td ({t}) Tj ET\n", 700 - 14 * k)).collect();
    let pbytes = pdf(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
        stream("", pcontent.as_bytes()),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
    ]);
    let mut pd = EditDoc::open(Arc::new(Source::open(Arc::new(Bytes::Owned(pbytes)), None, 0).unwrap()));
    let lines: Vec<[f64; 4]> = text::runs(&pd, 0).unwrap().into_iter().map(|r| r.rect).collect();
    let broken = "When the cat sat\non the mat, the dog lay by the door and watched the rain fall on the garden all day long until night came.";
    let mut pe = text::Editing::block(&pd, 0, &lines, 1.0).unwrap();
    let ppv = pe.preview("When the cat sat\n", text::Search::Full).unwrap();
    assert_eq!(ppv.carets.len(), "When the cat sat\n".chars().count() + 1);
    assert!(*ppv.baselines.last().unwrap() > ppv.baselines[0] + 10.0, "paragraph caret after Enter must move down: {:?}", ppv.baselines);
    text::edit_block(&mut pd, 0, &lines, broken, text::Grow::Push).unwrap();
    let pruns = text::runs(&pd, 0).unwrap();
    assert_eq!(pruns[0].text, "When the cat sat", "hard line break must end the first line at Return: {pruns:?}");
    assert!(pruns[1].text.starts_with("on the mat,"), "second line must start after Return: {pruns:?}");
}

// Real PDF fixtures for the plugin query boundary.
fn query_document(catalog: &str, annots: &str, content: &[u8], extra: &[Vec<u8>]) -> reader_core::Document {
    let mut objects = vec![
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>").into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> {annots} >>").into_bytes(),
        stream("", content),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
    ];
    objects.extend_from_slice(extra);
    reader_core::Document::from_bytes(pdf(&objects), None).unwrap()
}

#[test]
fn plugin_query_field_flags_come_from_the_field() {
    for (kind, flags, expected) in [("Tx", 8192, "text"), ("Tx", 4, "text"), ("Sig", 0, "signature")] {
        let field = format!("<< /T (pin) /FT /{kind} /Ff {flags} /V (1234) /Kids [7 0 R] >>").into_bytes();
        let widget = b"<< /Type /Annot /Subtype /Widget /FT /Tx /Ff 0 /Parent 6 0 R /Rect [72 700 172 720] /P 3 0 R >>".to_vec();
        let doc = query_document("/AcroForm << /Fields [6 0 R] >>", "/Annots [7 0 R]", b"", &[field, widget]);
        let context = reader_ops::plugin::context(&doc, 0, 1, &["pdf.query"]);
        let field = &context["query"]["fields"][0];
        assert_eq!(field["name"], "pin", "{context}");
        assert_eq!(field["type"], expected, "{context}");
        assert!(field["value"].is_null(), "restricted value exported: {context}");
    }
}

#[test]
fn plugin_query_widget_appearance_cannot_escape_its_box() {
    let grid = b"0.5 w 200 200 m 400 200 l S 200 240 m 400 240 l S 200 280 m 400 280 l S 200 200 m 200 280 l S 300 200 m 300 280 l S 400 200 m 400 280 l S BT /F1 10 Tf 310 260 Td (20) Tj 0 -40 Td (40) Tj -100 0 Td (30) Tj ET";
    let ap = stream("/Type /XObject /Subtype /Form /BBox [0 0 100 20] /Resources << /Font << /F1 5 0 R >> >>", b"BT /F1 10 Tf 138 -440 Td (SECRET) Tj ET");
    let field = b"<< /Type /Annot /Subtype /Widget /T (pin) /FT /Tx /Ff 8196 /V (SECRET) /Rect [72 700 172 720] /P 3 0 R /AP << /N 7 0 R >> >>".to_vec();
    let doc = query_document("/AcroForm << /Fields [6 0 R] >>", "/Annots [6 0 R]", grid, &[field, ap]);
    let query = reader_ops::plugin::context(&doc, 0, 1, &["pdf.query"]);
    let table = reader_ops::plugin::context(&doc, 0, 1, &["table.compute"]);
    assert!(!query.to_string().contains("SECRET"), "appearance text exported: {query}");
    assert!(!table.to_string().contains("SECRET"), "appearance text exported: {table}");
    assert!(query["query"]["words"].as_array().unwrap().iter().any(|w| w["text"] == "20"));
}

#[test]
fn plugin_query_destination_scan_is_bounded() {
    // The destination comes after the page-wide name-pair budget. Repeated short entries keep
    // the boundary test small; the old walker scanned every pair and resolved the target.
    let entries = "(a) null ".repeat(10_000);
    let catalog = format!("/Names << /Dests << /Names [{entries}(target) [3 0 R /Fit]] >> >>");
    let link = b"<< /Type /Annot /Subtype /Link /Rect [20 20 40 40] /Dest (target) >>".to_vec();
    let doc = query_document(&catalog, "/Annots [6 0 R]", b"", std::slice::from_ref(&link));
    let context = reader_ops::plugin::context(&doc, 0, 1, &["pdf.query"]);
    assert!(context["query"]["issues"].as_array().unwrap().iter().any(|i| i["message"].as_str().is_some_and(|s| s.contains("link destination target not found"))), "{context}");
    // Both destination representations still resolve an ordinary link.
    for catalog in ["/Dests << /target [3 0 R /Fit] >>", "/Names << /Dests << /Names [(target) [3 0 R /Fit]] >> >>"] {
        let doc = query_document(catalog, "/Annots [6 0 R]", b"", std::slice::from_ref(&link));
        let context = reader_ops::plugin::context(&doc, 0, 1, &["pdf.query"]);
        assert_eq!(context["query"]["issues"], serde_json::json!([]), "{context}");
    }
}

#[test]
fn plugin_query_large_cover_is_bounded() {
    let doc = query_document("", "", b"BT /F1 12 Tf 72 720 Td (A) Tj ET -1000000000 -1000000000 2000000000 2000000000 re f", &[]);
    let context = reader_ops::plugin::context(&doc, 0, 1, &["table.compute"]);
    assert_eq!(context["table"]["rows"], serde_json::json!([]), "{context}");
    let (_, content) = doc.styled_page(0).unwrap();
    assert!(content.glyphs.iter().any(|g| g.text == "A" && g.covered));
}

#[test]
fn standard_font_aliases_draw_with_the_same_widths() {
    use reader_core::{CancelToken, Document, RenderRequest};
    let render = |names: &str| {
        let bytes = pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 50] /Resources << /Font << /F 4 0 R >> >> /Contents 5 0 R >>".to_vec(),
            format!("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 {names}] >> >>").into_bytes(),
            stream("", b"BT /F 24 Tf 10 12 Td (ABCDEFGHI) Tj ET"),
        ]);
        Document::from_bytes(bytes, None).unwrap().render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap().data
    };
    let expected = render("/bar /macron /mu /periodcentered /hyphen /space /space /hyphen");
    let actual = render("/verticalbar /overscore /mu1 /middot /softhyphen /nonbreakingspace /nbspace /sfthyphen");
    assert!(expected.as_chunks::<4>().0.iter().any(|p| p != &expected[..4]));
    assert!(actual == expected, "aliases changed the rendered glyphs or their spacing");
}

#[cfg(feature = "system-fonts")]
#[test]
fn standard_font_draws_missing_letters_with_a_system_face() {
    // Requires Helvetica or a metric twin such as Liberation Sans with Ő and ő.
    if std::env::var_os("READER_TEST_SYSTEM_FONTS").is_none() {
        return;
    }
    use reader_core::{CancelToken, Document, RenderRequest};
    let extent = |text: &str, widths: &str| {
        let bytes = pdf(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 50] /Resources << /Font << /F 4 0 R >> >> /Contents 5 0 R >>".to_vec(),
            format!("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica {widths} /Encoding << /Differences [65 /Odblacute /odblacute] >> >>").into_bytes(),
            stream("", format!("BT /F 24 Tf 10 12 Td ({text}) Tj ET").as_bytes()),
        ]);
        let doc = Document::from_bytes(bytes, None).unwrap();
        let page = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
        let pixels = page.data.as_chunks::<4>().0;
        pixels.iter().enumerate().filter(|(_, p)| **p != pixels[0]).map(|(i, _)| i % page.width as usize).max().expect("letter did not draw")
    };
    let first = extent("A", "");
    let second = extent("B", "");
    assert!(extent("AB", "") > first.max(second), "letters overlap");
    let widths = "/FirstChar 65 /LastChar 66 /Widths [1500 600]";
    assert_eq!(extent("AB", widths), extent("B", widths) + 36, "explicit width must advance by 1.5 em");
}
