//! A clip narrowed and its region filled again blended each fill into the next along their
//! shared edges: the clips' coverages multiplied, and each fill went over the last by coverage.
//! 100,000 nested circles a page, each filled, came out 2.9 of 255 a channel off. Filled red
//! and then, under the same circle again, blue, a page shows no red.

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
fn a_region_filled_again_under_the_same_clip_hides_the_first_fill() {
    let circle = "26 10 m 26 13.3 23.3 16 20 16 c 16.7 16 14 13.3 14 10 c 14 6.7 16.7 4 20 4 c 23.3 4 26 6.7 26 10 c W n ";
    // A content stream past the drawing budget in bytes draws on the batched path, as such a
    // page does; a comment makes it that long.
    let content = format!("{circle}1 0 0 rg 0 0 40 20 re f {circle}0 0 1 rg 0 0 40 20 re f\n%{}", "x".repeat(8_000_000));
    let doc = Document::from_bytes(pdf(&content), None).unwrap();
    let page = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    let mut edge = 0;
    for (i, p) in page.data.as_chunks::<4>().0.iter().enumerate() {
        // White and blue have as much red as green: red ink would have more.
        assert!(p[0].abs_diff(p[1]) <= 1, "red at pixel {i}: {p:?}");
        edge += usize::from(p[1] > 0 && p[1] < 255);
    }
    assert!(edge > 0, "the circle's edge is antialiased");
    assert_eq!(&page.data[((10 * page.width + 20) * 4) as usize..][..3], &[0, 0, 255]);
}

#[test]
fn a_clip_curve_reaching_far_off_the_page_draws_at_once() {
    // A control point 10^40 away, its ends on the page: subdivided evenly to a hundredth of a
    // pixel, it would take some 10^20 steps.
    let far = format!("1{}.0", "0".repeat(40));
    let circle = "26 10 m 26 13.3 23.3 16 20 16 c 16.7 16 14 13.3 14 10 c 14 6.7 16.7 4 20 4 c 23.3 4 26 6.7 26 10 c W n ";
    let content = format!(
        "{circle}1 0 0 rg 0 0 40 20 re f 20 10 m {far} 0 21 11 20 14 c 30 14 l h W n 0 0 1 rg 0 0 40 20 re f\n%{}",
        "x".repeat(8_000_000)
    );
    let doc = Document::from_bytes(pdf(&content), None).unwrap();
    let page = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    assert_eq!(&page.data[..3], &[255, 255, 255]);
}