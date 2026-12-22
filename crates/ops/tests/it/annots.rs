//! Rectangles' fill (`/IC`): an outline-only one writes none and stays hollow; a filled one writes
//! it, draws it in its appearance and reads it back; and another app's filled rectangle keeps its
//! fill when it's moved (it came back hollow, its `/IC` dropped).

use reader_core::{CancelToken, Document, RenderRequest};
use reader_ops::Bytes;
use reader_ops::edit::annots::{self, Markup, Shape};
use reader_ops::edit::{self, EditDoc, Op, SaveOptions};
use std::sync::Arc;

/// One 300 x 400 page with another app's rectangle, blue around red (`/IC`), drawn so by its own
/// appearance; page space [41, 61, 139, 159].
fn doc() -> Vec<u8> {
    let ap = "0 0 1 RG 1 0 0 rg 2 w 1 1 98 98 re B";
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>".to_string(),
        "<< /Length 0 >>\nstream\n\nendstream".to_string(),
        "<< /Type /Annot /Subtype /Square /Rect [40 240 140 340] /C [0 0 1] /IC [1 0 0] /BS << /W 2 >> /F 4 /P 3 0 R /AP << /N 6 0 R >> >>".to_string(),
        format!("<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /Length {} >>\nstream\n{ap}\nendstream", ap.len()),
    ];
    pdf(&objs)
}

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

fn open(b: &[u8]) -> EditDoc {
    edit::open(Arc::new(Bytes::Owned(b.to_vec())), None, None).unwrap()
}

/// The pixel at page point `p` (top-left origin) of the saved document, drawn at scale 1.
fn pixel(d: &EditDoc, p: [u32; 2]) -> [u8; 3] {
    let doc = Document::from_bytes(d.to_bytes(&SaveOptions::default()).unwrap(), None).unwrap();
    let b = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    let i = ((p[1] * b.width + p[0]) * 4) as usize;
    [b.data[i], b.data[i + 1], b.data[i + 2]]
}

fn red(c: [u8; 3]) -> bool {
    c[0] > 200 && c[1] < 80 && c[2] < 80
}

fn white(c: [u8; 3]) -> bool {
    c.iter().all(|v| *v > 240)
}

/// The rectangle whose left edge is at `x` (page space), and its top at `y`.
fn square_at(d: &EditDoc, x: f64, y: f64) -> annots::PageAnnot {
    let near = |r: &[f64; 4]| (r[0] - x).abs() < 2.0 && (r[1] - y).abs() < 2.0;
    annots::list(d, 0).unwrap().into_iter().find(|a| matches!(a.markup.as_ref().map(|m| &m.shape), Some(Shape::Square(r)) if near(r))).unwrap()
}

#[test]
fn a_rectangle_is_filled_only_with_a_fill_colour() {
    let mut d = open(&doc());
    // Another app's: its fill read.
    assert_eq!(square_at(&d, 41.0, 61.0).markup.unwrap().fill_color, Some([1.0, 0.0, 0.0]));
    let add = |d: &mut EditDoc, rect: [f64; 4], fill_color: Option<[f64; 3]>| {
        let (id, date) = annots::stamp();
        let markup = Markup { shape: Shape::Square(rect), color: [0.0, 0.0, 1.0], width: 2.0, fill_color, ..Markup::default() };
        d.apply(Op::AddMarkup { page: 0, markup, id, date }).unwrap();
    };
    add(&mut d, [160.0, 40.0, 260.0, 140.0], None);
    add(&mut d, [160.0, 200.0, 260.0, 300.0], Some([1.0, 0.0, 0.0]));
    let hollow = square_at(&d, 160.0, 40.0);
    assert!(d.get_dict(hollow.annot).unwrap().get(b"IC").is_none());
    assert_eq!(hollow.markup.unwrap().fill_color, None);
    assert!(white(pixel(&d, [210, 90])), "an outline-only rectangle is filled");
    let filled = square_at(&d, 160.0, 200.0);
    assert!(d.get_dict(filled.annot).unwrap().get(b"IC").is_some());
    let m = filled.markup.unwrap();
    assert_eq!(m.fill_color, Some([1.0, 0.0, 0.0]));
    assert!(red(pixel(&d, [210, 250])), "a filled rectangle isn't filled");
    // Its fill cleared: hollow again, in one edit.
    d.apply(Op::EditMarkup { page: 0, annot: filled.annot, markup: Markup { fill_color: None, ..m }, date: annots::stamp().1 }).unwrap();
    assert!(d.get_dict(filled.annot).unwrap().get(b"IC").is_none());
    assert!(white(pixel(&d, [210, 250])), "a cleared fill still draws");
}

#[test]
fn a_filled_rectangle_moved_stays_filled() {
    let mut d = open(&doc());
    let a = square_at(&d, 41.0, 61.0);
    let m = a.markup.unwrap();
    let shape = m.shape.shifted([0.0, 180.0]).unwrap();
    d.apply(Op::EditMarkup { page: 0, annot: a.annot, markup: Markup { shape, ..m }, date: annots::stamp().1 }).unwrap();
    assert!(d.get_dict(a.annot).unwrap().get(b"IC").is_some(), "its /IC was dropped");
    assert!(red(pixel(&d, [90, 290])), "moved, it came back hollow");
    assert!(white(pixel(&d, [90, 110])), "it's still drawn where it was");
}

#[test]
fn placed_drawn_signature_preserves_selected_ink_colour() {
    let mut d = open(&doc());
    let blue_rgb = [0.0, 0x69 as f32 / 255.0, 0xdb as f32 / 255.0];
    let black_rgb = [0x1e as f32 / 255.0, 0x21 as f32 / 255.0, 0x21 as f32 / 255.0];
    let strokes = vec![vec![[10.0, 20.0], [110.0, 20.0]]];

    let sig_blue = reader_ops::edit::sign::drawn(&strokes, 4.0, blue_rgb).unwrap();
    let (id1, date1) = annots::stamp();
    d.apply(Op::AddSignature { page: 0, rect: [40.0, 260.0, 240.0, 310.0], sig: sig_blue, id: id1, date: date1 }).unwrap();

    let sig_black = reader_ops::edit::sign::drawn(&strokes, 4.0, black_rgb).unwrap();
    let (id2, date2) = annots::stamp();
    d.apply(Op::AddSignature { page: 0, rect: [40.0, 320.0, 240.0, 370.0], sig: sig_black, id: id2, date: date2 }).unwrap();

    let saved = Document::from_bytes(d.to_bytes(&SaveOptions::default()).unwrap(), None).unwrap();
    let b = saved.render(&RenderRequest::page(0, 2.0), &CancelToken::new()).unwrap();

    let scan_band = |y0: u32, y1: u32| {
        let mut bluest = [0u8; 3];
        let mut best_delta = i32::MIN;
        let mut darkest = [255u8; 3];
        let mut best_luma = u32::MAX;
        for y in (y0 * 2)..(y1 * 2) {
            for x in (40 * 2)..(240 * 2) {
                let i = ((y * b.width + x) * 4) as usize;
                let px = [b.data[i], b.data[i + 1], b.data[i + 2]];
                if px[0] > 235 && px[1] > 235 && px[2] > 235 {
                    continue;
                }
                let delta = i32::from(px[2]) - i32::from(px[0]);
                if delta > best_delta {
                    best_delta = delta;
                    bluest = px;
                }
                let luma = u32::from(px[0]) + u32::from(px[1]) + u32::from(px[2]);
                if luma < best_luma {
                    best_luma = luma;
                    darkest = px;
                }
            }
        }
        (darkest, bluest)
    };

    let (_, blue_px) = scan_band(260, 310);
    assert!(blue_px[2] >= 180 && blue_px[0] <= 40 && i32::from(blue_px[2]) - i32::from(blue_px[0]) >= 150, "placed blue signature rendered as {blue_px:?}");

    let (black_px, _) = scan_band(320, 370);
    assert!(black_px[0] <= 60 && (i32::from(black_px[2]) - i32::from(black_px[0])).abs() <= 15, "placed black signature rendered as {black_px:?}");
}

#[test]
fn oversized_png_import_returns_an_error() {
    for (w, h) in [(65535, 65535), (8192, 8193)] {
        let mut bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut bytes, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            // One pixel's compressed scanline, not the enormous image the valid header declares.
            let mut w = enc.write_header().unwrap();
            w.write_chunk(png::chunk::IDAT, b"\x78\x9c\x63\x60\x00\x02\x00\x00\x05\x00\x01").unwrap();
        }
        let input = edit::ImageInput { name: "oversized.png".into(), bytes };
        let err = edit::images_to_pdf(std::slice::from_ref(&input), edit::PageSize::Natural).err().expect("oversized PNG accepted");
        assert!(err.to_string().contains("image too large"), "{err}");
        let err = edit::sign::image(&input.name, &input.bytes).expect_err("oversized signature accepted");
        assert!(err.to_string().contains("image too large"), "{err}");
    }

    // An ordinary PNG still imports losslessly, including its transparent pixel.
    let mut bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut bytes, 2, 1);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&[255, 0, 0, 255, 0, 0, 255, 0]).unwrap();
    }
    let d = edit::images_to_pdf(&[edit::ImageInput { name: "small.png".into(), bytes }], edit::PageSize::Fit { dpi: Some(72.0) }).unwrap();
    assert!(red(pixel(&d, [0, 0])));
    assert!(white(pixel(&d, [1, 0])));
}

#[test]
fn free_text_font_family_round_trips_and_changes_layout() {
    use reader_ops::edit::{FontSpec, StandardFont};
    use reader_ops::pdf::Obj;

    let times = FontSpec::Standard(StandardFont::TimesRoman);
    let courier = FontSpec::Standard(StandardFont::Courier);
    // Inherited resources, a subset in a nested form, and a second style of the first family.
    let source = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] /Resources << /Font << /A << /Type /Font /Subtype /Type1 /BaseFont /Times-Roman >> >> /XObject << /X 4 0 R >> >> >>".into(),
        "<< /Type /Page /Parent 2 0 R >>".into(),
        "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Resources << /Font << /B << /Type /Font /Subtype /Type1 /BaseFont /ABCDEF+Courier-Bold >> /C << /Type /Font /Subtype /Type1 /BaseFont /Times-Italic >> >> >> /Length 0 >>\nstream\n\nendstream".into(),
    ]);
    assert_eq!(annots::page_font_families(&open(&source), 0), [Some(times.clone()), Some(courier.clone())]);

    // The same narrow letters have progressively longer advances in these three families.
    let text = "iiiiiiiiii";
    let metrics = [None, Some(&times), Some(&courier)].map(|font| {
        let preview = annots::text_box_preview_with_font(text, [0.0, 0.0, 250.0, 40.0], 26.0, font).unwrap();
        assert!(!preview.glyphs.is_empty());
        let fit = annots::text_box_fit_with_font(text, [0.0, 0.0, 54.0, 36.0], 26.0, font).unwrap();
        (preview.width, fit)
    });
    for pair in metrics.windows(2) {
        assert!(pair[0].0 < pair[1].0 && pair[0].1 > pair[1].1, "{metrics:?}");
    }

    let mut fonts = vec![(times, "/TiRo "), (courier, "/Cour ")];
    if std::env::var_os("READER_TEST_SYSTEM_FONTS").is_some()
        && let Some(font) = ["Georgia", "Arial"].map(|name| FontSpec::System(name.into())).into_iter().find(annots::text_box_font_available)
    {
        fonts.push((font, "/Helv "));
    }
    let mut d = open(&edit::blank_pdf(300.0, 400.0));
    for (i, (font, _)) in fonts.iter().enumerate() {
        let y = 20.0 + 50.0 * i as f64;
        let shape = Shape::FreeText { rect: [20.0, y, 280.0, y + 35.0], size: 20.0, align: None, border_color: None, fill_color: None, font: Some(font.clone()), fit: false };
        let markup = Markup { shape, contents: Some("Visible ink".into()), ..Markup::default() };
        let (id, date) = annots::stamp();
        d.apply(Op::AddMarkup { page: 0, markup, id, date }).unwrap();
    }
    let bytes = d.to_bytes(&SaveOptions::default()).unwrap();
    let saved = open(&bytes);
    let doc = Document::from_bytes(bytes, None).unwrap();
    let pixels = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    let boxes = annots::list(&saved, 0).unwrap();
    assert_eq!(boxes.len(), fonts.len());
    for (i, (a, (expected, resource))) in boxes.into_iter().zip(fonts).enumerate() {
        let Shape::FreeText { font, .. } = a.markup.unwrap().shape else { panic!() };
        assert_eq!(font.as_ref(), Some(&expected));
        let dict = saved.get_dict(a.annot).unwrap();
        assert!(matches!(dict.get(b"DA"), Some(Obj::Str(da)) if da.starts_with(resource.as_bytes())));
        if matches!(expected, FontSpec::System(_)) {
            assert!(dict.has(b"ReaderFontFamily"));
            let ap = saved.dget(&dict, b"AP").unwrap();
            let normal = saved.dget(ap.as_dict().unwrap(), b"N").unwrap();
            let res = saved.dget(normal.as_dict().unwrap(), b"Resources").unwrap();
            let faces = saved.dget(res.as_dict().unwrap(), b"Font").unwrap();
            assert!(faces.as_dict().unwrap().iter().any(|(_, face)| saved.resolve(face).as_dict().is_some_and(|f| f.name(b"Subtype") == Some(b"Type0"))));
        } else {
            assert!(!dict.has(b"ReaderFontFamily"));
        }
        let row = pixels.width as usize * 4;
        let y = 20 + 50 * i;
        assert!(pixels.data[y * row..(y + 35) * row].as_chunks::<4>().0.iter().any(|p| p[0] < 160));
    }
}

/// A page's fonts are read once through a resource dictionary that names itself through a form
/// written straight into it (a broken file): the walk ends (it went round for ever).
#[test]
fn page_fonts_end_on_a_resource_cycle() {
    let source = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>".into(),
        "<< /Type /Page /Parent 2 0 R /Resources 4 0 R >>".into(),
        "<< /Font << /A << /Type /Font /Subtype /Type1 /BaseFont /Courier >> >> /XObject << /F << /Subtype /Form /Resources 4 0 R >> >> >>".into(),
    ]);
    assert_eq!(annots::page_font_families(&open(&source), 0), [Some(reader_ops::edit::FontSpec::Standard(reader_ops::edit::StandardFont::Courier))]);
}

/// A text box set in a system family keeps it by name (`/ReaderFontFamily`); opened where that
/// family isn't installed (another computer, the browser build), it's set in its `/DA` font and
/// can still be moved (moving it failed: no font family of that name here).
#[test]
fn free_text_family_missing_here_falls_back_to_its_da_font() {
    use reader_ops::edit::{FontSpec, StandardFont};

    let source = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>".into(),
        "<< /Type /Page /Parent 2 0 R /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /FreeText /Rect [20 300 200 330] /Contents (Words) /DA (/TiRo 12.00 Tf 0 0 0 rg) /ReaderFontFamily (No Such Family Here) /NM (reader-1) /P 3 0 R >>".into(),
    ]);
    let mut d = open(&source);
    let a = annots::list(&d, 0).unwrap().pop().unwrap();
    let mut m = a.markup.clone().unwrap();
    let Shape::FreeText { rect, font, .. } = &mut m.shape else { panic!() };
    assert_eq!(*font, Some(FontSpec::Standard(StandardFont::TimesRoman)));
    rect[0] += 10.0;
    rect[2] += 10.0;
    d.apply(Op::EditMarkup { page: 0, annot: a.annot, markup: m, date: annots::stamp().1 }).unwrap();
}

/// A page turned again after a page was deleted keeps its text box where it shows. The turn was
/// kept on the page list, not on the page, so the box read in the page's earlier frame
/// (at [40 120 160 150] on a page turned back upright) while the saved file had it at [140 250 ..].
#[test]
fn a_page_turned_after_a_delete_keeps_its_text_box_in_place() {
    use reader_ops::edit::{AssembleOptions, PageGeom, Pick};

    let source = pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>".into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 300 400] >>".into(),
        "<< /Type /Page /Parent 2 0 R >>".into(),
        "<< /Type /Page /Parent 2 0 R >>".into(),
    ]);
    let mut d = open(&source);
    d.apply(Op::Rotate { pages: vec![0], degrees: 180, absolute: false }).unwrap();
    let shape = Shape::FreeText { rect: [40.0, 120.0, 160.0, 150.0], size: 12.0, align: None, border_color: None, fill_color: None, font: None, fit: true };
    let markup = Markup { shape, contents: Some("Received with thanks".into()), ..Markup::default() };
    let (id, date) = annots::stamp();
    d.apply(Op::AddMarkup { page: 0, markup, id, date }).unwrap();
    d.apply(Op::SetPages { picks: vec![Pick { source: 0, page: 0, rotate: 0 }], options: AssembleOptions::default() }).unwrap();
    d.apply(Op::Rotate { pages: vec![0], degrees: 180, absolute: false }).unwrap();
    assert_eq!(PageGeom::of(&d, d.page(0).unwrap()).rotate, 0);
    let saved = open(&d.to_bytes(&SaveOptions { new_file: true, ..Default::default() }).unwrap());
    let rect = |d: &EditDoc| annots::list(d, 0).unwrap().pop().unwrap().rect.map(f64::round);
    assert_eq!(rect(&saved), [140.0, 250.0, 260.0, 280.0]);
    assert_eq!(rect(&d), rect(&saved), "the live document reads the box in another place than the saved file");
}
