//! A real bug's guard: with page markers (Markdown) or form feeds (plain text) asked for, a
//! paragraph running over a page was joined to the page before it, so the next page's words came
//! before that page's mark, and a list running over a page (or a blank one) was held until it
//! ended, so the first page's items came after the later page's mark. Each page's text stays after
//! its own mark now; without marks the paragraph and the list still read as one.

use reader_core::{CancelToken, Document};
use reader_export::{Format, Options, export};
use std::collections::BTreeMap;

/// A PDF from object bodies (each without `N 0 obj`).
fn pdf(objs: &[String]) -> Vec<u8> {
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

/// Four pages: a paragraph ending mid-sentence on page 1 and finished on page 2; a list starting
/// at page 2's foot, past a blank page 3, and finished on page 4 before a paragraph of its own.
fn document() -> Vec<u8> {
    let page = |x: i32, lines: &[(i32, &str)]| lines.iter().map(|(y, s)| format!("BT /F1 10 Tf {x} {y} Td ({s}) Tj ET\n")).collect::<String>();
    let contents = [
        page(
            72,
            &[
                (700, "Alpha opens the first page with running text that is long enough to read as"),
                (686, "the body of the document, and its words go on for a while so that it reads"),
                (672, "as a paragraph whose last sentence carries on over the page break into the"),
            ],
        ),
        page(72, &[(700, "bravo words at the top of the second page, where that sentence finally ends."), (200, "- charlie item at the foot of the second page"), (186, "- delta item at the foot of the second page")]),
        String::new(),
        page(100, &[(700, "- echo item at the top of the fourth page"), (686, "- foxtrot item at the top of the fourth page"), (650, "Golf closes the fourth page with a sentence of its own.")]),
    ];
    let mut objs = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_string(), "<< /Type /Pages /Kids [4 0 R 5 0 R 6 0 R 7 0 R] /Count 4 >>".into(), "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into()];
    for k in 0..4 {
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {} 0 R /Resources << /Font << /F1 3 0 R >> >> >>", 8 + k));
    }
    for c in &contents {
        objs.push(format!("<< /Length {} >>\nstream\n{c}\nendstream", c.len()));
    }
    pdf(&objs)
}

fn run(doc: &Document, pages: &[usize], opts: &Options) -> String {
    let mut out = Vec::new();
    export(doc, pages, opts, None, &CancelToken::new(), &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// Markdown's text by the page (1-based) whose `<!-- page N -->` (or `<!-- page N: no text … -->`)
/// it follows.
fn by_marker(md: &str) -> BTreeMap<usize, String> {
    let mut pages: BTreeMap<usize, String> = BTreeMap::new();
    let mut at = 0;
    for line in md.lines() {
        if let Some(rest) = line.strip_prefix("<!-- page ") {
            at = rest.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap();
            pages.entry(at).or_default();
            continue;
        }
        pages.entry(at).or_default().push_str(&format!("{line}\n"));
    }
    pages
}

/// Each word on the page it's printed on, once in all the output.
fn check(pages: &BTreeMap<usize, String>, all: &str, wanted: &[(usize, &str)], how: &str) {
    for (page, word) in wanted {
        assert_eq!(all.matches(word).count(), 1, "{how}: {word:?} once in {all:?}");
        assert!(pages.get(page).is_some_and(|t| t.contains(word)), "{how}: {word:?} on page {page}: {pages:#?}");
    }
}

#[test]
fn page_marks_keep_each_page_text_after_its_own_mark() {
    let path = std::env::temp_dir().join(format!("reader-export-page-marks-{}.pdf", std::process::id()));
    std::fs::write(&path, document()).unwrap();
    let doc = Document::open(&path).unwrap();
    let words = [(1, "Alpha"), (1, "break into the"), (2, "bravo"), (2, "charlie"), (2, "delta"), (4, "echo"), (4, "foxtrot"), (4, "Golf")];

    let md = run(&doc, &[0, 1, 2, 3], &Options { format: Format::Markdown, page_markers: true, ..Options::default() });
    let pages = by_marker(&md);
    assert_eq!(pages.keys().copied().collect::<Vec<_>>(), vec![1, 2, 3, 4], "{md}");
    assert!(pages[&3].trim().is_empty(), "{md}");
    check(&pages, &md, &words, "markdown");
    // The two items are indented in the PDF. Neither is the parent of the other.
    assert!(pages[&4].lines().any(|line| line.starts_with("- echo ")), "{md}");
    assert!(pages[&4].lines().any(|line| line.starts_with("- foxtrot ")), "{md}");

    // A range: its pages' own numbers.
    let md = run(&doc, &[1, 2, 3], &Options { format: Format::Markdown, page_markers: true, ..Options::default() });
    let pages = by_marker(&md);
    assert_eq!(pages.keys().copied().collect::<Vec<_>>(), vec![2, 3, 4], "{md}");
    check(&pages, &md, &words[2..], "markdown range");

    let txt = run(&doc, &[0, 1, 2, 3], &Options { format: Format::Text, page_breaks: true, ..Options::default() });
    let pages: BTreeMap<usize, String> = txt.split('\x0c').enumerate().map(|(k, t)| (k + 1, t.to_string())).collect();
    assert_eq!(pages.len(), 4, "{txt:?}");
    check(&pages, &txt, &words, "text");

    // Continuous reading: the paragraph and the list read as one, as before.
    let md = run(&doc, &[0, 1, 2, 3], &Options::default());
    assert!(md.contains("break into the bravo words"), "{md}");
    assert!(!md.contains("<!-- page 2 -->"), "{md}");
    let txt = run(&doc, &[0, 1, 2, 3], &Options { format: Format::Text, ..Options::default() });
    assert!(txt.contains("break into the bravo words") && !txt.contains('\x0c'), "{txt:?}");
    let _ = std::fs::remove_file(&path);
}
