//! The critical paths end to end through the CLI, against a fixture built in code (and the corpus,
//! when `corpus/` is there).

use crate::common::*;
use std::path::Path;

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn text_of(file: &str) -> String {
    ok(&["text", file])
}

fn qpdf_check(file: &str) {
    qpdf_check_pw(file, None);
}

/// `qpdf --check`, with the password of an encrypted file.
fn qpdf_check_pw(file: &str, password: Option<&str>) {
    let qpdf = ["qpdf", "/opt/homebrew/bin/qpdf"].into_iter().map(String::from).chain(std::env::var("HOME").ok().map(|h| format!("{h}/.local/bin/qpdf"))).find(|q| std::process::Command::new(q).arg("--version").output().is_ok());
    if let Some(q) = qpdf {
        let mut args = vec!["--check".to_string(), file.to_string()];
        if let Some(pw) = password {
            args.insert(0, format!("--password={pw}"));
        }
        let o = std::process::Command::new(q).args(&args).output().unwrap();
        assert!(o.status.success(), "qpdf --check {file}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    }
}

#[test]
fn inspect_facts() {
    let d = tmp("facts");
    let f = fixture(&d);
    let f = s(&f);
    let info = json(&["info", f]);
    assert_eq!(info["schema"], "reader.info/1");
    assert_eq!(info["page_count"], 3);
    assert_eq!(info["title"], "Fixture");
    assert_eq!((&info["structure"]["page_layout"], &info["structure"]["direction"]), (&serde_json::json!("TwoPageRight"), &serde_json::json!("R2L")));
    assert_eq!(info["structure"]["form_fields"], 1);
    assert_eq!(info["structure"]["attachments"], 1);
    assert_eq!(info["structure"]["links"], 2);
    assert_eq!(info["pages"][2]["rotation"], 90);
    assert_eq!(info["pages"][2]["width"], 792.0);
    let links = json(&["links", f]);
    let by_kind = |k: &str| links["links"].as_array().unwrap().iter().find(|l| l["kind"] == k).unwrap().clone();
    assert_eq!(by_kind("uri")["uri"], "https://example.com/");
    assert_eq!(by_kind("uri")["text"], "Hello World");
    assert_eq!(by_kind("goto")["dest"]["page"], 2);
    assert_eq!(by_kind("goto")["text"], "Go to page two");
    let ann = json(&["annotations", f, "--type", "highlight"]);
    assert_eq!(ann["annotations"][0]["contents"], "check this");
    assert_eq!(ann["annotations"][0]["author"], "Reviewer");
    assert!(ann["annotations"][0]["text"].as_str().unwrap().starts_with("Second line"));
    let forms = json(&["forms", f]);
    assert_eq!(forms["fields"][0]["name"], "name");
    assert_eq!(forms["fields"][0]["value"], "Ada");
    assert_eq!(forms["fields"][0]["widgets"][0]["page"], 2);
    // Extract the attachment.
    let out = d.join("att");
    let a = json(&["attachments", f, "--extract", s(&out)]);
    assert_eq!(a["extracted"][0]["bytes"], 3);
    assert_eq!(std::fs::read(out.join("hello.txt")).unwrap(), b"hi\n");
    assert_eq!(ok(&["attachments", f, "--index", "1", "--stdout"]), "hi\n");
}

#[test]
fn text_formats_and_search() {
    let d = tmp("text");
    let f = fixture(&d);
    let f = s(&f);
    let t = text_of(f);
    assert!(t.contains("Hello World") && t.contains("Page two") && t.contains('\x0c'));
    let md = ok(&["text", f, "--format", "markdown"]);
    assert!(md.contains("<!-- page 1 -->") && md.contains("# Hello World"), "{md}");
    let hocr = ok(&["text", f, "--format", "hocr", "-p", "1"]);
    assert!(hocr.contains("class=\"ocrx_word\"") && hocr.contains(">Hello</span>"));
    let lay = ok(&["text", f, "--layout", "-p", "1"]);
    assert!(lay.contains("Hello World"));
    let chars = json_lines(&["chars", f, "-p", "1"]);
    assert_eq!(chars[0]["chars"][0]["c"], "H");
    let hits = json(&["search", f, r"\d{3}-\d{2}-\d{4}", "--regex"]);
    assert_eq!(hits["hit_count"], 1);
    assert_eq!(hits["hits"][0]["text"], "123-45-6789");
    // grep: file:page:line, exit 1 on no match.
    let g = ok(&["grep", "-i", "page t", f]);
    assert!(g.lines().any(|l| l.ends_with(":2:1:Page two")), "{g}");
    assert_eq!(run(&["grep", "nothing-like-this", f]).status.code(), Some(1));
    // Determinism: same input, same bytes.
    assert_eq!(ok(&["text", f, "--json", "--detail", "words"]), ok(&["text", f, "--json", "--detail", "words"]));
    // Stdin.
    let o = run_stdin(&["info", "-", "--json", "--no-analysis"], &std::fs::read(f).unwrap());
    assert!(o.status.success());
}

/// A custom symbol font without a complete Unicode map turned negative measurements positive.
#[test]
fn unmapped_minus_in_measurements() {
    // Synthetic Type 1C font. qA and qB are 600 by 48 bars at y=250 in a 760-unit cell,
    // with round and square ends. qC..qF are an underscore, a hyphen, two bars and a wedge.
    let cff = [
        1, 0, 4, 1, 0, 1, 1, 1, 6, 77, 97, 114, 107, 115,
        0, 1, 1, 1, 8, 189, 15, 193, 17, 139, 139, 18,
        0, 6, 1, 1, 3, 5, 7, 9, 11, 13, 113, 65, 113, 66, 113, 67, 113, 68, 113, 69, 113, 70, 0, 0,
        1, 1, 135, 5, 0, 7, 1, 1, 2, 31, 44, 56, 70, 91, 105, 14,
        249, 140, 247, 2, 247, 166, 21, 125, 123, 130, 124, 124, 155, 130, 153, 31, 248, 176, 6, 153, 155, 148, 154, 154, 123, 148, 125, 31, 14,
        249, 140, 219, 247, 118, 21, 248, 236, 187, 252, 236, 6, 14,
        249, 140, 219, 44, 21, 248, 236, 187, 252, 236, 6, 14,
        249, 140, 247, 122, 247, 118, 21, 247, 192, 187, 251, 192, 6, 14,
        249, 140, 219, 247, 118, 21, 248, 236, 155, 252, 236, 6, 155, 4, 248, 236, 155, 252, 236, 6, 14,
        249, 140, 219, 247, 118, 21, 248, 236, 6, 252, 236, 187, 5, 14,
    ];
    // Code 13 (hex) maps the very same outline as 11 to an en dash. Code 18 gives it a wider cell.
    // The marks below the controls are erased, white on white, black on black, or stroked over.
    let cmap = b"begincmap 1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfchar <13> <2013> endbfchar endcmap";
    let content = br"BT 40 150 Td /F 12 Tf (Change: ) Tj /S 12 Tf <11> Tj /F 12 Tf (2.5 to ) Tj /S 12 Tf <12> Tj /F 12 Tf (0.4) Tj
        0 -25 Td (Range: 3) Tj /S 12 Tf <13> Tj /F 12 Tf (6) Tj
        0 -25 Td (Controls: ) Tj /S 12 Tf <1415161718> Tj 3 Tr <11> Tj 0 Tr
        /Span << /ActualText (x) >> BDC /Span BMC <11> Tj EMC EMC
        0 -25 Td <11> Tj 1 g <12> Tj 0 g /F 12 Tf (7) Tj ET
        1 g 40 74 10 6 re f 0 g 40 50 10 8 re f
        BT 40 50 Td /S 12 Tf <11> Tj /F 12 Tf (8) Tj
        0 -25 Td /S 12 Tf 2 Tr 1 G 2 w <12> Tj 0 Tr /F 12 Tf (9) Tj ET";
    let pdf = pdf_bytes(&[
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] /Resources << /Font << /F 4 0 R /S 5 0 R >> >> /Contents 9 0 R >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Marks /FirstChar 17 /LastChar 24 /Widths [760 760 760 760 760 760 760 800] /Encoding << /Differences [17 /qA /qB /qA /qC /qD /qE /qF /qA] >> /FontDescriptor 6 0 R /ToUnicode 8 0 R >>".to_vec(),
        b"<< /Type /FontDescriptor /FontName /Marks /Flags 4 /FontBBox [0 -100 760 300] /ItalicAngle 0 /Ascent 300 /Descent -100 /CapHeight 300 /StemV 48 /FontFile3 7 0 R >>".to_vec(),
        stream_obj("/Subtype /Type1C", &cff),
        stream_obj("", cmap),
        stream_obj("", content),
    ]);
    let file = tmp("minus").join("signs.pdf");
    std::fs::write(&file, pdf).unwrap();
    for out in [text_of(s(&file)), ok(&["export", "--to", "md", s(&file)])] {
        assert!(out.contains("−2.5 to −0.4") && out.contains("3–6") && out.contains('7'), "{out}");
        assert_eq!(out.matches('−').count(), 2, "{out}");
    }
}

/// A case-sensitive query with a capital finds nothing on a page without one (it found every
/// lower-case match there: the case check read only the page's capitals).
#[test]
fn case_sensitive_search_on_a_page_without_capitals() {
    use lopdf::{Document, Object, Stream, dictionary};
    let d = tmp("case");
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
    let contents = doc.add_object(Stream::new(dictionary! {}, b"BT /F1 12 Tf 72 700 Td (the cat sat) Tj ET".to_vec()));
    let page = doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages, "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()], "Contents" => contents, "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } } });
    doc.objects.insert(pages, Object::Dictionary(dictionary! { "Type" => "Pages", "Count" => 1, "Kids" => vec![page.into()] }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", catalog);
    let f = d.join("lower.pdf");
    doc.save(&f).unwrap();
    let hits = |q: &str| json(&["search", s(&f), q, "--case-sensitive"])["hit_count"].clone();
    assert_eq!(hits("Cat"), 0);
    assert_eq!(hits("cat"), 1);
}

#[test]
fn render_formats() {
    let d = tmp("render");
    let f = fixture(&d);
    let f = s(&f);
    let r = json(&["render", f, "-p", "1", "--scale", "1", "-o", s(&d.join("p{page}.png"))]);
    assert_eq!(r["outputs"][0]["width"], 612);
    assert_eq!(r["outputs"][0]["height"], 792);
    let png = std::fs::read(d.join("p1.png")).unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    ok(&["render", f, "-p", "3", "--thumbnail", "100", "-o", s(&d.join("t.jpg"))]);
    assert!(std::fs::read(d.join("t.jpg")).unwrap().starts_with(&[0xFF, 0xD8]));
    let sheet = json(&["render", f, "--sheet", s(&d.join("sheet.png")), "--columns", "3", "--thumbnail", "64"]);
    assert_eq!(sheet["sheet"]["tiles"].as_array().unwrap().len(), 3);
    let o = run(&["render", f, "-p", "1", "--background", "transparent", "--scale", "0.5", "-o", "-"]);
    assert!(o.stdout.starts_with(b"\x89PNG"));
}

#[test]
fn security_and_metadata() {
    let d = tmp("sec");
    let f = fixture(&d);
    let f = s(&f);
    let enc = d.join("enc.pdf");
    ok(&["encrypt", f, "--user-password-file", &password_file(&d, "pw"), "--owner-password-file", &password_file(&d, "own"), "--allow", "print", "-o", s(&enc)]);
    let o = run(&["info", s(&enc), "--json"]);
    assert_eq!(o.status.code(), Some(5));
    let err: serde_json::Value = serde_json::from_slice(&o.stderr).unwrap();
    assert_eq!(err["error"]["code"], "encrypted");
    assert!(err["error"]["hint"].is_string());
    let info = json(&["info", s(&enc), "--password-file", &password_file(&d, "pw")]);
    assert_eq!(info["structure"]["security"]["method"], "AES-256");
    assert_eq!(info["structure"]["security"]["permissions"]["copy"], false);
    assert_eq!(info["structure"]["security"]["permissions"]["print"], true);
    assert!(ok(&["text", s(&enc), "--password-file", &password_file(&d, "pw")]).contains("Hello World"));
    let dec = d.join("dec.pdf");
    ok(&["decrypt", s(&enc), "--password-file", &password_file(&d, "pw"), "-o", s(&dec)]);
    assert!(text_of(s(&dec)).contains("Hello World"));
    qpdf_check(s(&dec));
    let meta = d.join("meta.pdf");
    ok(&["metadata", "set", f, "--title", "Neu Ü", "--set", "Company=ACME", "--unset", "author", "-o", s(&meta)]);
    let m = json(&["metadata", "get", s(&meta)]);
    assert_eq!(m["title"], "Neu Ü");
    assert_eq!(m["custom"]["Company"], "ACME");
    assert!(m["author"].is_null());
}

/// An encrypted document stays encrypted when redacted (the security review's H-4): the output
/// needs the same password, and its text is gone.
#[test]
fn redact_keeps_encryption() {
    let d = tmp("redact-enc");
    let f = fixture(&d);
    let enc = d.join("enc.pdf");
    ok(&["encrypt", s(&f), "--user-password-file", &password_file(&d, "pw"), "--owner-password-file", &password_file(&d, "own"), "-o", s(&enc)]);
    let out = d.join("red.pdf");
    ok(&["redact", s(&enc), "--password-file", &password_file(&d, "pw"), "--text", "Hello World", "-o", s(&out)]);
    let open = run(&["text", s(&out)]);
    assert!(!open.status.success(), "the redacted output opens without the password: {}", String::from_utf8_lossy(&open.stdout));
    let t = ok(&["text", s(&out), "--password-file", &password_file(&d, "pw")]);
    assert!(!t.contains("Hello World") && t.contains("Second line"), "{t}");
    qpdf_check_pw(s(&out), Some("pw"));
}

/// A page holding "SECRET" in every place a PDF keeps text or a picture of it: the page's text,
/// its thumbnail, an image's soft mask, a drawing, a form field and the XFA, marked content (its
/// properties inline and named) and the structure tree, a soft mask's group, a tiling pattern's
/// cell, a bookmark, the document's properties and XMP.
fn leak_fixture(path: &Path) {
    fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
        let mut v = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
        v.extend_from_slice(data);
        v.extend_from_slice(b"\nendstream");
        v
    }
    let content = b"/P << /MCID 0 /ActualText (SECRET) >> BDC BT /F1 20 Tf 20 150 Td (SECRET) Tj ET EMC BT /F1 20 Tf 20 50 Td (public) Tj ET 0 g 120 140 30 30 re f q 40 0 0 40 150 20 cm /Im1 Do Q q /GS1 gs 0 g 0 140 110 40 re f Q q /Pattern cs /P1 scn 0 140 110 40 re f Q /Span /MC1 BDC EMC";
    let alpha: Vec<u8> = (0..64).map(|i| if i % 8 == i / 8 { 255 } else { 0 }).collect();
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] /XFA 7 0 R >> /StructTreeRoot 8 0 R /MarkInfo << /Marked true >> /Outlines 10 0 R /Metadata 12 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> /XObject << /Im1 14 0 R >> /ExtGState << /GS1 17 0 R >> /Pattern << /P1 19 0 R >> /Properties << /MC1 << /ActualText (SECRET) >> >> >> /Annots [6 0 R] /Thumb 13 0 R /StructParents 0 >>".to_vec(),
        stream("", content),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        b"<< /FT /Tx /T (name) /V (SECRET NAME) /Type /Annot /Subtype /Widget /Rect [18 140 105 172] /P 3 0 R >>".to_vec(),
        stream("", b"<xdp:xdp><xfa:datasets><data><name>SECRET NAME</name></data></xfa:datasets></xdp:xdp>"),
        b"<< /Type /StructTreeRoot /K [9 0 R] >>".to_vec(),
        b"<< /Type /StructElem /S /P /P 8 0 R /Pg 3 0 R /K 0 /ActualText (SECRET) /Alt (a SECRET picture) >>".to_vec(),
        b"<< /Type /Outlines /First 11 0 R /Last 11 0 R /Count 1 >>".to_vec(),
        b"<< /Title (The SECRET chapter) /Parent 10 0 R /Dest [3 0 R /Fit] >>".to_vec(),
        stream("/Type /Metadata /Subtype /XML", b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><dc:title>SECRET report</dc:title></x:xmpmeta>"),
        stream("/Width 2 /Height 2 /ColorSpace /DeviceGray /BitsPerComponent 8", &[0, 255, 255, 0]),
        stream("/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask 15 0 R", &[255u8; 192]),
        stream("/Type /XObject /Subtype /Image /Width 8 /Height 8 /ColorSpace /DeviceGray /BitsPerComponent 8", &alpha),
        b"<< /Title (SECRET report) /Author (Someone) >>".to_vec(),
        b"<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G 18 0 R >> >>".to_vec(),
        stream("/Type /XObject /Subtype /Form /BBox [0 0 200 200] /Group << /S /Transparency /CS /DeviceGray >> /Resources << /Font << /F1 5 0 R >> >>", b"1 g BT /F1 20 Tf 20 150 Td (SECRET) Tj ET"),
        stream("/PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 200 200] /XStep 200 /YStep 200 /Resources << /Font << /F1 5 0 R >> >>", b"0 g BT /F1 20 Tf 20 150 Td (SECRET) Tj ET"),
    ];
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
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info 16 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    std::fs::write(path, out).unwrap();
}

/// The file with every stream decompressed (qpdf --qdf), when qpdf is there.
fn qpdf_plain(file: &Path, password: Option<&str>) -> Option<Vec<u8>> {
    let q = ["qpdf", "/opt/homebrew/bin/qpdf"].into_iter().map(String::from).chain(std::env::var("HOME").ok().map(|h| format!("{h}/.local/bin/qpdf"))).find(|q| std::process::Command::new(q).arg("--version").output().is_ok())?;
    let out = file.with_extension("qdf.pdf");
    let mut args = vec!["--qdf".to_string(), "--object-streams=disable".into(), "--decrypt".into()];
    if let Some(pw) = password {
        args.push(format!("--password={pw}"));
    }
    args.extend([s(file).to_string(), s(&out).to_string()]);
    let o = std::process::Command::new(q).args(&args).output().unwrap();
    assert!(o.status.code().is_some_and(|c| c == 0 || c == 3), "qpdf --qdf: {}", String::from_utf8_lossy(&o.stderr));
    std::fs::read(out).ok()
}

/// Redacting "SECRET" (bookmarks and metadata included) leaves it nowhere: not in the text, not in
/// the file's bytes, not in any stream decompressed; no thumbnail, alternate text or XFA left;
/// qpdf finds the file sound; an encrypted file stays encrypted.
#[test]
fn redact_leaves_nothing_behind() {
    let d = tmp("redact-leaks");
    let f = d.join("leaks.pdf");
    leak_fixture(&f);
    assert!(text_of(s(&f)).contains("SECRET"));
    let enc = d.join("enc.pdf");
    ok(&["encrypt", s(&f), "--user-password-file", &password_file(&d, "pw"), "-o", s(&enc)]);
    for (input, pw) in [(&f, None), (&enc, Some("pw"))] {
        let pf = pw.map(|p| password_file(&d, p));
        let out = d.join(format!("red-{}.pdf", pw.is_some()));
        let mut args = vec!["redact", s(input), "--text", "SECRET", "--remove-hidden", "-o", s(&out)];
        if let Some(p) = &pf {
            args.extend(["--password-file", p.as_str()]);
        }
        let rep = json(&args);
        assert_eq!(rep["details"]["verification"]["verified"], true, "{rep}");
        let mut t = vec!["text", s(&out)];
        if let Some(p) = &pf {
            t.extend(["--password-file", p.as_str()]);
            assert!(!run(&["text", s(&out)]).status.success(), "the encrypted input came out decrypted");
        }
        let text = ok(&t);
        assert!(!text.contains("SECRET") && text.contains("public"), "{text}");
        let holds = |b: &[u8], n: &[u8]| b.windows(n.len()).any(|w| w == n);
        if pw.is_none() {
            assert!(!holds(&std::fs::read(&out).unwrap(), b"SECRET"), "the file's bytes hold SECRET");
        }
        if let Some(plain) = qpdf_plain(&out, pw) {
            for (what, needle) in [("SECRET", b"SECRET".as_slice()), ("a thumbnail", b"/Thumb"), ("alternate text", b"/ActualText"), ("alternate text", b"/Alt "), ("the XFA", b"/XFA")] {
                assert!(!holds(&plain, needle), "the decompressed file holds {what}");
            }
        }
        let mut fa = vec!["forms", s(&out)];
        if let Some(p) = &pf {
            fa.extend(["--password-file", p.as_str()]);
        }
        let forms = json(&fa);
        assert!(forms["fields"].as_array().is_none_or(|f| f.iter().all(|x| x["value"].is_null() || x["value"] == "")), "{forms}");
        qpdf_check_pw(s(&out), pw);
    }
}

#[test]
fn agent_surface() {
    let d = tmp("agent");
    let f = fixture(&d);
    let f = s(&f);
    let cmds = json(&["commands"]);
    let names: Vec<&str> = cmds["commands"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    for n in ["info", "text", "split", "merge", "redact", "batch", "mcp", "schema"] {
        assert!(names.contains(&n), "{n} missing");
    }
    // Every advertised output schema exists.
    for c in cmds["commands"].as_array().unwrap() {
        for o in c["outputs"].as_array().unwrap() {
            let sc = json(&["schema", o.as_str().unwrap()]);
            assert!(sc["type"].is_string() || sc["$schema"].is_string(), "{o}");
        }
    }
    let all = json(&["schema", "--all"]);
    assert!(all["reader.info/1"].is_object() && all["reader.error/1"].is_object());
    let plugin_schema = &all["reader.plugin/1"];
    assert!(plugin_schema.is_object());
    assert!(plugin_schema["properties"]["output"].is_object());
    assert!(plugin_schema["properties"]["api_version"].is_object());
    assert!(plugin_schema["properties"]["contributes"]["properties"]["selection_actions"].is_object());
    assert!(plugin_schema["properties"]["contributes"]["properties"]["signature_styles"].is_object());
    // Plugin: TOML manifest details in snake_case, text output, and the new capability code.
    let event = serde_json::json!({
        "action": "export-summary",
        "document": {"pages": 3, "page": 1, "width": 612.0, "height": 792.0, "title": "Fixture", "selection": ""}
    })
    .to_string();
    let plugin = json(&[
        "plugin",
        "inspector",
        "--event",
        &event,
        "--grant",
        "document.read",
        "--grant",
        "ui.surface",
        "--grant",
        "output.text",
    ]);
    assert_eq!(plugin["schema"], "reader.plugin/1");
    assert_eq!(plugin["api_version"], 1);
    assert_eq!(plugin["entry"], "main.js");
    assert!(plugin["capabilities"].as_array().unwrap().iter().any(|c| c == "output.text"));
    assert!(plugin["contributes"]["export_actions"].as_array().unwrap().iter().any(|a| a == "export-summary"));
    assert!(plugin["output"].as_str().unwrap().contains("3 pages"));
    // Batch: in order, ids kept, a bad job doesn't stop the rest.
    // Written with serde_json, which escapes the path (a Windows path's backslashes aren't JSON).
    let jobs = [
        serde_json::json!({"id": "a", "args": ["info", f, "--no-analysis"]}),
        serde_json::json!(["text", f, "-p", "9"]),
        serde_json::json!({"id": 7, "command": "search", "args": [f, "page"]}),
    ]
    .iter()
    .map(|j| j.to_string() + "\n")
    .collect::<String>();
    let o = run_stdin(&["batch"], jobs.as_bytes());
    let lines: Vec<serde_json::Value> = String::from_utf8(o.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["id"], "a");
    assert_eq!(lines[0]["records"][0]["page_count"], 3);
    assert_eq!(lines[1]["exit"], 2);
    assert_eq!(lines[1]["error"]["error"]["code"], "page_out_of_range");
    assert_eq!(lines[2]["id"], 7);
    // "page" on pages 1 and 2, and both lines of the rotated page 3.
    assert_eq!(lines[2]["records"][0]["hit_count"], 4);
    // MCP: initialize, list tools, call one (with json, which agents pass and the command was
    // refused for, as given twice).
    // Then commands, a flag sent as "true", a dpi that isn't a number, an argument links hasn't, and
    // document's info.
    let msgs = format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n",
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"fonts","arguments":{"file":[f],"json":true}}}),
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"commands","arguments":{}}}"#,
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"links","arguments":{"file":f,"no_text":"true"}}}),
        serde_json::json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"render","arguments":{"file":f,"dpi":"high"}}}),
        serde_json::json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"links","arguments":{"file":f,"path":f}}}),
        serde_json::json!({"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"document","arguments":{"file":f,"op":"info"}}})
    );
    // Calls read and write only inside the server's root (security.rs has the rest).
    let o = run_stdin(&["mcp", "--root", s(&d)], msgs.as_bytes());
    let replies: Vec<serde_json::Value> = String::from_utf8(o.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    let by_id = |id: i64| replies.iter().find(|r| r["id"] == id).unwrap().clone();
    assert_eq!(by_id(1)["result"]["protocolVersion"], "2025-06-18");
    let tools = by_id(2)["result"]["tools"].as_array().unwrap().clone();
    assert!(tools.iter().any(|t| t["name"] == "split" && t["inputSchema"]["properties"]["every"].is_object()));
    // Each name once: annotations and forms were listed both as commands and as document tools,
    // and a call by the name only ever reached the document tool.
    let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert!(names.windows(2).all(|w| w[0] != w[1]), "a tool listed twice: {names:?}");
    // One name for the input file in every tool, and numbers typed as numbers: agents passed files
    // where file was asked, and a dpi of 110 was refused as not a string.
    assert!(tools.iter().all(|t| t["inputSchema"]["properties"].get("files").is_none()), "a tool names its input files");
    let render = tools.iter().find(|t| t["name"] == "render").unwrap();
    assert_eq!(render["inputSchema"]["properties"]["dpi"]["type"], "number");
    // One name a job: the commands content and document do as ops aren't tools of their own, nor
    // optimize (compress until it linearizes).
    for gone in ["runs", "edit-text", "images", "info", "outline", "attachments", "ocr", "optimize", "from-images"] {
        assert!(!names.contains(&gone), "{gone} listed");
    }
    assert_eq!(by_id(3)["result"]["isError"], false);
    assert_eq!(by_id(8)["result"]["structuredContent"]["pages"], 3);
    // commands lists the tools as served: the CLI's list named export's flags, and an agent called
    // the export tool with them.
    let index = by_id(4)["result"]["structuredContent"]["tools"].as_array().unwrap().clone();
    let export = index.iter().find(|t| t["name"] == "export").unwrap();
    assert!(export["args"]["op"].is_array() && export["args"]["file"].is_string(), "{export}");
    assert!(export["about"].as_str().unwrap().contains("Word"), "{export}");
    assert!(index.iter().all(|t| t["args"].get("files").is_none()));
    // "true" is a flag set, not one left out; a dpi of "high" is refused, saying what to send.
    assert_eq!(by_id(5)["result"]["isError"], false);
    let bad = by_id(6)["result"].clone();
    assert_eq!(bad["isError"], true);
    assert!(bad["content"][0]["text"].as_str().unwrap().contains("send dpi: 1.5"), "{bad}");
    let unknown = by_id(7)["result"].to_string();
    assert!(unknown.contains("has no argument `path`; it takes file"), "{unknown}");
}

/// `find`'s patterns find what they say and not what only looks like it (real forms of each,
/// and near misses: a bad check digit, a date that isn't one, digits inside a longer number), and
/// the ids it gives redact exactly those matches, nothing found after, and stop working once the
/// file changes.
#[test]
fn find_patterns_and_redact_by_id() {
    use lopdf::{Document, Object, Stream, dictionary};
    let d = tmp("find");
    let lines = [
        "Mail jane.doe@example.com or sales@mail.example.co.uk. Not user@localhost, a@b.c, john..doe@example.com",
        "Call +44 20 7946 0958, (555) 123-4567, 020 7946 0958 or +4915123456789. Not 1 000 000, 192.168.1.1, 123-45-6789",
        "IBAN DE89 3704 0044 0532 0130 00, NL91ABNA0417164300. Not DE89 3704 0044 0532 0130 01",
        "Card 4111 1111 1111 1111, 378282246310005. Not 4111 1111 1111 1112, 0000 0000 0000 0000",
        "On 2024-01-15, 15.01.2024, 1/15/24, 15 January 2024, Jan. 15, 2024. Not 31/02/2024, 13.13.2024, 1.2.3",
        "See https://example.com/a?b=1, www.example.org. Not report.pdf, https://nohost",
    ];
    let mut content = String::new();
    for (i, l) in lines.iter().enumerate() {
        content.push_str(&format!("BT /F1 8 Tf 30 {} Td ({}) Tj ET\n", 760 - 14 * i, l.replace('(', "\\(").replace(')', "\\)")));
    }
    let mut doc = Document::with_version("1.7");
    let pages = doc.new_object_id();
    let font = doc.add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding" });
    let contents = doc.add_object(Stream::new(dictionary! {}, content.into_bytes()));
    let page = doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages, "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()], "Contents" => contents, "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } } });
    doc.objects.insert(pages, Object::Dictionary(dictionary! { "Type" => "Pages", "Count" => 1, "Kids" => vec![page.into()] }));
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", catalog);
    let f = d.join("patterns.pdf");
    doc.save(&f).unwrap();
    let found = |file: &Path, pattern: &str| -> Vec<String> {
        let v = json(&["find", s(file), "--pattern", pattern, "--detail", "text"]);
        v["matches"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap().to_string()).collect()
    };
    for (pattern, want) in [
        ("email", &["jane.doe@example.com", "sales@mail.example.co.uk"][..]),
        ("phone", &["+44 20 7946 0958", "(555) 123-4567", "020 7946 0958", "+4915123456789"]),
        ("iban", &["DE89 3704 0044 0532 0130 00", "NL91ABNA0417164300"]),
        ("card", &["4111 1111 1111 1111", "378282246310005"]),
        ("date", &["2024-01-15", "15.01.2024", "1/15/24", "15 January 2024", "Jan. 15, 2024"]),
        ("url", &["https://example.com/a?b=1", "www.example.org"]),
    ] {
        assert_eq!(found(&f, pattern), want, "{pattern}");
    }
    let ids: Vec<String> = json(&["find", s(&f), "--pattern", "email"])["matches"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap().to_string()).collect();
    let out = d.join("redacted.pdf");
    let mut args = vec!["redact", s(&f), "-o", s(&out)];
    for id in &ids {
        args.extend(["--id", id.as_str()]);
    }
    assert_eq!(json(&args)["details"]["verification"]["verified"], true);
    assert_eq!(json(&["find", s(&out), "--pattern", "email", "--detail", "count"])["count"], 0);
    assert_eq!(found(&out, "phone").len(), 4, "only the emails were redacted");
    let again = run(&["redact", s(&out), "--id", ids[0].as_str(), "-o", s(&d.join("again.pdf"))]);
    assert!(!again.status.success() && String::from_utf8_lossy(&again.stderr).contains("before the document changed"), "an id outlived its file");
}

/// Calls an agent makes at once on one file each land: the MCP server runs them on its workers,
/// and edits in place each read the file, changed it and wrote it back over the others' (eight
/// pages added, five kept), or failed their check on the pages another had just written.
#[test]
fn mcp_in_place_calls_at_once_each_land() {
    let d = tmp("mcp-at-once");
    let f = fixture(&d);
    let mut msgs = vec![
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#.to_string(),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_string(),
    ];
    for id in 2..10 {
        msgs.push(serde_json::json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"pages","arguments":{"op":"insert_blank","file":s(&f),"before":1,"count":1,"in_place":true}}}).to_string());
    }
    let o = run_stdin(&["mcp", "--root", s(&d)], format!("{}\n", msgs.join("\n")).as_bytes());
    let replies: Vec<serde_json::Value> = String::from_utf8(o.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    for id in 2..10 {
        let r = replies.iter().find(|r| r["id"] == id).unwrap_or_else(|| panic!("no reply to {id}"));
        assert_eq!(r["result"]["isError"], false, "{r}");
    }
    assert_eq!(json(&["info", s(&f)])["page_count"], 11);
}

/// `render FILE.pdf out.png` takes the trailing image path as -o, a lone image path says how to
/// call it, and the top-level help names edit-image's --replace and points forms and form at
/// each other.
#[test]
fn render_trailing_output_and_help_discovery() {
    let d = tmp("render-trailing");
    let f = fixture(&d);
    let f = s(&f);
    let out = d.join("out.png");
    ok(&["render", "-p", "1", f, s(&out)]);
    assert!(std::fs::read(&out).unwrap().starts_with(b"\x89PNG"));
    // -o still works, and a sheet with no -o still renders to it.
    let explicit = d.join("explicit.png");
    ok(&["render", "-p", "1", f, "-o", s(&explicit)]);
    assert!(explicit.exists());
    let o = run(&["render", "-p", "1", "missing.png"]);
    assert!(!o.status.success(), "a lone image path was read as a PDF");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("give the input first"), "{err}");
    let help = ok(&["--help"]).split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(help.contains("--replace"), "edit-image's --replace isn't in the help: {help}");
    assert!(help.contains("use `form` to add") && help.contains("use `forms` to inspect"), "{help}");
}

#[test]
fn incomplete_render_fails_before_writing() {
    let d = tmp("incomplete-render");
    let input = d.join("page.pdf");
    let out = d.join("page.png");
    let pdf = pdf_bytes(&[
        b"<</Type /Catalog /Pages 2 0 R>>".to_vec(),
        b"<</Type /Pages /Kids [3 0 R] /Count 1>>".to_vec(),
        b"<</Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources <</XObject <</X 5 0 R>>>>>>".to_vec(),
        stream_obj("", &b"q 50 0 0 50 0 0 cm /X Do Q\n".repeat(125)),
        stream_obj("/Type /XObject /Subtype /Image /Width 30000 /Height 30000 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode", b"a"),
    ]);
    std::fs::write(&input, pdf).unwrap();
    let o = run(&["render", s(&input), "-o", s(&out)]);
    assert_eq!(o.status.code(), Some(6));
    assert!(String::from_utf8_lossy(&o.stderr).contains("render_failed"));
    assert!(!out.exists());
    let o = run(&["render", s(&input), "--json", "-o", "-"]);
    assert_eq!(o.status.code(), Some(6));
    assert!(o.stdout.is_empty());
}
