use super::super::Orientation::{self, Auto, Landscape, Portrait};
use reader_core::{CancelToken, Document, RenderRequest, Size};
use reader_ops::print::{PrintOptions, Sheet, place};

#[test]
fn each_job_starts_fresh_and_the_last_dialog_wins() {
    let tall = [Size::new(200., 300.)];
    let wide = [Size::new(300., 200.)];
    let portrait = Sheet::new(200., 300.);
    let landscape = Sheet::new(300., 200.);
    crate::config::with_test("", || {
        assert_eq!(Orientation::configured(), Auto);
        let first = Orientation::configured().layout(&wide, &[]);
        assert!(first.landscape);
        assert!(!place((300., 200.), &first.sheet(landscape, true)).rotated);
        // Fixed tray vs a deliberate change in the system panel.
        assert!(place((300., 200.), &first.sheet(portrait, false)).rotated);
        assert!(!place((300., 200.), &first.sheet(portrait, true)).rotated);
        let next = Orientation::configured().layout(&tall, &[]);
        assert!(!next.landscape);
        assert!(!place((200., 300.), &next.sheet(landscape, true)).rotated);
        assert!(!Auto.layout(&[Size::new(200., 200.)], &[]).landscape);
    });
    crate::config::with_test("print.auto-orientation = false\n", || {
        assert!(crate::config::problems().is_empty());
        assert_eq!(Orientation::configured(), Portrait);
        assert!(!Orientation::configured().layout(&wide, &[]).sheet(portrait, true).auto_rotate);
        assert!(Auto.layout(&wide, &[]).landscape);
        assert!(Landscape.layout(&tall, &[]).landscape);
        assert_eq!(Orientation::configured(), Portrait);
        Orientation::set_auto(true);
        assert_eq!(Orientation::configured(), Auto);
        assert!(!crate::config::export().contains("auto-orientation"));
    });
}

#[test]
fn mixed_crops_and_quarter_turns_print_once_inside_asymmetric_margins() {
    // Same red mark at the lower left of each crop, on square media. Cover all
    // intrinsic rotations, including rotations that cancel the turn onto paper.
    let mark = "1 0 0 rg 10 20 24 24 re f";
    let pdf = super::pdf(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R 6 0 R 7 0 R 8 0 R] /Count 6 /MediaBox [0 0 400 400] /CropBox [10 20 210 320] >>",
        "<< /Type /Page /Parent 2 0 R /Contents 9 0 R >>",
        "<< /Type /Page /Parent 2 0 R /Contents 9 0 R /Rotate 90 >>",
        "<< /Type /Page /Parent 2 0 R /Contents 9 0 R /Rotate 180 >>",
        "<< /Type /Page /Parent 2 0 R /Contents 9 0 R /Rotate 270 >>",
        "<< /Type /Page /Parent 2 0 R /Contents 9 0 R /CropBox [10 20 310 220] /Rotate 90 >>",
        "<< /Type /Page /Parent 2 0 R /Contents 9 0 R /CropBox [10 20 210 220] >>",
        &format!("<< /Length {} >>\nstream\n{mark}\nendstream", mark.len()),
    ]);
    let sizes = Document::from_bytes(pdf.clone(), None).unwrap().page_sizes();
    assert_eq!(sizes.iter().map(|s| (s.w, s.h)).collect::<Vec<_>>(), [(200., 300.), (300., 200.), (200., 300.), (300., 200.), (200., 300.), (200., 200.)]);
    assert!(Auto.layout(&sizes, &[1, 3]).landscape);
    let doc = reader_ops::edit::open(std::sync::Arc::new(reader_ops::Bytes::Owned(pdf)), None, None).unwrap();
    for mode in [Auto, Portrait, Landscape] {
        let layout = mode.layout(&sizes, &[]);
        assert_eq!(layout.landscape, mode == Landscape);
        let mut paper = if layout.landscape { Sheet::new(300., 200.) } else { Sheet::new(200., 300.) };
        paper.margins = [8., 12., 12., 8.];
        let sheet = layout.sheet(paper, true);
        let mut bytes = Vec::new();
        reader_ops::print::print_to(&doc, &PrintOptions { sheet: Some(sheet), ..PrintOptions::all(6) }, &mut bytes).unwrap();
        let job = Document::from_bytes(bytes, None).unwrap();
        for (i, s) in sizes.iter().enumerate() {
            let p = place((s.w as f64, s.h as f64), &sheet);
            let turn = mode == Auto && matches!(i, 1 | 3);
            assert_eq!(p.rotated, turn);
            let [x, y, w, h] = p.rect;
            assert!(x >= 8. - 1e-8 && y >= 8. - 1e-8);
            assert!((x + w / 2. - (sheet.width / 2. - 2.)).abs() < 1e-8);
            assert!((y + h / 2. - (sheet.height / 2. - 2.)).abs() < 1e-8);
            if mode == Auto {
                assert!((p.scale - 0.9).abs() < 1e-8);
            }
            let bitmap = job.render(&RenderRequest::page(i, 1.), &CancelToken::new()).unwrap();
            let right = matches!(i, 2 | 3);
            let top = matches!(i, 2 | 4) || (i == 1 && !turn) || (i == 3 && turn);
            let px = if right { x + w - 6. } else { x + 6. } as usize;
            let py = (sheet.height - if top { y + h - 6. } else { y + 6. }) as usize;
            let offset = (py * bitmap.width as usize + px) * 4;
            assert_eq!(&bitmap.data[offset..offset + 3], &[255, 0, 0], "{mode:?} page {i}");
        }
    }
}

#[test]
fn incomplete_page_cannot_be_exported_or_spooled() {
    use reader_export::images::{PageImageFormat, render_page_image};
    let content = "q 50 0 0 50 0 0 cm /X Do Q\n".repeat(125);
    let bytes = super::pdf(&[
        "<</Type /Catalog /Pages 2 0 R>>",
        "<</Type /Pages /Kids [3 0 R] /Count 1>>",
        "<</Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources <</XObject <</X 5 0 R>>>>>>",
        &format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<</Type /XObject /Subtype /Image /Width 30000 /Height 30000 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode /Length 1>>\nstream\na\nendstream",
    ]);
    let doc = Document::from_bytes(bytes.clone(), None).unwrap();
    let cancel = CancelToken::new();
    assert!(doc.render(&RenderRequest::page(0, 1.), &cancel).unwrap().truncated);
    for fmt in [PageImageFormat::Png, PageImageFormat::Jpeg] {
        let err = render_page_image(&doc, 0, 72., None, fmt, 90, &cancel).unwrap_err();
        assert_eq!(err.kind, reader_core::ErrorKind::IncompleteRender);
    }
    let edit = reader_ops::edit::open(std::sync::Arc::new(reader_ops::Bytes::Owned(bytes)), None, None).unwrap();
    let options = PrintOptions { as_image: Some(72.), ..PrintOptions::all(1) };
    let mut spool = Vec::new();
    let err = reader_ops::print::print_to(&edit, &options, &mut spool).unwrap_err();
    assert_eq!(err.kind, reader_core::ErrorKind::IncompleteRender);
    assert!(spool.is_empty());
}
