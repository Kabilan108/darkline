//! A real bug's guard: a page set in three columns read as a table wherever a few of its rows of
//! lines came out short, so those lines left the flow with a "Table" label on them and the
//! columns around them were spliced into one paragraph mid-sentence (census P60-282 page 10).
//! Columns of running text are no table.

use reader_core::{CancelToken, Document};
use reader_export::{Block, Pass, flow, plain};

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

/// Line `k` of column `c`: rows 5 to 8 come out under the 28 characters a cell a row of a
/// borderless table holds, the rest over it, as a wrapped paragraph's lines do either way.
fn line(c: usize, k: usize) -> String {
    let tail = match (5..9).contains(&k) {
        true => "aaa",
        false => "aaaaaaaaaaaaaaaa",
    };
    format!("col {c} line {k:02} {tail}")
}

fn read_columns(c: &str) -> String {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".into(),
        format!("<< /Length {} >>\nstream\n{c}\nendstream", c.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ]);
    let doc = Document::from_bytes(bytes, None).unwrap();
    let cancel = CancelToken::new();
    let pass = Pass::sample(&doc, &cancel).unwrap();
    let f = flow(&doc, &[0], &pass, &cancel).unwrap();
    let tables: Vec<&Block> = f.blocks.iter().map(|b| &b.block).filter(|b| matches!(b, Block::Table { .. })).collect();
    assert!(tables.is_empty(), "columns of running text read as a table: {tables:?}");
    f.blocks.iter().filter_map(|b| if let Block::Para(t) = &b.block { Some(plain(t)) } else { None }).collect::<Vec<_>>().join(" ")
}

/// Three columns of a paragraph each, four of their rows short: no table, and the text reads
/// down each column in turn with every line in it.
#[test]
fn columns_of_running_text_are_no_table() {
    const LINES: usize = 14;
    let mut c = String::new();
    for col in 0..3 {
        for k in 0..LINES {
            c += &format!("BT /F1 9 Tf {} {} Td ({}) Tj ET\n", 53 + 174 * col, 740 - 13 * k, line(col, k));
        }
    }
    let want = (0..3).flat_map(|c| (0..LINES).map(move |k| line(c, k))).collect::<Vec<_>>().join(" ");
    assert_eq!(read_columns(&c), want);
}

/// A full-width caption drawn last forces geometric ordering. A paragraph gap aligned
/// across the columns used to take the reader across the page before the left side ended.
#[test]
fn aligned_paragraph_gaps_do_not_break_the_columns() {
    let mut c = String::new();
    let mut expected = Vec::new();
    for (x, y, word) in [(45, 620, "Amber"), (45, 530, "Bronze"), (315, 620, "Cyan"), (315, 530, "Denim")] {
        for k in 1..=4 {
            expected.push(format!("{word}{k}"));
            c += &format!("BT /F1 10 Tf {x} {} Td ({word}{k} presents the new results from this paper.) Tj ET\n", y - k * 14);
        }
    }
    for y in [730, 716] {
        c += &format!("BT /F1 10 Tf 45 {y} Td (This line of the figure description spans both columns before the first paragraph of the study.) Tj ET\n");
    }
    let text = read_columns(&c);
    assert!(text.starts_with("This line of the figure description"));
    assert_eq!(text.split_whitespace().filter(|s| s.ends_with(|c: char| c.is_ascii_digit())).collect::<Vec<_>>(), expected);
}
