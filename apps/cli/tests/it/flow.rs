//! The reading flow's real bugs, one row each (the commit that fixed it), where a change to shared
//! code (reading order, headings, tables, footnotes, right-to-left lines: what reading mode, copy and
//! every export read) would bring them back: text read twice or not at all, out of order, a mark
//! linked to another note, a different answer each run. Each fixture is built in code; a case
//! failing names its row and the others still run.

use crate::common::*;
use std::path::Path;

/// One bug's guard: the commit that fixed it, what it guards, and its check on a fresh folder.
type Case = (&'static str, &'static str, fn(&Path));

/// Runs each case on its own folder; fails naming every case that failed.
fn run(name: &str, cases: &[Case]) {
    let failed: Vec<String> = cases
        .iter()
        .enumerate()
        .filter_map(|(k, (bug, what, check))| {
            let d = tmp(&format!("{name}-{k}"));
            std::panic::catch_unwind(|| check(&d)).err().map(|_| format!("{bug} {what}"))
        })
        .collect();
    assert!(failed.is_empty(), "failed: {failed:#?}");
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// `text`'s characters, each once, 500 thousandths of an em wide: a font for [`unicode_font_page`].
fn alphabet(text: &str) -> Vec<(char, u32)> {
    text.chars().fold(Vec::new(), |mut v, c| {
        if !v.iter().any(|(k, _)| *k == c) {
            v.push((c, 500));
        }
        v
    })
}

fn rev(w: &str) -> String {
    w.chars().rev().collect()
}

#[test]
fn right_to_left_lines_read_as_written() {
    run("rtl", &[
        ("c995caea", "an Arabic run in an English line", arabic_run_in_an_english_line),
        ("38aa24f1", "an English run on an Arabic page", english_run_on_an_arabic_page),
        ("23b67c91", "brackets in Arabic, drawn by shape or by meaning", brackets_in_arabic),
        ("f62c3f27", "numbers apart in a right-to-left line", numbers_in_a_right_to_left_line),
        ("e28b9ec0", "a Hebrew line drawn in touching pieces is one line", hebrew_line_in_touching_pieces),
    ]);
}

fn arabic_run_in_an_english_line(d: &Path) {
    let chars = alphabet("العنوان التالي سنة 2015 مضت");
    // On the page: the run's words right to left, its letters right to left, its digits left to right.
    let visual = [rev("مضت"), "2015".into(), rev("سنة"), rev("التالي"), rev("العنوان")].join(" ");
    let content = format!("BT /F1 10 Tf 72 700 Td (Write to United Nations Publications at: ) Tj /F9 10 Tf {} Tj /F1 10 Tf ( in New York.) Tj ET\n", codes(&chars, &visual));
    let out = ok(&["export", "--to", "txt", s(&unicode_font_page(d, &content, "ArialMT", false, &chars)), "-o", "-"]);
    assert!(out.contains("Publications at: العنوان التالي سنة 2015 مضت in New York."), "{out}");
}

fn english_run_on_an_arabic_page(d: &Path) {
    let chars = alphabet("العنوان التالي سنة مضت");
    let content = format!(
        "BT /F9 10 Tf 72 720 Td {} Tj ET\nBT /F9 10 Tf 72 708 Td {} Tj ET\nBT /F1 10 Tf 72 696 Td (United Nations Publications, New York, :) Tj /F9 10 Tf {} Tj ET\n",
        codes(&chars, &rev("مضت سنة العنوان التالي")),
        codes(&chars, &rev("سنة العنوان التالي مضت")),
        codes(&chars, &rev(" العنوان التالي")),
    );
    let out = ok(&["export", "--to", "txt", s(&unicode_font_page(d, &content, "ArialMT", false, &chars)), "-o", "-"]);
    assert!(out.contains("العنوان التالي: United Nations Publications, New York,"), "{out}");
}

fn brackets_in_arabic(d: &Path) {
    let logical = "القاهرة (مصر) مدينة";
    let chars = alphabet(logical);
    let drawn = rev(logical);
    let shapes: String = drawn.chars().map(|c| match c {
        '(' => ')',
        ')' => '(',
        c => c,
    }).collect();
    for (name, visual) in [("shapes", shapes), ("meanings", drawn)] {
        let content = format!("BT /F9 10 Tf 72 700 Td {} Tj ET\n", codes(&chars, &visual));
        let out = ok(&["export", "--to", "txt", s(&unicode_font_page(d, &content, "ArialMT", false, &chars)), "-o", "-"]);
        assert!(out.contains(logical), "{name}: {out}");
    }
}

fn numbers_in_a_right_to_left_line(d: &Path) {
    let chars: Vec<(char, u32)> = "سنة0123456789[]:- ".chars().map(|c| (c, 500)).collect();
    let c = format!("BT /F9 10 Tf 100 700 Td {} Tj ET\n", codes(&chars, "9:10:[25]2000 - 1990 ةنس"));
    let text = ok(&["text", s(&unicode_font_page(d, &c, "ArabicTest", false, &chars))]);
    assert!(text.contains("سنة 1990 - 2000[25]:9:10"), "{text}");
}

fn hebrew_line_in_touching_pieces(d: &Path) {
    let chars: Vec<(char, u32)> = "סעיףלחוקב0123456789() ".chars().map(|c| (c, 500)).collect();
    // Left to right on the page: "קוחל )" "4" "()ב(" "15" " ףיעס", 5 pt a glyph; drawn from the right.
    let piece = |x: f32, visual: &str| format!("BT /F9 10 Tf {x} 700 Td {} Tj ET\n", codes(&chars, visual));
    let c = [piece(165.0, " ףיעס"), piece(155.0, "15"), piece(135.0, "()ב("), piece(130.0, "4"), piece(100.0, "קוחל )")].concat();
    let text = ok(&["text", s(&unicode_font_page(d, &c, "DavidCLM", false, &chars))]);
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    assert_eq!(lines.len(), 1, "{text}");
    assert!(lines[0].contains("סעיף") && lines[0].contains("לחוק") && lines[0].contains("15(ב)(4)"), "{text}");
}

#[test]
fn tables_keep_every_cell_once_in_reading_order() {
    run("tables", &[
        ("45b429d2", "a line across a table's edge is read once", line_across_a_tables_edge),
        ("c69d0b32", "a row its column rules were left out of keeps its cells", row_its_rules_left_out_of),
        ("6042317e", "a right-to-left table's first column is its rightmost", right_to_left_columns),
        ("ac522223", "prose columns between rules are text, not a table", prose_columns_between_rules),
    ]);
}

fn line_across_a_tables_edge(d: &Path) {
    let mut c = String::from("0.5 w\n");
    for y in [700, 680, 636] {
        c.push_str(&format!("72 {y} m 300 {y} l S\n"));
    }
    let at = |c: &mut String, x: f32, y: f32, t: &str| c.push_str(&format!("BT /F1 9 Tf {x} {y} Td ({t}) Tj ET\n"));
    for (x, y, t) in [(76.0, 686.0, "Item"), (200.0, 686.0, "Count"), (76.0, 666.0, "Apples"), (200.0, 666.0, "3"), (76.0, 652.0, "Pears"), (200.0, 652.0, "5"), (76.0, 640.0, "Plums"), (200.0, 640.0, "8")] {
        at(&mut c, x, y, t);
    }
    at(&mut c, 262.0, 652.0, "Cherries are counted on the back of the sheet, by the grower.");
    for k in 0..12 {
        at(&mut c, 72.0, 600.0 - 13.0 * k as f32, "Body text of the inventory runs on below the table, line after line, as notes do.");
    }
    let md = ok(&["export", "--to", "md", s(&one_page(d, &c))]);
    assert!(md.lines().any(|l| l.starts_with("| Item")), "{md}");
    for word in ["Cherries", "grower"] {
        assert_eq!(md.matches(word).count(), 1, "{word}: {md}");
    }
}

fn row_its_rules_left_out_of(d: &Path) {
    let mut c = String::from("0.5 w\n");
    let (xs, top) = ([72, 152, 232, 312, 472], 720);
    for k in 0..=4 {
        let y = top - 20 * k;
        c.push_str(&format!("72 {y} m 472 {y} l S\n"));
    }
    for x in xs {
        if x == 72 || x == 472 {
            c.push_str(&format!("{x} {top} m {x} {} l S\n", top - 80));
        } else {
            // The columns down every row but the third: they stop at its top, start at its foot.
            c.push_str(&format!("{x} {top} m {x} {} l S\n{x} {} m {x} {} l S\n", top - 40, top - 60, top - 80));
        }
    }
    let rows = [["Glyph", "Dec", "Hex", "Name"], ["fi", "147", "0x93", "SMALL LIGATURE FI"], ["", "149", "0x95", "CAPITAL L WITH STROKE"], ["OE", "150", "0x96", "CAPITAL LIGATURE OE"]];
    for (k, row) in rows.iter().enumerate() {
        for (x, t) in xs.iter().zip(row) {
            c.push_str(&format!("BT /F1 9 Tf {} {} Td ({t}) Tj ET\n", x + 4, top - 14 - 20 * k as i32));
        }
    }
    let (tables, _) = tables_and_text(&one_page(d, &c));
    assert_eq!(tables.len(), 1, "{tables:?}");
    assert_eq!(tables[0][2], ["", "149", "0x95", "CAPITAL L WITH STROKE"], "{:?}", tables[0]);
}

fn right_to_left_columns(d: &Path) {
    let chars: Vec<(char, u32)> = "جامعةتريخلأسيزهرقا0123456789 ".chars().map(|c| (c, 500)).collect();
    let mut c = String::from("0.5 w\n");
    for y in [700, 680, 660, 640] {
        c.push_str(&format!("72 {y} m 400 {y} l S\n"));
    }
    for x in [72, 236, 400] {
        c.push_str(&format!("{x} 640 m {x} 700 l S\n"));
    }
    for (y, left, right) in [(686, "تاريخ التأسيس", "جامعة"), (666, "1908", "جامعة القاهرة"), (646, "970", "جامعة الأزهر")] {
        for (x, t) in [(80, left), (244, right)] {
            let visual = if t.starts_with(|c: char| c.is_ascii_digit()) { t.to_string() } else { rev(t) };
            c.push_str(&format!("BT /F9 10 Tf {x} {y} Td {} Tj ET\n", codes(&chars, &visual)));
        }
    }
    let md = ok(&["export", "--to", "md", s(&unicode_font_page(d, &c, "ArabicTest", false, &chars))]);
    assert!(md.contains("| جامعة | تاريخ التأسيس |") && md.contains("| جامعة القاهرة | 1908 |"), "{md}");
}

fn prose_columns_between_rules(d: &Path) {
    let mut c = String::from("0.5 w\n72 720 m 540 720 l S\n72 590 m 540 590 l S\n");
    for col in 0..3 {
        for k in 0..8 {
            c.push_str(&format!("BT /F1 9 Tf {} {} Td (household income rose in most of the) Tj ET\n", 72 + 160 * col, 705 - 14 * k));
        }
    }
    let (tables, text) = tables_and_text(&one_page(d, &c));
    assert!(tables.is_empty(), "{tables:?}");
    assert_eq!(text.matches("household income rose").count(), 24, "{text}");
}

#[test]
fn footnotes_link_their_marks_and_follow_the_text() {
    run("notes", &[
        ("49af53fd", "marks set together link each its own note", marks_set_together),
        ("bd1b9645", "a footnote just under the text is a footnote, the text not in it", note_just_under_the_text),
        ("f2b78634", "a first column's footnotes come after the page", first_columns_notes),
    ]);
}

fn marks_set_together(d: &Path) {
    let head = "BT /F2 10 Tf 72 700 Td (Aidan N. Gomez) Tj /F1 7 Tf 3 Ts (* \\262) Tj ET\nBT /F2 10 Tf 300 700 Td (Lukasz Kaiser) Tj /F1 7 Tf 3 Ts (*) Tj ET\n0.5 w 72 132 m 200 132 l S\nBT /F1 5.5 Tf 72 120 Td 3 Ts (*) Tj /F1 8 Tf 0 Ts ( Equal contribution.) Tj ET\nBT /F1 5.5 Tf 72 108 Td 3 Ts (\\262) Tj /F1 8 Tf 0 Ts ( Work performed while at Google Brain.) Tj ET\n";
    let out = ok(&["export", "--to", "md", s(&heading_page(d, head, "", "", &[])), "-o", "-"]);
    assert!(out.contains("Gomez**[^1] [^2]"), "{out}");
    assert!(out.contains("[^2]: Work performed while at Google Brain."), "{out}");
}

fn note_just_under_the_text(d: &Path) {
    let mut content = String::new();
    // The text refers to it: "gradients" and a raised 4.
    for (k, t) in ["While for small values of d the two mechanisms perform similarly, additive attention", "outperforms dot product attention without scaling. We suspect the dot products grow", "large in magnitude, pushing the softmax function into regions with tiny gradients) Tj /F1 6 Tf 4 Ts (4) Tj /F1 10 Tf 0 Ts (.", "Instead of a single attention function, we project the queries and keys h times."].iter().enumerate() {
        content.push_str(&format!("BT /F1 10 Tf 72 {} Td ({t}) Tj ET\n", 160 - 12 * k));
    }
    content.push_str("BT /F1 6 Tf 3 Ts 72 108 Td (4) Tj /F1 9 Tf 0 Ts (To illustrate why the dot products get large, assume that the components are) Tj ET\n");
    content.push_str("BT /F1 9 Tf 72 97 Td (independent random variables with mean 0 and variance 1.) Tj ET\n");
    let flow = json(&["export", "--to", "json", s(&pages_pdf(d, &[content]))]);
    let text = |b: &serde_json::Value| b["spans"].as_array().into_iter().flatten().map(|s| s["text"].as_str().unwrap_or("")).collect::<String>();
    let note = flow["blocks"].as_array().unwrap().iter().find(|b| text(b).contains("To illustrate")).expect("the note");
    assert!(note["kind"] == "footnote" && !text(note).contains("tiny gradients"), "{flow}");
}

fn first_columns_notes(d: &Path) {
    // Drawn as LaTeX does: the left column, its note at its foot, then the right column, which runs
    // past the note.
    let mut c = String::new();
    for k in 0..40 {
        c.push_str(&format!("BT /F1 10 Tf 72 {} Td (The left column runs on this line here.) Tj ET\n", 700 - 12 * k));
    }
    c.push_str("BT /F1 10 Tf 72 220 Td (Grouped queries help.) Tj /F1 7 Tf 3 Ts (1) Tj ET\n");
    c.push_str("0.5 w 72 182 m 200 182 l S\nBT /F1 5.5 Tf 72 170 Td 3 Ts (1) Tj /F1 8 Tf 0 Ts ( Work done at Google Research.) Tj ET\n");
    for k in 0..44 {
        c.push_str(&format!("BT /F1 10 Tf 330 {} Td (The right column runs on this line too.) Tj ET\n", 700 - 12 * k));
    }
    let flow = json(&["export", "--to", "json", s(&pages_pdf(d, &[c]))]);
    let texts: Vec<(String, String)> = flow["blocks"].as_array().unwrap().iter().map(|b| (b["kind"].as_str().unwrap().to_string(), b["spans"].as_array().map(|s| s.iter().map(|s| s["text"].as_str().unwrap_or("")).collect::<String>()).unwrap_or_default())).collect();
    let note = texts.iter().position(|(k, _)| k == "footnote").expect("a footnote");
    let right = texts.iter().rposition(|(_, t)| t.contains("right column")).unwrap();
    assert!(note > right, "{texts:?}");
}

#[test]
fn each_line_is_read_once_and_the_same_each_run() {
    run("lines", &[
        ("88b4018c", "a drop-capped heading isn't doubled", drop_capped_heading),
        ("88b4018c", "a tagged heading over four lines isn't doubled", tagged_heading_over_four_lines),
        ("b44f4892", "headings are the same each run", headings_each_run),
        ("e8a128cf", "text painted over is left out, struck-through text kept", text_painted_over),
        ("b3e1d3c4", "turned pages read as upright ones", turned_pages),
        ("5deacffb, 4fa50934", "a line drawn in pieces reads whole, the lines in order", lines_drawn_in_pieces),
        ("63d718f2", "an OCR layer's word over its neighbour reads in order", ocr_word_over_its_neighbour),
    ]);
}

fn drop_capped_heading(d: &Path) {
    let f = heading_page(d, "BT /F2 30 Tf 72 750 Td (Language Reference) Tj ET\nBT /F3 40 Tf 72 700 Td (B) Tj /F2 24 Tf (Operators in Type 4) Tj ET\nBT /F2 24 Tf 120 672 Td (Functions) Tj ET\n", "", "", &[]);
    for to in ["md", "txt"] {
        let out = ok(&["export", "--to", to, s(&f), "-o", "-"]);
        assert_eq!(out.matches("Operators in Type 4").count(), 1, "{out}");
        assert!(!out.contains("BOperators"), "{out}");
    }
}

fn tagged_heading_over_four_lines(d: &Path) {
    let mut head = String::from("/H1 << /MCID 0 >> BDC BT /F2 18 Tf 72 740 Td (Withholding Certificate) Tj ET EMC\n/H2 << /MCID 1 >> BDC\n");
    for (k, line) in ["Claim", "Dependent", "and Other", "Credits"].iter().enumerate() {
        head.push_str(&format!("BT /F2 10 Tf 36 {} Td ({line}) Tj ET\n", 700.0 - 11.5 * k as f32));
    }
    head.push_str("EMC\n");
    let tree = ["<< /Type /StructTreeRoot /K [9 0 R 10 0 R] /ParentTree 11 0 R >>", "<< /S /H1 /P 8 0 R /Pg 3 0 R /K 0 >>", "<< /S /H2 /P 8 0 R /Pg 3 0 R /K 1 >>", "<< /Nums [0 [9 0 R 10 0 R]] >>"];
    let f = heading_page(d, &head, " /StructTreeRoot 8 0 R /MarkInfo << /Marked true >>", " /StructParents 0", &tree);
    for to in ["md", "txt"] {
        let out = ok(&["export", "--to", to, s(&f), "-o", "-"]);
        assert_eq!(out.matches("Credits").count(), 1, "{out}");
        assert!(out.contains("Claim Dependent and Other Credits"), "{out}");
    }
}

fn headings_each_run(d: &Path) {
    let c = "BT /F1 24 Tf 72 700 Td (Quarterly Results) Tj ET\nBT /F1 10 Tf 72 660 Td (Quarterly Numbers) Tj ET\n".to_string();
    let f = pages_pdf(d, &[c]);
    let runs: Vec<String> = (0..8).map(|_| json(&["export", "--to", "json", s(&f)])["blocks"].as_array().unwrap().iter().map(|b| format!("{}{}", b["kind"], b["level"])).collect::<Vec<_>>().join(" ")).collect();
    assert!(runs.iter().all(|r| r == &runs[0]), "{runs:?}");
}

fn text_painted_over(d: &Path) {
    let mut c = String::new();
    for k in 0..3 {
        c.push_str(&format!("BT /F1 10 Tf 72 {} Td (a1111111111) Tj ET\n", 640 - 12 * k));
    }
    // The badge in strips, as a gradient is drawn, then its own words on it.
    for k in 0..56 {
        c.push_str(&format!("0.{} g 68 {} 70 1 re f\n", 5 + k % 4, 600 + k));
    }
    c.push_str("0 g BT /F1 9 Tf 74 615 Td (Check for updates) Tj ET\n");
    c.push_str("BT /F1 10 Tf 72 500 Td (Struck through text stays in.) Tj ET\n0 g 72 503 140 0.8 re f\n");
    for k in 0..8 {
        c.push_str(&format!("BT /F1 10 Tf 220 {} Td (The paper's own text runs on in its column, line after line.) Tj ET\n", 640 - 14 * k));
    }
    let md = ok(&["export", "--to", "md", s(&pages_pdf(d, &[c])), "-o", "-"]);
    assert!(!md.contains("a1111111111"), "{md}");
    assert!(md.contains("Check for updates") && md.contains("Struck through text stays in."), "{md}");
}

#[test]
fn markdown_saves_a_drawn_figure_beside_its_caption() {
    let d = tmp("drawn-figure");
    let doc = one_page(&d, "1 0 0 RG 2 w 90 600 m 130 670 l 170 610 l S
        170 610 m 210 690 l 250 620 l S 250 620 m 280 655 l 290 640 l S
        BT /F1 10 Tf 90 580 Td (Figure 1: A red trace.) Tj ET
        BT /F1 11 Tf 320 660 Td (The neighboring column must stay in the text.) Tj ET
        BT /F1 10 Tf 90 560 Td (The next comparison shows both conditions side by side.) Tj ET
        90 440 m 120 538 l 145 460 l S 145 460 m 170 530 l 200 475 l S
        0 0 1 RG 350 440 m 380 538 l 405 460 l S 405 460 m 430 530 l 460 475 l S
        BT /F1 10 Tf 90 420 Td (Figure 2: Two traces.) Tj ET");
    let md = d.join("out.md");
    let report = json(&["export", "--to", "md", s(&doc), "-o", s(&md)]);
    let text = std::fs::read_to_string(md).unwrap();
    let mut stripped = text.clone();
    for (i, caption) in ["Figure 1: A red trace.", "Figure 2: Two traces."].iter().enumerate() {
        let path = report["images"][i].as_str().unwrap();
        let png = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(d.join(path)).unwrap()));
        let mut reader = png.read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut buf).unwrap();
        let has = |rgb: &[u8]| buf.chunks_exact(frame.color_type.samples()).any(|p| p.starts_with(rgb));
        assert!(has(&[255, 0, 0]));
        assert_eq!(has(&[0, 0, 255]), i == 1);
        assert!(text.contains(&format!("]({path})\n\n{caption}")), "{text}");
        stripped = stripped.replace(&format!("![{caption}]({path})\n\n"), "");
    }
    assert_eq!(stripped, ok(&["export", "--to", "md", s(&doc), "--images", "none"]));
    assert!(text.contains("The neighboring column must stay in the text."));
}

#[test]
fn markdown_keeps_the_text_and_printed_order_of_a_numbered_fraction() {
    let d = tmp("fraction");
    let mut c = String::new();
    for y in [700, 685, 670] {
        c += &format!("BT /F1 10 Tf 75 {y} Td (The text beside the display includes the results of the previous comparison.) Tj ET\n");
    }
    c += "BT /F1 11 Tf 200 615 Td (s =) Tj ET
        BT /F1 10 Tf 228 622 Td (a + b) Tj ET
        224 618 m 260 618 l S
        BT /F1 10 Tf 232 607 Td (2) Tj ET
        BT /F1 10 Tf 394 615 Td (\\(1\\)) Tj ET
        BT /F1 10 Tf 75 565 Td (The following result.) Tj ET";
    let doc = one_page(&d, &c);
    let md = d.join("fraction.md");
    let report = json(&["export", "--to", "md", s(&doc), "-o", s(&md)]);
    let text = std::fs::read_to_string(md).unwrap();
    let plain = ok(&["export", "--to", "md", s(&doc), "--images", "none"]);
    assert!(text.contains("![Displayed equation]("), "{text}");
    let path = report["images"][0].as_str().unwrap();
    assert!(d.join(path).is_file());
    let link = format!("![Displayed equation]({path})");
    assert!(text.contains(&format!("(1)\n\n{link}\n\nThe following result.")), "{text}");
    assert_eq!(text.replace(&format!("\n{link}\n"), ""), plain);
}

#[test]
fn markdown_keeps_the_raster_and_its_visible_plot_labels() {
    let d = tmp("plot-labels");
    let image = format!("q 240 0 0 120 90 540 cm BI /W 32 /H 32 /CS /G /BPC 8 ID {} EI Q", "x".repeat(32 * 32));
    let page = |mode, n| {
        let mut content = format!("{image}\n1 0 0 rg BT /F1 10 Tf {mode} Tr\n");
        for x in [100, 255] {
            for y in [555, 580, 605, 630] {
                content.push_str(&format!("1 0 0 1 {x} {y} Tm ({y} Hz) Tj\n"));
            }
        }
        format!("{content}ET\n0 g BT /F1 10 Tf 0 Tr 90 520 Td (Fig. {n} | Spectra.) Tj ET")
    };
    let doc = pages_pdf(&d, &[page(0, 1), page(3, 2)]);
    let md = d.join("out.md");
    let report = json(&["export", "--to", "md", s(&doc), "-o", s(&md)]);
    let text = std::fs::read_to_string(md).unwrap();
    assert!(text.contains("inline-p1-1.png") && text.contains("inline-p2-1.png"), "{text}");
    assert!(text.contains("drawing-p1-1.png)\n\nFig. 1 | Spectra."), "{text}");
    assert_eq!(report["images"].as_array().unwrap().len(), 3);
    let png = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(d.join("out_images/drawing-p1-1.png")).unwrap()));
    let mut reader = png.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut buf).unwrap();
    let has = |rgb: &[u8]| buf.chunks_exact(frame.color_type.samples()).any(|p| p.starts_with(rgb));
    assert!(has(&[120, 120, 120]) && has(&[255, 0, 0]));
}

fn turned_pages(d: &Path) {
    let mut c = String::from("BT /F2 18 Tf 72 740 Td (A Turned Page) Tj ET\n");
    for k in 0..12 {
        c.push_str(&format!("BT /F1 11 Tf 72 {} Td (Line {} of the page: the quick brown fox jumps over the lazy dog.) Tj ET\n", 700 - 14 * k, k + 1));
    }
    let page = |name: &str, content: &str, rotate: &str| {
        let objs = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792]{rotate} /Contents 4 0 R /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>"),
            format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_string(),
        ];
        let dir = d.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        write_pdf(&dir, &objs)
    };
    let md = |f: &Path| ok(&["export", "--to", "md", s(f), "-o", "-"]);
    let upright = md(&page("upright", &c, ""));
    assert!(upright.contains("Line 12 of the page") && upright.contains("# A Turned Page"), "{upright}");
    for (name, content, rotate) in [("r90", c.clone(), " /Rotate 90"), ("r180", c.clone(), " /Rotate 180"), ("r270", c.clone(), " /Rotate 270"), ("cm", format!("q 0 1 -1 0 792 0 cm\n{c}Q\n"), "")] {
        assert_eq!(md(&page(name, &content, rotate)), upright, "{name}");
    }
    // Lines of two words: once read as margin text, the page exported nothing.
    let short = "BT /F1 12 Tf 50 300 Td (SECRET 7701) Tj ET\nBT /F1 12 Tf 50 280 Td (Short lines) Tj ET\n";
    for (name, rotate) in [("short90", " /Rotate 90"), ("short270", " /Rotate 270")] {
        let f = page(name, short, rotate);
        for to in ["md", "txt", "json"] {
            let out = ok(&["export", "--to", to, s(&f), "-o", "-"]);
            assert!(out.contains("SECRET 7701") && out.contains("Short lines"), "{name} {to}: {out}");
        }
    }
}

fn lines_drawn_in_pieces(d: &Path) {
    for (k, lines) in pieces_texts(d) {
        assert!(lines.iter().any(|l| l == "ASEC, Hispanic origin was reported by 17.1 percent of White householders,"), "{k}: {lines:?}");
        assert!(lines.iter().any(|l| l == "and Native Hawaiian and Other Pacific Islander origin were first collected."), "{k}: {lines:?}");
        let at = |t: &str| lines.iter().position(|l| l.starts_with(t));
        assert!(at("ASEC, Hispanic") < at("and Native Hawaiian"), "{k}: {lines:?}");
    }
}

fn ocr_word_over_its_neighbour(d: &Path) {
    let head = "BT 3 Tr /F1 10 Tf 100 740 Td (There are more) Tj ET\nBT 3 Tr /F1 20 Tf 50 Tz 150 740 Td (things) Tj ET\nBT 3 Tr /F1 10 Tf 100 Tz 180 740 Td (I could do) Tj ET\n";
    let out = ok(&["text", s(&heading_page(d, head, "", "", &[]))]);
    assert!(out.contains("There are more things I could do"), "{out}");
}

// ---- Fixtures built in code ----

/// `text` in [`unicode_font_page`]'s F9 of `chars`, as a hex string.
fn codes(chars: &[(char, u32)], text: &str) -> String {
    let codes: Vec<String> = text.chars().map(|c| format!("{:04X}", chars.iter().position(|(k, _)| *k == c).expect("a character of the font") + 1)).collect();
    format!("<{}>", codes.join(""))
}

/// A one-page PDF of `content` with F1 Helvetica, F4 Courier and F9 `name`, a Type0 font not
/// embedded (fixed pitch by its flags when `mono`) whose two-byte codes 1 on are `chars`, each
/// so many thousandths of an em wide; [`codes`] spells text in it.
fn unicode_font_page(d: &Path, content: &str, name: &str, mono: bool, chars: &[(char, u32)]) -> std::path::PathBuf {
    let widths: Vec<String> = chars.iter().map(|(_, w)| w.to_string()).collect();
    let map: Vec<String> = chars.iter().enumerate().map(|(k, (c, _))| format!("<{:04X}> <{:04X}>", k + 1, *c as u32)).collect();
    let cmap = format!("/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def /CMapName /Adobe-Identity-UCS def /CMapType 2 def 1 begincodespacerange <0000> <FFFF> endcodespacerange {} beginbfchar {} endbfchar endcmap CMapName currentdict /CMap defineresource pop end end", map.len(), map.join(" "));
    let objs = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R /F4 6 0 R /F9 7 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".to_string(),
        format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [8 0 R] /ToUnicode 10 0 R >>"),
        format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 9 0 R /DW 1000 /W [1 [{}]] >>", widths.join(" ")),
        format!("<< /Type /FontDescriptor /FontName /{name} /Flags {} /FontBBox [0 -210 1000 900] /ItalicAngle 0 /Ascent 900 /Descent -210 /CapHeight 700 /StemV 80 >>", if mono { 33 } else { 32 }),
        format!("<< /Length {} >>\nstream\n{cmap}\nendstream", cmap.len()),
    ];
    write_pdf(d, &objs)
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

/// The flow's tables (rows of cells) and its text, of `export --to json`.
fn tables_and_text(f: &Path) -> (Vec<Vec<Vec<String>>>, String) {
    let flow = json(&["export", "--to", "json", s(f)]);
    let mut tables = Vec::new();
    let mut text = String::new();
    for b in flow["blocks"].as_array().unwrap() {
        if b["kind"] == "table" {
            tables.push(b["rows"].as_array().unwrap().iter().map(|r| r.as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect()).collect());
        }
        for sp in b["spans"].as_array().into_iter().flatten() {
            text.push_str(sp["text"].as_str().unwrap_or(""));
            text.push(' ');
        }
    }
    (tables, text)
}

/// One page of `content` (Helvetica as F1) as a PDF in `d`.
fn one_page(d: &Path, content: &str) -> std::path::PathBuf {
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    write_pdf(d, &objs)
}

/// A one-page PDF with `head`'s text (fonts F1 Helvetica, F2 Helvetica-Bold, F3 Times-Bold,
/// F4 Courier) above a dozen lines of body text; `catalog` and `page` add to those dictionaries,
/// `more` are objects 8 on.
fn heading_page(d: &Path, head: &str, catalog: &str, page: &str, more: &[&str]) -> std::path::PathBuf {
    let mut content = head.to_string();
    for k in 0..12 {
        content.push_str(&format!("BT /F1 9 Tf 72 {} Td (Body text of the form runs on this line, as forms say what each box is for.) Tj ET\n", 600 - 12 * k));
    }
    let mut objs = vec![
        format!("<< /Type /Catalog /Pages 2 0 R{catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R /F2 6 0 R /F3 7 0 R /F4 << /Type /Font /Subtype /Type1 /BaseFont /Courier >> >> >>{page} >>"),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Bold >>".to_string(),
    ];
    objs.extend(more.iter().map(|o| o.to_string()));
    write_pdf(d, &objs)
}

/// A PDF of `contents`' pages (US Letter, fonts F1 Helvetica, F2 Helvetica-Bold, F4 Courier).
fn pages_pdf(d: &Path, contents: &[String]) -> std::path::PathBuf {
    let n = contents.len();
    let kids: Vec<String> = (0..n).map(|p| format!("{} 0 R", 3 + 2 * p)).collect();
    let font = 3 + 2 * n;
    let fonts = format!("/F1 {} 0 R /F2 {} 0 R /F4 {} 0 R", font, font + 1, font + 2);
    let mut objs = vec!["<< /Type /Catalog /Pages 2 0 R >>".to_string(), format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" "))];
    for (p, c) in contents.iter().enumerate() {
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {} 0 R /Resources << /Font << {fonts} >> >> >>", 4 + 2 * p));
        objs.push(format!("<< /Length {} >>\nstream\n{c}\nendstream", c.len()));
    }
    for base in ["Helvetica", "Helvetica-Bold", "Courier"] {
        objs.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} >>"));
    }
    write_pdf(d, &objs)
}

/// The text of [PIECES]'s page, upright and turned both ways by its matrix: its lines, each a line.
fn pieces_texts(d: &Path) -> Vec<(usize, Vec<String>)> {
    [PIECES.to_string(), format!("q 0 1 -1 0 792 0 cm\n{PIECES}Q\n"), format!("q 0 -1 1 0 0 792 cm\n{PIECES}Q\n")]
        .iter()
        .enumerate()
        .map(|(k, content)| {
            let dir = d.join(k.to_string());
            std::fs::create_dir_all(&dir).unwrap();
            let f = pages_pdf(&dir, std::slice::from_ref(content));
            (k, ok(&["text", s(&f)]).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        })
        .collect()
}

/// A footnote's two lines, drawn in pieces interleaved with each other and split inside words
/// (justified text drawn a run at a time), as the census report's sideways footnotes are.
const PIECES: &str = "BT /F1 7 Tf 72.000 691 Td (and Nat) Tj ET\nBT /F1 7 Tf 263.023 700 Td (householders,) Tj ET\nBT /F1 7 Tf 96.514 691 Td (ive Hawaiian and Other ) Tj ET\nBT /F1 7 Tf 217.894 700 Td (rcent of White ) Tj ET\nBT /F1 7 Tf 171.211 691 Td (Pacific Islander origi) Tj ET\nBT /F1 7 Tf 204.272 700 Td (1 pe) Tj ET\nBT /F1 7 Tf 233.840 691 Td (n were first collected.) Tj ET\nBT /F1 7 Tf 147.852 700 Td (as reported by 17.) Tj ET\nBT /F1 7 Tf 105.061 700 Td (panic origin w) Tj ET\nBT /F1 7 Tf 72.000 700 Td (ASEC, His) Tj ET\n";
