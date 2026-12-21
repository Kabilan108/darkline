//! Fonts whose text or glyphs were lost or wrong, rebuilt from pdf.js's test files: a ToUnicode
//! map with a stray `>` in its header was dropped, one leaving codes out lost them, and a
//! `/ToUnicode /Identity-H` said nothing (issue11651.pdf, issue2537r.pdf, javauninstall-7r.pdf,
//! #458); Type 3 glyph names that say nothing gave no text, and a Type 3 font whose glyph units
//! are its text space's had each word on a line of its own (french_diacritics.pdf,
//! issue14999_reduced.pdf, #458, #459); a substitute drew a soft hyphen as another glyph
//! (issue9084.pdf, #460); a non-embedded CID TrueType font's glyph-ID codes were drawn as the
//! substitute's glyphs of those IDs (issue4722.pdf, #461); a font whose `head` gives its `loca`
//! a format there isn't drew nothing (issue2537r.pdf, #462); vertical text was a line a
//! character (vertical.pdf, #467); and a tiny space set off its line broke the line (#564).

use super::cjk_and_jpx::{fields, obj, pdf, stream, truetype};
use reader_core::{Bitmap, CancelToken, Document, RenderRequest, TextPage};
use std::sync::Arc;

/// A one-page document (200 x 200) showing `content` with font F1, object 4; `objs` are
/// objects 4 on, the content stream after them.
fn page(content: &str, objs: Vec<Vec<u8>>) -> Vec<u8> {
    let at = 4 + objs.len();
    let mut all = vec![
        obj("<< /Type /Catalog /Pages 2 0 R >>"),
        obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        obj(&format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 4 0 R >> >> /Contents {at} 0 R >>")),
    ];
    all.extend(objs);
    all.push(stream("", content.as_bytes()));
    pdf(&all)
}

fn text_page(bytes: Vec<u8>) -> Arc<TextPage> {
    Document::from_bytes(bytes, None).unwrap().text_page(0).unwrap()
}

fn render(bytes: Vec<u8>) -> Bitmap {
    let doc = Document::from_bytes(bytes, None).unwrap();
    doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap()
}

fn inked(b: &Bitmap) -> bool {
    b.data.chunks(4).any(|p| p[..3].iter().any(|&c| c < 128))
}

/// A ToUnicode CMap of these `bfchar` entries (two-byte code, character), its header's
/// name `name`.
fn to_unicode(name: &str, entries: &[(u16, char)]) -> Vec<u8> {
    let chars: String = entries.iter().map(|(code, c)| format!("<{code:04X}> <{:04X}>\n", *c as u32)).collect();
    let body = format!(
        "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /{name} def /CMapType 2 def\n1 begincodespacerange <0000> <FFFF> endcodespacerange\n{} beginbfchar\n{chars}endbfchar\nendcmap CMapName currentdict /CMap defineresource pop end end",
        entries.len()
    );
    stream("", body.as_bytes())
}

/// A Type 0 font (object 4), Identity-H, its CIDFontType2 descendant named `name` (object 5)
/// with `descriptor` (object 6); `to_unicode` the font's `/ToUnicode` entry, if any.
fn cid_truetype(name: &str, to_unicode: Option<&str>, descriptor: &str) -> Vec<Vec<u8>> {
    let to_unicode = to_unicode.map(|t| format!("/ToUnicode {t}")).unwrap_or_default();
    vec![
        obj(&format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [5 0 R] {to_unicode} >>")),
        obj(&format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 6 0 R >>")),
        obj(&format!("<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [0 -200 1000 900] /ItalicAngle 0 /Ascent 900 /Descent -200 /CapHeight 700 /StemV 80 {descriptor} >>")),
    ]
}

/// The same, embedding `font` (object 7); a ToUnicode stream `to_unicode` is object 8.
fn embedded(font: Vec<u8>, to_unicode: Option<Vec<u8>>) -> Vec<Vec<u8>> {
    embedded_with(font, to_unicode.as_ref().map(|_| "8 0 R"), to_unicode)
}

fn embedded_with(font: Vec<u8>, entry: Option<&str>, to_unicode: Option<Vec<u8>>) -> Vec<Vec<u8>> {
    let mut objs = cid_truetype("ABCDEF+Embedded", entry, "/FontFile2 7 0 R");
    objs.push(stream(&format!("/Length1 {}", font.len()), &font));
    objs.extend(to_unicode);
    objs
}

#[test]
fn a_tounicode_map_with_a_stray_bracket_in_its_header_is_read() {
    // issue11651.pdf: `/CMapName /Adobe-Identity-UC>` threw away its ten mappings.
    let map = to_unicode("Adobe-Identity-UC>", &[(1, 'H'), (2, 'i')]);
    let tp = text_page(page("BT /F1 24 Tf 20 100 Td <00010002> Tj ET", embedded(truetype(3, None), Some(map))));
    assert_eq!(tp.text().trim(), "Hi");
}

#[test]
fn codes_a_tounicode_map_leaves_out_are_read_from_the_font() {
    // issue2537r.pdf: its map has a codespace only; the font's own `cmap` names every glyph.
    let map = to_unicode("Adobe-Identity-UCS", &[(1, 'H')]);
    let font = truetype(3, Some(&[('i' as u32, 2)]));
    let tp = text_page(page("BT /F1 24 Tf 20 100 Td <00010002> Tj ET", embedded(font, Some(map))));
    assert_eq!(tp.text().trim(), "Hi");
}

#[test]
fn an_identity_tounicode_reads_the_codes_as_characters() {
    // issue11915.pdf (non-embedded Arial), javauninstall-7r.pdf (embedded): `/ToUnicode /Identity-H`.
    let tp = text_page(page("BT /F1 24 Tf 20 100 Td <00480069> Tj ET", cid_truetype("Arial", Some("/Identity-H"), "")));
    assert_eq!(tp.text().trim(), "Hi");
    let tp = text_page(page("BT /F1 24 Tf 20 100 Td <524a9664> Tj ET", embedded_with(truetype(3, None), Some("/Identity-H"), None)));
    assert_eq!(tp.text().trim(), "削除");
}

/// A Type 3 font (object 4) of square glyphs, `width` wide in glyph units, named by
/// `/Differences` `diffs`, with `matrix` its FontMatrix; its glyph procedures objects 5 on.
fn type3(matrix: &str, width: u32, diffs: &[(u8, &str)]) -> Vec<Vec<u8>> {
    let (first, last) = (diffs.iter().map(|d| d.0).min().unwrap(), diffs.iter().map(|d| d.0).max().unwrap());
    let widths: Vec<String> = (first..=last).map(|_| width.to_string()).collect();
    let differences: String = diffs.iter().map(|(code, name)| format!("{code} /{name} ")).collect();
    let procs: String = diffs.iter().enumerate().map(|(i, (_, name))| format!("/{name} {} 0 R ", 5 + i)).collect();
    let glyph = format!("{width} 0 0 0 {width} {width} d1 0 0 {width} {width} re f");
    let mut objs = vec![obj(&format!(
        "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 {width} {width}] /FontMatrix {matrix} /CharProcs << {procs}>> /Encoding << /Type /Encoding /Differences [{differences}] >> /FirstChar {first} /LastChar {last} /Widths [{}] >>",
        widths.join(" ")
    ))];
    objs.extend(diffs.iter().map(|_| stream("", glyph.as_bytes())));
    objs
}

#[test]
fn type3_glyph_names_that_say_nothing_are_their_codes_characters() {
    // french_diacritics.pdf's dvips bitmap font (`/a224`), issue14999_reduced.pdf's `/BT`.
    let font = type3("[0.001 0 0 0.001 0 0]", 600, &[(65, "a65"), (66, "BT"), (224, "a224")]);
    let tp = text_page(page("BT /F1 24 Tf 20 100 Td (AB\\340) Tj ET", font));
    assert_eq!(tp.text().trim(), "ABà");
}

#[test]
fn a_type3_font_in_its_own_text_space_keeps_its_words_on_one_line() {
    // issue14999_reduced.pdf: FontMatrix [1 0 0 -1] set at 0.12 points, letters 50 units wide.
    let font = type3("[1 0 0 -1 0 0]", 50, &[(65, "A"), (66, "B"), (67, "C"), (68, "D")]);
    let tp = text_page(page("BT /F1 0.12 Tf 1 0 0 -1 10 100 Tm (AB) Tj 20 0 Td (CD) Tj ET", font));
    assert_eq!(tp.text().trim(), "AB CD");
    assert_eq!(tp.lines.len(), 1);
}

#[test]
fn a_substitute_draws_a_soft_hyphen_as_a_hyphen() {
    // issue9084.pdf: ArialMT's `<0010>` is U+00AD; it was drawn as the standard font's glyph 16.
    let shown = |c: char| render(page("BT /F1 60 Tf 40 80 Td <0010> Tj ET", [cid_truetype("ArialMT", Some("7 0 R"), ""), vec![to_unicode("Adobe-Identity-UCS", &[(0x10, c)])]].concat()));
    let soft = shown('\u{00AD}');
    assert!(inked(&soft));
    assert!(soft.data == shown('-').data, "a soft hyphen isn't drawn as a hyphen");
}

/// issue2840.pdf: Arial's Cyrillic, which the standard font in its place lacks. Without the
/// system's fonts it's drawn as nothing, not as the standard font's glyph of that ID; with them
/// (opt-in, `READER_TEST_SYSTEM_FONT_CYRILLIC`, as that needs Arial, Liberation Sans or Arimo),
/// with the system's.
#[test]
fn a_character_the_standard_font_lacks_is_drawn_with_the_systems_or_not_at_all() {
    let content = "BT /F1 60 Tf 40 80 Td <0010> Tj ET";
    let drawn = render(page(content, [cid_truetype("ArialMT", Some("7 0 R"), ""), vec![to_unicode("Adobe-Identity-UCS", &[(0x10, 'Д')])]].concat()));
    if !cfg!(feature = "system-fonts") {
        assert!(!inked(&drawn), "drawn as another glyph");
    } else if std::env::var_os("READER_TEST_SYSTEM_FONT_CYRILLIC").is_some() {
        // Not as the code's glyph without the map, whichever font that's drawn in.
        assert!(inked(&drawn) && drawn.data != render(page(content, cid_truetype("ArialMT", None, ""))).data, "drawn as nothing, or not as itself");
    }
}

#[test]
fn a_non_embedded_cid_truetype_fonts_codes_are_its_glyph_ids() {
    // issue4722.pdf: CenturyGothic,Bold, no ToUnicode, `<0027>` is D in the standard Macintosh order.
    let content = "BT /F1 40 Tf 20 80 Td <002700280036> Tj ET";
    let tp = text_page(page(content, cid_truetype("CenturyGothic,Bold", None, "")));
    assert_eq!(tp.text().trim(), "DES");
    let mapped = [cid_truetype("CenturyGothic,Bold", Some("7 0 R"), ""), vec![to_unicode("Adobe-Identity-UCS", &[(0x27, 'D'), (0x28, 'E'), (0x36, 'S')])]].concat();
    assert!(render(page(content, cid_truetype("CenturyGothic,Bold", None, ""))).data == render(page(content, mapped)).data, "glyph IDs drawn as other glyphs than their characters'");
}

/// A TrueType font of three glyphs, the third a square, its `loca` in long offsets while its
/// `head` says `loca_format`; its `cmap` maps L to the square.
fn square_font(loca_format: u32) -> Vec<u8> {
    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = Vec::new();
    let mut head = Vec::new();
    fields(&mut head, &[0x10000, 0x10000, 0, 0x5F0F_3CF5, 0, 1000, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, loca_format, 0], &[4, 4, 4, 4, 2, 2, 4, 4, 4, 4, 2, 2, 2, 2, 2, 2, 2, 2, 2]);
    tables.push((b"head", head));
    let mut hhea = Vec::new();
    fields(&mut hhea, &[0x10000, 880, 0xFF88, 0, 1000, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 3], &[4, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2]);
    tables.push((b"hhea", hhea));
    let mut maxp = Vec::new();
    fields(&mut maxp, &[0x10000, 3], &[4, 2]);
    maxp.resize(32, 0);
    tables.push((b"maxp", maxp));
    tables.push((b"hmtx", (0..3).flat_map(|_| [0x03, 0xE8, 0, 0]).collect()));
    // One contour, four on-curve points: (100, 0), (600, 0), (600, 700), (100, 700).
    let mut glyf = Vec::new();
    fields(&mut glyf, &[1, 100, 0, 600, 700, 3, 0, 0x0101_0101, 100, 500, 0, 0xFE0C, 0, 0, 700, 0], &[2, 2, 2, 2, 2, 2, 2, 4, 2, 2, 2, 2, 2, 2, 2, 2]);
    let mut loca = Vec::new();
    fields(&mut loca, &[0, 0, 0, glyf.len() as u32], &[4, 4, 4, 4]);
    tables.push((b"loca", loca));
    tables.push((b"glyf", glyf));
    let mut cmap = Vec::new();
    fields(&mut cmap, &[0, 1, 3, 10, 12, 12, 0, 28, 0, 1, 'L' as u32, 'L' as u32, 2], &[2, 2, 2, 2, 4, 2, 2, 4, 4, 4, 4, 4, 4]);
    tables.push((b"cmap", cmap));
    tables.sort_by_key(|t| *t.0);
    let mut out = Vec::new();
    fields(&mut out, &[0x10000, tables.len() as u32, 0, 0, 0], &[4, 2, 2, 2, 2]);
    let mut offset = 12 + 16 * tables.len();
    for (tag, data) in &tables {
        out.extend_from_slice(*tag);
        fields(&mut out, &[0, offset as u32, data.len() as u32], &[4, 4, 4]);
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

#[test]
fn a_font_whose_head_gives_its_loca_a_format_there_isnt_draws_its_glyphs() {
    // issue2537r.pdf's Helvetica-Bold subset says 256; its offsets are long. Its ToUnicode map has
    // a codespace only: the text is its own cmap's.
    let content = "BT /F1 100 Tf 40 60 Td <0002> Tj ET";
    let empty = || Some(to_unicode("Adobe-Identity-UCS", &[]));
    let drawn = render(page(content, embedded(square_font(256), empty())));
    assert!(inked(&drawn), "the glyph drew nothing");
    assert!(drawn.data == render(page(content, embedded(square_font(1), empty()))).data);
    assert_eq!(text_page(page(content, embedded(square_font(256), empty()))).text().trim(), "L");
}

/// vertical.pdf's setup (an embedded Adobe-Japan1 TrueType font, Identity-V, no ToUnicode):
/// CIDs 843, 845 and 847 (あいう) down a column at x = 100, and 843 again at x = 60.
fn columns() -> Vec<u8> {
    let font = truetype(848, None);
    page(
        "BT /F1 24 Tf 100 180 Td <034b034d034f> Tj ET BT /F1 24 Tf 60 180 Td <034b> Tj ET",
        vec![
            obj("<< /Type /Font /Subtype /Type0 /BaseFont /KXRNCQ+AokinMincho /Encoding /Identity-V /DescendantFonts [5 0 R] >>"),
            obj("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /KXRNCQ+AokinMincho /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 1 >> /DW 1000 /FontDescriptor 6 0 R >>"),
            obj("<< /Type /FontDescriptor /FontName /KXRNCQ+AokinMincho /Flags 4 /FontBBox [0 -120 1000 880] /ItalicAngle 0 /Ascent 880 /Descent -120 /CapHeight 880 /StemV 80 /FontFile2 7 0 R >>"),
            stream(&format!("/Length1 {}", font.len()), &font),
        ],
    )
}

#[test]
fn a_vertical_column_is_one_line() {
    let tp = text_page(columns());
    assert_eq!(tp.text(), "あいう\nあ");
    assert_eq!(tp.lines.len(), 2);
    // あ's cell: an em about its vertical origin at (100, 20), down to the next one.
    let b = tp.chars[0].quad.bbox();
    assert!([b.x0 - 88.0, b.y0 - 20.0, b.x1 - 112.0, b.y1 - 44.0].iter().all(|d| d.abs() < 0.1), "{b:?}");
}

/// #564: WPS sets the space after a colon or a closing bracket at 0.94 pt, at the line's top. The
/// line broke in two around it, and Markdown export moved the half after it out of its paragraph.
#[test]
fn a_tiny_space_set_off_the_line_keeps_the_line_whole() {
    let content = "BT /F1 10 Tf 1 0 0 1 20 100 Tm (Notes:) Tj ET BT /F1 0.94 Tf 1 0 0 1 49 108 Tm ( ) Tj ET BT /F1 10 Tf 1 0 0 1 55 100 Tm (first) Tj ET";
    let tp = text_page(page(content, vec![obj("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")]));
    assert_eq!(tp.lines.len(), 1, "{:?}", tp.text());
    assert_eq!(tp.text().trim(), "Notes: first");
}

#[test]
fn type3_fonts_with_distinct_tounicode_keep_their_text_and_equivalent_dicts_render_identically() {
    let glyph = stream("", b"700 0 0 0 500 700 d1 0 0 500 700 re f");
    let widths = obj("[700]");
    let cmap = |hex: &str| {
        let body = format!(
            "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
             /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
             /CMapName /Test-Unicode def /CMapType 2 def\n\
             1 begincodespacerange <00> <FF> endcodespacerange\n\
             1 beginbfchar <00> <{hex}> endbfchar\n\
             endcmap CMapName currentdict /CMap defineresource pop end end"
        );
        stream("", body.as_bytes())
    };
    let make_doc = |f2_dict: &str| {
        // Objects: 1=Catalog, 2=Pages, 3=Page, 4=glyph, 5=widths, 6=cmapA1, 7=cmapA2, 8=cmapB,
        // 9=F1, 10=F2, 11=F3, 12=Contents.
        let content = "BT /F1 18 Tf 20 100 Td <00> Tj /F2 18 Tf 20 0 Td <00> Tj /F3 18 Tf 20 0 Td <00> Tj ET";
        let objs = vec![
            obj("<< /Type /Catalog /Pages 2 0 R >>"),
            obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
            obj("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << /F1 9 0 R /F2 10 0 R /F3 11 0 R >> >> /Contents 12 0 R >>"),
            glyph.clone(),
            widths.clone(),
            cmap("0041"),
            cmap("0041"),
            cmap("0042"),
            obj("<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 0 /LastChar 0 /Widths 5 0 R /Encoding << /Type /Encoding /Differences [0 /C0] >> /CharProcs << /C0 4 0 R >> /Resources << >> /ToUnicode 6 0 R >>"),
            obj(f2_dict),
            obj("<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 0 /LastChar 0 /Widths 5 0 R /Encoding << /Type /Encoding /Differences [0 /C0] >> /CharProcs << /C0 4 0 R >> /Resources << >> /ToUnicode 8 0 R >>"),
            stream("", content.as_bytes()),
        ];
        pdf(&objs)
    };

    let shared = make_doc("<< /Type /Font /Subtype /Type3 /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 0 /LastChar 0 /Widths 5 0 R /Encoding << /Type /Encoding /Differences [0 /C0] >> /CharProcs << /C0 4 0 R >> /Resources << >> /ToUnicode 6 0 R >>");
    let tabs_and_dup_cmap = make_doc("<<\t/Type\t/Font\t/Subtype\t/Type3\t/FontMatrix\t[0.001\t0\t0\t0.001\t0\t0]\t/FirstChar\t0\t/LastChar\t0\t/Widths\t5\t0\tR\t/Encoding\t<<\t/Type\t/Encoding\t/Differences\t[0\t/C0]\t>>\t/CharProcs\t<<\t/C0\t4\t0\tR\t>>\t/Resources\t<<\t>>\t/ToUnicode\t7\t0\tR\t>>");

    let bmp_shared = render(shared.clone());
    let bmp_equiv = render(tabs_and_dup_cmap.clone());
    assert!(inked(&bmp_shared));
    assert_eq!(bmp_shared.data, bmp_equiv.data);

    let tp_shared = text_page(shared);
    let tp_equiv = text_page(tabs_and_dup_cmap);
    // F1 ('A'), F2 ('A', equivalent dict with tabs + duplicate CMap), F3 ('B', distinct CMap).
    assert_eq!(tp_shared.text().replace(' ', ""), "AAB");
    assert_eq!(tp_equiv.text().replace(' ', ""), "AAB");
}
