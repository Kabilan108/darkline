//! Transparency and clipping bugs from pdf.js's test files, rebuilt here: a knockout group's
//! elements blended where they overlap instead of the later knocking out the earlier, nested
//! groups and soft masks too (knockout_nested.pdf and others, #463), and a Multiply in a
//! non-isolated group multiplied with nothing (knockout_blend_multiply.pdf); a text clip (`7 Tr`)
//! whose glyphs have no outline, as a recursive composite glyph hasn't, was dropped and the fill
//! after it covered the page (recursiveCompositGlyf.pdf, #465); and a small image with a huge
//! 1-bit soft mask drawn many times, its mask decoded for every draw (issue16263.pdf, #468: a
//! slide's 40 arrows took 0.9 s), which must still draw each mask at its own size. A luminosity
//! mask whose group has no `/CS` was dropped (#643), and images placed edge to edge showed a light
//! line at each join inside a pixel, worse with each clipped to its own rectangle (#642). An
//! enlarged image with `/Interpolate` whose soft mask had none drew the mask's shapes jagged (#660).

use reader_core::display::Sink;
use reader_core::display::vello_cpu::kurbo::{Affine, BezPath, Rect, Stroke};
use reader_core::display::vello_cpu::peniko::{BlendMode, Fill, ImageQuality};
use reader_core::display::vello_cpu::{ImageSource, PaintType, Pixmap, Tint};
use reader_core::{Bitmap, CancelToken, Document, PixelRect, RenderRequest};
use std::sync::Arc;

fn pdf(objs: &[Vec<u8>]) -> Vec<u8> {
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
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

fn obj(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut v = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    v.extend_from_slice(data);
    v.extend_from_slice(b"\nendstream");
    v
}

/// A 200 x 160 page with `resources`, drawing `content`; `extra` are objects 5 on.
fn page(resources: &str, content: &str, extra: Vec<Vec<u8>>) -> Vec<u8> {
    let mut objs = vec![
        obj("<< /Type /Catalog /Pages 2 0 R >>"),
        obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        obj(&format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 160] /Resources << {resources} >> /Contents 4 0 R >>")),
        stream("", content.as_bytes()),
    ];
    objs.extend(extra);
    pdf(&objs)
}

/// A form XObject the size of the page, a transparency group with these `/I` and `/K`.
fn group(isolated: bool, knockout: bool, resources: &str, content: &str) -> Vec<u8> {
    stream(
        &format!("/Type /XObject /Subtype /Form /BBox [0 0 200 160] /Resources << {resources} >> /Group << /S /Transparency /CS /DeviceRGB /I {isolated} /K {knockout} >>"),
        content.as_bytes(),
    )
}

fn render(bytes: Vec<u8>) -> Bitmap {
    let doc = Document::from_bytes(bytes, None).unwrap();
    doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap()
}

/// The colour at (x, y) in PDF points from the bottom left (the bitmap is the page at 1x).
fn px(b: &Bitmap, x: u32, y: u32) -> [u8; 3] {
    let i = (((b.height - 1 - y) * b.width + x) * 4) as usize;
    [b.data[i], b.data[i + 1], b.data[i + 2]]
}

fn near(got: [u8; 3], want: [u8; 3]) -> bool {
    got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 3)
}

const RED: [u8; 3] = [255, 0, 0];
/// Blue at half opacity over white paper.
const LIGHT_BLUE: [u8; 3] = [127, 127, 255];

/// Red at x 20..120 and half-opaque blue at x 70..170, both y 30..110, in a knockout group: where
/// they overlap (x 95) only the blue shows, over the paper. `blue` draws the blue.
fn knockout(blue_resources: &str, blue: &str, extra: Vec<Vec<u8>>) {
    let mut objs = vec![group(true, true, blue_resources, &format!("1 0 0 rg 20 30 100 80 re f\n{blue}"))];
    objs.extend(extra);
    let b = render(page("/XObject << /G 5 0 R >>", "/G Do", objs));
    assert!(near(px(&b, 45, 70), RED), "red alone: {:?}", px(&b, 45, 70));
    assert!(near(px(&b, 95, 70), LIGHT_BLUE), "the overlap knocked out: {:?}", px(&b, 95, 70));
    assert!(near(px(&b, 145, 70), LIGHT_BLUE), "blue alone: {:?}", px(&b, 145, 70));
}

#[test]
fn a_nested_knockout_group_knocks_out_the_elements_before_it() {
    // knockout_nested.pdf: the blue in a knockout group of its own.
    knockout(
        "/XObject << /C 6 0 R >>",
        "/C Do",
        vec![group(true, true, "/ExtGState << /Half << /ca 0.5 >> >>", "/Half gs 0 0 1 rg 70 30 100 80 re f")],
    );
}

#[test]
fn a_group_at_half_opacity_in_a_knockout_group_knocks_out_as_one() {
    // knockout_nested_group_alpha.pdf: an isolated, non-knockout group drawn at `ca` 0.5.
    knockout(
        "/XObject << /C 6 0 R >> /ExtGState << /Half << /ca 0.5 /CA 0.5 >> >>",
        "/Half gs /C Do",
        vec![group(true, false, "", "0 0 1 rg 70 30 100 80 re f")],
    );
}

#[test]
fn a_soft_masked_element_of_a_knockout_group_knocks_out_by_its_shape() {
    // knockout_smask.pdf: the blue's opacity is a luminosity soft mask of 50% grey; it clears the
    // red under all of it.
    knockout(
        "/ExtGState << /SM << /SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0] >> >> >>",
        "/SM gs 0 0 1 rg 70 30 100 80 re f",
        vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 200 160] /Group << /S /Transparency /CS /DeviceGray >>",
            b"0.5 g 0 0 200 160 re f",
        )],
    );
}

#[test]
fn a_blend_in_a_non_isolated_group_blends_with_what_is_under_the_group() {
    // knockout_blend_multiply.pdf: cyan multiplied with the page's yellow is green.
    let blend = group(false, true, "/ExtGState << /M << /BM /Multiply >> >>", "/M gs 0 1 1 rg 40 30 120 100 re f");
    let b = render(page("/XObject << /G 5 0 R >>", "1 1 0 rg 0 0 200 160 re f /G Do", vec![blend]));
    assert!(near(px(&b, 100, 80), [0, 255, 0]), "multiplied: {:?}", px(&b, 100, 80));
    assert!(near(px(&b, 10, 10), [255, 255, 0]), "the yellow around it: {:?}", px(&b, 10, 10));
}

#[test]
fn glyphs_in_a_knockout_group_knock_out_by_their_outlines_only() {
    // Text over the red: inside the letters only the text (half-opaque blue), around them the red.
    let text = group(
        true,
        true,
        "/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> /ExtGState << /Half << /ca 0.5 >> >>",
        "1 0 0 rg 0 0 200 160 re f /Half gs 0 0 1 rg BT /F1 120 Tf 20 30 Td (I) Tj ET",
    );
    let b = render(page("/XObject << /G 5 0 R >>", "/G Do", vec![text]));
    // Helvetica's I: x 20 + 0.112 .. 0.209 em of 120 points.
    assert!(near(px(&b, 39, 60), LIGHT_BLUE), "inside the I: {:?}", px(&b, 39, 60));
    assert!(near(px(&b, 60, 60), RED), "beside it: {:?}", px(&b, 60, 60));
}

#[test]
fn a_shading_and_a_soft_masked_image_knock_out_by_their_own_shapes() {
    // A shading's shape is where it paints (blue at x 140..180, not the red), not the box `sh`
    // fills.
    let shading = "/Shading << /Sh << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [140 0 180 0] /Function << /FunctionType 2 /Domain [0 1] /C0 [0 0 1] /C1 [0 0 1] /N 1 >> >> >>";
    let b = render(page("/XObject << /G 5 0 R >>", "/G Do", vec![group(true, true, shading, "1 0 0 rg 20 30 100 80 re f /Sh sh")]));
    assert!(near(px(&b, 45, 70), RED), "red beside the shading: {:?}", px(&b, 45, 70));
    assert!(near(px(&b, 160, 70), [0, 0, 255]), "the shading: {:?}", px(&b, 160, 70));
    // An image's soft mask is its opacity: its square knocks out, and blue at half shows.
    let image = stream("/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask 7 0 R", &[0, 0, 255].repeat(4));
    let mask = stream("/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceGray /BitsPerComponent 8", &[128; 4]);
    knockout("/XObject << /Im 6 0 R >>", "q 100 0 0 80 70 30 cm /Im Do Q", vec![image, mask]);
}

/// Big-endian fields: each value in as many bytes as `widths` says.
fn fields(out: &mut Vec<u8>, values: &[u32], widths: &[usize]) {
    for (v, w) in values.iter().zip(widths) {
        out.extend_from_slice(&v.to_be_bytes()[4 - w..]);
    }
}

/// A TrueType font whose `h` (glyph 1) is a composite glyph made of itself, as
/// recursiveCompositGlyf.pdf's is: it has no outline.
fn recursive_font() -> Vec<u8> {
    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = Vec::new();
    let mut head = Vec::new();
    // version, revision, checksum adjustment, magic, flags, units per em, created, modified,
    // box, mac style, smallest size, direction, short loca, glyph format.
    fields(&mut head, &[0x10000, 0x10000, 0, 0x5F0F_3CF5, 0, 1000, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0], &[4, 4, 4, 4, 2, 2, 4, 4, 4, 4, 2, 2, 2, 2, 2, 2, 2, 2, 2]);
    tables.push((b"head", head));
    let mut hhea = Vec::new();
    fields(&mut hhea, &[0x10000, 800, 0xFF38, 0, 600, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 2], &[4, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2]);
    tables.push((b"hhea", hhea));
    let mut maxp = Vec::new();
    fields(&mut maxp, &[0x10000, 2], &[4, 2]);
    maxp.resize(32, 0);
    tables.push((b"maxp", maxp));
    tables.push((b"hmtx", [0x02, 0x58, 0, 0].repeat(2)));
    // Glyph 0 empty, glyph 1 at 0..16: one component, glyph 1 itself at (0, 0).
    let mut glyf = Vec::new();
    fields(&mut glyf, &[0xFFFF, 0, 0, 500, 700, 0x0002, 1, 0, 0], &[2, 2, 2, 2, 2, 2, 2, 1, 1]);
    let mut loca = Vec::new();
    fields(&mut loca, &[0, 0, glyf.len() as u32 / 2], &[2, 2, 2]);
    tables.push((b"loca", loca));
    tables.push((b"glyf", glyf));
    // Windows Unicode BMP, format 4: `h` to glyph 1.
    let mut cmap = Vec::new();
    fields(&mut cmap, &[0, 1, 3, 1, 12], &[2, 2, 2, 2, 4]);
    fields(&mut cmap, &[4, 32, 0, 4, 4, 1, 0, 0x68, 0xFFFF, 0, 0x68, 0xFFFF, (1 + 0x10000 - 0x68) & 0xFFFF, 1, 0, 0], &[2; 16]);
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

fn text_clip(content: &str) -> Bitmap {
    let font = recursive_font();
    render(page(
        "/Font << /F1 5 0 R >>",
        content,
        vec![
            obj("<< /Type /Font /Subtype /TrueType /BaseFont /TestRecursiveFont /FirstChar 104 /LastChar 104 /Widths [600] /Encoding /WinAnsiEncoding /FontDescriptor 6 0 R >>"),
            obj("<< /Type /FontDescriptor /FontName /TestRecursiveFont /Flags 32 /FontBBox [0 0 500 700] /ItalicAngle 0 /Ascent 800 /Descent -200 /CapHeight 700 /StemV 80 /FontFile2 7 0 R >>"),
            stream(&format!("/Length1 {}", font.len()), &font),
        ],
    ))
}

#[test]
fn a_text_clip_of_glyphs_without_outlines_clips_everything_away() {
    let b = text_clip("BT /F1 70 Tf 7 Tr 20 60 Td (hhh) Tj ET 1 0 0 rg 0 0 200 160 re f");
    assert!(b.data.chunks(4).all(|p| p[..3] == [255, 255, 255]), "the red fill shows: {:?}", px(&b, 100, 80));
    // The clip ends with the state it was set in.
    let b = text_clip("q BT /F1 70 Tf 7 Tr 20 60 Td (hhh) Tj ET Q 1 0 0 rg 0 0 200 160 re f");
    assert!(near(px(&b, 100, 80), RED), "after Q: {:?}", px(&b, 100, 80));
}

/// A 2 x 2 white image with a `width` x `height` 1-bit soft mask whose left `set` columns are
/// set: drawn where its mask is.
fn masked_image(width: u32, height: u32, set: u32) -> (Vec<u8>, Vec<u8>) {
    let row_bytes = width.div_ceil(8) as usize;
    let mut row = vec![0u8; row_bytes];
    for x in 0..set as usize {
        row[x / 8] |= 0x80 >> (x % 8);
    }
    let mask = stream(&format!("/Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceGray /BitsPerComponent 1"), &row.repeat(height as usize));
    let image = stream("/Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask 7 0 R", &[255; 12]);
    (image, mask)
}

#[test]
fn an_image_drawn_again_keeps_its_soft_mask_at_each_size() {
    // A 2048 x 256 mask, its left quarter set, drawn 40 times at 40 x 10 points (the decoded
    // mask is kept for the draws after the first two), then at 160 x 40 (decoded again, at that
    // size), over black: white only where the mask is.
    let (image, mask) = masked_image(2048, 256, 512);
    let small: String = (0..40).map(|i| format!("q 40 0 0 10 {} {} cm /Im Do Q ", (i % 4) * 40, (i / 4) * 10)).collect();
    let content = format!("0 g 0 0 200 160 re f {small} q 160 0 0 40 0 110 cm /Im Do Q");
    let b = render(page("/XObject << /Im 6 0 R >>", &content, vec![obj("null"), image, mask]));
    for (x, y) in [(4, 5), (124, 95), (20, 130)] {
        assert!(near(px(&b, x, y), [255; 3]), "inside the mask at ({x}, {y}): {:?}", px(&b, x, y));
    }
    for (x, y) in [(30, 5), (154, 95), (100, 130)] {
        assert!(near(px(&b, x, y), [0; 3]), "outside the mask at ({x}, {y}): {:?}", px(&b, x, y));
    }
}

// A one-source-pixel diagram rule. At 300 dpi these placements cover exactly 480
// columns / 792 rows. An extra resampled column or row splits the rule at the centre.
#[test]
fn image_reduction_at_fractional_display_scales_keeps_the_middle_rule() {
    for (scale, w, h, matrix, line) in [
        (1.25, 1600, 40, "384 0 0 8 -112 76", 801),
        (1.5, 40, 2200, "8 0 0 528 76 -184", 1101),
    ] {
        let mut data = vec![255; w * h];
        for i in 0..w.min(h) {
            data[if w > h { i * w + line } else { line * w + i }] = 0;
        }
        let image = stream(&format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8 /Interpolate true"), &data);
        let doc = Document::from_bytes(page("/XObject << /Im 5 0 R >>", &format!("{matrix} cm /Im Do"), vec![image]), None).unwrap();
        let b = doc.render(&RenderRequest::page(0, scale), &CancelToken::new()).unwrap();
        let mid = (80.0 * scale) as usize;
        let ink = 255 - b.data[4 * (mid * b.width as usize + mid)];
        assert!(ink >= 70, "middle rule at {scale}x: {ink}");
    }
}

#[test]
fn image_reduction_preserves_fine_rules_at_fractional_origins_and_extents() {
    for (width, x, line, interpolate, column) in [(32.0, 0.5, 63, true, 16), (31.22, 0.0, 82, false, 20)] {
        let mut data = vec![255; 128 * 32 * 3];
        for row in data.as_chunks_mut::<{ 128 * 3 }>().0 {
            row[line * 3..line * 3 + 3].fill(0);
        }
        let image = stream(&format!("/Type /XObject /Subtype /Image /Width 128 /Height 32 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Interpolate {interpolate}"), &data);
        let b = render(page("/XObject << /Im 5 0 R >>", &format!("{width} 0 0 8 {x} 40 cm /Im Do"), vec![image]));
        // At the half-pixel origin the ink should be concentrated in one
        // column. At the fractional width the rule straddles two columns.
        let ink = u16::from(255 - px(&b, column, 44)[0]);
        let ink = if interpolate { ink } else { ink + u16::from(255 - px(&b, column - 1, 44)[0]) };
        assert!(ink >= 50, "rule in a {width}-pixel image: {ink}");
    }
}

/// The image paints a display list sets: each pixmap with the quality it's sampled at.
#[derive(Default)]
struct Images(Vec<(ImageQuality, Arc<Pixmap>)>);

impl Sink for Images {
    fn set_paint(&mut self, p: &PaintType) {
        if let PaintType::Image(i) = p
            && let ImageSource::Pixmap(pixmap) = &i.image
        {
            self.0.push((i.sampler.quality, pixmap.clone()));
        }
    }
    fn set_transform(&mut self, _: Affine) {}
    fn set_fill_rule(&mut self, _: Fill) {}
    fn set_paint_transform(&mut self, _: Affine) {}
    fn set_stroke(&mut self, _: &Stroke) {}
    fn set_blend_mode(&mut self, _: BlendMode) {}
    fn set_tint(&mut self, _: Option<Tint>) {}
    fn set_aliasing_threshold(&mut self, _: Option<u8>) {}
    fn reset_state(&mut self) {}
    fn fill_path(&mut self, _: &BezPath) {}
    fn stroke_path(&mut self, _: &BezPath) {}
    fn fill_rect(&mut self, _: &Rect) {}
    fn push_clip_path(&mut self, _: &BezPath) {}
    fn push_clip_rect(&mut self, _: &Rect) {}
    fn pop_clip(&mut self) {}
    fn push_layer(&mut self, _: Option<&BezPath>, _: Option<BlendMode>, _: Option<f32>) {}
    fn pop_layer(&mut self) {}
}

// #505: with a soft mask the same reduction was resized to whole pixels and then filtered again
// where it was drawn, spreading the rule over two columns. It goes on the device grid as the
// opaque image does, drawn 1:1 from premultiplied pixels that never exceed their alpha.
#[test]
fn a_soft_masked_image_reduction_stays_sharp_and_premultiplied() {
    let mut data = vec![255; 128 * 32 * 3];
    for row in data.as_chunks_mut::<{ 128 * 3 }>().0 {
        row[63 * 3..64 * 3].fill(0);
    }
    // White fading in over the left quarter, opaque at the rule.
    let alpha: Vec<u8> = (0..128 * 32).map(|i| (i % 128 * 8).min(255) as u8).collect();
    let image = stream("/Type /XObject /Subtype /Image /Width 128 /Height 32 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Interpolate true /SMask 6 0 R", &data);
    let mask = stream("/Type /XObject /Subtype /Image /Width 128 /Height 32 /ColorSpace /DeviceGray /BitsPerComponent 8 /Interpolate true", &alpha);
    let doc = Document::from_bytes(page("/XObject << /Im 5 0 R >>", "32 0 0 8 0.5 40 cm /Im Do", vec![image, mask]), None).unwrap();
    let b = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    let ink = 255 - px(&b, 16, 44)[0];
    assert!(ink >= 50, "rule under a soft mask: {ink}");

    let mut images = Images::default();
    doc.display_list(0, 1.0, Default::default()).unwrap().replay(&mut images, None);
    let [(quality, pixmap)] = &images.0[..] else { panic!("{} image paints", images.0.len()) };
    assert_eq!(*quality, ImageQuality::Low, "drawn 1:1");
    let pixels = pixmap.data_as_u8_slice().as_chunks::<4>().0;
    assert!(pixels.iter().all(|&[r, g, b, a]| r <= a && g <= a && b <= a), "colour above alpha");
    assert!(pixels.iter().any(|p| p[3] > 0 && p[3] < 255), "no partial alpha");
}

#[test]
fn image_reduction_handles_bilevel_cmyk_and_masked_edges() {
    let image = |dict: &str, data: &[u8]| stream(&format!("/Type /XObject /Subtype /Image /Width 32 /Height 32 {dict}"), data);
    let gray = image("/ColorSpace /DeviceGray /BitsPerComponent 1", &[0, 0, 255, 255].repeat(32));
    let cmyk = image("/ColorSpace /DeviceCMYK /BitsPerComponent 8", &[255, 0, 0, 0].repeat(1024));
    // The transparent blue half must not leak into the half-opaque red.
    let colors = [[255, 0, 0].repeat(16), [0, 0, 255].repeat(16)].concat().repeat(32);
    let red = image("/ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask 8 0 R", &colors);
    let mask = image("/ColorSpace /DeviceGray /BitsPerComponent 8", &[[128; 16], [0; 16]].concat().repeat(32));
    let b = render(page(
        "/XObject << /G 5 0 R /C 6 0 R /R 7 0 R >>",
        "q 8 0 0 8 10.25 40 cm /G Do Q q 8 0 0 8 20.25 40 cm /C Do Q q 8 0 0 8 30.25 40 cm /R Do Q q 0 64 -64 0 140 40 cm /G Do Q",
        vec![gray, cmyk, red, mask],
    ));
    assert_eq!(px(&b, 11, 44), [0; 3]);
    assert_eq!(px(&b, 16, 44), [255; 3]);
    let cyan = px(&b, 24, 44);
    assert!(cyan[2] > cyan[0] && cyan[1] > cyan[0]);
    assert!(near(px(&b, 32, 44), [255, 127, 127]));
    assert_eq!(px(&b, 36, 44), [255; 3]);
    for x in 30..38 {
        let [r, g, b] = px(&b, x, 44);
        assert_eq!(r, 255);
        assert_eq!(g, b);
    }
    assert_eq!(px(&b, 100, 50), [0; 3]);
    assert_eq!(px(&b, 100, 90), [255; 3]);
}

#[test]
fn a_translated_luminosity_mask_keeps_its_background_outside_the_group() {
    let mask = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 30 40] /Matrix [1 0 0 1 10 0] /Group << /S /Transparency /CS /DeviceGray >> /Resources << >>",
        b"1 g 0 0 30 40 re f",
    );
    let b = render(page(
        "/ExtGState << /M << /SMask << /S /Luminosity /BC [0.25] /G 5 0 R >> >> >>",
        "q 1 0 0 1 70 60 cm /M gs 0 0 100 100 re W n 1 0 0 rg 0 0 100 100 re f Q",
        vec![mask],
    ));
    assert!(near(px(&b, 90, 80), RED));
    assert!(near(px(&b, 75, 80), [255, 191, 191]));
    assert!(near(px(&b, 130, 80), [255, 191, 191]));
    assert_eq!(px(&b, 65, 80), [255; 3]);
}

#[test]
fn a_subpixel_stencil_keeps_phase_holes_and_the_backdrop() {
    // Period 3/4 px; the hole leaves the first and last quarters of each
    // period painted. Three adjacent pixels see 9/16, 6/16, 9/16 red.
    let pattern = stream(
        "/Type /Pattern /PatternType 1 /PaintType 2 /TilingType 2 /BBox [0 0 4 4] /XStep 4 /YStep 4 /Matrix [0.1875 0 0 0.125 0 0] /Resources << >>",
        b"0 0 4 4 re 1 0 2 4 re f*",
    );
    let b = render(page(
        "/ColorSpace << /C [/Pattern /DeviceRGB] >> /Pattern << /P 5 0 R >>",
        "0 0 1 rg 0 0 200 160 re f /C cs 1 0 0 /P scn 0 0 200 160 re 60 40 80 80 re f*",
        vec![pattern],
    ));
    assert!(near(px(&b, 0, 80), [143, 0, 112]));
    assert!(near(px(&b, 1, 80), [96, 0, 159]));
    assert!(near(px(&b, 2, 80), [143, 0, 112]));
    assert_eq!(px(&b, 80, 80), [0, 0, 255]);
}

#[test]
fn isolated_reuse_separates_inherited_ink_and_composites_each_placement() {
    let tile = stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 20 20] /Group << /S /Transparency /I true >> /Resources << >>",
        b"0 0 20 20 re f",
    );
    let b = render(page(
        "/XObject << /F 5 0 R >> /ExtGState << /D << /BM /Difference >> >>",
        "1 g 0 0 200 160 re f 1 0 0 rg /F Do 1 0 0 1 30 0 cm /F Do 1 0 0 1 30 0 cm q /D gs /F Do Q \
         1 0 0 1 30 0 cm 0 0 1 rg /F Do 1 0 0 1 30 0 cm 1 0 0 rg 0 0 10 20 re W n /F Do",
        vec![tile],
    ));
    assert!(near(px(&b, 40, 10), RED));
    assert!(near(px(&b, 70, 10), [0, 255, 255]));
    assert!(near(px(&b, 100, 10), [0, 0, 255]));
    assert!(near(px(&b, 125, 10), RED));
    assert!(near(px(&b, 135, 10), [255; 3]));
}

#[test]
fn a_sheared_subpixel_cell_integrates_both_partial_periods() {
    // In the first pixel the red spans have total width 5/8 - y/2 from
    // y=0 to 1/4, then 3/8 from y=1/2 to 3/4. Their area is 15/64.
    let pattern = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2 /BBox [0 0 1 1] /XStep 1 /YStep 1 /Matrix [0.75 0 0.25 0.5 0 0] /Resources << >>",
        b"1 0 0 rg 0 0 0.5 0.5 re f",
    );
    let parent = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2 /BBox [0 0 12 12] /XStep 12 /YStep 12 /Resources << /Pattern << /S 6 0 R >> >>",
        b"/Pattern cs /S scn 0 0 12 12 re f",
    );
    let b = render(page(
        "/Pattern << /P 5 0 R >>",
        "0 0 1 rg 0 0 200 160 re f /Pattern cs /P scn 0 0 200 160 re f",
        vec![parent, pattern],
    ));
    assert!(near(px(&b, 0, 0), [60, 0, 195]));
    assert!(near(px(&b, 1, 0), [72, 0, 183]));
}

#[test]
fn a_tiny_parent_period_samples_only_its_window_of_the_child() {
    let parent = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2 /BBox [0 0 1 1] /XStep 1 /YStep 1 /Resources << /Pattern << /S 6 0 R >> >>",
        b"/Pattern cs /S scn 0 0 1 1 re f",
    );
    let child = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2 /BBox [0 0 100 100] /XStep 100 /YStep 100 /Resources << >>",
        b"1 0 0 rg 0 0 1 1 re f",
    );
    let b = render(page("/Pattern << /P 5 0 R >>", "/Pattern cs /P scn 0 0 200 160 re f", vec![parent, child]));
    assert!(near(px(&b, 90, 90), RED));
}

#[test]
fn a_diagonal_cell_clip_through_a_corner_still_clips_the_child_to_a_triangle() {
    let parent = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2 /BBox [0 -1000 80 1000] /XStep 1000 /YStep 2000 /Matrix [1 -1 1 1 0 160] /Resources << /Pattern << /S 6 0 R >> >>",
        b"/Pattern cs /S scn 0 -1000 80 2000 re f",
    );
    let child = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2 /BBox [0 0 1 1] /XStep 1 /YStep 1 /Matrix [0.5 0 0 0.5 0 0] /Resources << >>",
        b"1 0 0 rg 0 0 1 1 re f",
    );
    let b = render(page("/Pattern << /P 5 0 R >>", "/Pattern cs /P scn 0 0 200 160 re f", vec![parent, child]));
    assert!(near(px(&b, 10, 150), RED));
    assert_eq!(px(&b, 150, 10), [255; 3]);
}

#[test]
fn an_optional_full_size_pattern_texture_cannot_discard_a_compact_display_list() {
    // At 40x the fill spans 8000 x 6400 pixels, but the diagonal only needs
    // a ten-pixel texture. Trying the area integrator must not cancel recording.
    let pattern = stream(
        "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2 /BBox [0 0 10 10] /XStep 10 /YStep 10 /Matrix [0.024 0 0 0.024 0 0] /Resources << >>",
        b"0 0 m 10 10 l S",
    );
    let bytes = page("/Pattern << /P 5 0 R >>", "/Pattern cs /P scn 0 0 200 160 re f", vec![pattern]);
    let doc = Document::from_bytes(bytes, None).unwrap();
    assert!(doc.display_list(0, 40., Default::default()).is_some());
}

#[test]
fn a_zero_length_stroke_paints_only_a_round_cap() {
    let b = render(page("", "1 0 0 RG 20 w 0 J 40 80 m 40 80 l S 1 J 100 80 m 100 80 l S 2 J 160 80 m 160 80 l S", vec![]));
    assert_eq!(px(&b, 40, 80), [255; 3]);
    assert_eq!(px(&b, 100, 80), RED);
    assert_eq!(px(&b, 108, 88), [255; 3]);
    assert_eq!(px(&b, 160, 80), [255; 3]);
}

/// The same red bar twice under a soft mask fading from left to right: the upper mask's group
/// has `/CS`, the lower one's has none (`lower_bc` its `/BC`, if any). The shading is clipped to
/// x 0..150, so the backdrop shows right of it.
fn faded_bars(lower_bc: &str) -> Vec<u8> {
    let group = |cs: &str| {
        stream(
            &format!("/Type /XObject /Subtype /Form /BBox [0 0 200 160] /Group << /S /Transparency {cs} >> /Resources << /Shading << /S 7 0 R >> >>"),
            b"0 0 150 160 re W n /S sh",
        )
    };
    page(
        "/ExtGState << /A 5 0 R /B 6 0 R >>",
        "q /A gs 1 0 0 rg 10 100 180 40 re f Q q /B gs 1 0 0 rg 10 20 180 40 re f Q",
        vec![
            obj("<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G 8 0 R >> >>"),
            obj(&format!("<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G 9 0 R {lower_bc} >> >>")),
            obj("<< /ShadingType 2 /ColorSpace /DeviceGray /Coords [10 0 150 0] /Extend [true true] /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >>"),
            group("/CS /DeviceGray"),
            group(""),
        ],
    )
}

// #643: a luminosity mask whose group has no /CS (required, but published files leave it out)
// was dropped, so its fade drew solid. /CS only says how to read /BC: without it /BC's
// component count picks the space (three: RGB), and without /BC the backdrop is black.
#[test]
fn a_luminosity_mask_without_a_colour_space_still_fades() {
    let b = render(faded_bars(""));
    for x in [20, 45, 80, 115, 140] {
        assert!(near(px(&b, x, 40), px(&b, x, 120)), "at x {x}: lower {:?}, upper {:?}", px(&b, x, 40), px(&b, x, 120));
    }
    assert!(near(px(&b, 80, 40), [255, 127, 127]), "half way: {:?}", px(&b, 80, 40));
    // Right of the shading: the black backdrop hides the bar.
    assert_eq!(px(&b, 170, 40), [255; 3]);
    // A white /BC in RGB shows it there instead.
    let b = render(faded_bars("/BC [1 1 1]"));
    assert!(near(px(&b, 80, 40), [255, 127, 127]), "half way: {:?}", px(&b, 80, 40));
    assert!(near(px(&b, 170, 40), RED), "white backdrop: {:?}", px(&b, 170, 40));
}

/// Four `side` x `side` gray-48 images placed edge to edge at x = 20 + 40.3 i, above (y 95..135)
/// the same four each clipped to its own rectangle (y 15..55), as figures made of panels are.
fn touching_images(side: usize) -> Vec<u8> {
    let image = stream(&format!("/Type /XObject /Subtype /Image /Width {side} /Height {side} /ColorSpace /DeviceGray /BitsPerComponent 8"), &vec![48; side * side]);
    let content: String = (0..4)
        .map(|i| {
            let x = 20.0 + 40.3 * f64::from(i);
            format!("q 40.3 0 0 40 {x:.1} 95 cm /I Do Q q {x:.1} 15 40.3 40 re W n 40.3 0 0 40 {x:.1} 15 cm /I Do Q\n")
        })
        .collect();
    page("/XObject << /I 5 0 R >>", &content, vec![image])
}

/// The lightest gray inside both rows of `touching_images` drawn at `scale` (48 where no join
/// shows; `data` is RGBA, `width` pixels wide).
fn lightest_join(data: &[u8], width: usize, scale: f64) -> u8 {
    let (x0, x1) = ((20.0 * scale).ceil() as usize + 1, (181.2 * scale).floor() as usize - 1);
    let mut lightest = 0;
    for (top, bottom) in [(25.0, 65.0), (105.0, 145.0)] {
        for y in (top * scale).ceil() as usize + 1..(bottom * scale).floor() as usize - 1 {
            for x in x0..x1 {
                lightest = lightest.max(data[4 * (y * width + x)]);
            }
        }
    }
    lightest
}

// #642: where a join fell inside a pixel, each side covered only its part of it and paper showed
// through: with each image clipped to its own rectangle on the CPU, and on the GPU (whose image
// edges were antialiased too) also without. Reduced (200 px) and enlarged (2 px) images, the
// page and its tiles; the GPU's scenes in reader-render-gpu's tests.
#[test]
fn images_placed_edge_to_edge_leave_no_light_line_where_they_meet() {
    for side in [200, 2] {
        let doc = Document::from_bytes(touching_images(side), None).unwrap();
        for scale in [1.0, 1.3333, 1.64, 2.58] {
            let req = RenderRequest::page(0, scale);
            let b = doc.render(&req, &CancelToken::new()).unwrap();
            let page = lightest_join(&b.data, b.width as usize, f64::from(scale));
            assert_eq!(page, 48, "{side} px images at {scale}x: a join shows {page}");
            // In 96-pixel tiles from the display list, as the views draw.
            let mut tiled = vec![0; b.data.len()];
            for ty in (0..b.height).step_by(96) {
                for tx in (0..b.width).step_by(96) {
                    let (w, h) = (96.min(b.width - tx), 96.min(b.height - ty));
                    let t = doc.render(&req.region(PixelRect { x: tx, y: ty, w, h }), &CancelToken::new()).unwrap();
                    for row in 0..h {
                        let at = 4 * ((ty + row) * b.width + tx) as usize;
                        tiled[at..at + 4 * w as usize].copy_from_slice(&t.data[4 * (row * t.width) as usize..][..4 * w as usize]);
                    }
                }
            }
            let tiles = lightest_join(&tiled, b.width as usize, f64::from(scale));
            assert_eq!(tiles, 48, "{side} px images at {scale}x in tiles: a join shows {tiles}");
        }
    }
}

/// A 60 x 40 soft mask holding a ring and five bars 1.6 mask pixels thick, each pixel its
/// coverage, as hex: the picture of #660.
fn ring_and_bars() -> String {
    let mut hex = String::new();
    for y in 0..40 {
        for x in 0..60 {
            let mut covered = 0;
            for j in 0..8 {
                for i in 0..8 {
                    let (u, v) = (f64::from(x) + (f64::from(i) + 0.5) / 8.0, f64::from(y) + (f64::from(j) + 0.5) / 8.0);
                    let r = (u - 18.0).hypot(v - 20.0);
                    if (12.0..15.0).contains(&r) || (u > 38.0 && u < 58.0 && v > 4.0 && v < 36.0 && (v - 4.0) % 7.0 < 1.6) {
                        covered += 1;
                    }
                }
            }
            hex += &format!("{:02x}", (covered * 255 + 32) / 64);
        }
    }
    hex + ">"
}

/// A black `side` x `side * 2 / 3` image with `/Interpolate true` drawn 75 x 50 pt twice, at x 15.3
/// and 105.3, y 50: its soft mask (`ring_and_bars`) has no `/Interpolate` on the left and
/// `/Interpolate true` on the right.
fn masked_pictures(side: usize) -> Vec<u8> {
    let (w, h) = (side, side * 2 / 3);
    let image = |mask: u32| stream(&format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceGray /BitsPerComponent 8 /Interpolate true /SMask {mask} 0 R"), &vec![0; w * h]);
    let mask = |extra: &str| stream(&format!("/Type /XObject /Subtype /Image /Width 60 /Height 40 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /ASCIIHexDecode {extra}"), ring_and_bars().as_bytes());
    page(
        "/XObject << /A 5 0 R /B 6 0 R >>",
        "q 75 0 0 50 15.3 50 cm /A Do Q q 75 0 0 50 105.3 50 cm /B Do Q",
        vec![image(7), image(8), mask(""), mask("/Interpolate true")],
    )
}

// #660: an image with /Interpolate true whose soft mask has none was enlarged smoothly and its mask
// with nearest-neighbour, which drew some mask rows twice: 2 pt bars at 1.25x came out 1.62 to
// 2.62 pt. The mask follows its image now, so both pictures draw alike: an image of the mask's
// size, a smaller one (its mask drawn on its own) and a larger one (reduced on the pixel grid
// while its mask is enlarged), in the page and its tiles; the GPU's scenes in reader-render-gpu's
// tests.
#[test]
fn a_soft_mask_without_interpolate_is_smoothed_with_its_image() {
    for side in [60, 6, 600] {
        let doc = Document::from_bytes(masked_pictures(side), None).unwrap();
        for scale in [1.0, 1.5] {
            let req = RenderRequest::page(0, scale);
            let b = doc.render(&req, &CancelToken::new()).unwrap();
            let mut tiled = vec![0; b.data.len()];
            for ty in (0..b.height).step_by(96) {
                for tx in (0..b.width).step_by(96) {
                    let (w, h) = (96.min(b.width - tx), 96.min(b.height - ty));
                    let t = doc.render(&req.region(PixelRect { x: tx, y: ty, w, h }), &CancelToken::new()).unwrap();
                    for row in 0..h {
                        let at = 4 * ((ty + row) * b.width + tx) as usize;
                        tiled[at..at + 4 * w as usize].copy_from_slice(&t.data[4 * (row * t.width) as usize..][..4 * w as usize]);
                    }
                }
            }
            let s = f64::from(scale);
            let width = b.width as usize;
            for (how, data) in [("page", &b.data), ("tiles", &tiled)] {
                let gray = |x: usize, y: usize| data[4 * (y * width + x)];
                // The pictures, top-down y 60..110, 90 pt apart.
                let offset = (90.0 * s) as usize;
                let mut most = 0;
                for y in (60.0 * s) as usize..(110.0 * s) as usize {
                    for x in (15.3 * s) as usize..(90.3 * s) as usize + 1 {
                        most = most.max(gray(x, y).abs_diff(gray(x + offset, y)));
                    }
                }
                assert!(most <= 1, "{side} px image at {scale}x, {how}: the pictures differ by {most}");
                // Each bar is 2 pt thick: its ink summed down a column through its middle.
                for k in 0..5 {
                    let top = 60.0 + 1.25 * (4.0 + 7.0 * f64::from(k));
                    let x = (75.3 * s) as usize;
                    let ink: f64 = (((top - 3.0) * s) as usize..((top + 5.0) * s) as usize).map(|y| f64::from(255 - gray(x, y)) / 255.0).sum();
                    let thick = ink / s;
                    assert!((1.9..2.2).contains(&thick), "{side} px image at {scale}x, {how}: bar {k} is {thick:.2} pt");
                }
            }
        }
    }
}

/// A 400 x 300 white image with a 4-pixel black frame (1.00 pt when drawn at 100 x 75 pt),
/// placed four times on a 260 x 215 page at integer and fractional point origins: the reproducer
/// of #667.
fn framed_images(extra_dict: &str, extra_objs: Vec<Vec<u8>>) -> Vec<u8> {
    let (w, h, f) = (400usize, 300usize, 4usize);
    let mut data = vec![255u8; w * h];
    for y in 0..h {
        if y < f || y >= h - f {
            data[y * w..(y + 1) * w].fill(0);
        } else {
            data[y * w..y * w + f].fill(0);
            data[(y + 1) * w - f..(y + 1) * w].fill(0);
        }
    }
    let at = [(20.0, 120.0), (140.25, 120.25), (20.5, 20.5), (140.9, 20.9)];
    let body: String = at.iter().map(|(x, y)| format!("q 100 0 0 75 {x} {y} cm /I Do Q\n")).collect();
    let mut objs = vec![
        obj("<< /Type /Catalog /Pages 2 0 R >>"),
        obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        obj("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 260 215] /Contents 4 0 R /Resources << /XObject << /I 5 0 R >> >> >>"),
        stream("", body.as_bytes()),
        stream(&format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} /BitsPerComponent 8 /ColorSpace /DeviceGray {extra_dict}"), &data),
    ];
    objs.extend(extra_objs);
    pdf(&objs)
}

/// Integrated frame thickness (in pt) for all 16 sides of `framed_images` (RGBA buffer `data`,
/// row width `width`, rendered at `scale` px/pt).
fn frame_side_thicknesses(data: &[u8], width: usize, height: usize, scale: f64) -> [(usize, &'static str, f64); 16] {
    let gray = |x: usize, y: usize| f64::from(255 - data[4 * (y * width + x)]) / 255.0;
    let at = [(20.0, 120.0), (140.25, 120.25), (20.5, 20.5), (140.9, 20.9)];
    let pad = (6.0 * scale).ceil() as isize;
    let mut out = [(0, "", 0.0); 16];
    let mut idx = 0;
    for (i, &(x_pt, y_pdf)) in at.iter().enumerate() {
        let top_pt = 215.0 - (y_pdf + 75.0);
        let bot_pt = 215.0 - y_pdf;
        let left_pt = x_pt;
        let right_pt = x_pt + 100.0;
        let mid_x = ((left_pt + 50.0) * scale).round() as usize;
        let mid_y = ((top_pt + 37.5) * scale).round() as usize;
        for (side, center, vertical) in [
            ("top", top_pt * scale, true),
            ("bottom", bot_pt * scale, true),
            ("left", left_pt * scale, false),
            ("right", right_pt * scale, false),
        ] {
            let c = center.round() as isize;
            let limit = if vertical { height } else { width } as isize;
            let lo = (c - pad).max(0) as usize;
            let hi = (c + pad).min(limit - 1) as usize;
            let ink: f64 = (lo..=hi).map(|p| if vertical { gray(mid_x, p) } else { gray(p, mid_y) }).sum();
            out[idx] = (i, side, ink / scale);
            idx += 1;
        }
    }
    out
}

// #667: when an image landed between device pixels, reduce::grid rounded edges to the nearest
// pixel while fill_rect with aliasing_threshold = Some(1) painted every touched pixel, letting
// Extend::Pad repeat the outer edge texel and thickening a 1.00 pt frame up to 1.73 pt at 100%,
// 1.60 pt at 164% and 1.37 pt at 258%. Snapping rectilinear images onto the exact whole pixels
// they cover maps every side evenly across CPU pages, tiles and GPU scenes.
#[test]
fn image_edge_frame_thickness_stays_even_at_fractional_placements() {
    let opaque_mask = stream("/Type /XObject /Subtype /Image /Width 400 /Height 300 /BitsPerComponent 8 /ColorSpace /DeviceGray", &vec![255u8; 400 * 300]);
    for (kind, bytes) in [
        ("opaque", framed_images("", vec![])),
        ("smask", framed_images("/SMask 6 0 R", vec![opaque_mask])),
    ] {
        let doc = Document::from_bytes(bytes, None).unwrap();
        for scale in [1.0f32, 1.64, 2.58] {
            let req = RenderRequest::page(0, scale);
            let b = doc.render(&req, &CancelToken::new()).unwrap();
            let mut tiled = vec![0; b.data.len()];
            for ty in (0..b.height).step_by(96) {
                for tx in (0..b.width).step_by(96) {
                    let (w, h) = (96.min(b.width - tx), 96.min(b.height - ty));
                    let t = doc.render(&req.region(PixelRect { x: tx, y: ty, w, h }), &CancelToken::new()).unwrap();
                    for row in 0..h {
                        let at = 4 * ((ty + row) * b.width + tx) as usize;
                        tiled[at..at + 4 * w as usize].copy_from_slice(&t.data[4 * (row * t.width) as usize..][..4 * w as usize]);
                    }
                }
            }
            assert_eq!(tiled, b.data, "{kind} at {scale}x: tiles diverge from whole page");
            for (rect, side, thick) in frame_side_thicknesses(&b.data, b.width as usize, b.height as usize, f64::from(scale)) {
                assert!(
                    (0.95..=1.08).contains(&thick),
                    "{kind} at {scale}x rect {rect} {side}: {thick:.3} pt (expected ~1.00 pt)"
                );
            }
        }
    }

    // A 1:1/enlarged rectilinear raster image is also scale-bound in the display list: zooming
    // from 1.0x to 1.64x on the same Document must re-record at 1.64x rather than scaling the
    // 1.0x snap or skipping grid-fitting.
    let (w, h) = (100usize, 75usize);
    let mut small = vec![255u8; w * h];
    for y in 0..h {
        if y == 0 || y == h - 1 {
            small[y * w..(y + 1) * w].fill(0);
        } else {
            small[y * w] = 0;
            small[(y + 1) * w - 1] = 0;
        }
    }
    let at = [(20.0, 120.0), (140.25, 120.25), (20.5, 20.5), (140.9, 20.9)];
    let body: String = at.iter().map(|(x, y)| format!("q 100 0 0 75 {x} {y} cm /I Do Q
")).collect();
    let doc = Document::from_bytes(
        pdf(&[
            obj("<< /Type /Catalog /Pages 2 0 R >>"),
            obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
            obj("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 260 215] /Contents 4 0 R /Resources << /XObject << /I 5 0 R >> >> >>"),
            stream("", body.as_bytes()),
            stream("/Type /XObject /Subtype /Image /Width 100 /Height 75 /BitsPerComponent 8 /ColorSpace /DeviceGray /Interpolate true", &small),
        ]),
        None,
    )
    .unwrap();
    let _ = doc.render(&RenderRequest::page(0, 1.0).region(PixelRect { x: 0, y: 0, w: 96, h: 96 }), &CancelToken::new()).unwrap();
    let zoomed = doc.render(&RenderRequest::page(0, 1.64), &CancelToken::new()).unwrap();
    for (rect, side, thick) in frame_side_thicknesses(&zoomed.data, zoomed.width as usize, zoomed.height as usize, 1.64) {
        assert!(
            (0.95..=1.10).contains(&thick),
            "cached zoom 1.0->1.64 rect {rect} {side}: {thick:.3} pt (expected ~1.00 pt)"
        );
    }
}
