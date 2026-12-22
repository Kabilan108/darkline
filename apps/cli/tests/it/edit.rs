//! G25: a page stored turned (`/Rotate 90`, `180` or `270`) keeps its text editable where it
//! stands. The text is set upright in the page's own coordinates, so `runs` must not call it
//! turned, `edit-text` must change it (shorter, longer, or in a font the run lacks), and the page
//! must draw it where it was and the way up its turn puts it. Text a producer turned itself (a 45°
//! watermark) stays blocked. And a watermark removed takes its image out of the file with it.

use crate::common::*;
use std::path::Path;

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// `objs` (object 1 the catalog) as `page.pdf` in `d`.
fn write_pdf(d: &Path, objs: &[String]) -> std::path::PathBuf {
    let mut pdf = b"%PDF-1.7\n".to_vec();
    let mut at = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        at.push(pdf.len());
        pdf.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let x = pdf.len();
    pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in at {
        pdf.extend(format!("{o:010} 00000 n \n").as_bytes());
    }
    pdf.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    let f = d.join("page.pdf");
    std::fs::write(&f, pdf).unwrap();
    f
}

/// A one-page PDF (Helvetica as F1) whose page draws `content`.
fn page_pdf(d: &Path, content: &str) -> std::path::PathBuf {
    write_pdf(
        d,
        &[
            "<< /Type /Catalog /Pages 2 0 R >>".into(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".into(),
            format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        ],
    )
}

fn rect(v: &serde_json::Value) -> [f64; 4] {
    serde_json::from_value(v.clone()).unwrap()
}

/// How far along `dir` (a unit vector) a page-space box reaches: its lowest and highest.
fn span(r: [f64; 4], dir: (f64, f64)) -> (f64, f64) {
    let a = r[0] * dir.0 + r[1] * dir.1;
    let b = r[2] * dir.0 + r[3] * dir.1;
    (a.min(b), a.max(b))
}

/// The box around `a` and `b`.
fn join(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

/// The box around `r` grown by `pad` points each way.
fn grow(r: [f64; 4], pad: f64) -> [f64; 4] {
    [r[0] - pad, r[1] - pad, r[2] + pad, r[3] + pad]
}

fn within(outer: [f64; 4], inner: [f64; 4]) -> bool {
    inner[0] >= outer[0] && inner[1] >= outer[1] && inner[2] <= outer[2] && inner[3] <= outer[3]
}

#[test]
fn text_on_a_page_stored_turned_is_edited_where_it_stands() {
    let d = tmp("turned-edit");
    let content = "BT /F1 18 Tf 72 700 Td (Hello World) Tj ET\n\
                   BT /F1 12 Tf 72 660 Td (Second line of body text) Tj ET\n\
                   q 0.7071 0.7071 -0.7071 0.7071 300 400 cm BT /F1 12 Tf 0 0 Td (Watermark) Tj ET Q\n";
    let base = page_pdf(&d, content);
    for deg in [90, 180, 270] {
        let rotated = d.join(format!("rotated-{deg}.pdf"));
        let edited = d.join(format!("edited-{deg}.pdf"));
        std::fs::copy(&base, &rotated).unwrap();
        ok(&["pages", s(&rotated), "--rotate", &deg.to_string(), "--in-place"]);
        std::fs::copy(&rotated, &edited).unwrap();

        // Its text is upright in the page's own coordinates: only the watermark, which its
        // producer turned, is turned.
        let before = json(&["runs", s(&edited)]);
        let runs = before["pages"][0]["runs"].as_array().unwrap();
        assert_eq!(runs.len(), 3, "{deg}°: {runs:?}");
        for r in &runs[..2] {
            assert!(r.get("blocked").is_none(), "{deg}°: “{}” is blocked: {}", r["text"].as_str().unwrap_or_default(), r["blocked"]);
        }
        assert_eq!(runs[2]["blocked"], "Turned or slanted text can't be edited yet.", "{deg}°");
        let was: Vec<[f64; 4]> = runs.iter().map(|r| rect(&r["rect"])).collect();

        // Shorter, then longer, then a character the run's font lacks (a bundled face sets it).
        ok(&["edit-text", s(&edited), "-p", "1", "-r", "1", "--text", "Hi", "--in-place"]);
        let set = json(&["edit-text", s(&edited), "-p", "1", "-r", "2", "--text", "A longer second line of body text than before", "--in-place"]);
        assert_eq!(set["details"]["run"], 2);
        let fb = json(&["edit-text", s(&edited), "-p", "1", "-r", "1", "--text", "Hαi", "--in-place"]);
        assert!(!fb["details"]["fallbacks"].as_array().is_none_or(|f| f.is_empty()), "{deg}°: no fallback for α: {fb}");

        let t = ok(&["text", s(&edited)]);
        assert!(t.contains("Hαi\n"), "{deg}°: {t}");
        assert!(t.contains("A longer second line of body text than before\n"), "{deg}°: {t}");
        // Still stored turned, its page as big as the turn makes it.
        let info = json(&["info", s(&edited)]);
        assert_eq!(info["pages"][0]["rotation"], deg);
        assert_eq!(info["pages"][0]["width"], if deg == 180 { 612.0 } else { 792.0 }, "{deg}°: {:?}", info["pages"][0]);

        // Only the two edited lines' pixels changed, and each one where it was or now reaches:
        // drawn along the page's own x, which the turn makes run down (90°), left (180°) or up
        // (270°), never across the page.
        let now = json(&["runs", s(&edited)]);
        let after = now["pages"][0]["runs"].as_array().unwrap();
        let dir = match deg {
            90 => (0.0, 1.0),
            180 => (-1.0, 0.0),
            270 => (0.0, -1.0),
            _ => (1.0, 0.0),
        };
        let perp = (-dir.1, dir.0);
        let mut allowed: Vec<[f64; 4]> = was[..2].iter().map(|r| grow(*r, 4.0)).collect();
        for r in after.iter().filter(|r| !r["text"].as_str().unwrap_or_default().contains("Watermark")) {
            let r = rect(&r["rect"]);
            let (lo, hi) = span(r, perp);
            for (k, a) in allowed.iter_mut().enumerate() {
                let (x, y) = span(grow(was[k], 4.0), perp);
                if hi.min(y) - lo.max(x) > 0.0 {
                    *a = join(*a, grow(r, 4.0));
                }
            }
        }
        let o = run(&["diff", "--schema", "1", s(&rotated), s(&edited), "--json"]);
        // Diff exits 1 when they differ, which is the point.
        assert_eq!(o.status.code(), Some(1), "{deg}°: {} {}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        let diff: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{deg}°: not one JSON document ({e})"));
        let page = &diff["pages"][0];
        assert_eq!(page["changed"], true, "{deg}°: the edit changed no pixels");
        for region in page["regions"].as_array().unwrap() {
            let b = rect(&region["bbox"]);
            assert!(allowed.iter().any(|a| within(*a, b)), "{deg}°: the render changed at {b:?}, outside the edited lines {allowed:?}");
        }
    }
}
/// Removing a marked watermark took its drawing off the pages and left the image itself in the
/// saved file, named by the pages' resources, for anyone to take out.
#[test]
fn a_removed_image_watermark_leaves_no_image_in_the_file() {
    let d = tmp("watermark-image");
    let base = page_pdf(&d, "BT /F1 18 Tf 72 700 Td (Body) Tj ET");
    let logo = d.join("logo.png");
    let mut e = png::Encoder::new(std::fs::File::create(&logo).unwrap(), 2, 1);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&[255, 0, 0, 0, 0, 255]).unwrap();
    let (marked, clean) = (d.join("marked.pdf"), d.join("clean.pdf"));
    ok(&["stamp", s(&base), "--watermark-image", s(&logo), "--rotate", "45", "-o", s(&marked)]);
    let images = |p: &Path| String::from_utf8_lossy(&std::fs::read(p).unwrap()).matches("/Subtype/Image").count();
    assert_eq!(images(&marked), 1);
    ok(&["watermarks", s(&marked), "--remove", "all", "-o", s(&clean)]);
    assert_eq!(images(&clean), 0, "the removed watermark's image is still in the file");
    assert!(ok(&["text", s(&clean)]).contains("Body"));
}
