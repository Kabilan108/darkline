//! Regression tests for BrotliDecode (with PNG/TIFF predictors and XRef/content streams, #464)
//! and encrypted PDFs with damaged cross-reference tables (#466).

use reader_core::{CancelToken, Document, ErrorKind, RenderRequest};

/// Uncompressed zlib stream (stored DEFLATE blocks) with Adler-32 checksum.
fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = vec![0x78, 0x01];
    let chunks: Vec<&[u8]> = if raw.is_empty() { vec![&[][..]] } else { raw.chunks(65535).collect() };
    for (i, chunk) in chunks.iter().enumerate() {
        let last = u8::from(i + 1 == chunks.len());
        let len = chunk.len() as u16;
        out.push(last);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
    }
    let (mut s1, mut s2) = (1_u32, 0_u32);
    for &b in raw {
        s1 = (s1 + u32::from(b)) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    out.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());
    out
}

/// RFC 7932 Brotli uncompressed metablock encoding for payloads up to 65536 bytes.
fn brotli_stored(raw: &[u8]) -> Vec<u8> {
    if raw.is_empty() {
        // WBITS=0 (1b), ISLAST=1 (1b), ISLASTEMPTY=1 (1b) -> 0b0000_0110
        return vec![0x06];
    }
    assert!(raw.len() <= 65536);
    // WBITS=0 (bit 0), ISLAST=0 (bit 1), MNIBBLES=00 (bits 2..3 -> 4 nibbles),
    // MLEN-1 (bits 4..19), ISUNCOMPRESSED=1 (bit 20), 3 zero padding bits -> 3 bytes.
    let hdr = (((raw.len() - 1) as u32) << 4) | (1 << 20);
    let mut out = Vec::with_capacity(raw.len() + 4);
    out.extend_from_slice(&hdr.to_le_bytes()[..3]);
    out.extend_from_slice(raw);
    // Final empty metablock: ISLAST=1 (bit 0), ISLASTEMPTY=1 (bit 1) -> 0x03.
    out.push(0x03);
    out
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let (a, b, c) = (i32::from(a), i32::from(b), i32::from(c));
    let p = a + b - c;
    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

/// Apply a PDF /Predictor encoding to an 8-bit image (`w * h * bpp` bytes).
fn encode_predictor(raw: &[u8], w: usize, h: usize, bpp: usize, predictor: u8) -> Vec<u8> {
    let row_len = w * bpp;
    assert_eq!(raw.len(), row_len * h);
    match predictor {
        1 => raw.to_vec(),
        2 => {
            // TIFF Predictor 2: horizontal differencing per component.
            let mut out = Vec::with_capacity(raw.len());
            for row in raw.chunks_exact(row_len) {
                for i in 0..row_len {
                    let left = if i >= bpp { row[i - bpp] } else { 0 };
                    out.push(row[i].wrapping_sub(left));
                }
            }
            out
        }
        10..=15 => {
            let mut out = Vec::with_capacity((row_len + 1) * h);
            let zero = vec![0_u8; row_len];
            for r in 0..h {
                let cur = &raw[r * row_len..(r + 1) * row_len];
                let prev = if r == 0 { &zero[..] } else { &raw[(r - 1) * row_len..r * row_len] };
                // For PNG Optimum (15), rotate across all 5 PNG filter types per row.
                let filt = if predictor == 15 { (r % 5) as u8 } else { predictor - 10 };
                out.push(filt);
                for i in 0..row_len {
                    let a = if i >= bpp { cur[i - bpp] } else { 0 };
                    let b = prev[i];
                    let c = if i >= bpp { prev[i - bpp] } else { 0 };
                    let pred = match filt {
                        0 => 0,
                        1 => a,
                        2 => b,
                        3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                        4 => paeth(a, b, c),
                        _ => unreachable!(),
                    };
                    out.push(cur[i].wrapping_sub(pred));
                }
            }
            out
        }
        _ => unreachable!(),
    }
}

fn assemble_pdf(version: &str, objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = format!("%PDF-{version}\n").into_bytes();
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1)
            .as_bytes(),
    );
    out
}

fn image_pdf(w: usize, h: usize, filter: &str, decode_parms: &str, stream_bytes: &[u8]) -> Vec<u8> {
    let content = b"q 64 0 0 64 0 0 cm /Im0 Do Q";
    let mut img = format!(
        "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /{filter} {decode_parms} /Length {} >>\nstream\n",
        stream_bytes.len()
    )
    .into_bytes();
    img.extend_from_slice(stream_bytes);
    img.extend_from_slice(b"\nendstream");

    let mut content_obj = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    content_obj.extend_from_slice(content);
    content_obj.extend_from_slice(b"\nendstream");

    assemble_pdf(
        "2.0",
        &[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 64 64] /Resources << /XObject << /Im0 5 0 R >> >> /Contents 4 0 R >>".to_vec(),
            content_obj,
            img,
        ],
    )
}

// A Flate image past the stream limit used to draw only its first rows. Reduce
// the same page at fractional phase both with room for all samples and without.
#[test]
fn a_reduced_flate_image_keeps_every_row_and_its_device_phase() {
    let (w, h) = (191, 173);
    let raw: Vec<u8> = (0..w * h).flat_map(|i| [(i % w) as u8, (i / w) as u8, (i * 47) as u8]).collect();
    let req = RenderRequest::page(0, 0.843);
    let cancel = CancelToken::new();
    for predictor in [1, 2, 15] {
        let data = zlib_stored(&encode_predictor(&raw, w, h, 3, predictor));
        let params = format!("/Decode [1 0 0 1 0 1] /DecodeParms << /Predictor {predictor} /Colors 3 /Columns {w} >>");
        let bytes = image_pdf(w, h, "FlateDecode", &params, &data);
        let render = || Document::from_bytes(bytes.clone(), None).unwrap().render(&req, &cancel).unwrap();
        let reference = render();
        let reduced = hayro_interpret::hayro_syntax::with_max_decoded_len(32 << 10, render);
        assert!(reference.data == reduced.data, "different pixels with predictor {predictor}");
    }
}

#[test]
fn brotli_decode_png_and_tiff_predictors_match_flate_pixel_for_pixel() {
    // 5x5 RGB gradient with varied channel deltas so every predictor produces distinct bytes.
    let (w, h, bpp) = (5_usize, 5_usize, 3_usize);
    let mut raw = Vec::with_capacity(w * h * bpp);
    for y in 0..h {
        for x in 0..w {
            raw.push(((x * 53 + y * 29 + 17) & 0xff) as u8);
            raw.push(((x * 19 + y * 61 + 83) & 0xff) as u8);
            raw.push(((x * 97 + y * 13 + 211) & 0xff) as u8);
        }
    }

    let cancel = CancelToken::new();
    let req = RenderRequest::page(0, 1.0);

    for predictor in [1_u8, 2, 10, 11, 12, 13, 14, 15] {
        let filtered = encode_predictor(&raw, w, h, bpp, predictor);
        let parms = if predictor == 1 {
            String::new()
        } else {
            format!("/DecodeParms << /Predictor {predictor} /Colors 3 /BitsPerComponent 8 /Columns {w} >>")
        };

        let flate_pdf = image_pdf(w, h, "FlateDecode", &parms, &zlib_stored(&filtered));
        let mut brotli_stream = brotli_stored(&filtered);
        // Trailing whitespace after the Brotli stream is common in PDF streams and must be ignored.
        brotli_stream.extend_from_slice(b"\r\n");
        let brotli_pdf = image_pdf(w, h, "BrotliDecode", &parms, &brotli_stream);

        let flate_bmp = Document::from_bytes(flate_pdf, None).unwrap().render(&req, &cancel).unwrap();
        let brotli_bmp = Document::from_bytes(brotli_pdf, None).unwrap().render(&req, &cancel).unwrap();

        assert_eq!(flate_bmp.width, brotli_bmp.width, "predictor {predictor}");
        assert_eq!(flate_bmp.height, brotli_bmp.height, "predictor {predictor}");
        assert_eq!(
            flate_bmp.data, brotli_bmp.data,
            "BrotliDecode with predictor {predictor} must match FlateDecode pixel-for-pixel"
        );
    }

    // Also verify a real Huffman-compressed Brotli stream (2x2 RGB red/green/blue/yellow
    // with PNG Up predictor 12) matches its Flate control pixel-for-pixel.
    let quad_rgb: [u8; 12] = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    let quad_png_up_flate = zlib_stored(&encode_predictor(&quad_rgb, 2, 2, 3, 12));
    let quad_png_up_brotli: &[u8] = b"\x1b\r\x00\xf8\xa7\x01\xfe\x05\x02\x96&\xb8D\x01?\xe4\x13";
    let parms12 = "/DecodeParms << /Predictor 12 /Colors 3 /BitsPerComponent 8 /Columns 2 >>";
    let f12 = Document::from_bytes(image_pdf(2, 2, "FlateDecode", parms12, &quad_png_up_flate), None)
        .unwrap()
        .render(&req, &cancel)
        .unwrap();
    let b12 = Document::from_bytes(image_pdf(2, 2, "BrotliDecode", parms12, quad_png_up_brotli), None)
        .unwrap()
        .render(&req, &cancel)
        .unwrap();
    assert_eq!(f12.data, b12.data, "compressed Brotli PNG Up 12 must match Flate");
}

#[test]
fn brotli_decode_xref_stream_and_content_stream_open_and_extract_text() {
    let content_raw = b"BT /F1 18 Tf 20 60 Td (Brotli XRef OK) Tj ET";
    let content_br = brotli_stored(content_raw);

    let mut content_obj = format!(
        "<< /Filter /BrotliDecode /Length {} >>\nstream\n",
        content_br.len()
    )
    .into_bytes();
    content_obj.extend_from_slice(&content_br);
    content_obj.extend_from_slice(b"\nendstream");

    let objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 240 120] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_vec(),
        content_obj,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];

    let mut out = b"%PDF-2.0\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }

    // Object 6: Brotli-compressed XRef stream with PNG Up predictor 12 (W = [1 4 1], 7 entries).
    let xref_pos = out.len();
    let mut xref_raw = Vec::new();
    xref_raw.extend_from_slice(&[0, 0, 0, 0, 0, 255]);
    for &off in &offsets {
        xref_raw.push(1);
        xref_raw.extend_from_slice(&(off as u32).to_be_bytes());
        xref_raw.push(0);
    }
    xref_raw.push(1);
    xref_raw.extend_from_slice(&(xref_pos as u32).to_be_bytes());
    xref_raw.push(0);

    let xref_pred = encode_predictor(&xref_raw, 6, 7, 1, 12);
    let xref_br = brotli_stored(&xref_pred);

    out.extend_from_slice(
        format!(
            "6 0 obj\n<< /Type /XRef /Size 7 /Root 1 0 R /W [1 4 1] /Filter /BrotliDecode /DecodeParms << /Predictor 12 /Columns 6 >> /Length {} >>\nstream\n",
            xref_br.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(&xref_br);
    out.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{xref_pos}\n%%EOF\n").as_bytes());

    let doc = Document::from_bytes(out, None).expect("Brotli XRef stream PDF must open");
    assert_eq!(doc.page_count(), 1);
    let text = doc.text_page(0).unwrap().text();
    assert!(text.contains("Brotli XRef OK"), "unexpected text: {text:?}");
}

#[test]
fn brotli_decode_rejects_corrupt_and_invalid_predictor_without_panicking() {
    let bad_pdf = image_pdf(2, 2, "BrotliDecode", "", &[0xff, 0xff, 0xff]);
    let doc = Document::from_bytes(bad_pdf, None).unwrap();
    let _ = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new());

    let zero_cols = image_pdf(
        2,
        2,
        "BrotliDecode",
        "/DecodeParms << /Predictor 2 /Columns 0 >>",
        &brotli_stored(&[1, 2, 3, 4]),
    );
    let doc = Document::from_bytes(zero_cols, None).unwrap();
    let _ = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new());
}

fn plain_text_pdf(msg: &str) -> Vec<u8> {
    let content = format!("BT /F1 14 Tf 20 60 Td ({msg}) Tj ET");
    let mut content_obj = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    content_obj.extend_from_slice(content.as_bytes());
    content_obj.extend_from_slice(b"\nendstream");

    assemble_pdf(
        "1.7",
        &[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 240 120] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_vec(),
            content_obj,
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ],
    )
}

fn encrypt_options(user_password: &str, owner_password: &str) -> reader_ops::edit::EncryptOptions {
    reader_ops::edit::EncryptOptions {
        user_password: user_password.into(),
        owner_password: owner_password.into(),
        print: true,
        print_high_quality: true,
        modify: true,
        copy: true,
        annotate: true,
        fill_forms: true,
        accessibility: true,
        assemble: true,
        encrypt_metadata: true,
    }
}

fn encrypt_pdf(
    plain: Vec<u8>,
    user_password: &str,
    owner_password: &str,
    object_streams: Option<bool>,
) -> Vec<u8> {
    use reader_ops::edit::{SaveMode, SaveOptions};
    let doc = reader_ops::edit::open(std::sync::Arc::new(reader_ops::Bytes::Owned(plain)), None, None).unwrap();
    let enc = encrypt_options(user_password, owner_password);
    doc.to_bytes(&SaveOptions {
        mode: SaveMode::Rewrite,
        object_streams,
        encrypt: Some(enc),
        ..Default::default()
    })
    .unwrap()
}

fn corrupt_startxref(pdf: &[u8]) -> Vec<u8> {
    let at = pdf.windows(9).rposition(|w| w == b"startxref").expect("startxref present");
    let mut broken = pdf[..at].to_vec();
    broken.extend_from_slice(b"startxref\n12\n%%EOF\n");
    broken
}

#[test]
fn encrypted_pdf_with_damaged_xref_reports_encrypted_and_opens_with_password() {
    let encrypted = encrypt_pdf(plain_text_pdf("Secret Damaged XRef"), "secret", "owner", None);
    let broken = corrupt_startxref(&encrypted);

    let Err(err) = Document::from_bytes(broken.clone(), None) else {
        panic!("must fail without password");
    };
    assert_eq!(err.kind, ErrorKind::Encrypted, "expected Encrypted, got: {err:?}");

    let Err(err) = Document::from_bytes(broken.clone(), Some("wrong")) else {
        panic!("must fail with wrong password");
    };
    assert_eq!(err.kind, ErrorKind::Encrypted, "expected Encrypted, got: {err:?}");

    let doc = Document::from_bytes(broken, Some("secret")).expect("must open with right password");
    assert_eq!(doc.page_count(), 1);
    let text = doc.text_page(0).unwrap().text();
    assert!(text.contains("Secret Damaged XRef"), "unexpected decrypted text: {text:?}");
}

#[test]
fn encrypted_objstm_pdf_with_damaged_xref_reports_encrypted_and_opens_with_password() {
    let encrypted = encrypt_pdf(plain_text_pdf("Encrypted ObjStm XRef"), "secret", "owner", Some(true));
    assert!(encrypted.windows(7).any(|w| w == b"/ObjStm"), "expected object streams in test fixture");
    let broken = corrupt_startxref(&encrypted);

    let Err(err) = Document::from_bytes(broken.clone(), None) else {
        panic!("must fail without password");
    };
    assert_eq!(err.kind, ErrorKind::Encrypted, "expected Encrypted, got: {err:?}");

    let Err(err) = Document::from_bytes(broken.clone(), Some("wrong")) else {
        panic!("must fail with wrong password");
    };
    assert_eq!(err.kind, ErrorKind::Encrypted, "expected Encrypted, got: {err:?}");

    let doc = Document::from_bytes(broken, Some("secret")).expect("must open encrypted ObjStm PDF with password");
    assert_eq!(doc.page_count(), 1);
    let text = doc.text_page(0).unwrap().text();
    assert!(text.contains("Encrypted ObjStm XRef"), "unexpected decrypted text: {text:?}");
}

#[test]
fn encrypted_pdf_with_empty_user_password_and_damaged_xref_opens_cleanly() {
    let encrypted = encrypt_pdf(plain_text_pdf("Empty Password XRef"), "", "owner", None);
    let broken = corrupt_startxref(&encrypted);

    let doc = Document::from_bytes(broken, None).expect("empty-user-password PDF with damaged xref must open");
    assert_eq!(doc.page_count(), 1);
    let text = doc.text_page(0).unwrap().text();
    assert!(text.contains("Empty Password XRef"), "unexpected decrypted text: {text:?}");
}

/// A clear page and an encrypted attachment, with or without the /AuthEvent that
/// pdf.js's encrypted-attachment.pdf omits. Exercise both /Crypt and implicit /EFF.
fn attachment_pdf(ef_open: bool) -> Vec<u8> {
    use super::cjk_and_jpx::{obj, stream};
    use reader_ops::pdf::{Obj, crypt::Encryptor, obj::{Identity, write_dict}};

    let writer = Encryptor::new(&encrypt_options("secret", "owner")).unwrap();
    let mut dict = writer.dict().clone();
    let Some(Obj::Dict(cf)) = dict.get_mut(b"CF") else { unreachable!() };
    let Some(Obj::Dict(filter)) = cf.get_mut(b"StdCF") else { unreachable!() };
    if ef_open {
        filter.set("AuthEvent", Obj::name(b"EFOpen"));
    } else {
        filter.remove(b"AuthEvent");
    }
    dict.set("StmF", Obj::name(b"Identity"));
    dict.set("StrF", Obj::name(b"Identity"));
    dict.set("EFF", Obj::name(b"StdCF"));
    let mut encryption = Vec::new();
    write_dict(&mut encryption, &dict, &mut Identity, &[]);
    let data = writer.encrypt(b"attachment contents");
    let mut out = assemble_pdf("1.7", &[
        obj("<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a) << /Type /Filespec /F (a) /EF << /F 7 0 R >> >>] >> >> >>"),
        obj("<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
        obj("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 240 120] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"),
        stream("", b"BT /F1 14 Tf 20 60 Td (Attachment Only XRef) Tj ET"),
        obj("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"),
        encryption,
        stream("/Type /EmbeddedFile /Filter [/Crypt] /DecodeParms [<< /Name /StdCF >>]", &data),
        stream("/Type /EmbeddedFile", &data),
    ]);
    let at = out.windows(5).rposition(|w| w == b"/Root").unwrap();
    out.splice(at..at, b"/Encrypt 6 0 R /ID [<66> <66>] ".iter().copied());
    out
}

#[test]
fn attachment_only_pdf_with_damaged_xref_opens_without_password() {
    use hayro_interpret::hayro_syntax::{Pdf, object::{ObjectIdentifier, Stream}};

    for ef_open in [true, false] {
        let broken = corrupt_startxref(&attachment_pdf(ef_open));
        let doc = Document::from_bytes(broken.clone(), None).unwrap();
        assert_eq!(doc.page_count(), 1);
        assert!(doc.text_page(0).unwrap().text().contains("Attachment Only XRef"));
        let image = doc.render(&RenderRequest::page(0, 1.0), &CancelToken::new()).unwrap();
        assert!(image.data.iter().any(|&c| c < 128));

        let locked = Pdf::new(broken.clone()).unwrap();
        let unlocked = Pdf::new_with_password(broken, "secret").unwrap();
        for n in [7, 8] {
            let id = ObjectIdentifier::new(n, 0);
            assert!(locked.xref().get::<Stream<'_>>(id).unwrap().raw_data().is_empty());
            assert_eq!(&*unlocked.xref().get::<Stream<'_>>(id).unwrap().raw_data(), b"attachment contents");
        }
    }
}

#[test]
fn unencrypted_pdf_with_damaged_xref_still_opens_cleanly() {
    let broken = corrupt_startxref(&plain_text_pdf("Plain Damaged XRef"));
    let doc = Document::from_bytes(broken, None).expect("unencrypted damaged xref must still open");
    assert_eq!(doc.page_count(), 1);
    let text = doc.text_page(0).unwrap().text();
    assert!(text.contains("Plain Damaged XRef"), "unexpected text: {text:?}");
}