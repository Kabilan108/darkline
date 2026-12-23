//! Regression guards for borderless grouped tables (#420): single-cell group subheaders inside a
//! borderless column grid stay in the table so no header or trailing groups are dropped in
//! Markdown or XLSX, while wide prose between two separate tables does not merge them.

use reader_core::{CancelToken, Document};
use reader_export::{Block, Format, Options, Pass, Tables, export, flow, plain};
#[cfg(feature = "xlsx")]
use reader_export::Sheets;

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

fn page_pdf(content: &str) -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".into(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ])
}

fn text_at_size(out: &mut String, size: f32, x: f32, y: f32, s: &str) {
    let escaped = s.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)");
    *out += &format!("BT /F1 {size} Tf {x} {y} Td ({escaped}) Tj ET\n");
}

fn text_at(out: &mut String, x: f32, y: f32, s: &str) {
    text_at_size(out, 12.0, x, y, s);
}

fn row3(out: &mut String, y: f32, a: &str, b: &str, c: &str) {
    text_at(out, 40.0, y, a);
    text_at(out, 240.0, y, b);
    text_at(out, 430.0, y, c);
}

fn open_temp(tag: &str, bytes: &[u8]) -> (Document, std::path::PathBuf) {
    let path = std::env::temp_dir().join(format!("reader-export-tables-{tag}-{}.pdf", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    let doc = Document::open(&path).unwrap();
    (doc, path)
}

/// Exact #420 layout: a 3-column borderless table with single-cell group subheaders
/// ("Stationery", "Kitchen", "Garden") above groups of 3, 2 and 1 product rows.
fn grouped_table_pdf() -> Vec<u8> {
    let mut c = String::new();
    row3(&mut c, 740.0, "Product", "Units", "Cost");
    text_at(&mut c, 40.0, 710.0, "Stationery");
    row3(&mut c, 680.0, "Blue pencil", "42", "$97");
    row3(&mut c, 650.0, "Red pen", "17", "$23");
    row3(&mut c, 620.0, "Green eraser", "85", "$51");
    text_at(&mut c, 40.0, 590.0, "Kitchen");
    row3(&mut c, 560.0, "White mug", "14", "$22");
    row3(&mut c, 530.0, "Black cup", "33", "$66");
    text_at(&mut c, 40.0, 500.0, "Garden");
    row3(&mut c, 470.0, "Clay pot", "12", "$40");
    page_pdf(&c)
}

#[cfg(feature = "xlsx")]
fn xlsx_parts(xlsx: &[u8]) -> (String, String) {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(xlsx)).expect("the export is not a zip");
    let mut read = |name: &str| {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut zip.by_name(name).unwrap_or_else(|_| panic!("no {name} in the export")), &mut s).unwrap();
        s
    };
    (read("xl/worksheets/sheet1.xml"), read("xl/sharedStrings.xml"))
}

#[test]
fn grouped_borderless_table_keeps_header_groups_and_all_rows() {
    let (doc, path) = open_temp("grouped-420", &grouped_table_pdf());
    let cancel = CancelToken::new();

    let pass = Pass::sample(&doc, &cancel).unwrap();
    let f = flow(&doc, &[0], &pass, &cancel).unwrap();
    let tables: Vec<&Vec<Vec<String>>> = f
        .blocks
        .iter()
        .filter_map(|b| match &b.block {
            Block::Table { rows, .. } => Some(rows),
            _ => None,
        })
        .collect();
    assert_eq!(tables.len(), 1, "expected one intact grouped table: {tables:?}");
    let expected: Vec<Vec<&str>> = vec![
        vec!["Product", "Units", "Cost"],
        vec!["Stationery", "", ""],
        vec!["Blue pencil", "42", "$97"],
        vec!["Red pen", "17", "$23"],
        vec!["Green eraser", "85", "$51"],
        vec!["Kitchen", "", ""],
        vec!["White mug", "14", "$22"],
        vec!["Black cup", "33", "$66"],
        vec!["Garden", "", ""],
        vec!["Clay pot", "12", "$40"],
    ];
    let actual: Vec<Vec<&str>> = tables[0].iter().map(|r| r.iter().map(String::as_str).collect()).collect();
    assert_eq!(actual, expected, "grouped table dropped or shifted rows");

    for mode in [Tables::Auto, Tables::Stream] {
        let opts = Options { format: Format::Markdown, tables: mode, ..Default::default() };
        let mut buf = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut buf).unwrap();
        let md = String::from_utf8(buf).unwrap();
        assert_eq!(report.tables.len(), 1, "markdown ({mode:?}) should emit one table:\n{md}");
        assert!(md.contains("| Product | Units | Cost |"), "missing header row in markdown:\n{md}");
        for row in [
            "| Stationery |  |  |",
            "| Blue pencil | 42 | $97 |",
            "| Red pen | 17 | $23 |",
            "| Green eraser | 85 | $51 |",
            "| Kitchen |  |  |",
            "| White mug | 14 | $22 |",
            "| Black cup | 33 | $66 |",
            "| Garden |  |  |",
            "| Clay pot | 12 | $40 |",
        ] {
            assert!(md.contains(row), "missing row `{row}` in markdown:\n{md}");
        }
    }

    #[cfg(feature = "xlsx")]
    {
        let opts = Options { format: Format::Xlsx, sheets: Sheets::Table, ..Default::default() };
        let mut xlsx = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut xlsx).unwrap();
        assert_eq!(report.tables.len(), 1, "xlsx should emit one grouped table: {report:?}");
        let (sheet, strings) = xlsx_parts(&xlsx);
        assert!(sheet.contains("dimension ref=\"A1:C10\""), "expected A1:C10 for header + 3 groups + 6 products: {sheet}");
        for want in [
            "Product",
            "Units",
            "Cost",
            "Stationery",
            "Blue pencil",
            "Red pen",
            "Green eraser",
            "Kitchen",
            "White mug",
            "Black cup",
            "Garden",
            "Clay pot",
        ] {
            assert!(strings.contains(&format!("<t>{want}</t>")), "xlsx lost `{want}`: {strings}");
        }
        for num in ["<v>42</v>", "<v>97</v>", "<v>17</v>", "<v>23</v>", "<v>85</v>", "<v>51</v>", "<v>14</v>", "<v>22</v>", "<v>33</v>", "<v>66</v>", "<v>12</v>", "<v>40</v>"] {
            assert!(sheet.contains(num), "xlsx missing numeric cell `{num}`: {sheet}");
        }
    }

    let _ = std::fs::remove_file(&path);
}

#[test]
fn prose_between_borderless_tables_does_not_merge_them() {
    let mut c = String::new();
    // First table (4 rows, 3 columns at x=40, 240, 430).
    row3(&mut c, 740.0, "Product", "Units", "Cost");
    row3(&mut c, 710.0, "Blue pencil", "42", "$97");
    row3(&mut c, 680.0, "Red pen", "17", "$23");
    row3(&mut c, 650.0, "Green eraser", "85", "$51");
    // Unrelated prose line spanning across multiple columns with the same vertical spacing.
    let prose = "The following inventory lists kitchen supplies stored in the separate annex.";
    text_at(&mut c, 40.0, 620.0, prose);
    // Second table (4 rows, same column x-coordinates).
    row3(&mut c, 590.0, "Item", "Units", "Cost");
    row3(&mut c, 560.0, "White mug", "14", "$22");
    row3(&mut c, 530.0, "Black cup", "33", "$66");
    row3(&mut c, 500.0, "Clay pot", "12", "$40");

    let (doc, path) = open_temp("prose-split-420", &page_pdf(&c));
    let cancel = CancelToken::new();

    let pass = Pass::sample(&doc, &cancel).unwrap();
    let f = flow(&doc, &[0], &pass, &cancel).unwrap();
    let tables: Vec<&Vec<Vec<String>>> = f
        .blocks
        .iter()
        .filter_map(|b| match &b.block {
            Block::Table { rows, .. } => Some(rows),
            _ => None,
        })
        .collect();
    assert_eq!(tables.len(), 2, "wide prose paragraph must keep the two tables separate: {tables:?}");
    assert_eq!(tables[0].len(), 4, "first table row count: {:?}", tables[0]);
    assert_eq!(tables[1].len(), 4, "second table row count: {:?}", tables[1]);

    let paras: Vec<String> = f
        .blocks
        .iter()
        .filter_map(|b| match &b.block {
            Block::Para(t) => Some(plain(t)),
            _ => None,
        })
        .collect();
    assert!(paras.iter().any(|p| p.contains("kitchen supplies stored in the separate annex")), "prose paragraph was absorbed into a table: {paras:?}");

    #[cfg(feature = "xlsx")]
    {
        let opts = Options { format: Format::Xlsx, sheets: Sheets::Table, ..Default::default() };
        let mut xlsx = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut xlsx).unwrap();
        assert_eq!(report.tables.len(), 2, "xlsx should keep the two tables separate: {report:?}");
    }

    let _ = std::fs::remove_file(&path);
}

#[test]
fn horizontal_divider_rule_ends_stream_table() {
    // Exact #455 primary reproduction: Company A's 2-row ratio table separated by a horizontal
    // divider rule from Company B's heading + 4% portfolio weight and following paragraph.
    let mut c = String::new();
    text_at_size(&mut c, 10.0, 40.0, 750.0, "Company A");
    text_at_size(&mut c, 10.0, 40.0, 700.0, "PE Ratio");
    text_at_size(&mut c, 10.0, 205.0, 700.0, "PB Ratio");
    text_at_size(&mut c, 10.0, 370.0, 700.0, "Dividend yield");
    text_at_size(&mut c, 10.0, 40.0, 682.0, "42.50");
    text_at_size(&mut c, 10.0, 205.0, 682.0, "5.20");
    text_at_size(&mut c, 10.0, 370.0, 682.0, "0.50%");
    c += "0.7 G 40 662 m 435 662 l S 0 G\n";
    text_at_size(&mut c, 10.0, 40.0, 640.0, "Company B");
    text_at_size(&mut c, 10.0, 408.0, 640.0, "4%");
    text_at_size(&mut c, 10.0, 40.0, 620.0, "Company B makes household appliances and supplies independent retailers.");

    let (doc, path) = open_temp("divider-455", &page_pdf(&c));
    let cancel = CancelToken::new();

    for mode in [Tables::Auto, Tables::Stream] {
        let opts = Options { format: Format::Markdown, tables: mode, ..Default::default() };
        let mut buf = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut buf).unwrap();
        let md = String::from_utf8(buf).unwrap();
        assert_eq!(report.tables.len(), 1, "markdown ({mode:?}) should emit one table:\n{md}");
        assert!(md.contains("| PE Ratio | PB Ratio | Dividend yield |"), "missing header ({mode:?}):\n{md}");
        assert!(md.contains("| 42.50 | 5.20 | 0.50% |"), "missing ratio row ({mode:?}):\n{md}");
        assert!(!md.contains("| Company B |"), "Company B was absorbed into the table ({mode:?}):\n{md}");
        assert!(md.contains("Company B"), "Company B should remain in the document ({mode:?}):\n{md}");
        assert!(md.contains("4%"), "4% should remain in the document ({mode:?}):\n{md}");
    }

    #[cfg(feature = "xlsx")]
    {
        let opts = Options { format: Format::Xlsx, sheets: Sheets::Table, ..Default::default() };
        let mut xlsx = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut xlsx).unwrap();
        assert_eq!(report.tables.len(), 1, "xlsx should emit one table: {report:?}");
        let (sheet, strings) = xlsx_parts(&xlsx);
        assert!(sheet.contains("dimension ref=\"A1:C2\""), "expected A1:C2 for header + ratio row: {sheet}");
        assert!(!strings.contains("<t>Company B</t>"), "Company B leaked into xlsx table: {strings}");
    }

    let _ = std::fs::remove_file(&path);
}

#[test]
fn large_vertical_gap_separates_chart_axis_from_stream_table() {
    // Exact #455 related reproduction: four chart year ticks 75pt above a 3-row table with 22pt
    // row spacing must stay outside the table.
    let mut c = String::new();
    c += "40 730 m 170 780 l 300 760 l 430 805 l S 40 820 m 40 720 l 450 720 l S\n";
    for (x, s) in [(40.0, "2020"), (170.0, "2021"), (300.0, "2022"), (430.0, "2023")] {
        text_at_size(&mut c, 10.0, x, 700.0, s);
    }
    for (x, s) in [(40.0, "North"), (170.0, "South"), (300.0, "East"), (430.0, "West")] {
        text_at_size(&mut c, 10.0, x, 625.0, s);
    }
    for (x, s) in [(40.0, "Sales"), (170.0, "Sales"), (300.0, "Sales"), (430.0, "Sales")] {
        text_at_size(&mut c, 10.0, x, 603.0, s);
    }
    for (x, s) in [(40.0, "100"), (170.0, "200"), (300.0, "300"), (430.0, "400")] {
        text_at_size(&mut c, 10.0, x, 581.0, s);
    }

    let (doc, path) = open_temp("axis-455", &page_pdf(&c));
    let cancel = CancelToken::new();

    for mode in [Tables::Auto, Tables::Stream] {
        let opts = Options { format: Format::Markdown, tables: mode, ..Default::default() };
        let mut buf = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut buf).unwrap();
        let md = String::from_utf8(buf).unwrap();
        assert_eq!(report.tables.len(), 1, "markdown ({mode:?}) should emit one table:\n{md}");
        assert!(md.contains("| North | South | East | West |"), "header should be North..West ({mode:?}):\n{md}");
        assert!(!md.contains("| 2020 |"), "chart ticks were absorbed into the table ({mode:?}):\n{md}");
    }

    #[cfg(feature = "xlsx")]
    {
        let opts = Options { format: Format::Xlsx, sheets: Sheets::Table, ..Default::default() };
        let mut xlsx = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut xlsx).unwrap();
        assert_eq!(report.tables.len(), 1, "xlsx should emit one table: {report:?}");
        let (sheet, strings) = xlsx_parts(&xlsx);
        assert!(sheet.contains("dimension ref=\"A1:D3\""), "expected A1:D3 without chart years: {sheet}");
        assert!(!strings.contains("<t>2020</t>"), "chart ticks leaked into xlsx table: {strings}");
    }

    let _ = std::fs::remove_file(&path);
}

#[test]
fn irregular_row_spacing_keeps_borderless_table_intact() {
    // Ordinary borderless table with an extra blank line between sections must stay one table.
    let mut c = String::new();
    text_at_size(&mut c, 10.0, 40.0, 740.0, "Region");
    text_at_size(&mut c, 10.0, 200.0, 740.0, "Q1");
    text_at_size(&mut c, 10.0, 340.0, 740.0, "Q2");
    text_at_size(&mut c, 10.0, 40.0, 722.0, "North");
    text_at_size(&mut c, 10.0, 200.0, 722.0, "120");
    text_at_size(&mut c, 10.0, 340.0, 722.0, "135");
    // Extra section gap (32pt pitch vs 18pt normal pitch, no divider rule).
    text_at_size(&mut c, 10.0, 40.0, 690.0, "South");
    text_at_size(&mut c, 10.0, 200.0, 690.0, "98");
    text_at_size(&mut c, 10.0, 340.0, 690.0, "110");
    text_at_size(&mut c, 10.0, 40.0, 672.0, "East");
    text_at_size(&mut c, 10.0, 200.0, 672.0, "84");
    text_at_size(&mut c, 10.0, 340.0, 672.0, "91");

    let (doc, path) = open_temp("irregular-455", &page_pdf(&c));
    let cancel = CancelToken::new();

    let pass = Pass::sample(&doc, &cancel).unwrap();
    let f = flow(&doc, &[0], &pass, &cancel).unwrap();
    let tables: Vec<&Vec<Vec<String>>> = f
        .blocks
        .iter()
        .filter_map(|b| match &b.block {
            Block::Table { rows, .. } => Some(rows),
            _ => None,
        })
        .collect();
    assert_eq!(tables.len(), 1, "irregular spacing should keep the table intact: {tables:?}");
    assert_eq!(tables[0].len(), 4, "expected all 4 rows: {:?}", tables[0]);

    let _ = std::fs::remove_file(&path);
}
#[test]
fn underlined_year_header_keeps_header_row() {
    let mut c = String::new();
    text_at_size(&mut c, 10.0, 40.0, 700.0, "Metric");
    text_at_size(&mut c, 10.0, 205.0, 700.0, "2022");
    text_at_size(&mut c, 10.0, 370.0, 700.0, "2023");
    c += "40 693 m 435 693 l S\n";
    text_at_size(&mut c, 10.0, 40.0, 678.0, "Revenue");
    text_at_size(&mut c, 10.0, 205.0, 678.0, "120");
    text_at_size(&mut c, 10.0, 370.0, 678.0, "145");
    text_at_size(&mut c, 10.0, 40.0, 660.0, "Expenses");
    text_at_size(&mut c, 10.0, 205.0, 660.0, "80");
    text_at_size(&mut c, 10.0, 370.0, 660.0, "95");
    text_at_size(&mut c, 10.0, 40.0, 642.0, "Profit");
    text_at_size(&mut c, 10.0, 205.0, 642.0, "40");
    text_at_size(&mut c, 10.0, 370.0, 642.0, "50");

    let (doc, path) = open_temp("year-header-457", &page_pdf(&c));
    let cancel = CancelToken::new();
    for mode in [Tables::Auto, Tables::Stream] {
        let opts = Options { format: Format::Markdown, tables: mode, ..Default::default() };
        let mut buf = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut buf).unwrap();
        let md = String::from_utf8(buf).unwrap();
        assert_eq!(report.tables.len(), 1, "expected 1 table ({mode:?}):\n{md}");
        assert!(md.contains("| Metric | 2022 | 2023 |"), "year header dropped ({mode:?}):\n{md}");
    }
    #[cfg(feature = "xlsx")]
    {
        let opts = Options { format: Format::Xlsx, sheets: Sheets::Table, ..Default::default() };
        let mut xlsx = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut xlsx).unwrap();
        assert_eq!(report.tables.len(), 1);
        let (sheet, strings) = xlsx_parts(&xlsx);
        assert!(sheet.contains("dimension ref=\"A1:C4\""), "expected A1:C4: {sheet}");
        assert!(strings.contains("<t>Metric</t>"), "Metric header missing from xlsx: {strings}");
    }
    let _ = std::fs::remove_file(&path);
}

#[test]
fn single_rule_total_row_stays_in_stream_table() {
    let mut c = String::new();
    text_at_size(&mut c, 10.0, 40.0, 728.0, "Product");
    text_at_size(&mut c, 10.0, 240.0, 728.0, "Units");
    text_at_size(&mut c, 10.0, 430.0, 728.0, "Cost");
    text_at_size(&mut c, 10.0, 40.0, 710.0, "Blue pencil");
    text_at_size(&mut c, 10.0, 240.0, 710.0, "42");
    text_at_size(&mut c, 10.0, 430.0, 710.0, "$97");
    text_at_size(&mut c, 10.0, 40.0, 692.0, "Red pen");
    text_at_size(&mut c, 10.0, 240.0, 692.0, "17");
    text_at_size(&mut c, 10.0, 430.0, 692.0, "$23");
    text_at_size(&mut c, 10.0, 40.0, 674.0, "Green eraser");
    text_at_size(&mut c, 10.0, 240.0, 674.0, "85");
    text_at_size(&mut c, 10.0, 430.0, 674.0, "$51");
    c += "40 667 m 470 667 l S\n";
    text_at_size(&mut c, 10.0, 40.0, 652.0, "Total");
    text_at_size(&mut c, 10.0, 240.0, 652.0, "144");
    text_at_size(&mut c, 10.0, 430.0, 652.0, "$171");

    let (doc, path) = open_temp("total-rule-457", &page_pdf(&c));
    let cancel = CancelToken::new();
    for mode in [Tables::Auto, Tables::Stream] {
        let opts = Options { format: Format::Markdown, tables: mode, ..Default::default() };
        let mut buf = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut buf).unwrap();
        let md = String::from_utf8(buf).unwrap();
        assert_eq!(report.tables.len(), 1, "expected 1 table ({mode:?}):\n{md}");
        assert!(md.contains("| Total | 144 | $171 |"), "Total row split out ({mode:?}):\n{md}");
    }
    #[cfg(feature = "xlsx")]
    {
        let opts = Options { format: Format::Xlsx, sheets: Sheets::Table, ..Default::default() };
        let mut xlsx = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut xlsx).unwrap();
        assert_eq!(report.tables.len(), 1);
        let (sheet, strings) = xlsx_parts(&xlsx);
        assert!(sheet.contains("dimension ref=\"A1:C5\""), "expected A1:C5: {sheet}");
        assert!(strings.contains("<t>Total</t>"), "Total missing from xlsx: {strings}");
    }
    let _ = std::fs::remove_file(&path);
}

fn two_rule_pdf(first_rule: f32, last: (f32, &str, &str)) -> Vec<u8> {
    let mut c = format!("30 {first_rule} m 450 {first_rule} l S\n30 621 m 450 621 l S\n");
    for (y, name, value) in [
        (700.0, "Metric", "Value"), (678.0, "Price earnings", "42.50"),
        (656.0, "Price book", "5.20"), (634.0, "Sharpe ratio", "1.25"), last,
    ] {
        text_at_size(&mut c, 10.0, 40.0, y, name);
        text_at_size(&mut c, 10.0, 390.0, y, value);
    }
    page_pdf(&c)
}

#[test]
fn internal_rules_keep_the_outer_rows() {
    let (doc, path) = open_temp("internal-rules", &two_rule_pdf(667.0, (612.0, "Dividend yield", "0.50%")));
    let cancel = CancelToken::new();
    let mut buf = Vec::new();
    export(&doc, &[0], &Options::default(), None, &cancel, &mut buf).unwrap();
    let md = String::from_utf8(buf).unwrap();
    let mut lines = md.lines().filter(|line| line.starts_with("| ") && !line.starts_with("| ---"));
    for label in ["Metric", "Price earnings", "Price book", "Sharpe ratio", "Dividend yield"] {
        assert!(lines.next().unwrap().starts_with(&format!("| {label} |")), "{md}");
    }

    #[cfg(feature = "xlsx")]
    for (tables, range) in [(Tables::Auto, "A1:B5"), (Tables::Stream, "A1:B5"), (Tables::Lattice, "A1:B2")] {
        let opts = Options { format: Format::Xlsx, tables, ..Default::default() };
        let mut bytes = Vec::new();
        let report = export(&doc, &[0], &opts, None, &cancel, &mut bytes).unwrap();
        assert_eq!(report.tables.len(), 1);
        let (sheet, _) = xlsx_parts(&bytes);
        assert!(sheet.contains(&format!("dimension ref=\"{range}\"")), "{tables:?}: {sheet}");
    }
    let _ = std::fs::remove_file(path);
}

#[test]
fn header_underline_does_not_count_as_a_body_divider() {
    // Same spacing and columns. Only the first rule's position changes the boundary.
    for (rule, label, in_table) in [(667.0, "Invoice ID", false), (689.0, "Total", true)] {
        let (doc, path) = open_temp("second-rule", &two_rule_pdf(rule, (606.0, label, "10054")));
        let opts = Options { tables: Tables::Stream, ..Default::default() };
        let mut buf = Vec::new();
        export(&doc, &[0], &opts, None, &CancelToken::new(), &mut buf).unwrap();
        let md = String::from_utf8(buf).unwrap();
        assert!(md.contains("| Sharpe ratio | 1.25 |") && md.contains(label), "{md}");
        assert_eq!(md.contains(&format!("| {label} | 10054 |")), in_table, "{md}");
        let _ = std::fs::remove_file(path);
    }
}

#[test]
fn captions_separate_tables_with_the_same_rule_width() {
    let mut c = String::new();
    for y in [730, 675, 629, 560, 532, 488] {
        c += &format!("32 {y} m 548 {y} l S\n");
    }
    text_at_size(&mut c, 10.0, 40.0, 715.0, "Table 1: Measurements on the same samples");
    c += "BT /F1 10 Tf 8 Tw 40 704 Td (taken on two different days.) Tj 0 Tw ET\n";
    text_at_size(&mut c, 10.0, 180.0, 690.0, "First visit");
    text_at_size(&mut c, 10.0, 310.0, 690.0, "Second visit");
    for (y, a, b, d) in [(678.0, "Sample", "Mean", "Mean"), (657.0, "Alpha", "1.2", "1.4"), (640.0, "Beta", "2.5", "2.1")] {
        for (x, cell) in [(40.0, a), (170.0, b), (300.0, d)] {
            text_at_size(&mut c, 10.0, x, y, cell);
        }
    }
    text_at(&mut c, 40.0, 607.0, "We repeated each observation after one week.");
    text_at(&mut c, 40.0, 581.0, "Table 2:");
    text_at(&mut c, 104.0, 581.0, "Repeated measurements.");
    row3(&mut c, 542.0, "Source", "Mean", "Count");
    row3(&mut c, 515.0, "Table 1", "1.8", "4");
    row3(&mut c, 498.0, "Figure 2", "1.5", "6");

    let doc = Document::from_bytes(page_pdf(&c), None).unwrap();
    let mut buf = Vec::new();
    let report = export(&doc, &[0], &Options::default(), None, &CancelToken::new(), &mut buf).unwrap();
    let md = String::from_utf8(buf).unwrap();
    assert_eq!(report.tables.len(), 2, "{md}");
    assert!(md.contains("| Sample | First visit Mean | Second visit Mean |") && md.contains("| Figure 2 | 1.5 | 6 |"), "{md}");
    assert!(md.contains("taken on two different days.") && md.contains("\nWe repeated each observation"), "{md}");
}

#[test]
fn two_disjoint_tables_do_not_drop_two_rule_hybrid_table() {
    let mut c = String::new();
    // 14pt 6-row ruled table above a 10pt 2-rule table.
    c.push_str("30 760 m 500 760 l S
30 600 m 500 600 l S
");
    for (idx, y) in [735.0, 711.0, 687.0, 663.0, 639.0, 615.0].into_iter().enumerate() {
        text_at_size(&mut c, 14.0, 40.0, y, &format!("Summary Item {}", idx + 1));
        text_at_size(&mut c, 14.0, 380.0, y, &format!("{}.00", (idx + 1) * 100));
    }
    c.push_str("30 506 m 450 506 l S
30 440 m 450 440 l S
");
    for (y, name, val) in [
        (520.0, "Metric", "Value"),
        (487.0, "Alpha", "12.50"),
        (454.0, "Beta", "34.20"),
        (421.0, "Total", "46.70"),
    ] {
        text_at_size(&mut c, 10.0, 40.0, y, name);
        text_at_size(&mut c, 10.0, 390.0, y, val);
    }
    let (doc, path) = open_temp("two-disjoint-hybrid", &page_pdf(&c));
    let cancel = CancelToken::new();
    let mut buf = Vec::new();
    let report = export(&doc, &[0], &Options::default(), None, &cancel, &mut buf).unwrap();
    let md = String::from_utf8(buf).unwrap();
    assert_eq!(report.tables.len(), 2, "second table must not vanish: {md}");
    assert!(md.contains("| Alpha | 12.50 |") && md.contains("| Beta | 34.20 |"), "{md}");
    let _ = std::fs::remove_file(path);
}

#[test]
fn two_identically_spaced_body_dividers_keep_grand_total() {
    let mut c = String::new();
    c.push_str("30 692 m 440 692 l S
30 650 m 460 650 l S
");
    for (y, name, val) in [
        (740.0, "Item", "Amount"),
        (722.0, "Alpha", "10.00"),
        (704.0, "Beta", "20.00"),
        (680.0, "Subtotal", "30.00"),
        (662.0, "Tax", "3.00"),
        (638.0, "Total", "33.00"),
    ] {
        text_at_size(&mut c, 10.0, 40.0, y, name);
        text_at_size(&mut c, 10.0, 390.0, y, val);
    }
    let (doc, path) = open_temp("subtotal-and-total", &page_pdf(&c));
    for tables in [Tables::Auto, Tables::Stream] {
        let opts = Options { tables, ..Default::default() };
        let mut buf = Vec::new();
        export(&doc, &[0], &opts, None, &CancelToken::new(), &mut buf).unwrap();
        let md = String::from_utf8(buf).unwrap();
        assert!(md.contains("| Subtotal | 30.00 |") && md.contains("| Total | 33.00 |"), "{tables:?}: {md}");
    }
    let _ = std::fs::remove_file(path);
}

#[test]
fn vertical_divider_separates_independent_stream_tables() {
    let mut c = String::from("250 590 m 250 725 l S\n");
    for (x, y, label, value) in [
        (40.0, 700.0, "Region", "Sales"),
        (40.0, 678.0, "North", "150"),
        (40.0, 656.0, "South", "120"),
        (40.0, 634.0, "East", "110"),
        (40.0, 612.0, "West", "90"),
        (340.0, 700.0, "Channel", "Orders"),
        (340.0, 678.0, "Online", "23"),
        (340.0, 656.0, "Store", "12"),
    ] {
        text_at(&mut c, x, y, label);
        text_at(&mut c, x + 110.0, y, value);
    }
    // Optional amounts in the same positions still belong to the rows on the left.
    let amounts = c.replace("Channel", "Discount").replace("Orders", "Net").replace("Online", "10%").replace("Store", "20%");
    let (doc, path) = open_temp("optional-amounts", &page_pdf(&amounts));
    let mut buf = Vec::new();
    export(&doc, &[0], &Options::default(), None, &CancelToken::new(), &mut buf).unwrap();
    let md = String::from_utf8(buf).unwrap();
    assert!(md.contains("| North | 150 | 10% | 23 |"), "{md}");
    let _ = std::fs::remove_file(path);

    // The right table must not continue into the left one on the next page.
    let page = "<< /Type /Page /Parent 2 0 R /Contents 5 0 R >>";
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 612 792] /Resources << /Font << /F1 6 0 R >> >> >>".into(),
        page.into(),
        page.into(),
        format!("<< /Length {} >>\nstream\n{c}endstream", c.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ]);
    let (doc, path) = open_temp("parallel", &bytes);
    for tables in [Tables::Auto, Tables::Stream] {
        let opts = Options { tables, ..Default::default() };
        let mut buf = Vec::new();
        let report = export(&doc, &[0], &opts, None, &CancelToken::new(), &mut buf).unwrap();
        let md = String::from_utf8(buf).unwrap();
        assert_eq!(report.tables.len(), 2, "{tables:?}: {md}");
        assert!(md.contains("| North | 150 |\n| South | 120 |\n| East | 110 |\n| West | 90 |"), "{md}");
        assert!(md.contains("| Online | 23 |\n| Store | 12 |"), "{md}");
    }
    #[cfg(feature = "xlsx")]
    {
        let opts = Options { format: Format::Xlsx, ..Default::default() };
        let mut buf = Vec::new();
        export(&doc, &[0, 1], &opts, None, &CancelToken::new(), &mut buf).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(buf)).unwrap();
        assert!(zip.by_name("xl/worksheets/sheet4.xml").is_ok());
    }
    let _ = std::fs::remove_file(path);
}

#[test]
fn repeated_columns_keep_a_single_item_section() {
    let mut c = String::new();
    row3(&mut c, 740.0, "Added", "Category", "Share");
    row3(&mut c, 710.0, "Alpha", "Retail", "12%");
    row3(&mut c, 680.0, "Beta", "Energy", "8%");
    row3(&mut c, 610.0, "Reduced", "Category", "Share");
    row3(&mut c, 580.0, "Delta", "Retail", "5.5% -1.0%");
    let (doc, path) = open_temp("single-item-section", &page_pdf(&c));
    let mut buf = Vec::new();
    let report = export(&doc, &[0], &Options::default(), None, &CancelToken::new(), &mut buf).unwrap();
    let md = String::from_utf8(buf).unwrap();
    assert_eq!(report.tables.len(), 2, "{md}");
    assert!(md.contains("| Reduced | Category | Share |\n| --- | --- | --- |\n| Delta | Retail | 5.5% -1.0% |"), "{md}");
    let _ = std::fs::remove_file(path);
}

#[test]
fn wrapped_label_stays_with_its_value_before_a_row_or_gap() {
    for next in [600.0, 564.0] {
        let mut c = String::new();
        for (y, name, units) in [
            (700.0, "Department", "Units"),
            (678.0, "Arts", "25"),
            (656.0, "Sports", "30"),
            (634.0, "Science and", "42"),
            (next, "Engineering", "11"),
            (next - 22.0, "Finance", "12"),
            (next - 44.0, "Music", "15"),
        ] {
            text_at_size(&mut c, 10.0, 40.0, y, name);
            text_at_size(&mut c, 10.0, 340.0, y, units);
        }
        text_at_size(&mut c, 10.0, 40.0, 622.0, "Technology");
        let (doc, path) = open_temp("wrapped-label", &page_pdf(&c));
        let mut buf = Vec::new();
        export(&doc, &[0], &Options::default(), None, &CancelToken::new(), &mut buf).unwrap();
        let md = String::from_utf8(buf).unwrap();
        assert!(md.contains("| Science and Technology | 42 |"), "{md}");
        let _ = std::fs::remove_file(path);
    }
}
