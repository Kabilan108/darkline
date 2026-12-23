//! Text drawn over a picture stays in the flow: invisible text (`3 Tr`, an OCR layer) is never
//! hidden by the picture's image, and readable text on a placed image (a sentence, a heading, a
//! card of aligned lines) is the page's text, not the picture's labels. Short isolated labels on
//! a diagram are still absorbed, and running prose over a background picture still drops it.

use reader_core::{CancelToken, Document};
use reader_export::{Block, Pass, flow, plain};

/// A PDF from objects (each without `N 0 obj`).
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

fn obj(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut s = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    s.extend_from_slice(data);
    s.extend_from_slice(b"\nendstream");
    s
}

/// A page `w` x `h` drawing `content`, with a 1 x 1 grey image as `/Im` and Helvetica as `/F1`.
fn page(w: f32, h: f32, content: &str) -> Vec<u8> {
    pdf(&[
        obj("<< /Type /Catalog /Pages 2 0 R >>"),
        obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        obj(&format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Contents 4 0 R /Resources << /Font << /F1 6 0 R >> /XObject << /Im 5 0 R >> >> >>"
        )),
        stream("", content.as_bytes()),
        stream("/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8", &[0]),
        obj("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
    ])
}

/// The page's text in the flow, block by block.
fn read(bytes: Vec<u8>, name: &str) -> (Vec<Block>, Vec<String>) {
    let path = std::env::temp_dir().join(format!("reader-export-figures-{name}-{}.pdf", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    let doc = Document::open(&path).unwrap();
    let cancel = CancelToken::new();
    let pass = Pass::sample(&doc, &cancel).unwrap();
    let f = flow(&doc, &[0], &pass, &cancel).unwrap();
    let _ = std::fs::remove_file(&path);
    let blocks = f.blocks.iter().map(|b| b.block.clone()).collect();
    let paras = f
        .blocks
        .iter()
        .filter_map(|b| if let Block::Para(t) = &b.block { Some(plain(t)) } else { None })
        .collect();
    (blocks, paras)
}

#[test]
fn invisible_text_over_a_picture_stays_in_the_flow() {
    let content = "q 500 0 0 496 0 0 cm /Im Do Q\n\
                   BT /F1 11 Tf 3 Tr 40 380 Td (invisible words over the picture) Tj ET\n\
                   BT /F1 11 Tf 540 400 Td (right column words here) Tj ET\n";
    let (blocks, paras) = read(page(794.0, 496.0, content), "invisible");
    let fig = blocks.iter().position(|b| matches!(b, Block::Figure { .. })).unwrap_or_else(|| panic!("the picture left the flow: {blocks:?}"));
    let text = paras.join(" ");
    let (hidden, right) = (
        text.find("invisible words over the picture").unwrap_or_else(|| panic!("invisible text dropped: {paras:?}")),
        text.find("right column words here").unwrap_or_else(|| panic!("right column dropped: {paras:?}")),
    );
    let first = blocks.iter().position(|b| matches!(b, Block::Para(t) if plain(t).contains("invisible words over the picture"))).unwrap();
    assert!(fig < first, "the picture came after its text: {blocks:?}");
    assert!(hidden < right, "the right column came before the text over the picture: {paras:?}");
}

#[test]
fn readable_text_over_a_picture_stays_in_the_flow() {
    let content = "q 500 0 0 496 0 0 cm /Im Do Q\n\
                   BT /F1 16 Tf 60 400 Td (Employee file) Tj ET\n\
                   BT /F1 11 Tf 60 380 Td (Review: Exceeds) Tj ET\n\
                   BT /F1 11 Tf 60 362 Td (Desk: 7) Tj ET\n\
                   BT /F1 11 Tf 60 330 Td (This card sits on the illustration.) Tj ET\n\
                   BT /F1 11 Tf 540 400 Td (right column words here) Tj ET\n";
    let (blocks, paras) = read(page(794.0, 496.0, content), "readable");
    let fig = blocks.iter().position(|b| matches!(b, Block::Figure { .. })).unwrap_or_else(|| panic!("the picture left the flow: {blocks:?}"));
    let at = |want: &str| blocks.iter().position(|b| matches!(b, Block::Para(t) if plain(t).contains(want))).unwrap_or_else(|| panic!("{want:?} dropped: {paras:?}"));
    for want in ["Employee file", "Review: Exceeds", "Desk: 7", "This card sits on the illustration."] {
        assert!(fig < at(want), "the picture came after {want:?}: {blocks:?}");
        assert!(at(want) < at("right column words here"), "{want:?} came after the right column: {blocks:?}");
    }
}

#[test]
fn isolated_panel_labels_are_still_absorbed() {
    let content = "q 100 0 0 100 30 200 cm /Im Do Q\n\
                   BT /F1 11 Tf 45 250 Td (A) Tj ET\n\
                   BT /F1 11 Tf 95 250 Td (B) Tj ET\n";
    let (blocks, paras) = read(page(400.0, 400.0, content), "labels");
    assert!(blocks.iter().any(|b| matches!(b, Block::Figure { .. })), "the diagram left the flow: {blocks:?}");
    assert!(!paras.iter().any(|p| p.trim() == "A" || p.trim() == "B"), "panel labels left the figure: {paras:?}");
}

#[test]
fn prose_below_a_caption_continues_in_the_next_column() {
    let content = "q 210 0 0 70 50 490 cm /Im Do Q\n\
                   BT /F1 7 Tf 90 466 Td (Time in seconds) Tj ET\n\
                   BT /F1 9 Tf 55 450 Td (Figure 3: Arrival times.) Tj ET\n\
                   BT /F1 9 Tf 55 439 Td (The curves overlap.) Tj ET\n\
                   BT /F1 10 Tf 50 423 Td (how long did the readers wait for the first page) Tj ET\n\
                   BT /F1 10 Tf 50 411 Td (to appear? We measured the delay in each trial,) Tj ET\n\
                   BT /F1 10 Tf 320 530 Td (and found that the wait was quite short.) Tj ET\n";
    let (blocks, paras) = read(page(600.0, 600.0, content), "caption");
    let caption = "Figure 3: Arrival times. The curves overlap.";
    assert!(blocks.iter().any(|b| matches!(b, Block::Figure { alt, .. } if alt == caption)));
    assert!(blocks.iter().any(|b| matches!(b, Block::Caption(t) if plain(t) == caption)));
    assert_eq!(paras, ["Time in seconds", "how long did the readers wait for the first page to appear? We measured the delay in each trial, and found that the wait was quite short."]);
}

#[test]
fn prose_over_a_background_picture_still_drops_it() {
    let content = "q 500 0 0 496 0 0 cm /Im Do Q\n\
                   BT /F1 11 Tf 40 420 Td (one two three four five six seven eight nine) Tj ET\n\
                   BT /F1 11 Tf 40 400 Td (ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen) Tj ET\n\
                   BT /F1 11 Tf 40 380 Td (nineteen twenty twentyone twentytwo twentythree twentyfour twentyfive twentysix twentyseven) Tj ET\n";
    let (blocks, paras) = read(page(794.0, 496.0, content), "prose");
    assert!(!blocks.iter().any(|b| matches!(b, Block::Figure { .. })), "a background picture stayed: {blocks:?}");
    let text = paras.join(" ");
    for want in ["one two three four five six seven eight nine", "twentyseven"] {
        assert!(text.contains(want), "{want:?} dropped: {paras:?}");
    }
}
