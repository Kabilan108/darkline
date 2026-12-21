//! Pages read in any order, on any number of threads, are the same pages: a page tree that
//! contradicts its counts (a page that can't be read, a page listed twice) found out by whichever
//! page came first renumbered the pages read after (issue22011.pdf, bug_1506.pdf).

use reader_core::Document;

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

/// One flat node of 12 pages, each saying its number; page 6's dictionary has a stray `)`.
fn unreadable_page() -> Vec<u8> {
    let mut objs = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_string(), String::new(), "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string()];
    let mut kids = Vec::new();
    for n in 1..=12 {
        let (page, content) = (objs.len() + 1, objs.len() + 2);
        kids.push(format!("{page} 0 R"));
        let stray = if n == 6 { " )" } else { "" };
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 {}] /Resources << /Font << /F1 3 0 R >> >> /Contents {content} 0 R{stray} >>", 300 + n));
        let s = format!("BT /F1 12 Tf 40 40 Td (Page {n}) Tj ET");
        objs.push(format!("<< /Length {} >>\nstream\n{s}\nendstream", s.len()));
    }
    objs[1] = format!("<< /Type /Pages /Kids [{}] /Count 12 >>", kids.join(" "));
    pdf(&objs)
}

/// Two nodes of two pages: the first lists one page twice, the second that page and another.
fn page_listed_twice() -> Vec<u8> {
    let content = |s: &str| format!("<< /Length {} >>\nstream\nBT /F1 12 Tf 20 20 Td ({s}) Tj ET\nendstream", s.len() + 31);
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 4 >>".into(),
        "<< /Type /Pages /Parent 2 0 R /Kids [5 0 R 5 0 R] /Count 2 >>".into(),
        "<< /Type /Pages /Parent 2 0 R /Kids [5 0 R 6 0 R] /Count 2 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 200] /Resources << /Font << /F1 9 0 R >> >> /Contents 7 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 300] /Resources << /Font << /F1 9 0 R >> >> /Contents 8 0 R >>".into(),
        content("Short"),
        content("Tall"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ])
}

/// Each page's size and text, read in `order` (every page sizes first, when asked).
fn read(bytes: &[u8], order: &[usize], sizes_first: bool) -> Vec<(i32, String)> {
    let doc = Document::from_bytes(bytes.to_vec(), None).unwrap();
    if sizes_first {
        let _ = doc.page_sizes();
    }
    let mut got = vec![(0, String::new()); doc.page_count()];
    for &i in order {
        let text = doc.text_page(i).map(|t| t.text()).unwrap_or_else(|e| format!("{e}"));
        got[i] = (doc.page_size(i).map_or(-1, |s| s.h as i32), text.trim().to_string());
    }
    got
}

#[test]
fn pages_are_the_same_in_any_order_and_in_parallel() {
    for (name, bytes) in [("unreadable page", unreadable_page()), ("page listed twice", page_listed_twice())] {
        let n = Document::from_bytes(bytes.clone(), None).unwrap().page_count();
        let serial = read(&bytes, &(0..n).collect::<Vec<_>>(), false);
        // Each page where the counts put it; the ones they lead nowhere for, blank.
        if name == "unreadable page" {
            assert_eq!(n, 12);
            for (i, (h, text)) in serial.iter().enumerate() {
                if i == 5 {
                    assert_eq!(text, "", "{name}");
                } else {
                    assert_eq!((*h, text.as_str()), (301 + i as i32, format!("Page {}", i + 1).as_str()), "{name}");
                }
            }
        } else {
            let want: Vec<(i32, String)> = [(200, "Short"), (200, "Short"), (200, "Short"), (300, "Tall")].iter().map(|&(h, t)| (h, t.to_string())).collect();
            assert_eq!(serial, want, "{name}");
        }
        assert_eq!(read(&bytes, &(0..n).rev().collect::<Vec<_>>(), false), serial, "{name}: backwards");
        assert_eq!(read(&bytes, &(0..n).collect::<Vec<_>>(), true), serial, "{name}: sizes first");
        // Threads each starting at another page, one of them reading every size first.
        for round in 0..40 {
            let doc = Document::from_bytes(bytes.clone(), None).unwrap();
            let got: Vec<Vec<(usize, i32, String)>> = std::thread::scope(|s| {
                let doc = &doc;
                let handles: Vec<_> = (0..n.min(8))
                    .map(|t| {
                        s.spawn(move || {
                            if t == (round % 8) {
                                let _ = doc.page_sizes();
                            }
                            (0..n)
                                .map(|k| (k + t * n / 8 + round) % n)
                                .map(|i| {
                                    let text = doc.text_page(i).map(|p| p.text()).unwrap_or_else(|e| format!("{e}"));
                                    (i, doc.page_size(i).map_or(-1, |s| s.h as i32), text.trim().to_string())
                                })
                                .collect()
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            assert_eq!(doc.page_count(), n, "{name}");
            for (i, h, text) in got.into_iter().flatten() {
                assert_eq!((h, text.as_str()), (serial[i].0, serial[i].1.as_str()), "{name}: page {i}, round {round}");
            }
        }
    }
}

#[test]
fn comments_separate_reference_tokens_in_kids_and_contents() {
    let text = "BT /F1 12 Tf 20 20 Td (Third) Tj ET";
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3% first\r0 R 4 0% second\r\nR 5 % third\n0 % more\n% still more\rR] /Count 3 /MediaBox [0 0 200 300] >>".into(),
        "<< /Type /Page /Parent 2 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 250] >>".into(),
        "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 6% font\n0 R >> >> /Contents [7 0% text\nR] >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len()),
    ]);
    let doc = Document::from_bytes(bytes, None).unwrap();
    assert_eq!(doc.page_count(), 3);
    assert_eq!(doc.page_size(1).unwrap().h, 250.0);
    assert_eq!(doc.text_page(2).unwrap().text().trim(), "Third");
}

#[test]
fn deep_page_tree_keeps_inheritance_and_leaves_middle_pages_unread() {
    // The last page used to trigger a full walk past 64 levels. Each remaining
    // subtree shrinks by one, including the final single-page /Pages node.
    let mut objs = vec!["<< /Type /Catalog /Pages 2 0 R >>".into()];
    for i in 0..70 {
        let node = 2 + i * 2;
        let parent = if i == 0 { String::new() } else { format!("/Parent {} 0 R", node - 2) };
        let next = if i == 69 { String::new() } else { format!("{} 0 R", node + 2) };
        let attrs = match i {
            0 => "/MediaBox [0 0 100 200] /Resources << /Font << /F1 142 0 R >> >>",
            18 => "/Rotate 90",
            53 => "/MediaBox [0 0 300 400]",
            _ => "",
        };
        objs.push(format!("<< /Type /Pages {parent} /Kids [{} 0 R {next}] /Count {} {attrs} >>", node + 1, 70 - i));
        objs.push(format!("<< /Type /Page /Parent {node} 0 R /Contents 143 0 R >>"));
    }
    let text = "BT /F1 12 Tf 20 20 Td (Inherited) Tj ET";
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into());
    objs.push(format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len()));
    let doc = Document::from_bytes(pdf(&objs), None).unwrap();
    assert_eq!(doc.page_count(), 70);
    assert!(!doc.has_media_on_page(0));
    assert!(!doc.page_sizes_known());
    for (i, w, h) in [(69, 400., 300.), (18, 200., 100.), (17, 100., 200.), (53, 400., 300.), (52, 200., 100.)] {
        let size = doc.page_size(i).unwrap();
        assert_eq!((size.w, size.h), (w, h));
    }
    assert_eq!(doc.text_page(69).unwrap().text().trim(), "Inherited");
    assert!(!doc.has_media());
    assert!(!doc.page_sizes_known());
    assert_eq!(doc.page_sizes().len(), 70);
}

#[test]
fn shared_page_subtrees_keep_each_parents_inherited_values() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 6 >>".into(),
        "<< /Type /Pages /Kids [5 0 R 6 0 R] /Count 3 /MediaBox [0 0 100 200] >>".into(),
        "<< /Type /Pages /Kids [5 0 R 6 0 R] /Count 3 /MediaBox [0 0 300 400] >>".into(),
        "<< /Type /Pages /Kids [7 0 R] /Count 1 /Rotate 90 >>".into(),
        "<< /Type /Pages /Kids [8 0 R] /Count 2 /Rotate 90 >>".into(),
        "<< /Type /Pages /Kids [9 0 R] /Count 1 >>".into(),
        "<< /Type /Pages /Kids [9 0 R 10 0 R] /Count 2 >>".into(),
        "<< /Type /Page >>".into(),
        "<< /Type /Page /Rotate 0 >>".into(),
    ]);
    let doc = Document::from_bytes(bytes, None).unwrap();
    let sizes: Vec<_> = doc.page_sizes().iter().map(|s| (s.w, s.h)).collect();
    assert_eq!(sizes, [(200., 100.), (200., 100.), (100., 200.), (400., 300.), (400., 300.), (300., 400.)]);
}
