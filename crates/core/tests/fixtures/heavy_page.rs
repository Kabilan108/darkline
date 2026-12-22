/// The study sheet from #641: paint the bar last so a partial render is obvious.
pub fn objects() -> Vec<String> {
    let mut path = String::from("0 0 m\n");
    for i in 1..=9000 {
        path.push_str(&format!("{} {} l\n", i * 7 % 15, i * 11 % 13));
    }
    path.push_str("0.05 w S");
    let mut body = String::new();
    for i in 0..1000 {
        body.push_str(&format!("q 1 0 0 1 {} {} cm /X Do Q\n", 20 + i % 40 * 14, 60 + i / 40 * 28));
    }
    body.push_str("0 0 1 rg 20 20 560 25 re f");
    vec![
        "<</Type /Catalog /Pages 2 0 R>>".into(),
        "<</Type /Pages /Kids [3 0 R] /Count 1>>".into(),
        "<</Type /Page /Parent 2 0 R /MediaBox [0 0 600 780] /Contents 4 0 R /Resources <</XObject <</X 5 0 R>>>>>>".into(),
        format!("<< /Length {} >>\nstream\n{body}\nendstream", body.len()),
        format!("<< /Type /XObject /Subtype /Form /BBox [0 0 15 13] /Length {} >>\nstream\n{path}\nendstream", path.len()),
    ]
}
