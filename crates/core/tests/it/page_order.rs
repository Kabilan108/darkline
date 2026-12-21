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

/// A 300-level tree (each node a page and the next node) kept in two object streams behind a
/// cross-reference stream big enough to be read in place, then an update in a classic table
/// replacing page 7's text: pages in their order, inherited sizes and rotations, the update.
fn deep_tree_in_object_streams() -> Vec<u8> {
    const N: usize = 300;
    let (node, page, content) = (|k: usize| 10 + k, |k: usize| 10 + N + k, |k: usize| 10 + 2 * N + k);
    let (nodes_stream, pages_stream, xref_obj) = (5usize, 6usize, 7usize);
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut normal = std::collections::BTreeMap::new();
    let mut put = |out: &mut Vec<u8>, num: usize, body: &str| {
        normal.insert(num, out.len());
        out.extend_from_slice(format!("{num} 0 obj\n{body}\nendobj\n").as_bytes());
    };
    put(&mut out, 1, &format!("<< /Type /Catalog /Pages {} 0 R >>", node(0)));
    put(&mut out, 3, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
    for k in 0..N {
        let s = format!("BT /F1 12 Tf 20 20 Td (Page {}) Tj ET", k + 1);
        put(&mut out, content(k), &format!("<< /Length {} >>\nstream\n{s}\nendstream", s.len()));
    }
    let objstm = |objs: Vec<(usize, String)>| {
        let (mut head, mut body) = (String::new(), String::new());
        for (num, o) in &objs {
            head.push_str(&format!("{num} {} ", body.len()));
            body.push_str(o);
            body.push('\n');
        }
        format!("<< /Type /ObjStm /N {} /First {} /Length {} >>\nstream\n{head}{body}\nendstream", objs.len(), head.len(), head.len() + body.len())
    };
    let nodes: Vec<_> = (0..N)
        .map(|k| {
            let kids = if k + 1 < N { format!("[{} 0 R {} 0 R]", page(k), node(k + 1)) } else { format!("[{} 0 R]", page(k)) };
            let attrs = match k {
                0 => "/MediaBox [0 0 200 300] /Resources << /Font << /F1 3 0 R >> >>",
                100 => "/Rotate 90",
                250 => "/MediaBox [0 0 400 500]",
                _ => "",
            };
            (node(k), format!("<< /Type /Pages /Kids {kids} /Count {} {attrs} >>", N - k))
        })
        .collect();
    let pages: Vec<_> = (0..N)
        .map(|k| {
            let own = if k == 50 { "/MediaBox [0 0 111 222]" } else { "" };
            (page(k), format!("<< /Type /Page /Parent {} 0 R /Contents {} 0 R {own} >>", node(k), content(k)))
        })
        .collect();
    let mut packed = std::collections::BTreeMap::new();
    for (stream, objs) in [(nodes_stream, nodes), (pages_stream, pages)] {
        for (i, (num, _)) in objs.iter().enumerate() {
            packed.insert(*num, (stream, i));
        }
        put(&mut out, stream, &objstm(objs));
    }
    // 70,000 rows, most free: past the size read in place.
    let size = 70_000usize;
    let at = out.len();
    let mut rows = Vec::with_capacity(size * 7);
    for num in 0..size {
        let (t, a, b) = match (normal.get(&num), packed.get(&num)) {
            (Some(&o), _) => (1u8, o as u32, 0u16),
            (_, Some(&(s, i))) => (2, s as u32, i as u16),
            _ => (0, 0, 0),
        };
        rows.push(t);
        rows.extend_from_slice(&a.to_be_bytes());
        rows.extend_from_slice(&b.to_be_bytes());
    }
    out.extend_from_slice(format!("{xref_obj} 0 obj\n<< /Type /XRef /Size {size} /W [1 4 2] /Root 1 0 R /Length {} >>\nstream\n", rows.len()).as_bytes());
    out.extend_from_slice(&rows);
    out.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{at}\n%%EOF\n").as_bytes());
    // The update: page 7's content stream again, in a table whose /Prev is the stream.
    let s = "BT /F1 12 Tf 20 20 Td (Updated) Tj ET";
    let replaced = out.len();
    out.extend_from_slice(format!("{} 0 obj\n<< /Length {} >>\nstream\n{s}\nendstream\nendobj\n", content(6), s.len()).as_bytes());
    let table = out.len();
    out.extend_from_slice(format!("xref\n{} 1\n{replaced:010} 00000 n\r\ntrailer\n<< /Size {size} /Root 1 0 R /Prev {at} >>\nstartxref\n{table}\n%%EOF\n", content(6)).as_bytes());
    out
}

#[test]
fn deep_page_tree_in_object_streams_keeps_order_and_inheritance() {
    let doc = Document::from_bytes(deep_tree_in_object_streams(), None).unwrap();
    assert_eq!(doc.page_count(), 300);
    // The last page first: read through the index of the object streams' nodes.
    for (i, w, h) in [(299, 500., 400.), (0, 200., 300.), (50, 111., 222.), (99, 200., 300.), (100, 300., 200.), (249, 300., 200.), (250, 500., 400.)] {
        let size = doc.page_size(i).unwrap();
        assert_eq!((size.w, size.h), (w, h), "page {}", i + 1);
    }
    for (i, text) in [(299, "Page 300"), (6, "Updated"), (150, "Page 151"), (0, "Page 1")] {
        assert_eq!(doc.text_page(i).unwrap().text().trim(), text);
    }
}
