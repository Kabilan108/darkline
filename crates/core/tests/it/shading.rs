//! A shading drawn through a texture (function-based, a mesh, an axial one that stops inside the
//! area painted) took its edge pixels from the opposite edge: the texture repeated, so a clip
//! edge in the middle of a pixel blended the last column with the first. Black to white across
//! a box left a grey line down its white end.

use reader_core::{Bitmap, CancelToken, Document, RenderRequest};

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
    let mut v = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    v.extend_from_slice(data);
    v.extend_from_slice(b"\nendstream");
    v
}

fn px(b: &Bitmap, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * b.width + x) * 4) as usize;
    [b.data[i], b.data[i + 1], b.data[i + 2]]
}

#[test]
fn a_sampled_shadings_edge_pixels_are_its_own_edge() {
    // Two boxes from x = 20.5 to 120.5, black at the left to white at the right: a function-based
    // shading above (pixel rows 40 to 90), a triangle mesh below (rows 120 to 170).
    let mesh = [0, 0, 0, 0, 0, 255, 0, 255, 0, 0, 255, 0, 0, 255, 0, 255, 0, 255, 255, 255, 0, 0, 255, 0];
    let bytes = pdf(&[
        obj("<< /Type /Catalog /Pages 2 0 R >>"),
        obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        obj("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Shading << /Sh1 5 0 R /Sh2 7 0 R >> >> /Contents 4 0 R >>"),
        stream("", b"q 20.5 110 100 50 re W n /Sh1 sh Q q 20.5 30 100 50 re W n /Sh2 sh Q"),
        obj("<< /ShadingType 1 /ColorSpace /DeviceGray /Domain [0 1 0 1] /Matrix [100 0 0 50 20.5 110] /Function 6 0 R >>"),
        stream("/FunctionType 4 /Domain [0 1 0 1] /Range [0 1]", b"{ pop }"),
        stream("/ShadingType 4 /ColorSpace /DeviceGray /BitsPerCoordinate 8 /BitsPerComponent 8 /BitsPerFlag 8 /Decode [20.5 120.5 30 80 0 1]", &mesh),
    ]);
    let doc = Document::from_bytes(bytes, None).unwrap();
    let b = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    // The half-covered column at each end: half black over the page, and white.
    let edges = [("function-based", 65), ("mesh", 145)].map(|(kind, y)| (kind, px(&b, 20, y)[0], px(&b, 120, y)[0]));
    assert!(edges.iter().all(|&(_, black, white)| (110..=145).contains(&black) && white >= 250), "(kind, black end, white end): {edges:?}");
}
