//! Form filling: every field kind written, read back by the editor and by the inspector the CLI's
//! `forms` uses, saved as an incremental update, undone; appearances generated and drawn.

use reader_core::{CancelToken, Document, RenderRequest};
use reader_ops::Bytes;
use reader_ops::edit::form_author::{ButtonImage, FieldKindSpec, FieldPatch, FieldSpec, WidgetLook};
use reader_ops::edit::forms::{self, ColorSpec, F_HIDDEN, F_NO_VIEW, F_PRINT, FieldChange, Value};
use reader_ops::edit::{self, EditDoc, Op, SaveOptions};
use reader_ops::inspect::Inspector;
use reader_ops::pdf::{Obj, Ref};
use std::sync::Arc;

/// One 300 x 400 page with a text field, a multi-line one, a check box (with its own appearances),
/// a radio group of two (without any), a combo box and a list box.
fn doc() -> Vec<u8> {
    form_with("")
}

fn form_with(perms: &str) -> Vec<u8> {
    let objs = [
        &format!("<< /Type /Catalog /Pages 2 0 R {perms}/AcroForm << /Fields [5 0 R 6 0 R 7 0 R 8 0 R 11 0 R 12 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 13 0 R >> >> >> >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>",
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R 7 0 R 9 0 R 10 0 R 11 0 R 12 0 R] >>",
        "<< /Length 0 >>\nstream\n\nendstream",
        "<< /FT /Tx /T (name) /TU (Your name) /Type /Annot /Subtype /Widget /Rect [20 350 200 370] /P 3 0 R >>",
        "<< /FT /Tx /T (notes) /Ff 4096 /Type /Annot /Subtype /Widget /Rect [20 250 200 340] /P 3 0 R /DA (/Helv 10 Tf 0 0 1 rg) >>",
        "<< /FT /Btn /T (agree) /V /Off /Type /Annot /Subtype /Widget /Rect [20 220 34 234] /P 3 0 R /AS /Off /AP << /N << /Yes 14 0 R /Off 15 0 R >> >> >>",
        "<< /FT /Btn /T (size) /Ff 49152 /Kids [9 0 R 10 0 R] >>",
        "<< /Parent 8 0 R /Type /Annot /Subtype /Widget /Rect [20 190 34 204] /P 3 0 R /MK << >> /AP << /N << /S 14 0 R /Off 15 0 R >> >> /AS /Off >>",
        "<< /Parent 8 0 R /Type /Annot /Subtype /Widget /Rect [60 190 74 204] /P 3 0 R >>",
        "<< /FT /Ch /T (colour) /Ff 131072 /Opt [[(r) (Red)] [(g) (Green)]] /Type /Annot /Subtype /Widget /Rect [20 150 200 170] /P 3 0 R >>",
        "<< /FT /Ch /T (days) /Ff 2097152 /Opt [(Mon) (Tue) (Wed)] /Type /Annot /Subtype /Widget /Rect [20 60 200 140] /P 3 0 R /Q 1 >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 14 14] /Length 13 >>\nstream\n0 g 2 2 10 10 re f\nendstream",
        "<< /Type /XObject /Subtype /Form /BBox [0 0 14 14] /Length 0 >>\nstream\n\nendstream",
    ];
    pdf(&objs)
}

/// The objects as a PDF, numbered from 1, with a cross-reference table.
fn pdf(objs: &[&str]) -> Vec<u8> {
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

/// The form of `doc` in a certified document: /Perms /DocMDP points at the certification's signature
/// (filling allowed, P 2), and a usage-rights signature (/UR3), which filling does break.
fn certified() -> Vec<u8> {
    form_with("/Perms << /DocMDP << /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 10 20 10] /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 2 /V /1.2 >> >>] >> /UR3 << /Type /Sig /Contents <00> >> >> ")
}

fn open(b: &[u8]) -> EditDoc {
    edit::open(Arc::new(Bytes::Owned(b.to_vec())), None, None).unwrap()
}

fn values(d: &EditDoc) -> Vec<(String, Value)> {
    forms::fields(d).into_iter().map(|f| (f.name, f.value)).collect()
}

fn filled() -> Vec<(&'static str, Value)> {
    vec![
        ("name", Value::Text("Ada Lövelace".into())),
        ("notes", Value::Text("A first line that is long enough to wrap in the box.\nAnd a second.".into())),
        ("agree", Value::On(Some("Yes".into()))),
        ("size", Value::On(Some("S".into()))),
        ("colour", Value::Choice(vec!["g".into()])),
        ("days", Value::Choice(vec!["Mon".into(), "Wed".into()])),
    ]
}

fn fill(d: &mut EditDoc) {
    let fs = forms::fields(d);
    let values = filled().into_iter().map(|(n, v)| (fs.iter().find(|f| f.name == n).unwrap().field, v)).collect();
    d.apply(Op::SetFields { values }).unwrap();
}

/// Filling a certified document's form keeps its certification (/Perms /DocMDP, the security
/// review's M-5); only the usage-rights signature, which filling breaks, goes.
fn filling_keeps_the_certification() {
    let mut d = open(&certified());
    assert_eq!(forms::certification(&d), Some(2), "certified, filling allowed");
    assert_eq!(forms::certification(&open(&doc())), None);
    fill(&mut d);
    assert!(!d.requires_signed_copy());
    let mut out = Vec::new();
    let report = d.save_to(&mut out, &SaveOptions::default()).unwrap();
    assert_eq!(report.mode, "incremental");
    assert!(out.starts_with(&certified()));
    assert!(!report.reason.contains("keeps the signatures valid"));
    let src = reader_ops::pdf::Source::open(Arc::new(Bytes::Owned(out)), None, 0).unwrap();
    let r = src.root();
    let cat = src.get_dict(r.num, r.gn).unwrap();
    let perms = cat.get(b"Perms").and_then(|p| match p {
        reader_ops::pdf::Obj::Dict(d) => Some(d.clone()),
        reader_ops::pdf::Obj::Ref(r) => src.get_dict(r.num, r.gn),
        _ => None,
    });
    let perms = perms.expect("/Perms is gone: the certification with it");
    assert!(perms.has(b"DocMDP") && !perms.has(b"UR3"), "{perms:?}");
}

/// A signed field whose type it inherits from its parent, and a certification alone, count as
/// signatures. Their presence alone says nothing about validity.
fn signatures_inherit_their_type_and_count_certifications() {
    let plain = String::from_utf8(doc()).unwrap();
    // The radio group's parent becomes a signature field: its kid (with a value) inherits /FT.
    let inherited = plain.replacen("<< /FT /Btn /T (size) /Ff 49152 /Kids [9 0 R 10 0 R] >>", "<< /FT /Sig /T (size) /Kids [9 0 R 10 0 R] >>", 1).replacen("<< /Parent 8 0 R /Type /Annot /Subtype /Widget /Rect [20 190 34 204]", "<< /Parent 8 0 R /T (a) /V << /Type /Sig /Contents <00> >> /Type /Annot /Subtype /Widget /Rect [20 190 34 204]", 1);
    assert_eq!(open(inherited.as_bytes()).signatures(), 1, "a signature field typed by its parent");
    assert!(open(&certified()).signatures() >= 1, "a certified document");
}

/// T02-F02: `/Perms /DocMDP` certifies only when the signature dictionary is structurally signed.
/// Nothing here is cryptographically verified yet, so these are the cheap structural checks that
/// reject unsigned and placeholder <00…> dictionaries a forger can paste into the catalog.
fn an_unsigned_docmdp_does_not_certify() {
    // No /ByteRange: nothing was signed at all.
    let forged = "<< /Type /Sig /Filter /Adobe.PPKLite /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 1 >> >>] >>";
    assert_eq!(forms::certification(&open(&docmdp(forged))), None);
}

fn a_placeholder_contents_does_not_certify() {
    // Real-looking ranges but the placeholder <00> an unsigned signature carries.
    let empty = "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 10 20 10] /Contents () /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 1 >> >>] >>";
    assert_eq!(forms::certification(&open(&docmdp(empty))), None);
    let zero = "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 10 20 10] /Contents <0000> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 1 >> >>] >>";
    assert_eq!(forms::certification(&open(&docmdp(zero))), None);
}

fn a_malformed_byte_range_does_not_certify() {
    // The two ranges overlap, so the claimed signed bytes are inconsistent.
    let overlap = "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 20 10 5] /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 1 >> >>] >>";
    assert_eq!(forms::certification(&open(&docmdp(overlap))), None);
    // A zero-length signed range covers nothing.
    let empty = "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 0 10 5] /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 1 >> >>] >>";
    assert_eq!(forms::certification(&open(&docmdp(empty))), None);
    // Four integers exactly: a truncated array is not a range pair.
    let short = "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 10 20] /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 1 >> >>] >>";
    assert_eq!(forms::certification(&open(&docmdp(short))), None);
    // A negative offset is not a file position.
    let negative = "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 -10 20 10] /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 1 >> >>] >>";
    assert_eq!(forms::certification(&open(&docmdp(negative))), None);
}

fn a_structurally_signed_docmdp_certifies() {
    let signed = "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 10 20 10] /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 1 >> >>] >>";
    assert_eq!(forms::certification(&open(&docmdp(signed))), Some(1));
    // /P defaults to 2 when the TransformParams omit it, as the PDF spec says.
    let no_p = "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 10 20 10] /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << >> >>] >>";
    assert_eq!(forms::certification(&open(&docmdp(no_p))), Some(2));
}

/// A /P that is present but not 1, 2 or 3 (out of range, or not a number) grants no edit: it is
/// not the omitted /P's default, and not clamped up to the most permissive level.
fn a_malformed_p_permits_nothing() {
    for p in ["4", "(2)", "true"] {
        let sig = format!("<< /Type /Sig /ByteRange [0 10 20 10] /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P {p} >> >>] >>");
        let base = form_with(&format!("/Perms << /DocMDP {sig} >> "));
        let mut d = open(&base);
        assert_eq!(forms::certification(&d), Some(1), "/P {p}");
        let name = forms::fields(&d).into_iter().find(|f| f.name == "name").unwrap().field;
        d.apply(Op::SetFields { values: vec![(name, Value::Text("Ada".into()))] }).unwrap();
        assert!(d.requires_signed_copy(), "/P {p} let a fill append to the certified file");
    }
}

/// A certified form whose other signature locks every field once signed: filling one is not an
/// update the certification permits, whichever way the fill is made.
fn a_signed_field_lock_stops_filling_in_place() {
    let cert = "<< /Type /Sig /ByteRange [0 10 20 10] /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P 2 >> >>] >>";
    let catalog = format!("<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP {cert} >> /AcroForm << /Fields [5 0 R 6 0 R] >> >>");
    let base = pdf(&[
        catalog.as_str(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>",
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R] >>",
        "<< /Length 0 >>\nstream\n\nendstream",
        "<< /FT /Tx /T (name) /Type /Annot /Subtype /Widget /Rect [20 350 200 370] /P 3 0 R >>",
        "<< /FT /Sig /T (approval) /Type /Annot /Subtype /Widget /Rect [20 300 200 330] /P 3 0 R /Lock << /Type /SigFieldLock /Action /All >> /V << /Type /Sig /ByteRange [0 10 20 10] /Contents <0304> >> >>",
    ]);
    let mut d = open(&base);
    assert_eq!(forms::certification(&d), Some(2));
    let name = forms::fields(&d).into_iter().find(|f| f.name == "name").unwrap().field;
    d.apply(Op::SetFields { values: vec![(name, Value::Text("Ada".into()))] }).unwrap();
    assert!(d.requires_signed_copy(), "a fill of a locked field appended to the signed file");
}

#[test]
fn only_docmdp_level_three_permits_appending_markup() {
    for level in 1..=3 {
        let sig = format!("<< /Type /Sig /ByteRange [0 10 20 10] /Contents <0102> /Reference [<< /TransformMethod /DocMDP /TransformParams << /P {level} >> >>] >>");
        let mut d = open(&docmdp(&sig));
        d.apply(Op::AddMarkup { page: 0, markup: Default::default(), id: "note".into(), date: "D:20261220000000Z".into() }).unwrap();
        let report = d.save_to(&mut Vec::new(), &SaveOptions::default()).unwrap();
        assert_eq!(report.mode == "incremental", level == 3);
        d.apply(Op::Rotate { pages: vec![0], degrees: 90, absolute: false }).unwrap();
        assert!(d.requires_signed_copy());
    }
}

/// A one-page document whose catalog's `/Perms /DocMDP` is `sig`: a whole signature dictionary
/// (its /Contents, /ByteRange and /Reference) exactly as a forger might paste it.
fn docmdp(sig: &str) -> Vec<u8> {
    let cat = format!("<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP {sig} >> >>");
    let objs = [
        cat.as_str(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>",
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>",
        "<< /Length 0 >>\nstream\n\nendstream",
    ];
    pdf(&objs)
}

fn filled_values_save_incrementally_and_read_back() {
    let base = doc();
    let mut d = open(&base);
    // The radio group's second button has no appearance to name its state (it gets "Opt1").
    // Choose the first.
    let mut want = filled();
    want[3].1 = Value::On(Some("S".into()));
    let fs = forms::fields(&d);
    let ids: Vec<_> = want.iter().map(|(n, v)| (fs.iter().find(|f| f.name == *n).unwrap().field, v.clone())).collect();
    d.apply(Op::SetFields { values: ids }).unwrap();
    let saved = d.to_bytes(&SaveOptions::default()).unwrap();
    assert!(saved.starts_with(&base), "not an incremental update");
    let want: Vec<(String, Value)> = want.into_iter().map(|(n, v)| (n.to_string(), v)).collect();
    assert_eq!(values(&d), want);
    assert_eq!(values(&open(&saved)), want);
    // The inspector (the CLI's forms) sees the values, and an appearance on every widget.
    let ins = Inspector::open(Arc::new(Bytes::Owned(saved.clone())), None).unwrap();
    let f = ins.form();
    let v: Vec<Option<String>> = f.fields.iter().map(|f| f.value.as_ref().map(|v| v.to_string())).collect();
    assert_eq!(v[0].as_deref(), Some("\"Ada Lövelace\""));
    assert_eq!(f.fields[2].checked, Some(true));
    assert_eq!(f.fields[3].checked, Some(true));
    assert_eq!(v[4].as_deref(), Some("\"g\""));
    let e = open(&saved);
    for fd in forms::fields(&e) {
        for w in fd.widgets {
            let wd = e.get_dict(w.annot).unwrap();
            assert!(wd.has(b"AP"), "{} has no appearance", fd.name);
        }
    }
    // The radio buttons show the chosen one.
    let as_of = |i: usize| e.get_dict(forms::fields(&e)[3].widgets[i].annot).unwrap().name(b"AS").map(|n| n.to_vec());
    assert_eq!((as_of(0), as_of(1)), (Some(b"S".to_vec()), Some(b"Off".to_vec())));
}

fn appearances_draw_the_values() {
    let base = doc();
    let mut d = open(&base);
    fill(&mut d);
    let saved = Document::from_bytes(d.to_bytes(&SaveOptions::default()).unwrap(), None).unwrap();
    let preview = Document::from_bytes(base, None).unwrap().with_overlay(d.overlay().unwrap()).unwrap();
    for doc in [&preview, &saved] {
        let b = doc.render(&RenderRequest::page(0, 2.0), &CancelToken::new()).unwrap();
        // Dark pixels inside a page-space box (top-left origin), at scale 2.
        let ink = |r: [f64; 4]| {
            let mut n = 0;
            for y in (r[1] * 2.0) as u32..(r[3] * 2.0) as u32 {
                for x in (r[0] * 2.0) as u32..(r[2] * 2.0) as u32 {
                    let i = ((y * b.width + x) * 4) as usize;
                    if b.data[i] < 128 && b.data[i + 1] < 128 {
                        n += 1;
                    }
                }
            }
            n
        };
        assert!(ink([20.0, 30.0, 200.0, 50.0]) > 50, "name not drawn");
        assert!(ink([20.0, 60.0, 200.0, 150.0]) > 50, "notes not drawn");
        assert!(ink([20.0, 166.0, 34.0, 180.0]) > 20, "check box not drawn");
        assert!(ink([60.0, 196.0, 74.0, 210.0]) > 10, "radio button not drawn");
        assert!(ink([20.0, 230.0, 200.0, 250.0]) > 50, "combo box not drawn");
        assert!(ink([20.0, 260.0, 200.0, 340.0]) > 50, "list box not drawn");
        assert_eq!(ink([220.0, 30.0, 290.0, 380.0]), 0);
    }
}

/// M-5 (security review): filling keeps a certification signature; signatures inherit their type.
#[test]
fn filling_keeps_certifications() {
    let cases: &[(&str, fn())] = &[
        ("filling_keeps_the_certification", filling_keeps_the_certification),
        ("signatures_inherit_their_type_and_count_certifications", signatures_inherit_their_type_and_count_certifications),
        ("a_signed_field_lock_stops_filling_in_place", a_signed_field_lock_stops_filling_in_place),
    ];
    for (name, case) in cases {
        eprintln!("case: {name}");
        case();
    }
}

/// T02-F02: forged or malformed `/DocMDP` dictionaries never certify; a structurally signed one
/// does, and `/P` defaults to 2 when omitted.
#[test]
fn forged_docmdp_does_not_certify() {
    let cases: &[(&str, fn())] = &[
        ("an_unsigned_docmdp_does_not_certify", an_unsigned_docmdp_does_not_certify),
        ("a_placeholder_contents_does_not_certify", a_placeholder_contents_does_not_certify),
        ("a_malformed_byte_range_does_not_certify", a_malformed_byte_range_does_not_certify),
        ("a_structurally_signed_docmdp_certifies", a_structurally_signed_docmdp_certifies),
        ("a_malformed_p_permits_nothing", a_malformed_p_permits_nothing),
    ];
    for (name, case) in cases {
        eprintln!("case: {name}");
        case();
    }
}

/// Fill forms: values saved incrementally and read back, their appearances drawn.
#[test]
fn forms_fill_and_read_back() {
    let cases: &[(&str, fn())] = &[
        ("filled_values_save_incrementally_and_read_back", filled_values_save_incrementally_and_read_back),
        ("appearances_draw_the_values", appearances_draw_the_values),
    ];
    for (name, case) in cases {
        eprintln!("case: {name}");
        case();
    }
}


// ---- The form model: a widget's own /DA and /Ff, and a field's default value (G22) ----

/// A PDF of `objs`, references 1-based, the catalog first.
fn pdf_of(objs: Vec<String>) -> Vec<u8> {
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

/// One text field with three widgets: their own /DA at 12 and 8 pt, and one with none (the field's
/// 23 pt). One page, 300 x 400, no appearances.
fn widgets_with_their_own_da() -> Vec<u8> {
    let w = |rect: &str, da: &str| format!("<< /Parent 5 0 R /Type /Annot /Subtype /Widget /Rect {rect} /P 3 0 R{da} >>");
    pdf_of(vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 23 Tf 0 g) /DR << /Font << /Helv 9 0 R >> >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>".into(),
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [6 0 R 7 0 R 8 0 R] >>".into(),
        "<< /Length 0 >>\nstream\n\nendstream".into(),
        "<< /FT /Tx /T (visitor) /Kids [6 0 R 7 0 R 8 0 R] /DA (/Helv 23 Tf 0 g) >>".into(),
        w("[20 350 200 370]", " /DA (/Helv 12 Tf 0 g)"),
        w("[20 300 200 320]", " /DA (/Helv 8 Tf 0 g)"),
        w("[20 250 200 270]", ""),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
    ])
}

/// A widget's `/AP /N` content, decoded.
fn normal_text(d: &EditDoc, annot: reader_ops::pdf::Ref) -> Option<String> {
    let wd = d.get_dict(annot)?;
    let n = d.dget(&wd, b"AP").and_then(|ap| ap.as_dict().and_then(|a| d.dget(a, b"N")))?;
    match n {
        reader_ops::pdf::Obj::Stream(s) => Some(String::from_utf8_lossy(&d.stream_decoded(&s)?).into_owned()),
        _ => None,
    }
}

/// Each widget of a field is set at its own /DA's size: 12, 8, and the field's 23 where it has none.
fn each_widget_keeps_its_own_da() {
    let mut d = open(&widgets_with_their_own_da());
    let fs = forms::fields(&d);
    assert_eq!(fs.len(), 1);
    let sizes: Vec<f64> = fs[0].widgets.iter().map(|w| forms::text_size(&d, &fs[0], w, "Ada")).collect();
    assert_eq!(sizes, vec![12.0, 8.0, 23.0], "text_size follows the widget's /DA, then the field's");
    // What is written is what is typed at: each widget's appearance sets its own size.
    d.apply(Op::SetFields { values: vec![(fs[0].field, Value::Text("Ada".into()))] }).unwrap();
    let fs = forms::fields(&d);
    let drawn: Vec<String> = fs[0].widgets.iter().filter_map(|w| normal_text(&d, w.annot)).collect();
    assert_eq!(drawn.len(), 3);
    for (ap, size) in drawn.iter().zip(["12.00 Tf", "8.00 Tf", "23.00 Tf"]) {
        assert!(ap.contains(size), "an appearance is not set at {size}: {ap}");
        assert!(ap.contains("(Ada)"), "an appearance doesn't show the value: {ap}");
    }
}

/// One text field `shared` with two widgets, the second carrying its own /Ff bit 1 (read-only).
fn widgets_with_their_own_flags(field_flags: i64) -> Vec<u8> {
    pdf_of(vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 8 0 R >> >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>".into(),
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [6 0 R 7 0 R] >>".into(),
        "<< /Length 0 >>\nstream\n\nendstream".into(),
        format!("<< /FT /Tx /T (shared) /Kids [6 0 R 7 0 R]{} >>", if field_flags == 0 { String::new() } else { format!(" /Ff {field_flags}") }),
        "<< /Parent 5 0 R /Type /Annot /Subtype /Widget /Rect [20 350 200 370] /P 3 0 R >>".into(),
        "<< /Parent 5 0 R /Type /Annot /Subtype /Widget /Rect [20 300 200 320] /P 3 0 R /Ff 1 >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
    ])
}

/// A widget's own /Ff bit 1 makes that widget read-only: Tab skips it, its sibling stays editable.
fn a_widgets_own_read_only_flag_counts() {
    let d = open(&widgets_with_their_own_flags(0));
    let fs = forms::fields(&d);
    assert!(!fs[0].read_only, "the field isn't read-only");
    assert_eq!((fs[0].widgets[0].read_only, fs[0].widgets[1].read_only), (false, true), "only the second widget is");
    assert_eq!(forms::tab_order(&fs), vec![(0, 0)], "Tab skips the read-only widget");
}

/// The field's own /Ff bit 1 still makes every widget of it read-only.
fn a_fields_read_only_flag_covers_its_widgets() {
    let d = open(&widgets_with_their_own_flags(1));
    let fs = forms::fields(&d);
    assert!(fs[0].read_only);
    assert!(fs[0].widgets.iter().all(|w| w.read_only));
    assert!(forms::tab_order(&fs).is_empty());
}

/// One text field `visitor` with `/DV (Visitor)`, no /V (or an explicit empty one), no appearance.
fn default_value(v: Option<&str>) -> Vec<u8> {
    pdf_of(vec![
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 6 0 R >> >> >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>".into(),
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>".into(),
        "<< /Length 0 >>\nstream\n\nendstream".into(),
        format!(
            "<< /FT /Tx /T (visitor) /DV (Visitor) /Type /Annot /Subtype /Widget /Rect [20 350 200 370] /P 3 0 R{} >>",
            v.map(|v| format!(" /V ({v})")).unwrap_or_default()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
    ])
}

/// Dark pixels in a page-space box (top-left origin) of a bitmap rendered at scale 2.
fn ink_of(b: &reader_core::Bitmap, r: [f64; 4]) -> usize {
    let mut n = 0;
    for y in (r[1] * 2.0) as u32 + 1..((r[3] * 2.0) as u32).min(b.height) {
        for x in (r[0] * 2.0) as u32 + 1..((r[2] * 2.0) as u32).min(b.width) {
            let i = ((y * b.width + x) * 4) as usize;
            if b.data[i] < 128 && b.data[i + 1] < 128 {
                n += 1;
            }
        }
    }
    n
}

/// A field with no /V shows its /DV; an explicit empty /V stays empty; /DV survives a value.
fn the_default_value_is_the_fields_until_it_has_one() {
    let base = default_value(None);
    let mut d = open(&base);
    let f = forms::fields(&d).remove(0);
    assert_eq!(f.value, Value::Text("Visitor".into()), "no /V: the default value is the field's");
    // No appearance in the file: one is drawn, showing the default, and it renders.
    assert_eq!(forms::ensure_appearances(&mut d).unwrap(), 1);
    let ap = normal_text(&d, f.widgets[0].annot).expect("an appearance was drawn");
    assert!(ap.contains("(Visitor)"), "the appearance doesn't show the default: {ap}");
    let doc = Document::from_bytes(base, None).unwrap().with_overlay(d.overlay().unwrap()).unwrap();
    let b = doc.render(&RenderRequest::page(0, 2.0), &CancelToken::new()).unwrap();
    assert!(ink_of(&b, [20.0, 30.0, 200.0, 50.0]) > 50, "the default value isn't drawn");

    // A value set is the field's; the default stays in the file next to it.
    d.apply(Op::SetFields { values: vec![(f.field, Value::Text("Ada".into()))] }).unwrap();
    assert_eq!(forms::fields(&d)[0].value, Value::Text("Ada".into()));
    let fd = d.get_dict(f.field).unwrap();
    assert!(fd.has(b"DV"), "setting a value dropped /DV");
    assert!(normal_text(&d, f.widgets[0].annot).is_some_and(|ap| ap.contains("(Ada)")));

    // Cleared, the field stays empty: /V is written empty rather than dropped, so the default
    // doesn't come back as the value.
    d.apply(Op::SetFields { values: vec![(f.field, Value::Text(String::new()))] }).unwrap();
    assert_eq!(forms::fields(&d)[0].value, Value::Text(String::new()), "a cleared field shows nothing, not its /DV");
    let fd = d.get_dict(f.field).unwrap();
    assert!(matches!(d.dget(&fd, b"V"), Some(reader_ops::pdf::Obj::Str(s)) if s.is_empty()), "a cleared field has no empty /V");
}

/// An explicit /V () wins over /DV: a field someone cleared on purpose stays empty.
fn an_explicit_empty_value_wins_over_the_default() {
    let mut d = open(&default_value(Some("")));
    let f = forms::fields(&d).remove(0);
    assert_eq!(f.value, Value::Text(String::new()));
    assert_eq!(forms::ensure_appearances(&mut d).unwrap(), 1);
    let ap = normal_text(&d, f.widgets[0].annot).expect("an appearance was drawn");
    assert!(!ap.contains("Visitor"), "an empty /V drew the default: {ap}");
}

#[test]
fn forms_model() {
    let cases: &[(&str, fn())] = &[
        ("each_widget_keeps_its_own_da", each_widget_keeps_its_own_da),
        ("a_widgets_own_read_only_flag_counts", a_widgets_own_read_only_flag_counts),
        ("a_fields_read_only_flag_covers_its_widgets", a_fields_read_only_flag_covers_its_widgets),
        ("the_default_value_is_the_fields_until_it_has_one", the_default_value_is_the_fields_until_it_has_one),
        ("an_explicit_empty_value_wins_over_the_default", an_explicit_empty_value_wins_over_the_default),
    ];
    // Each case runs, its failure kept, so one run says every gap there is.
    let mut failed = Vec::new();
    for (name, case) in cases {
        eprintln!("case: {name}");
        let ok = std::panic::catch_unwind(case).is_ok();
        eprintln!("case: {name}: {}", if ok { "ok" } else { "FAILED" });
        if !ok {
            failed.push(*name);
        }
    }
    assert!(failed.is_empty(), "{} cases failed: {failed:?}", failed.len());
}

// ---- The field model and the batch update ----

/// A change to `field` with every other entry left alone.
fn change(field: Ref) -> FieldChange {
    FieldChange {
        field,
        value: None,
        formatted: None,
        display: None,
        readonly: None,
        required: None,
        text_color: None,
        fill_color: None,
        stroke_color: None,
        text_size: None,
        caption: None,
        options: None,
    }
}

fn named<'a>(fields: &'a [forms::FormField], name: &str) -> &'a forms::FormField {
    fields.iter().find(|f| f.name == name).unwrap_or_else(|| panic!("no field {name:?}"))
}

fn normal(d: &EditDoc, annot: Ref) -> Vec<u8> {
    let wd = d.get_dict(annot).unwrap();
    let ap = d.dget(&wd, b"AP").unwrap();
    let n = d.dget(ap.as_dict().unwrap(), b"N").unwrap();
    match n {
        Obj::Stream(s) => d.stream_decoded(&s).unwrap(),
        _ => Vec::new(),
    }
}

fn da_of(d: &EditDoc, field: Ref) -> String {
    let fd = d.get_dict(field).unwrap();
    match d.dget(&fd, b"DA") {
        Some(Obj::Str(s)) => String::from_utf8_lossy(&s).into_owned(),
        other => panic!("no /DA: {other:?}"),
    }
}

fn flags_of(d: &EditDoc, annot: Ref) -> u32 {
    d.get_dict(annot).unwrap().get(b"F").and_then(|f| d.resolve(f).as_f64()).unwrap_or(0.0) as u32
}

fn mk_of(d: &EditDoc, annot: Ref) -> reader_ops::pdf::Dict {
    d.get_dict(annot).and_then(|wd| d.dget(&wd, b"MK")).and_then(|m| m.as_dict().cloned()).unwrap_or_default()
}

/// A field tree with a parent carrying every inheritable entry, a widget-less terminal child
/// that calculates, a widget whose page comes only from its /P, a list with /I and /TI, a push
/// button with a caption and a turn, and a signature field.
fn rich() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm 8 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>",
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [6 0 R 11 0 R 13 0 R] >>",
        "<< /Length 0 >>\nstream\n\nendstream",
        "<< /T (group) /FT /Tx /Ff 3 /V (inherited) /DV (default) /DA (/Helv 9 Tf 0 0 1 rg) /Q 1 /MaxLen 12 /TU (Group label) /Kids [6 0 R 7 0 R 10 0 R] >>",
        "<< /Parent 5 0 R /T (child) /Type /Annot /Subtype /Widget /Rect [20 350 200 370] /P 3 0 R /F 4 /MK << /BG [0.9] /BC [0 0 1] /R 90 >> /BS << /W 2 >> >>",
        "<< /Parent 5 0 R /T (other) /Type /Annot /Subtype /Widget /Rect [20 300 200 320] /P 3 0 R /F 6 >>",
        "<< /Fields [5 0 R 11 0 R 13 0 R 14 0 R] /CO [10 0 R 6 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 12 0 R >> >> >>",
        "<< /S /JavaScript /JS (event.value = 1) >>",
        "<< /Parent 5 0 R /T (total) /AA << /C 9 0 R >> >>",
        "<< /FT /Ch /Ff 2097152 /T (days) /Opt [[(mon) (Monday)] [(tue) (Tuesday)]] /I [1] /TI 1 /Type /Annot /Subtype /Widget /Rect [20 60 200 140] /P 3 0 R /Q 1 >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
        "<< /FT /Btn /Ff 65536 /T (go) /Type /Annot /Subtype /Widget /Rect [200 20 280 50] /P 3 0 R /MK << /CA (Send) /BG [1 1 1] /BC [0 0 0] /R 90 >> >>",
        "<< /FT /Sig /T (sign) /Type /Annot /Subtype /Widget /Rect [200 60 280 100] /P 3 0 R >>",
    ])
}

/// A document whose catalog, page, fields, annotation and outline all run JavaScript.
fn scripted() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /Names << /JavaScript << /Names [(open) 8 0 R] >> >> /OpenAction 8 0 R /AA << /WC 8 0 R >> /Outlines 9 0 R /AcroForm 7 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>",
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R 6 0 R] /AA << /O 8 0 R >> >>",
        "<< /Length 0 >>\nstream\n\nendstream",
        "<< /FT /Tx /T (f) /Type /Annot /Subtype /Widget /Rect [20 350 200 370] /P 3 0 R /AA << /K 8 0 R /F 8 0 R >> >>",
        "<< /Type /Annot /Subtype /Link /Rect [20 300 200 320] /P 3 0 R /A 8 0 R /AA << /E 8 0 R >> >>",
        "<< /Fields [5 0 R] /CO [5 0 R] /XFA 11 0 R >>",
        "<< /S /JavaScript /JS (app.alert\\(1\\)) >>",
        "<< /Type /Outlines /First 10 0 R >>",
        "<< /Title (a) /Parent 9 0 R /A 8 0 R /AA << /E 8 0 R >> >>",
        "<< /Length 0 >>\nstream\n\nendstream",
    ])
}

fn update_form_applies_a_batch() {
    let base = doc();
    let mut d = open(&base);
    let before = forms::fields(&d);
    let r = |name: &str| named(&before, name).field;

    let mut name = change(r("name"));
    name.value = Some(Value::Text("1234.56".into()));
    name.formatted = Some(Some("$1,234.56".into()));
    name.display = Some(0);
    name.text_color = Some(Some(ColorSpec::Rgb(1.0, 0.0, 0.0)));
    name.fill_color = Some(Some(ColorSpec::Gray(0.9)));
    name.stroke_color = Some(Some(ColorSpec::Cmyk(0.0, 0.0, 1.0, 0.0)));
    name.text_size = Some(14.0);
    let mut notes = change(r("notes"));
    notes.display = Some(1);
    let mut agree = change(r("agree"));
    agree.display = Some(3);
    let mut colour = change(r("colour"));
    colour.display = Some(2);
    let mut days = change(r("days"));
    days.value = Some(Value::Choice(vec!["b".into()]));
    days.options = Some(vec![("a".into(), "Alpha".into()), ("b".into(), "Beta".into())]);
    days.readonly = Some(true);
    days.required = Some(true);
    d.apply(Op::UpdateForm { changes: vec![name, notes, agree, colour, days], clear_need_appearances: false }).unwrap();

    // The raw value is /V; the Format script's text is only in /AP /N.
    let fd = d.get_dict(r("name")).unwrap();
    assert_eq!(match d.dget(&fd, b"V") { Some(Obj::Str(s)) => String::from_utf8_lossy(&s).into_owned(), other => panic!("no /V: {other:?}") }, "1234.56");
    let ap = String::from_utf8_lossy(&normal(&d, named(&forms::fields(&d), "name").widgets[0].annot)).into_owned();
    assert!(ap.contains("$1,234.56"), "the formatted text isn't drawn: {ap}");
    let da = da_of(&d, r("name"));
    assert!(da.contains("14.00 Tf") && da.contains("1.000 0.000 0.000 rg"), "{da}");
    let mk = mk_of(&d, named(&forms::fields(&d), "name").widgets[0].annot);
    assert_eq!(mk.get(b"BG").and_then(|b| b.as_array().map(|a| a.len())), Some(1));
    assert_eq!(mk.get(b"BC").and_then(|b| b.as_array().map(|a| a.len())), Some(4), "CMYK kept as four components");

    // Display modes write /F and take hidden and not-shown fields out of Tab's way.
    let name_w = named(&forms::fields(&d), "name").widgets[0].annot;
    let notes_w = named(&forms::fields(&d), "notes").widgets[0].annot;
    let agree_w = named(&forms::fields(&d), "agree").widgets[0].annot;
    let colour_w = named(&forms::fields(&d), "colour").widgets[0].annot;
    assert_eq!(flags_of(&d, name_w) & F_PRINT, F_PRINT);
    assert_eq!(flags_of(&d, notes_w) & F_HIDDEN, F_HIDDEN);
    assert_eq!(flags_of(&d, agree_w) & F_NO_VIEW, F_NO_VIEW);
    assert_eq!(flags_of(&d, colour_w) & (F_HIDDEN | F_NO_VIEW | F_PRINT), 0);
    let now = forms::fields(&d);
    let order: Vec<&str> = forms::tab_order(&now).iter().map(|(fi, _)| now[*fi].name.as_str()).collect();
    assert!(order.contains(&"name") && order.contains(&"colour"), "{order:?}");
    assert!(!order.contains(&"notes"), "a hidden field keeps its Tab stop: {order:?}");
    assert!(!order.contains(&"agree"), "a field that isn't shown keeps its Tab stop: {order:?}");
    assert!(!order.contains(&"days"), "a read-only field keeps its Tab stop: {order:?}");
    assert!(named(&now, "days").read_only && named(&now, "days").required);
    let days = named(&now, "days");
    assert_eq!(days.options, vec![("a".to_string(), "Alpha".to_string()), ("b".to_string(), "Beta".to_string())]);
    assert_eq!(days.value, Value::Choice(vec!["b".into()]));

    // One operation is one undo step.
    d.undo().unwrap();
    assert_eq!(named(&forms::fields(&d), "name").value, Value::Text(String::new()));
    assert!(named(&forms::fields(&d), "notes").widgets[0].is_visible());
    d.redo().unwrap();
    assert_eq!(named(&forms::fields(&d), "name").value, Value::Text("1234.56".into()));

    // Clearing the formatted override redraws the raw value.
    let mut clear = change(r("name"));
    clear.formatted = Some(None);
    d.apply(Op::UpdateForm { changes: vec![clear], clear_need_appearances: false }).unwrap();
    let ap = String::from_utf8_lossy(&normal(&d, named(&forms::fields(&d), "name").widgets[0].annot)).into_owned();
    assert!(!ap.contains('$') && ap.contains("1234.56"), "{ap}");

    // A batch with an unknown field leaves no change at all.
    let before: Vec<(String, Value)> = forms::fields(&d).into_iter().map(|f| (f.name, f.value)).collect();
    let mut good = change(r("name"));
    good.value = Some(Value::Text("lost".into()));
    let bad = change(Ref::new_obj(999));
    assert!(d.apply(Op::UpdateForm { changes: vec![good, bad], clear_need_appearances: false }).is_err());
    let after: Vec<(String, Value)> = forms::fields(&d).into_iter().map(|f| (f.name, f.value)).collect();
    assert_eq!(before, after);

    // Nothing was removed, so the save appends an update and every reader gets it back.
    let saved = d.to_bytes(&SaveOptions::default()).unwrap();
    assert!(saved.starts_with(&base), "not an incremental update");
    let e = open(&saved);
    assert_eq!(named(&forms::fields(&e), "name").value, Value::Text("1234.56".into()));
    assert_eq!(named(&forms::fields(&e), "days").options[1].1, "Beta");
}

fn update_form_clears_need_appearances() {
    let base = String::from_utf8(doc()).unwrap().replacen("/AcroForm <<", "/AcroForm << /NeedAppearances true", 1).into_bytes();
    let mut d = open(&base);
    let r = named(&forms::fields(&d), "name").field;
    let mut name = change(r);
    name.value = Some(Value::Text("Ada".into()));
    d.apply(Op::UpdateForm { changes: vec![name], clear_need_appearances: true }).unwrap();
    let saved = d.to_bytes(&SaveOptions::default()).unwrap();
    let ins = Inspector::open(Arc::new(Bytes::Owned(saved)), None).unwrap();
    assert!(!ins.form().need_appearances, "/NeedAppearances survived the regeneration");
}

fn fields_inherit_and_keep_widgetless_terminals() {
    let mut d = open(&rich());
    let fs = forms::fields(&d);
    let names: Vec<&str> = fs.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, vec!["group.child", "group.other", "group.total", "days", "go", "sign"], "{names:?}");

    let child = named(&fs, "group.child");
    assert_eq!(child.kind, forms::Kind::Text { multiline: false, password: false, comb: false });
    assert_eq!(child.value, Value::Text("inherited".into()));
    assert_eq!(child.default, Some(Value::Text("default".into())));
    assert_eq!(child.label.as_deref(), Some("Group label"));
    assert_eq!(child.max_len, Some(12));
    assert_eq!(child.align, 1);
    assert_eq!(child.default_appearance.as_deref(), Some("/Helv 9 Tf 0 0 1 rg"));
    assert!(child.read_only && child.required);
    let w = &child.widgets[0];
    assert_eq!(w.annot_flags & F_PRINT, F_PRINT);
    assert!(w.is_visible() && w.is_printable());
    assert_eq!(w.background, Some([0.9, 0.9, 0.9]));
    assert_eq!(w.border, Some([0.0, 0.0, 1.0]));
    assert_eq!(w.border_width, 2.0);
    assert_eq!(w.rotate, 90);

    // A widget only its /P places is still on its page.
    let other = named(&fs, "group.other");
    assert_eq!(other.widgets[0].page, Some(0));
    assert!(!other.widgets[0].is_visible() && !other.widgets[0].is_printable());

    // A field with no widget of its own is a field all the same.
    let total = named(&fs, "group.total");
    assert!(total.widgets.is_empty());
    assert_eq!(total.value, Value::Text("inherited".into()));
    assert!(total.actions.iter().any(|(trigger, _)| trigger == "C"));

    let days = named(&fs, "days");
    assert_eq!(days.kind, forms::Kind::List { multi: true });
    assert_eq!(days.selected, vec![1]);
    assert_eq!(days.top_index, Some(1));
    assert_eq!(days.options, vec![("mon".to_string(), "Monday".to_string()), ("tue".to_string(), "Tuesday".to_string())]);

    assert_eq!(named(&fs, "go").kind, forms::Kind::PushButton);
    assert_eq!(named(&fs, "go").widgets[0].caption.as_deref(), Some("Send"));
    assert_eq!(named(&fs, "sign").kind, forms::Kind::Signature);

    // The push button's caption and turn reach its appearance.
    let go = named(&forms::fields(&d), "go").field;
    let mut caption = change(go);
    caption.caption = Some("Launch".into());
    d.apply(Op::UpdateForm { changes: vec![caption], clear_need_appearances: false }).unwrap();
    let go = named(&forms::fields(&d), "go").clone();
    let wd = d.get_dict(go.widgets[0].annot).unwrap();
    let ca = d.dget(&mk_of(&d, go.widgets[0].annot), b"CA").unwrap();
    assert_eq!(match ca { Obj::Str(s) => String::from_utf8_lossy(&s).into_owned(), other => panic!("{other:?}") }, "Launch");
    let ap = d.dget(&wd, b"AP").unwrap();
    let n = d.dget(ap.as_dict().unwrap(), b"N").unwrap();
    let Obj::Stream(s) = n else { panic!("no appearance stream") };
    let content = String::from_utf8_lossy(&d.stream_decoded(&s).unwrap()).into_owned();
    assert!(content.contains("(Launch) Tj"), "{content}");
    assert!(s.dict.has(b"Matrix"), "the turn is lost");
}

fn calculation_order_uses_co_then_calculating_fields() {
    let d = open(&rich());
    let fs = forms::fields(&d);
    let total = named(&fs, "group.total").field;
    let child = named(&fs, "group.child").field;
    assert_eq!(forms::calculation_order(&d), vec![total, child], "/CO in its own order");

    // Without /CO: the fields with /AA /C, in field order.
    let plain = String::from_utf8(rich()).unwrap().replacen(" /CO [10 0 R 6 0 R]", "", 1).into_bytes();
    let d = open(&plain);
    assert_eq!(forms::calculation_order(&d), vec![named(&forms::fields(&d), "group.total").field]);
}

fn strip_scripts_removes_every_script() {
    let base = scripted();
    let before = Inspector::open(Arc::new(Bytes::Owned(base.clone())), None).unwrap();
    assert!(before.summary().javascript, "the fixture has no script");

    let mut d = open(&base);
    d.apply(Op::StripScripts).unwrap();
    assert_eq!(Op::StripScripts.removes_data(), Some("removing document scripts"));
    let saved = d.to_bytes(&SaveOptions::default()).unwrap();
    assert!(!saved.starts_with(&base), "removing scripts must rewrite the file");

    let ins = Inspector::open(Arc::new(Bytes::Owned(saved.clone())), None).unwrap();
    assert!(!ins.summary().javascript, "a script is still there");
    assert!(!ins.form().xfa, "/XFA is still there");

    let e = open(&saved);
    let cat = e.catalog().unwrap();
    assert!(!cat.has(b"Names") && !cat.has(b"OpenAction") && !cat.has(b"AA"), "{cat:?}");
    let af = e.dget(&cat, b"AcroForm").unwrap().as_dict().cloned().unwrap();
    assert!(!af.has(b"CO") && !af.has(b"XFA"), "{af:?}");
    assert!(forms::calculation_order(&e).is_empty());
    let fields = e.dget(&af, b"Fields").unwrap().as_array().cloned().unwrap();
    let fd = e.get_dict(fields[0].as_ref().unwrap()).unwrap();
    assert!(!fd.has(b"AA"), "{fd:?}");
    let page = e.page(0).unwrap();
    let pd = e.get_dict(page).unwrap();
    let annots = e.dget(&pd, b"Annots").unwrap().as_array().cloned().unwrap();
    for a in annots {
        let ad = e.get_dict(a.as_ref().unwrap()).unwrap();
        assert!(!ad.has(b"A") && !ad.has(b"AA"), "{ad:?}");
    }
    let out = e.dget(&cat, b"Outlines").unwrap().as_dict().cloned().unwrap();
    let first = out.get(b"First").and_then(|f| f.as_ref()).unwrap();
    let item = e.get_dict(first).unwrap();
    assert!(!item.has(b"A") && !item.has(b"AA"), "{item:?}");
}

/// Changing form fields as one edit: the raw value and the formatted appearance, display,
/// flags, colours, size, caption, choices, one undo step, and an incremental save.
#[test]
fn forms_batch_and_model() {
    let cases: &[(&str, fn())] = &[
        ("update_form_applies_a_batch", update_form_applies_a_batch),
        ("update_form_clears_need_appearances", update_form_clears_need_appearances),
        ("fields_inherit_and_keep_widgetless_terminals", fields_inherit_and_keep_widgetless_terminals),
        ("calculation_order_uses_co_then_calculating_fields", calculation_order_uses_co_then_calculating_fields),
        ("strip_scripts_removes_every_script", strip_scripts_removes_every_script),
    ];
    for (name, case) in cases {
        eprintln!("case: {name}");
        case();
    }
}


// ---- Pictures on push buttons (G34) ----

/// The bytes of a solid `side` × `side` PNG.
fn solid_png(r: u8, g: u8, b: u8) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, 4, 4);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        let px = [r, g, b].repeat(16);
        w.write_image_data(&px).unwrap();
    }
    out
}

/// The bytes of a solid 4 × 4 JPEG.
fn solid_jpeg(r: u8, g: u8, b: u8) -> Vec<u8> {
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, 75).encode(&[r, g, b].repeat(16), 4, 4, jpeg_encoder::ColorType::Rgb).unwrap();
    out
}

/// A 200 × 200 page filled white, to put a button on (saved and reopened, as a document being
/// edited is).
fn picture_page() -> EditDoc {
    let bytes = edit::images_to_pdf(&[edit::ImageInput { name: "white.png".into(), bytes: solid_png(255, 255, 255) }], edit::PageSize::Fixed { w: 200.0, h: 200.0, margin: 0.0 })
        .unwrap()
        .to_bytes(&SaveOptions::default())
        .unwrap();
    open(&bytes)
}

/// A one-page PDF filled red, as a button's picture.
fn picture_pdf() -> Vec<u8> {
    edit::images_to_pdf(&[edit::ImageInput { name: "red.png".into(), bytes: solid_png(255, 0, 0) }], edit::PageSize::Fixed { w: 40.0, h: 40.0, margin: 0.0 })
        .unwrap()
        .to_bytes(&SaveOptions::default())
        .unwrap()
}

/// Add `pic`, a borderless push button at [40, 40, 120, 120] showing `name`'s picture.
fn add_picture(d: &mut EditDoc, name: &str, bytes: Vec<u8>, src_page: usize, hidden: bool) {
    d.apply(Op::AddFields {
        specs: vec![FieldSpec {
            name: "pic".into(),
            label: None,
            page: 0,
            rect: [40.0, 40.0, 120.0, 120.0],
            kind: FieldKindSpec::PushButton { caption: String::new(), image: Some(ButtonImage { name: name.into(), bytes: Arc::new(bytes), src_page }) },
            read_only: false,
            required: false,
            hidden,
            no_export: false,
            look: WidgetLook { border_color: None, background: None, border_width: 0.0, ..Default::default() },
        }],
    })
    .unwrap();
}

/// `pic`'s widget has its picture (`/MK /I`, `/TP 1`, `/IF`) and an appearance (`/AP /N`).
fn check_icon(d: &EditDoc, what: &str) {
    let f = forms::fields(d).into_iter().find(|f| f.name == "pic").unwrap_or_else(|| panic!("{what}: no field pic"));
    let wd = d.get_dict(f.widgets[0].annot).expect("widget");
    let mk = d.dget(&wd, b"MK").and_then(|m| m.as_dict().cloned()).expect("no /MK");
    assert!(matches!(mk.get(b"I"), Some(Obj::Ref(_))), "{what}: /MK /I isn't an indirect reference");
    assert_eq!(d.resolve(mk.get(b"TP").expect("no /MK /TP")).as_f64(), Some(1.0), "{what}: /MK /TP isn't 1");
    assert!(mk.get(b"IF").is_some(), "{what}: no /MK /IF");
    let n = d.dget(&wd, b"AP").and_then(|a| a.as_dict().and_then(|ad| d.dget(ad, b"N")));
    assert!(n.is_some(), "{what}: no /AP /N");
}

/// Pixels inside a page-space box, at scale 2, that aren't white.
fn coloured(b: &reader_core::Bitmap, r: [f64; 4]) -> usize {
    let mut n = 0;
    for y in (r[1] * 2.0) as u32 + 1..((r[3] * 2.0) as u32).min(b.height) {
        for x in (r[0] * 2.0) as u32 + 1..((r[2] * 2.0) as u32).min(b.width) {
            let i = ((y * b.width + x) * 4) as usize;
            if b.data[i] < 250 || b.data[i + 1] < 250 || b.data[i + 2] < 250 {
                n += 1;
            }
        }
    }
    n
}

fn render_picture(b: &[u8]) -> reader_core::Bitmap {
    Document::from_bytes(b.to_vec(), None).unwrap().render(&RenderRequest::page(0, 2.0), &CancelToken::new()).unwrap()
}

/// A picture button takes a PNG, a JPEG, an SVG and a PDF page: each is embedded as an icon and
/// drawn inside the button.
#[test]
fn picture_buttons_take_every_kind_of_artwork() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="#00ff00"/></svg>"##.to_vec();
    let cases: Vec<(&str, Vec<u8>, usize)> = vec![
        ("red.png", solid_png(255, 0, 0), 0),
        ("blue.jpg", solid_jpeg(0, 0, 255), 0),
        ("green.svg", svg, 0),
        ("red.pdf", picture_pdf(), 0),
    ];
    for (name, bytes, page) in cases {
        let mut d = picture_page();
        add_picture(&mut d, name, bytes, page, false);
        let saved = d.to_bytes(&SaveOptions::default()).unwrap();
        check_icon(&open(&saved), name);
        let b = render_picture(&saved);
        assert!(coloured(&b, [40.0, 40.0, 120.0, 120.0]) > 100, "{name}: the picture isn't drawn inside the button");
        assert_eq!(coloured(&b, [140.0, 140.0, 190.0, 190.0]), 0, "{name}: the picture spills outside the button");
    }
}

/// A hidden picture button draws nothing; showing and hiding it again through an edit keeps its
/// icon and appearance and only turns its `/F` hidden bit.
#[test]
fn a_picture_button_hides_and_shows_without_losing_its_picture() {
    let mut d = picture_page();
    add_picture(&mut d, "red.png", solid_png(255, 0, 0), 0, true);
    let hidden = d.to_bytes(&SaveOptions::default()).unwrap();
    assert_eq!(coloured(&render_picture(&hidden), [40.0, 40.0, 120.0, 120.0]), 0, "a hidden button is drawn");

    let mut d = open(&hidden);
    d.apply(Op::EditField { name: "pic".into(), patch: FieldPatch { hidden: Some(false), ..Default::default() } }).unwrap();
    let shown = d.to_bytes(&SaveOptions::default()).unwrap();
    assert!(coloured(&render_picture(&shown), [40.0, 40.0, 120.0, 120.0]) > 100, "a shown button isn't drawn");
    check_icon(&open(&shown), "after showing");

    let mut d = open(&shown);
    d.apply(Op::EditField { name: "pic".into(), patch: FieldPatch { hidden: Some(true), ..Default::default() } }).unwrap();
    let hidden = d.to_bytes(&SaveOptions::default()).unwrap();
    assert_eq!(coloured(&render_picture(&hidden), [40.0, 40.0, 120.0, 120.0]), 0, "a button hidden again is still drawn");
    check_icon(&open(&hidden), "after hiding again");
}

/// Moving and reframing a picture button keeps its picture, re-centred in its new box.
#[test]
fn an_edit_of_a_picture_buttons_box_and_border_keeps_its_picture() {
    let mut d = picture_page();
    add_picture(&mut d, "red.png", solid_png(255, 0, 0), 0, false);
    let look = reader_ops::edit::form_author::LookPatch { border_color: Some(Some([0.0, 0.0, 0.0])), background: Some(Some([1.0, 1.0, 1.0])), border_width: Some(2.0), ..Default::default() };
    d.apply(Op::EditField { name: "pic".into(), patch: FieldPatch { rect: Some([50.0, 20.0, 150.0, 140.0]), look: Some(look), ..Default::default() } }).unwrap();
    let saved = d.to_bytes(&SaveOptions::default()).unwrap();
    check_icon(&open(&saved), "after moving");
    let b = render_picture(&saved);
    assert!(coloured(&b, [50.0, 20.0, 150.0, 140.0]) > 100, "the picture isn't drawn in its new box");
    assert_eq!(coloured(&b, [10.0, 150.0, 30.0, 190.0]), 0, "the picture spilled outside its new box");
}

#[test]
fn plugin_page_text_does_not_republish_private_widget_values() {
    let bytes = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 500 700] >>",
        "<< /Type /Page /Parent 2 0 R /Annots [4 0 R 5 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (public) /Rect [20 20 250 60] /V (public-value) >>",
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (private) /Rect [20 75 250 115] /Ff 4 /V (private-value) >>",
    ]);
    let doc = Document::from_bytes(bytes, None).unwrap();
    let snapshot = reader_ops::plugin::context(&doc, 0, 1, &["pdf.query", "page.text", "table.compute"]);
    assert_eq!(snapshot["query"]["fields"][0]["value"], "public-value");
    assert!(snapshot["query"]["fields"][1]["value"].is_null());
    assert!(!snapshot.to_string().contains("private-value"));
}
