//! A fill whose parts overlap inside pixels was drawn as dark as the sum of their coverages:
//! 333,334 thin triangles crossing a page in one path came out with coverage `min(1, area)`
//! instead of their union's. A pixel half covered by thousands of copies of one shape is half
//! covered.

use reader_core::{CancelToken, Document, RenderRequest};

fn pdf(content: &str) -> Vec<u8> {
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 20] /Contents 4 0 R >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let x = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f\r\n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

#[test]
fn overlapping_parts_cover_their_union() {
    // One path: 4096 copies of a rectangle over the left half of pixel column 10, nonzero and
    // even-odd (an even count of copies winds to nothing in even-odd).
    let copies = "10 0 0.5 20 re ".repeat(4096);
    let doc = Document::from_bytes(pdf(&format!("0 g {copies}f")), None).unwrap();
    let page = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    let at = |x: u32, y: u32| page.data[((y * page.width + x) * 4) as usize];
    for y in [2, 10, 17] {
        assert!(at(10, y).abs_diff(128) <= 4, "half covered: {} at y {y}", at(10, y));
        assert_eq!(at(9, y), 255);
        assert_eq!(at(11, y), 255);
    }
    let doc = Document::from_bytes(pdf(&format!("0 g {copies}f*")), None).unwrap();
    let page = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    assert_eq!(page.data[(10 * page.width + 10) as usize * 4], 255);
}