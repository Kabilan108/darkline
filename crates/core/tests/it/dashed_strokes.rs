//! Strokes of dashes too fine to draw are drawn solid at the dashes' mean coverage. Drawn one by
//! one, two of them meeting inside a pixel each left the other's part of it uncovered, so a page
//! of abutting hatched bands came out striped with light seams. A pixel half covered by each of
//! two such strokes is as dark as one they both cover; one stroke over another composites.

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
fn abutting_fine_dashes_leave_no_seam() {
    // Black bands 4 pt wide, half inked: from y 6.5 to 10.5 and from 10.5 to 14.5 (pixel row 9
    // holds the seam, half of it each band's), then a third over the second.
    let dashed = "[0.001 0.001] 0 d 4 w";
    let doc = Document::from_bytes(pdf(&format!("0 G {dashed} 0 8.5 m 40 8.5 l S 0 12.5 m 40 12.5 l S")), None).unwrap();
    let page = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    let at = |x: u32, y: u32| page.data[((y * page.width + x) * 4) as usize];
    for x in [3, 20, 36] {
        let inside = at(x, 7);
        assert!(inside.abs_diff(128) <= 1, "half inked: {inside}");
        assert!(at(x, 9).abs_diff(inside) <= 1, "seam {} against {inside}", at(x, 9));
        assert!(at(x, 11).abs_diff(inside) <= 1);
    }
    let doc = Document::from_bytes(pdf(&format!("0 G {dashed} 0 8.5 m 40 8.5 l S 0 8.5 m 40 8.5 l S")), None).unwrap();
    let page = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    // Half over half: a quarter left.
    assert!(page.data[((11 * page.width + 20) * 4) as usize].abs_diff(64) <= 1);
}
