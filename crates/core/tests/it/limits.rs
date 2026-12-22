//! Hostile files from fuzzing (fuzz/regressions) and the security review: each opens, renders and
//! gives its text, or fails with an error, never a panic, a runaway allocation or a hang; and a
//! page whose drawing panics fails alone. And what rendering keeps: one ICC transform a profile,
//! nothing of a closed document, and fonts of the pages drawn last only. Single allocations over 256 MiB are refused here, so a
//! run that asks for one stops ("memory allocation of N bytes failed") instead of taking it.

use reader_core::{Backend, Bitmap, CancelToken, DocInfo, Document, ErrorKind, OutlineItem, PageContent, PageRenderer, PixelRect, Rasterizer, RenderRequest, Result, Size, TileJob, TileKey, Transform};
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::hayro_syntax::object::stream::ImageDecodeParams;
use hayro_interpret::hayro_syntax::object::{ObjectIdentifier, Stream};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

const LIMIT: usize = 16 << 20;
const REFUSED: usize = 256 << 20;

struct Capped;

unsafe impl GlobalAlloc for Capped {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() > REFUSED {
            return std::ptr::null_mut();
        }
        track(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if layout.size() > REFUSED {
            return std::ptr::null_mut();
        }
        track(layout.size() as isize);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        track(-(layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if new_size > REFUSED {
            return std::ptr::null_mut();
        }
        track(new_size as isize - layout.size() as isize);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

thread_local! {
    /// This thread's bytes allocated since `peak` began, and the most at once.
    static LIVE: std::cell::Cell<(isize, isize)> = const { std::cell::Cell::new((0, 0)) };
}

fn track(delta: isize) {
    let _ = LIVE.try_with(|l| {
        let (live, most) = l.get();
        l.set((live + delta, most.max(live + delta)));
    });
}

/// Runs `f`: the most this thread had allocated at once while it ran, in bytes.
fn peak(f: impl FnOnce()) -> usize {
    LIVE.with(|l| l.set((0, 0)));
    f();
    LIVE.with(|l| l.get().1.max(0) as usize)
}

#[global_allocator]
static ALLOC: Capped = Capped;

fn regression(name: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/regressions").join(name)).unwrap()
}

/// A panic the engine contained (`Document::render`, `text_page`, opening): still a bug.
fn bug<T>(r: &Result<T>) -> bool {
    matches!(r, Err(e) if e.message.ends_with("an engine bug"))
}

/// What the fuzz targets do with a file: open it, read what opening reads, and render and read
/// the text of its first two pages (whole at 0.5x and a tile at 1x), with no engine bug on the way.
fn exercise(bytes: Vec<u8>) {
    let doc = Document::from_bytes(bytes, None);
    assert!(!bug(&doc), "opening: {:?}", doc.err());
    let Ok(doc) = doc else { return };
    let _ = (doc.info(), doc.outline());
    for i in 0..doc.page_count().min(2) {
        let whole = doc.render(&RenderRequest::page(i, 0.5), &CancelToken::new());
        let tile = doc.render(&RenderRequest::page(i, 1.0).region(PixelRect::new(0, 0, 256, 256)), &CancelToken::new());
        let text = doc.text_page(i);
        assert!(!bug(&whole) && !bug(&tile) && !bug(&text), "page {}: {:?} {:?} {:?}", i + 1, whole.err(), tile.err(), text.err());
        let _ = doc.links(i);
    }
}

/// Runs `f` under this suite's thread-local decoded-length cap (`LIMIT`), failing if it takes
/// more than `secs` (its thread is left behind). Thread-local scoping keeps the process-wide
/// default (1 GiB) untouched for sibling integration tests (e.g. `media::IN_MEMORY_CAP`).
fn within<T: Send + 'static>(secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        tx.send(hayro_interpret::hayro_syntax::with_max_decoded_len(LIMIT, f))
    });
    match rx.recv_timeout(Duration::from_secs(secs)) {
        Ok(v) => v,
        Err(RecvTimeoutError::Timeout) => panic!("still running after {secs} s"),
        Err(RecvTimeoutError::Disconnected) => panic!("it panicked"),
    }
}

/// A one-page PDF: the page is `media` and draws `content`, with `image` (its dictionary's
/// entries and data) as `/Im`.
fn pdf(media: &str, content: &[u8], image: Option<(&str, &[u8])>) -> Vec<u8> {
    pdf_with(media, "", content, image)
}

/// The same with `filter`'s entries in the content stream's dictionary.
fn pdf_with(media: &str, filter: &str, content: &[u8], image: Option<(&str, &[u8])>) -> Vec<u8> {
    let mut objects = vec![
        b"<</Type /Catalog /Pages 2 0 R>>".to_vec(),
        b"<</Type /Pages /Kids [3 0 R] /Count 1>>".to_vec(),
        format!("<</Type /Page /Parent 2 0 R /MediaBox {media} /Contents 4 0 R /Resources <</XObject <</Im 5 0 R>>>>>>").into_bytes(),
        stream(filter, content),
    ];
    if let Some((dict, data)) = image {
        objects.push(stream(dict, data));
    }
    with_xref(objects)
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut s = format!("<<{dict} /Length {}>>\nstream\n", data.len()).into_bytes();
    s.extend_from_slice(data);
    s.extend_from_slice(b"\nendstream");
    s
}

/// Objects 1.. (the first the catalog) with a cross-reference table.
fn with_xref(objects: Vec<Vec<u8>>) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<</Size {} /Root 1 0 R>>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
    out
}

/// `data` in one zlib stream of stored blocks.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01, 1];
    let len = data.len() as u16;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(data);
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in data {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    out.extend_from_slice(&((b << 16) | a).to_be_bytes());
    out
}

fn open(bytes: Vec<u8>) -> Document {
    Document::from_bytes(bytes, None).unwrap()
}

/// A one-page PDF whose page draws `content` with `resources`, followed by `objects` (the
/// first is object 5).
fn pdf_with_resources(media: &str, content: &[u8], resources: &str, objects: Vec<Vec<u8>>) -> Vec<u8> {
    let mut all = vec![
        b"<</Type /Catalog /Pages 2 0 R>>".to_vec(),
        b"<</Type /Pages /Kids [3 0 R] /Count 1>>".to_vec(),
        format!("<</Type /Page /Parent 2 0 R /MediaBox {media} /Contents 4 0 R /Resources {resources}>>").into_bytes(),
        stream("", content),
    ];
    all.extend(objects);
    with_xref(all)
}

/// A one-page PDF filled by an axial shading whose function is the type 4 stream `program`.
fn type4_shading_pdf(program: &[u8]) -> Vec<u8> {
    let function = stream("/FunctionType 4 /Domain [0 1] /Range [0 1]", program);
    let shading = b"<</ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 100 100] /Extend [true true] /Function 5 0 R>>".to_vec();
    pdf_with_resources("[0 0 100 100]", b"q /Sh1 sh Q", "<</Shading <</Sh1 6 0 R>>>>", vec![function, shading])
}

// T01-F01 (security review): a Type 3 glyph's CharProc is a content stream, so it can show text
// with the font that defines it: every level re-entered `render_glyph` with no depth check, and
// enough levels overflowed the stack (an abort, which `catch_unwind` can't catch). The glyph
// isn't drawn past the 50 levels forms are capped at. It shows with the page's resources (a
// font's own /Resources naming the font is refused by the object cycle guard).
fn type3_glyph_showing_itself() {
    let font = "<</Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs <</g1 5 0 R>> /Encoding <</Type /Encoding /Differences [120 /g1]>> /FirstChar 120 /LastChar 120 /Widths [1]>>";
    let doc = open(pdf_with_resources(
        "[0 0 100 100]",
        b"BT /F1 12 Tf 10 50 Td (x) Tj ET",
        "<</Font <</F1 6 0 R>>>>",
        vec![stream("", b"BT /F1 1 Tf (x) Tj ET"), font.as_bytes().to_vec()],
    ));
    assert!(doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).is_ok());
}

// T01-F02: a tiling pattern's cell can paint with a tiling pattern; every level allocated a child
// render context before recursing, so with no depth check 1024 levels overflowed the stack (an
// abort). A pattern's /Resources can't name its own object (the object cycle guard refuses it),
// so the cell paints the next of 1024 patterns and the last one paints the first. Past the forms'
// cap the cell is painted flat.
fn pattern_ring() {
    let cell = b"/Pattern cs /P0 scn 0 0 10 10 re f";
    let objects = (0..1024).map(|i| {
        let next = 5 + (i + 1) % 1024;
        let dict = format!("/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 10 10] /XStep 10 /YStep 10 /Resources <</Pattern <</P0 {next} 0 R>>>>");
        stream(&dict, cell)
    }).collect();
    let doc = open(pdf_with_resources("[0 0 100 100]", cell, "<</Pattern <</P0 5 0 R>>>>", objects));
    assert!(doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).is_ok());
}

// T01-F03: a type 4 function of nested procedures recursed once a `{` while parsing
// (`parse_procedure_inner`), with no depth cap: 100000 braces overflowed the stack before a
// single operator ran. Past 50 levels the function is refused and its shading is skipped.
fn type4_nested_procedures() {
    let mut program = vec![b'{'; 100_000];
    program.resize(200_000, b'}');
    let doc = open(type4_shading_pdf(&program));
    assert!(doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).is_ok());
}

// T01-F06: type 4 `idiv` divided with Rust's integer division, which panics on a zero divisor
// (the panic was caught and surfaced as an engine-bug render error) and on `i32::MIN / -1`. A
// refused division leaves the shading's samples as they were, so the page draws.
fn type4_idiv_by_zero_and_overflow() {
    for program in [&b"{ 1 0 idiv }"[..], b"{ -2147483648 -1 idiv }"] {
        let doc = open(type4_shading_pdf(program));
        assert!(doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).is_ok());
    }
}

// T01-F05: a tiling pattern's copy loop ran over its whole /BBox, so a /BBox of 1e9 with a step
// of 1 was ~1e18 empty-cell interpretations; with no device call inside the cell nothing charged
// the drawing budget or checked cancelling, and the render never returned. Only the topmost
// copies are drawn now, and each charges the budget.
fn tiling_pattern_with_a_huge_bbox() {
    let pattern = "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 1000000000 1000000000] /XStep 1 /YStep 1 /Resources <</ProcSet []>>";
    let doc = open(pdf_with_resources("[0 0 100 100]", b"/Pattern cs /P0 scn 0 0 100 100 re f", "<</Pattern <</P0 5 0 R>>>>", vec![stream(pattern, b"q Q")]));
    within(5, move || assert!(doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).is_ok()));
}

// T01-F04: a halftone segment's declared grid sized a `u32` a cell before any data was decoded:
// a tiny segment declaring 65535 x 65535 asked for 17 GB (the capped allocator aborts the run at
// that point). The grid is now bounded by what the segment's data can drive (32 cells a byte, as
// the text region's instances), so the segment is refused and the page decodes white, within the
// render's allocation. Its one-pattern dictionary is fuzz-14's (a valid arithmetic-coded 1 x 1
// pattern); the halftone region is 1 x 1 on a 1 x 1 page, so only the grid is oversized.
fn jbig2_halftone_grid() {
    // From fuzz-14's pattern dictionary: arithmetic-coded, template 3, one pattern.
    const PATTERN_DATA: [u8; 89] = [
        0x00, 0x00, 0xf7, 0xf9, 0xfb, 0xff, 0x08, 0xfe, 0x7d, 0x7d, 0xcd, 0x7d, 0x7d, 0x75, 0x9c, 0x99, 0x99, 0x67, 0x5b, 0x66, 0x10, 0x2d, 0x66, 0x3c, 0x66, 0x41, 0x6e, 0x99, 0x89, 0x99, 0x99, 0x99, 0x98, 0x99, 0x99, 0x99, 0x99, 0x99, 0x99, 0x99, 0x99, 0x99, 0x99, 0x99, 0x49, 0x7d, 0x9f, 0x6c, 0x7d, 0x7d, 0x7d, 0x00, 0x34, 0x44, 0x65, 0x63, 0xba, 0x01, 0x6f, 0x64, 0x65, 0x00, 0x01, 0x75, 0x9f, 0x6c, 0x7d, 0x7d, 0x7d, 0x00, 0x34, 0x44, 0x65, 0x63, 0xba, 0x01, 0x6f, 0x64, 0x65, 0x00, 0x01, 0x71, 0x65, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let be = |v: &[u32]| v.iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>();
    let seg = |num: u8, kind: u8, refs: &[u8], body: &[u8]| {
        let mut s = vec![0, 0, 0, num, kind, (refs.len() as u8) << 5];
        s.extend_from_slice(refs);
        s.push(1);
        s.extend_from_slice(&(body.len() as u32).to_be_bytes());
        [s, body.to_vec()].concat()
    };
    let page = seg(1, 48, &[], &[be(&[1, 1, 0, 0]), vec![0, 0, 0]].concat());
    let pattern = seg(2, 16, &[], &[&[0x2e, 1, 1, 0, 0, 0, 0][..], &PATTERN_DATA].concat());
    // Region 1 x 1, its flags, grid 65535 x 65535, offsets and vectors 0, then four data bytes.
    let halftone = seg(3, 22, &[2], &[be(&[1, 1, 0, 0]), vec![0, 0], be(&[65535, 65535, 0, 0]), vec![0; 4], vec![0; 4]].concat());
    let jbig2 = [page, pattern, halftone].concat();
    let most = within(5, move || peak(|| drop(decode_image("/Filter /JBIG2Decode", &jbig2, 1, 1, None))));
    assert!(most <= 16 << 20, "{} MiB at once", most >> 20);
}

// T01-001 (security review): a predictor's `zero_row` allocation was sized straight from `/Columns`,
// bypassing the stream decode limit whenever `/BitsPerComponent` != 8 (TIFF predictor 2) or `/Colors`
// didn't hit the 8-bit fast path (e.g. PNG predictor 12 with `/Colors 5`): a 1-byte stream asked
// for terabytes and aborted. A declared row past the decode limit is refused now, and a stream with
// no complete row allocates no row buffer.
fn predictor_huge_columns() {
    let payload = zlib_stored(&[0]);
    for dict in [
        "/Filter /FlateDecode /DecodeParms <</Predictor 2 /BitsPerComponent 16 /Columns 549755813888>>",
        "/Filter /FlateDecode /DecodeParms <</Predictor 12 /Colors 5 /BitsPerComponent 8 /Columns 100000000000>>",
    ] {
        let file = with_xref(vec![
            b"<</Type /Catalog /Pages 2 0 R>>".to_vec(),
            b"<</Type /Pages /Kids [] /Count 0>>".to_vec(),
            stream(dict, &payload),
        ]);
        let pdf = Pdf::new(std::sync::Arc::new(file)).unwrap();
        let most = within(5, move || {
            peak(|| {
                let s = pdf.xref().get::<Stream<'_>>(ObjectIdentifier::new(3, 0)).unwrap();
                assert!(s.decoded_data().is_err(), "over-limit predictor row should fail: {dict}");
            })
        });
        assert!(most <= 1 << 20, "{} MiB at once", most >> 20);
    }
    // Under a small per-thread decode limit, a row larger than the limit is also refused.
    let file = with_xref(vec![
        b"<</Type /Catalog /Pages 2 0 R>>".to_vec(),
        b"<</Type /Pages /Kids [] /Count 0>>".to_vec(),
        stream("/Filter /FlateDecode /DecodeParms <</Predictor 2 /BitsPerComponent 16 /Columns 100000>>", &payload),
    ]);
    let pdf = Pdf::new(std::sync::Arc::new(file)).unwrap();
    let most = within(5, move || {
        peak(|| {
            hayro_interpret::hayro_syntax::with_max_decoded_len(64 << 10, || {
                let s = pdf.xref().get::<Stream<'_>>(ObjectIdentifier::new(3, 0)).unwrap();
                assert!(s.decoded_data().is_err(), "predictor row past thread limit should fail");
            });
        })
    });
    assert!(most <= 1 << 20, "{} KiB at once", most >> 10);
}

// T01-002 (security review): resolving a chain of distinct indirect objects checked only for cycles,
// not depth: a few thousand Type 3 stitching functions each pointing to the next recursed through
// `Function::new` / `Type3::new` until the stack overflowed (an abort `catch_unwind` can't catch).
fn type3_function_chain() {
    const DEPTH: usize = 4000;
    let mut objects = Vec::with_capacity(DEPTH + 2);
    // Object 5 is the shading; objects 6..6+DEPTH are Type 3 functions; object 6+DEPTH is Type 2.
    objects.push(b"<</ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 100 100] /Extend [true true] /Function 6 0 R>>".to_vec());
    for i in 0..DEPTH {
        let next = 7 + i;
        objects.push(format!("<</FunctionType 3 /Domain [0 1] /Functions [{next} 0 R] /Encode [0 1] /Bounds []>>").into_bytes());
    }
    objects.push(b"<</FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1>>".to_vec());
    let bytes = pdf_with_resources(
        "[0 0 100 100]",
        b"q /Sh1 sh Q",
        "<</Shading <</Sh1 5 0 R>>>>",
        objects,
    );
    // Also verify hayro-syntax's own indirect-resolution depth cap directly (distinct indirect
    // dictionaries chaining through Dict::get must terminate at the cap, not walk all 4000).
    let pdf = Pdf::new(std::sync::Arc::new(bytes.clone())).unwrap();
    let mut cur = pdf.xref().get::<hayro_interpret::hayro_syntax::object::Dict<'_>>(ObjectIdentifier::new(6, 0));
    let mut hops = 0usize;
    while let Some(d) = cur {
        hops += 1;
        assert!(hops <= 300, "indirect resolution chain did not stop at depth cap");
        cur = d.get::<hayro_interpret::hayro_syntax::object::Array<'_>>(b"Functions")
            .and_then(|a| a.iter::<hayro_interpret::hayro_syntax::object::Dict<'_>>().next());
    }
    assert!(hops <= 260, "expected indirect resolution cap <= 256, got {hops}");
    let doc = open(bytes);
    within(5, move || assert!(doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).is_ok()));
}

// T01-003 (security review): a Type 0 sampled function stored one `f32` (4 bytes) per sample, so at
// `/BitsPerSample 1` a decoded stream expanded 32x past `max_decoded_len()` with no bound on the
// derived `Vec<f32>`. Refusing when `stride * 4 > max_decoded_len()` keeps the allocation bounded.
fn type0_sampled_function_amplification() {
    let data = vec![0u8; 64 << 10]; // 64 KiB -> 524,288 1-bit samples -> 2 MiB as `Vec<f32>`
    let func = stream("/FunctionType 0 /Domain [0 1] /Range [0 1] /BitsPerSample 1 /Size [524288]", &data);
    let shading = b"<</ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 100 100] /Extend [true true] /Function 5 0 R>>".to_vec();
    let doc = open(pdf_with_resources(
        "[0 0 100 100]",
        b"q /Sh1 sh Q",
        "<</Shading <</Sh1 6 0 R>>>>",
        vec![func, shading],
    ));
    let most = within(5, move || {
        peak(|| {
            hayro_interpret::hayro_syntax::with_max_decoded_len(128 << 10, || {
                let bm = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
                // Shading function is refused, so the page stays white instead of shading black.
                assert!(bm.data[((50 * bm.width + 50) * 4) as usize] > 240, "over-limit Type 0 function was evaluated");
            });
        })
    });
    assert!(most <= 1 << 20, "{} KiB at once", most >> 10);
}

// T01-004 (security review): packed/sub-byte image decoders (`bpc` 1..7, 9..15) allocated and filled
// the full declared `/Width` x `/Height` x components grid even for a 1-byte stream (65535^2 at
// bpc 1 = 4.3 GiB, at bpc 5 RGB = 12.9 GiB), and expanded packed streams past `max_decoded_len()`.
fn packed_image_huge_dims() {
    for dict in [
        "/Type /XObject /Subtype /Image /Width 65535 /Height 65535 /ColorSpace /DeviceGray /BitsPerComponent 1",
        "/Type /XObject /Subtype /Image /Width 65535 /Height 65535 /ColorSpace /DeviceRGB /BitsPerComponent 5",
    ] {
        let doc = open(pdf("[0 0 100 100]", b"q 100 0 0 100 0 0 cm /Im Do Q", Some((dict, &[0]))));
        let most = within(5, move || {
            peak(|| {
                assert!(doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).is_ok());
            })
        });
        assert!(most <= 16 << 20, "{} MiB at once for {dict}", most >> 20);
    }
    // Even with a full 64 KiB 1-bit stream, expanding it 8x to 512 KiB exceeds a 128 KiB limit.
    let data = vec![0u8; 64 << 10];
    let dict = "/Type /XObject /Subtype /Image /Width 512 /Height 1024 /ColorSpace /DeviceGray /BitsPerComponent 1";
    let doc = open(pdf("[0 0 100 100]", b"q 100 0 0 100 0 0 cm /Im Do Q", Some((dict, &data))));
    let most = within(5, move || {
        peak(|| {
            hayro_interpret::hayro_syntax::with_max_decoded_len(128 << 10, || {
                let bm = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
                // Image is refused under the 128 KiB limit, so the page stays white.
                assert!(bm.data[((50 * bm.width + 50) * 4) as usize] > 240, "over-limit packed image was drawn");
            });
        })
    });
    assert!(most <= 512 << 10, "{} KiB at once", most >> 10);
}

// FUZZ-01: JPEG 2000 in 25 million tiles (4.5 GB when fuzzed).
fn fuzz_01_jpx_in_25_million_tiles() {
    within(30, || exercise(regression("fuzz-01-jpx-oom.pdf")));
}

// FUZZ-04: JPEG 2000 in 4 million tiles (stopped after 121 s when fuzzed).
fn fuzz_04_jpx_in_4_million_tiles() {
    within(30, || exercise(regression("fuzz-04-render-hang.pdf")));
}

// FUZZ-05: a glyph drawn from the glyph cache at an offset past `i32`.
fn fuzz_05_glyph_offset_past_i32() {
    within(30, || exercise(regression("fuzz-05-glyph-cache-overflow.pdf")));
}

// FUZZ-06 (reader-ops' cross-reference reader) through the engine.
fn fuzz_06_xref_past_the_end() {
    within(30, || exercise(regression("fuzz-06-ops-parse-oob.pdf")));
}

// FUZZ-07: a font's `/Differences` counted on from `i64::MAX`.
fn fuzz_07_differences_past_i64() {
    within(30, || exercise(regression("fuzz-07-hayro-font-diff-overflow.pdf")));
}

// Fuzzed on this branch: a JBIG2 mask whose symbol dictionary's height classes, past the end of
// its data, each ended before their first symbol (38 s a decode in release).
fn fuzz_11_jbig2_height_classes_without_symbols() {
    within(30, || exercise(regression("fuzz-11-jbig2-empty-height-classes.pdf")));
}

// FUZZ-13: a CID font's widths (/W) giving one width to the 45 million CIDs from 1048 to 45261049
// (896 MB and 1.5 s for `info` on its 27 KB).
fn fuzz_13_cid_widths_over_45_million_cids() {
    within(10, || exercise(regression("fuzz-13-cid-widths-over-45-million-cids.pdf")));
}

// FUZZ-14: a JBIG2 pattern dictionary's patterns read the pixel one pattern width to their left
// at `-(width as i8)`: 128 wide (the find) negated `i8::MIN`, a panic where overflow is checked,
// and past 128 it was a pixel to the right, so the patterns decoded wrong. The find's dictionary
// (its template, height and data) drawn by a halftone region at 128 and 200 wide; the page's
// black pixels and their hash are jbig2enc-rust's decoder's, whose offset is `-(width as i16)`.
fn fuzz_14_jbig2_patterns_wider_than_128() {
    let find = regression("fuzz-14-jbig2-pattern-128-wide.bin");
    // After its fuzz header (8), its page information segment (30) and its dictionary's header (11).
    let dict = &find[49..];
    let seg = |num: u8, kind: u8, refs: &[u8], body: &[u8]| {
        let mut s = vec![0, 0, 0, num, kind, (refs.len() as u8) << 5];
        s.extend_from_slice(refs);
        s.push(1);
        s.extend_from_slice(&(body.len() as u32).to_be_bytes());
        [s, body.to_vec()].concat()
    };
    let be = |v: &[u32]| v.iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>();
    for (width, black, hash) in [(128_u8, 32226, 0x3fca_93b6_be3d_7581_u64), (200, 49989, 0xcfc5_4a6f_383c_ddba)] {
        let (w, h) = (3 * u32::from(width), u32::from(dict[2]));
        let pattern = [&[dict[0], width, dict[2], 0, 0, 0, 1][..], &dict[7..]].concat();
        let grid = [be(&[w, h, 0, 0]), vec![0, 0], be(&[3, 1, 0, 0]), vec![width, 0, 0, 0, 0x5a, 0xc3, 0x3c, 0xa5, 0x0f, 0xf0]].concat();
        let data = [seg(1, 48, &[], &[be(&[w, h, 0, 0]), vec![0, 0, 0]].concat()), seg(2, 16, &[], &pattern), seg(3, 22, &[2], &grid)].concat();
        let file = with_xref(vec![b"<</Type /Catalog /Pages 2 0 R>>".to_vec(), b"<</Type /Pages /Kids [] /Count 0>>".to_vec(), stream("/Filter /JBIG2Decode", &data)]);
        let pdf = Pdf::new(std::sync::Arc::new(file)).unwrap();
        let image = pdf.xref().get::<Stream<'_>>(ObjectIdentifier::new(3, 0)).unwrap().decoded_image(&ImageDecodeParams { width: w, height: h, ..Default::default() }).unwrap();
        let px = image.data.iter().map(|&b| b == 0);
        let fnv = px.clone().fold(0xcbf2_9ce4_8422_2325_u64, |a, b| (a ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
        assert_eq!((px.filter(|&b| b).count(), fnv), (black, hash), "{width} wide: the page's black pixels and hash");
    }
}

/// `data` decoded as an image stream with `dict`'s entries (`/Length` added), `width` x `height`
/// as its dictionary would say, with `components` (none for the decoder's own).
fn decode_image(dict: &str, data: &[u8], width: u32, height: u32, components: Option<u8>) -> Option<Vec<u8>> {
    let file = with_xref(vec![b"<</Type /Catalog /Pages 2 0 R>>".to_vec(), b"<</Type /Pages /Kids [] /Count 0>>".to_vec(), stream(dict, data)]);
    let pdf = Pdf::new(std::sync::Arc::new(file)).unwrap();
    let params = ImageDecodeParams { width, height, num_components: components, ..Default::default() };
    Some(pdf.xref().get::<Stream<'_>>(ObjectIdentifier::new(3, 0))?.decoded_image(&params).ok()?.data.into_owned())
}

// H-5 (security review): a fax image decoded smaller kept a `u64` a column of its output for
// the band's black pixels, while only its output was held to the limit: one row of 2 billion
// columns was 1 GB of output and 8 GB of sums. Its decode is held to three times the limit, all
// it allocates at once.
fn a_reduced_fax_images_sums_are_within_the_limit() {
    let dict = "/Filter /CCITTFaxDecode /DecodeParms <</K -1 /Columns 33554432 /Rows 1>>";
    let most = peak(|| drop(decode_image(dict, &[0; 16], 1 << 25, 1, None)));
    assert!(most <= 3 * LIMIT, "{} MiB at once", most >> 20);
}

// H-5: a progressive JPEG keeps two bytes a sample of each of its components until its last scan,
// so one with more components than it's drawn with (4, its color space 2) kept four times its
// output: 3.7 GB under the 1 GiB limit at 22000 x 22000, as its own size was all that was checked.
fn a_progressive_jpegs_coefficients_are_within_the_limit() {
    let (w, h) = (2600u16, 2600u16);
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xDB, 0, 67, 0];
    jpeg.extend([1; 64]);
    jpeg.extend([&[0xFF, 0xC2, 0, 20, 8][..], &h.to_be_bytes(), &w.to_be_bytes(), &[4, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0, 4, 0x11, 0]].concat());
    for class in [0x00, 0x10] {
        jpeg.extend([0xFF, 0xC4, 0, 20, class, 1]);
        jpeg.extend([0; 16]);
    }
    jpeg.extend([0xFF, 0xDA, 0, 8, 1, 1, 0, 0, 0, 0]);
    jpeg.extend([0; 64]);
    jpeg.extend([0xFF, 0xD9]);
    let most = peak(|| drop(decode_image("/Filter /DCTDecode", &jpeg, w.into(), h.into(), Some(2))));
    assert!(most <= 3 * LIMIT, "{} MiB at once", most >> 20);
}

/// A 200 x 200 page with `annot`, an annotation dictionary without an appearance stream.
fn annotated(annot: &str) -> Document {
    let objs = vec![
        b"<</Type /Catalog /Pages 2 0 R>>".to_vec(),
        b"<</Type /Pages /Kids [3 0 R] /Count 1>>".to_vec(),
        b"<</Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R]>>".to_vec(),
        annot.as_bytes().to_vec(),
    ];
    open(with_xref(objs))
}

// M-1 (security review): a squiggly underline's appearance, made when it has none, is a zigzag
// of up to 2001 points a quadrilateral, all of it written out before any of it is drawn (where
// the drawing budget is counted): 20 bytes of /QuadPoints were 40 KB of content, 20000 of them
// 1.2 GB. 1000 here; the render's allocations are held to 16 MiB at once.
fn a_squiggly_underlines_appearance_is_bounded() {
    let quads = "0 1 3000 1 0 0 3000 0 ".repeat(1000);
    let doc = annotated(&format!("<</Type /Annot /Subtype /Squiggly /Rect [0 0 200 200] /QuadPoints [{quads}]>>"));
    let most = peak(|| drop(doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new())));
    assert!(most <= 16 << 20, "{} MiB at once", most >> 20);
}

// M-1: free text's appearance, made when it has none, broke its lines by measuring each line
// again with each word added, quadratic in a line's length, before any drawing (so the budget and
// cancelling couldn't stop it): one line of 40000 words, in a rectangle a million points wide.
fn free_texts_lines_are_broken_in_linear_time() {
    let text = "a ".repeat(40_000);
    let doc = annotated(&format!("<</Type /Annot /Subtype /FreeText /Rect [0 0 1000000 100] /DA (/Helv 1 Tf) /Contents ({text})>>"));
    within(10, move || drop(doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new())));
}

// Tiny hostile files (tests/fixtures): a page tree listing itself, an image claiming huge
// dimensions, a huge media box, an XObject drawing itself.
fn cyclic_page_tree() {
    within(30, || exercise(fixture("cyclic_page_tree.pdf")));
}

fn huge_image_dims() {
    within(30, || exercise(fixture("huge_image_dims.pdf")));
}

fn huge_mediabox() {
    within(30, || exercise(fixture("huge_mediabox.pdf")));
}

fn recursive_xobject() {
    within(30, || exercise(fixture("recursive_xobject.pdf")));
}

// The review's 17 GB render: each side was checked against `u16`, not their product (30000 pt at
// 2x: 14.4 GB). Tiles of the page are drawn as before.
fn full_page_renders_are_capped() {
    let doc = open(pdf("[0 0 30000 30000]", b"0 0 1 rg 0 0 100 100 re f", None));
    let whole = doc.render(&RenderRequest::page(0, 2.0), &CancelToken::new());
    assert_eq!(whole.map(|_| ()).map_err(|e| e.kind), Err(ErrorKind::InvalidArgument));
    let tile = RenderRequest::page(0, 2.0).region(PixelRect::new(0, 0, 256, 256));
    assert!(doc.render(&tile, &CancelToken::new()).is_ok());
    // 65534 px wide panicked in vello (util.rs:237, its tile grid past u16).
    let doc = open(pdf("[0 0 32767 10]", b"", None));
    let whole = doc.render(&RenderRequest::page(0, 2.0), &CancelToken::new());
    assert_eq!(whole.map(|_| ()).map_err(|e| e.kind), Err(ErrorKind::InvalidArgument));
}

const MASK: &str = "/Type /XObject /Subtype /Image /ImageMask true /BitsPerComponent 1";

// Our reduction keeps a byte and a `u32` per column of a row: 40 times the data of a mask one row
// high (67 million columns here, 8 MB).
fn mask_row_buffers() {
    let width = (1u32 << 26) + 64;
    let data = vec![0u8; width.div_ceil(8) as usize];
    let doc = open(pdf("[0 0 100 100]", b"q 100 0 0 1 0 0 cm /Im Do Q", Some((&format!("{MASK} /Width {width} /Height 1"), &data))));
    assert!(doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).is_ok());
}

// Our reduction's rounding overflowed `u32` for cells of over 16843009 pixels: 8 x 2200000
// pixels painted through (clear bits of a stencil) drawn as one.
fn mask_reduced_to_one_pixel() {
    let doc = open(pdf("[0 0 100 100]", b"q 1 0 0 1 0 0 cm /Im Do Q", Some((&format!("{MASK} /Width 8 /Height 2200000"), &vec![0; 2_200_000]))));
    assert!(doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).is_ok());
}

/// Two pages, the first of which panics when drawn: a stand-in for a bug in the engine.
struct PanicsOnFirstPage;

impl Backend for PanicsOnFirstPage {
    fn name(&self) -> &'static str {
        "test"
    }
    fn page_count(&self) -> usize {
        2
    }
    fn page_size(&self, _page: usize) -> Result<Size> {
        Ok(Size { w: 64.0, h: 64.0 })
    }
    fn info(&self) -> DocInfo {
        DocInfo::default()
    }
    fn outline(&self) -> Vec<OutlineItem> {
        Vec::new()
    }
    fn content(&self, _page: usize) -> Result<PageContent> {
        Ok(PageContent::default())
    }
    fn rasterizer(&self) -> &dyn Rasterizer {
        self
    }
}

impl Rasterizer for PanicsOnFirstPage {
    fn render(&self, req: &RenderRequest, _cancel: &CancelToken) -> Result<Bitmap> {
        assert!(req.page != 0, "a bug drawing page 1");
        let (w, h) = ((64.0 * req.scale) as u32, (64.0 * req.scale) as u32);
        Ok(Bitmap { width: w, height: h, data: vec![255; (w * h * 4) as usize], page_to_pixel: Transform::scale(req.scale), truncated: false, provisional: false })
    }
}

// A page whose drawing panics fails alone: the worker that drew it goes on to the next page, and
// the renderer doesn't stay busy with it.
#[test]
fn a_page_that_panics_fails_alone() {
    let doc = Document::from_backend(Box::new(PanicsOnFirstPage));
    let renderer = PageRenderer::new(1, 64 << 20);
    let (first, second) = (TileKey::preview(doc.id(), 0, 1.0), TileKey::preview(doc.id(), 1, 1.0));
    renderer.want(vec![TileJob { doc: doc.clone(), key: first }, TileJob { doc: doc.clone(), key: second }]);
    assert!(renderer.wait_idle(Duration::from_secs(10)), "still busy");
    assert!(renderer.get(&second).is_some());
    assert!(renderer.get(&first).is_none() && renderer.failed(&first));
}

// FUZZ-09 in a cross-reference stream: opening the file divided by zero.
fn opening_a_file_with_a_broken_xref_stream() {
    let mut objects = vec![
        b"<</Type /Catalog /Pages 2 0 R>>".to_vec(),
        b"<</Type /Pages /Kids [] /Count 0>>".to_vec(),
    ];
    objects.push(stream("/Type /XRef /Size 4 /W [1 2 1] /Root 1 0 R /Filter /FlateDecode /DecodeParms <</Predictor 2 /Columns 0>>", &zlib_stored(&[1; 16])));
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut xref = 0;
    for (i, o) in objects.iter().enumerate() {
        xref = bytes.len();
        bytes.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        bytes.extend_from_slice(o);
        bytes.extend_from_slice(b"\nendobj\n");
    }
    bytes.extend_from_slice(format!("startxref\n{xref}\n%%EOF\n").as_bytes());
    assert!(Document::from_bytes(bytes, None).is_err());
}

// The same in a page's content stream: its text divided by zero.
fn text_of_a_page_with_a_broken_content_stream() {
    let content = zlib_stored(b"BT /F1 12 Tf (a) Tj ET");
    let doc = open(pdf_with("[0 0 100 100]", "/Filter /FlateDecode /DecodeParms <</Predictor 2 /Columns 0>>", &content, None));
    let _ = doc.text_page(0);
    let _ = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new());
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)).unwrap()
}

/// The mean of a region's grey (RGBA pixels), rendered at 1x.
fn mean(doc: &Document, x: u32, y: u32) -> u32 {
    let bm = doc.render(&RenderRequest::page(0, 1.0).region(PixelRect::new(x, y, 64, 64)), &CancelToken::new()).unwrap();
    let px = bm.data.as_chunks::<4>().0;
    px.iter().map(|p| u32::from(p[0])).sum::<u32>() / px.len() as u32
}

// Nothing is left blank: a 2100 x 2100 JPEG 2000 drawn 1:1 is past the limit (17.6 MB of
// samples), so its next resolution level down is drawn, scaled up; its square shows.
fn a_jpx_past_the_limit_is_drawn_less_sharp() {
    let image = fixture("jpx-2100-square.j2k");
    let dict = "/Type /XObject /Subtype /Image /Width 2100 /Height 2100 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /JPXDecode";
    let doc = open(pdf("[0 0 2100 2100]", b"q 2100 0 0 2100 0 0 cm /Im Do Q", Some((dict, &image))));
    within(30, move || {
        let (square, paper) = (mean(&doc, 760, 760), mean(&doc, 100, 100));
        assert!(square < 64 && paper > 192, "square {square}, paper {paper}");
    });
}

// The same for a fax image of 4200 x 4200 (17.6 MB as bytes) drawn 1:1.
fn a_fax_image_past_the_limit_is_drawn_less_sharp() {
    let image = fixture("g4-4200-square.bin");
    let dict = "/Type /XObject /Subtype /Image /Width 4200 /Height 4200 /ColorSpace /DeviceGray /BitsPerComponent 1 /Filter /CCITTFaxDecode /DecodeParms <</K -1 /Columns 4200 /Rows 4200>>";
    let doc = open(pdf("[0 0 4200 4200]", b"q 4200 0 0 4200 0 0 cm /Im Do Q", Some((dict, &image))));
    within(30, move || {
        let (square, paper) = (mean(&doc, 1550, 1550), mean(&doc, 100, 100));
        assert!(square.abs_diff(paper) > 192, "square {square}, paper {paper}");
    });
}

// The same for JPEG: a colour one of 4200 x 4200 (53 MB as RGB; its square cyan, so it shows only
// with its colour decoded) and a progressive grey one of 12000 x 12000 (144 MB; decoded whole, its
// coefficients alone are 288 MB, an allocation this file refuses).
fn a_jpeg_past_the_limit_is_drawn_less_sharp() {
    for (name, size, cs, at) in [("jpeg-4200-cyan-square.jpg.zz", 4200, "/DeviceRGB", 1550), ("jpeg-12000-square-progressive.jpg.zz", 12000, "/DeviceGray", 4400)] {
        let image = fixture(name);
        let dict = format!("/Type /XObject /Subtype /Image /Width {size} /Height {size} /ColorSpace {cs} /BitsPerComponent 8 /Filter [/FlateDecode /DCTDecode]");
        let doc = open(pdf(&format!("[0 0 {size} {size}]"), format!("q {size} 0 0 {size} 0 0 cm /Im Do Q").as_bytes(), Some((&dict, &image))));
        within(30, move || {
            let (square, paper) = (mean(&doc, at, at), mean(&doc, 100, 100));
            assert!(square < 64 && paper > 192, "{name}: square {square}, paper {paper}");
        });
    }
}

// A mask too wide for the reduction's row buffers (67 M columns, one row) is reduced another way,
// not left out: drawn 100 x 1 pt, it paints its row.
fn a_mask_too_wide_for_the_row_buffers_is_drawn() {
    let width = (1u32 << 26) + 64;
    let data = vec![0u8; width.div_ceil(8) as usize];
    let doc = open(pdf("[0 0 100 100]", b"q 100 0 0 1 0 0 cm /Im Do Q", Some((&format!("{MASK} /Width {width} /Height 1"), &data))));
    let bm = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    let row = &bm.data[(99 * 100 * 4) as usize..];
    assert!(row.as_chunks::<4>().0.iter().filter(|p| p[0] < 128).count() > 90, "the mask's row isn't painted");
}

// A page past the drawing budget in images is drawn whole: 125 images, each declaring 30000 x 30000
// (900 M pixels; its data an 8 x 8 JPEG), drawn 10 pt apart. Each costs the decode limit's pixels
// (65 K units at 16 MiB), so 121 fit the budget's 8 M; the rest get halves of what's left. The last
// must show.
fn images_past_the_drawing_budget_are_drawn() {
    let content: String = (0..125).map(|i| format!("q 10 0 0 10 {} {} cm /Im Do Q ", i % 13 * 10, i / 13 * 10)).collect();
    let dict = "/Type /XObject /Subtype /Image /Width 30000 /Height 30000 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode";
    let doc = open(pdf("[0 0 130 100]", content.as_bytes(), Some((dict, &fixture("jpeg-8-black.jpg")))));
    let bm = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
    let grey = |x: u32, y: u32| bm.data[((y * bm.width + x) * 4) as usize];
    assert!(grey(5, 95) < 64, "the first image isn't drawn");
    assert!(grey(124 % 13 * 10 + 5, 100 - (124 / 13 * 10 + 5)) < 64, "the last image isn't drawn");
}

// An A0 page at 600 dpi (19867 x 28084, 558 M pixels) is past what one render draws; printing
// it at the largest scale that fits draws it, a little less sharp, instead of nothing.
fn a_page_too_large_for_one_render_draws_at_the_scale_that_fits() {
    let doc = open(pdf("[0 0 2384 3370]", b"0 g 100 100 200 200 re f", None));
    let (size, asked) = (doc.page_size(0).unwrap(), 600.0 / 72.0);
    assert!(doc.render(&RenderRequest::page(0, asked), &CancelToken::new()).is_err());
    let scale = RenderRequest::fitting_scale(size, asked);
    let (w, h) = RenderRequest::full_pixels(size, scale);
    assert!(scale < asked && scale > asked * 0.65 && u64::from(w) * u64::from(h) <= 1 << 28, "{scale}: {w} x {h}");
    assert_eq!(RenderRequest::fitting_scale(size, 2.0), 2.0);
}

/// Fuzz finds and hostile files (fuzz/regressions, tests/fixtures, and broken streams built here): each opens, renders and gives its text, or fails with an error; never a panic, a runaway allocation or a hang.
#[test]
fn hostile_files_fail_cleanly() {
    let cases: &[(&str, fn())] = &[
        ("fuzz_01_jpx_in_25_million_tiles", fuzz_01_jpx_in_25_million_tiles),
        ("fuzz_04_jpx_in_4_million_tiles", fuzz_04_jpx_in_4_million_tiles),
        ("fuzz_05_glyph_offset_past_i32", fuzz_05_glyph_offset_past_i32),
        ("fuzz_06_xref_past_the_end", fuzz_06_xref_past_the_end),
        ("fuzz_07_differences_past_i64", fuzz_07_differences_past_i64),
        ("fuzz_11_jbig2_height_classes_without_symbols", fuzz_11_jbig2_height_classes_without_symbols),
        ("fuzz_13_cid_widths_over_45_million_cids", fuzz_13_cid_widths_over_45_million_cids),
        ("fuzz_14_jbig2_patterns_wider_than_128", fuzz_14_jbig2_patterns_wider_than_128),
        ("a_squiggly_underlines_appearance_is_bounded", a_squiggly_underlines_appearance_is_bounded),
        ("free_texts_lines_are_broken_in_linear_time", free_texts_lines_are_broken_in_linear_time),
        ("opening_a_file_with_a_broken_xref_stream", opening_a_file_with_a_broken_xref_stream),
        ("text_of_a_page_with_a_broken_content_stream", text_of_a_page_with_a_broken_content_stream),
        ("cyclic_page_tree", cyclic_page_tree),
        ("huge_image_dims", huge_image_dims),
        ("huge_mediabox", huge_mediabox),
        ("recursive_xobject", recursive_xobject),
        ("type3_glyph_showing_itself", type3_glyph_showing_itself),
        ("pattern_ring", pattern_ring),
        ("type4_nested_procedures", type4_nested_procedures),
        ("type4_idiv_by_zero_and_overflow", type4_idiv_by_zero_and_overflow),
        ("tiling_pattern_with_a_huge_bbox", tiling_pattern_with_a_huge_bbox),
        ("jbig2_halftone_grid", jbig2_halftone_grid),
        ("predictor_huge_columns", predictor_huge_columns),
        ("type3_function_chain", type3_function_chain),
        ("type0_sampled_function_amplification", type0_sampled_function_amplification),
        ("packed_image_huge_dims", packed_image_huge_dims),
    ];
    hayro_interpret::hayro_syntax::with_max_decoded_len(LIMIT, || {
        for (name, case) in cases {
            eprintln!("case: {name}");
            case();
        }
    });
}

/// H-3 (security review): a whole-page render is capped (2^28 pixels, sides to 65532); a page past it draws at the largest scale that fits, and one past the drawing budget in images draws them less sharp.
#[test]
fn renders_are_capped() {
    let cases: &[(&str, fn())] = &[
        ("full_page_renders_are_capped", full_page_renders_are_capped),
        ("a_page_too_large_for_one_render_draws_at_the_scale_that_fits", a_page_too_large_for_one_render_draws_at_the_scale_that_fits),
        ("images_past_the_drawing_budget_are_drawn", images_past_the_drawing_budget_are_drawn),
    ];
    hayro_interpret::hayro_syntax::with_max_decoded_len(LIMIT, || {
        for (name, case) in cases {
            eprintln!("case: {name}");
            case();
        }
    });
}

/// H-1, M-7 (security review): images and masks past the decode limit are decoded within it (mask row buffers, a mask reduced to a pixel), and drawn less sharp rather than left out (JPEG 2000, fax, JPEG).
#[test]
fn decode_limits_hold_and_still_draw() {
    let cases: &[(&str, fn())] = &[
        ("mask_row_buffers", mask_row_buffers),
        ("mask_reduced_to_one_pixel", mask_reduced_to_one_pixel),
        ("a_mask_too_wide_for_the_row_buffers_is_drawn", a_mask_too_wide_for_the_row_buffers_is_drawn),
        ("a_jpx_past_the_limit_is_drawn_less_sharp", a_jpx_past_the_limit_is_drawn_less_sharp),
        ("a_fax_image_past_the_limit_is_drawn_less_sharp", a_fax_image_past_the_limit_is_drawn_less_sharp),
        ("a_reduced_fax_images_sums_are_within_the_limit", a_reduced_fax_images_sums_are_within_the_limit),
        ("a_progressive_jpegs_coefficients_are_within_the_limit", a_progressive_jpegs_coefficients_are_within_the_limit),
        ("a_jpeg_past_the_limit_is_drawn_less_sharp", a_jpeg_past_the_limit_is_drawn_less_sharp),
    ];
    hayro_interpret::hayro_syntax::with_max_decoded_len(LIMIT, || {
        for (name, case) in cases {
            eprintln!("case: {name}");
            case();
        }
    });
}
/// A page of `n` CMYK images, each with its own copy of one ICC profile, as design tools write
/// them (#478: hundreds a page).
fn icc_per_image(n: usize) -> Vec<u8> {
    let icc: &[u8] = include_bytes!("../../../../vendor/hayro-interpret/assets/CGATS001Compat-v2-micro.icc");
    let names: Vec<String> = (0..n).map(|i| format!("/Im{i} {} 0 R", 5 + 2 * i)).collect();
    let content: String = (0..n).map(|i| format!("q 10 0 0 10 {} {} cm /Im{i} Do Q\n", (i % 10) * 12, (i / 10) * 12)).collect();
    let mut objects = vec![
        b"<</Type /Catalog /Pages 2 0 R>>".to_vec(),
        b"<</Type /Pages /Kids [3 0 R] /Count 1>>".to_vec(),
        format!("<</Type /Page /Parent 2 0 R /MediaBox [0 0 120 120] /Contents 4 0 R /Resources <</XObject <<{}>>>>>>", names.join(" ")).into_bytes(),
        stream("", content.as_bytes()),
    ];
    for i in 0..n {
        objects.push(stream(&format!("/Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 /ColorSpace [/ICCBased {} 0 R]", 6 + 2 * i), &[0, 128, 255, 0, 255, 0, 0, 64, 32, 32, 32, 32, 0, 0, 0, 255]));
        objects.push(stream("/N 4", icc));
    }
    with_xref(objects)
}

/// What drawing `bytes`' page leaves held on the thread that drew it (its render caches), in
/// bytes, after the profile's first transform was made there for another document.
fn kept_after_render(bytes: Vec<u8>) -> isize {
    std::thread::spawn(move || {
        let warm = open(icc_per_image(1));
        let _ = warm.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
        let doc = open(bytes);
        let before = LIVE.with(|l| l.get().0);
        let _ = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
        LIVE.with(|l| l.get().0) - before
    })
    .join()
    .unwrap()
}

/// #478: each ICC stream object got its own colour transform (about 660 KB for a CMYK profile)
/// in every rendering thread's cache, so a document whose images each embed the same profile went
/// past 10 GB in 32 pages. One profile is one transform, however many objects carry it.
#[test]
fn copies_of_one_icc_profile_share_one_transform() {
    let one = kept_after_render(icc_per_image(1));
    let many = kept_after_render(icc_per_image(60));
    assert!(many < one + 60 * (16 << 10), "60 copies of a profile kept {many} bytes, one {one}");
}

/// `pages` pages, each showing a glyph of `fonts` Type 3 fonts of its own, as a converter's
/// invisible text layer does (#549): each font lists 100 `/CharProcs` entries, one glyph
/// program that only sets metrics, and no two merge (their `/Widths` differ).
fn type3_layer(pages: usize, fonts: usize) -> Vec<u8> {
    let names: String = (0..100).map(|g| format!("/g{g} ")).collect();
    let procs: String = (0..100).map(|g| format!("/g{g} 3 0 R ")).collect();
    let mut objects = vec![b"<</Type /Catalog /Pages 2 0 R>>".to_vec(), Vec::new(), stream("", b"500 0 0 0 500 700 d1")];
    let mut kids = String::new();
    for p in 0..pages {
        let (mut used, mut text) = (String::new(), String::from("BT 3 Tr "));
        for f in 0..fonts {
            let widths = format!("{} {}", 1000 + p * fonts + f, "500 ".repeat(99));
            objects.push(format!("<</Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 65 /LastChar 164 /Widths [{widths}] /Encoding <</Type /Encoding /Differences [65 {names}]>> /CharProcs <<{procs}>> /Resources <<>>>>").into_bytes());
            used.push_str(&format!("/F{f} {} 0 R ", objects.len()));
            text.push_str(&format!("/F{f} 10 Tf 1 0 0 1 {} {} Tm (A) Tj ", 20 + f % 10 * 50, 700 - f / 10 * 20));
        }
        text.push_str("ET");
        objects.push(stream("", text.as_bytes()));
        objects.push(format!("<</Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources <</Font <<{used}>>>> /Contents {} 0 R>>", objects.len()).into_bytes());
        kids.push_str(&format!("{} 0 R ", objects.len()));
    }
    objects[1] = format!("<</Type /Pages /Kids [{kids}] /Count {pages}>>").into_bytes();
    with_xref(objects)
}

/// What drawing and reading the text of the first `n` pages of `bytes`, one after another,
/// leaves held on the thread that did it, in bytes; each page's text is checked as it goes.
fn kept_after_pages(bytes: Vec<u8>, n: usize, fonts: usize) -> isize {
    std::thread::spawn(move || {
        let doc = open(bytes);
        let before = LIVE.with(|l| l.get().0);
        for i in (0..n).chain([0]) {
            let _ = doc.render(&RenderRequest::page(i, 0.5), &CancelToken::new()).unwrap();
            assert_eq!(doc.text_page(i).unwrap().text().matches('A').count(), fonts, "page {}", i + 1);
        }
        LIVE.with(|l| l.get().0) - before
    })
    .join()
    .unwrap()
}

/// #549: a thread's render cache kept every font of every page it drew or read until the document
/// closed, so a layer of 500 distinct Type 3 fonts a page held 590 MB a thread after 16 pages
/// (gigabytes in the app). It keeps the fonts of the pages it drew last: what a pass leaves
/// doesn't grow with the pages passed.
#[test]
fn distinct_type3_fonts_page_after_page_dont_pile_up() {
    let two = kept_after_pages(type3_layer(8, 40), 2, 40);
    let eight = kept_after_pages(type3_layer(8, 40), 8, 40);
    assert!(eight < two + two / 2, "8 pages kept {eight} bytes, 2 pages {two}");
}

/// #478: a closed document stayed parsed in the render caches of threads that had drawn it (the
/// tile workers until their next render, the recent files' thumbnailer for good), with what its
/// pages decoded: closing a tab gave back almost nothing. Its backend going drops them everywhere,
/// also on a thread whose earlier render stopped at its drawing budget (which poisoned its lock).
#[test]
fn a_closed_document_leaves_no_render_caches_behind() {
    let engine = std::sync::Arc::new(Pdf::new(icc_per_image(4)).unwrap());
    let parsed = std::sync::Arc::downgrade(&engine);
    let doc = Document::from_engine(engine).unwrap();
    let (drawn, wait_drawn) = std::sync::mpsc::channel();
    let (release, wait_release) = std::sync::mpsc::channel::<()>();
    let worker = {
        let doc = doc.clone();
        std::thread::spawn(move || {
            // A page past its drawing budget stops by unwinding out of the render cache's lock.
            let content: String = (0..125).map(|i| format!("q 10 0 0 10 {} {} cm /Im Do Q ", i % 13 * 10, i / 13 * 10)).collect();
            let dict = "/Type /XObject /Subtype /Image /Width 30000 /Height 30000 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode";
            let stopped = open(pdf("[0 0 130 100]", content.as_bytes(), Some((dict, &fixture("jpeg-8-black.jpg")))));
            assert!(stopped.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap().truncated);
            doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
            drop(doc);
            drawn.send(()).unwrap();
            // Idle and alive, as a tile worker waits for its next job.
            let _ = wait_release.recv();
        })
    };
    wait_drawn.recv().unwrap();
    drop(doc);
    let left = parsed.upgrade().is_some();
    release.send(()).unwrap();
    worker.join().unwrap();
    assert!(!left, "the closed document is still parsed in an idle thread's render cache");
}

#[test]
fn invalid_stroke_width_cannot_make_pattern_coverage_negative() {
    let huge = format!("1{}", "0".repeat(309));
    let content = format!("/Pattern CS /P SCN {huge} 0 0 {huge} 0 0 cm 0 0 0 0 0 0 cm
        -5 w 2 J [.01 .03] 0 d BT /F1 12 Tf 1 Tr (A) Tj ET");
    let resources = "<< /Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >>
        /Pattern << /P << /PatternType 2 /Shading << /ShadingType 2 /ColorSpace /DeviceGray
        /Coords [0 0 0 0] /Function << /FunctionType 2 /Domain [0 1] /N 1 >> >> >> >> >>";
    let doc = open(pdf_with_resources("[0 0 1 1]", content.as_bytes(), resources, vec![]));
    doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
}

#[path = "../fixtures/heavy_page.rs"]
mod heavy_page;

/// #641: a wide band exhausts the scene on declared image sizes. The same
/// images fit in their own tiles. Check both caller-owned and straight RGBA.
#[test]
fn dense_band_retries_in_tiles() {
    let mut body: String = (0..24).map(|i| format!("q 10 0 0 10 {} 20 cm /Im Do Q\n", i * 128)).collect();
    body.push_str("0 0 1 rg 20 0 3010 8 re f");
    let dict = "/Type /XObject /Subtype /Image /Width 30000 /Height 30000 /ColorSpace /DeviceGray /BitsPerComponent 8 /Filter /DCTDecode";
    let doc = open(pdf("[0 0 3072 32]", body.as_bytes(), Some((dict, &fixture("jpeg-8-black.jpg")))));
    let req = RenderRequest::page(0, 1.).region(PixelRect::new(1, 1, 3070, 31));
    let cancel = CancelToken::new();
    let b = doc.render(&req, &cancel).unwrap();
    assert!(!b.truncated);
    let mut pixels = vec![0; 3072 * 31 * 4];
    assert!(!doc.render_into(&req, &mut pixels, 3072, &cancel).unwrap().truncated);
    for (row, direct) in b.data.as_chunks::<{ 3070 * 4 }>().0.iter().zip(pixels.as_chunks::<{ 3072 * 4 }>().0) {
        assert!(row.as_slice() == &direct[..row.len()]);
    }
    let px = |x: usize, y: usize| &b.data[(y * 3070 + x) * 4..][..3];
    for i in 0..24usize {
        assert_eq!(px(i * 128 + 4, 6), [0; 3]);
    }
    assert_eq!(px(3000, 27), [0, 0, 255]);

    // A reduced decode that never supplied pixels is not a successful retry.
    let missing = open(pdf("[0 0 3072 32]", body.as_bytes(), Some((dict, b"a"))));
    assert!(missing.render(&req, &cancel).unwrap().truncated);
}

/// #641: the page's last rows and the bar painted after all 9 million segments
/// disappeared, even from a strip containing only a few rows.
#[test]
#[ignore = "full nine-million-segment print sweep; run with --release --ignored"]
fn heavy_page_is_complete() {
    let objects = heavy_page::objects().into_iter().map(String::into_bytes).collect();
    let doc = open(with_xref(objects));
    for (scale, bands) in [(1., false), (1.64, false), (3., false), (600. / 72., true), (600. / 72., false)] {
        let (w, h) = RenderRequest::full_pixels(doc.page_size(0).unwrap(), scale);
        let rows = if bands { (16 << 20) / (4 * w) } else { h };
        let mut count = 0;
        for y in (0..h).step_by(rows as usize) {
            let req = RenderRequest::page(0, scale).region(PixelRect::new(0, y, w, rows)).threads(4);
            let b = doc.render(&req, &CancelToken::new()).unwrap();
            assert!(!b.truncated, "{scale}x at {y}");
            let sample = |x: u32, row: u32| &b.data[((row - y) * w + x) as usize * 4..][..3];
            let px = |n| (n as f32 * scale) as u32;
            for i in 0..1000 {
                let row = px(714 - i / 40 * 28);
                if (y..y + b.height).contains(&row) {
                    assert!((px(22 + i % 40 * 14)..px(32 + i % 40 * 14)).any(|x| sample(x, row)[0] < 160), "{scale}x shape {i}");
                    count += 1;
                }
            }
            if y + b.height == h {
                assert_eq!(sample(px(300), px(745)), [0, 0, 255]);
            }
        }
        assert_eq!(count, 1000);
    }
}
