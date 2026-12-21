use crate::common::*;
use std::{fs, path::Path};

#[cfg(unix)]
#[test]
fn certificate_inputs_reject_special_files() {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};

    let dir = tmp("signature-special-files");
    let input = fixture(&dir);
    let keys = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/signing");
    let pem = keys.join("test.pem");
    let fifo = dir.join("identity.fifo");
    let path = std::ffi::CString::new(s(&fifo)).unwrap();
    // SAFETY: the path is a live, NUL-terminated string.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);

    let mut accepted = Vec::new();
    for args in [
        vec!["certs", "list", "--pem", s(&fifo)],
        vec!["certs", "list", "--pem", s(&pem), "--key", s(&fifo)],
        vec!["signatures", s(&input), "--trust-root", s(&fifo)],
        vec!["signatures", s(&input), "--timestamp-root", s(&fifo)],
    ] {
        let path = fifo.clone();
        let bytes = fs::read(&pem).unwrap();
        let writer = std::thread::spawn(move || {
            // The writer only lets an open of the FIFO return; a reader that rejects the file and
            // closes it early (broken pipe) is what the test wants, not a failure.
            if let Ok(mut file) = fs::OpenOptions::new().write(true).open(path) {
                let _ = file.write_all(&bytes);
            }
        });
        let output = run(&args);
        // The rejecting implementation never opens the FIFO. Give the writer
        // a reader before joining it; the small fixture fits in the pipe.
        let reader = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&fifo)
            .unwrap();
        writer.join().unwrap();
        drop(reader);
        if output.status.success()
            || !String::from_utf8_lossy(&output.stderr).contains("not a regular file")
        {
            accepted.push(format!(
                "{args:?}: status {:?}, stderr {}",
                output.status.code(),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }
    let path = fifo.clone();
    let bytes = fs::read(&pem).unwrap();
    let writer = std::thread::spawn(move || {
        // The writer only lets an open of the FIFO return; a reader that rejects the file and
        // closes it early (broken pipe) is what the test wants, not a failure.
        if let Ok(mut file) = fs::OpenOptions::new().write(true).open(path) {
            let _ = file.write_all(&bytes);
        }
    });
    // Construction reads the local root but never sends a timestamp request.
    let result = reader_ops::edit::certificate::TimestampServer::new(
        "http://timestamp.invalid",
        Some(&fifo),
    );
    let reader = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(&fifo)
        .unwrap();
    writer.join().unwrap();
    drop(reader);
    if !result.is_err_and(|e| e.to_string().contains("not a regular file")) {
        accepted.push("timestamp server root".into());
    }
    assert!(
        accepted.is_empty(),
        "special files were not rejected: {accepted:#?}"
    );
}

#[test]
fn verification_roots_reject_oversized_files() {
    let dir = tmp("signature-root-size");
    let input = fixture(&dir);
    let pem = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/signing/test.pem");
    let oversized = dir.join("root.pem");
    fs::copy(pem, &oversized).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&oversized)
        .unwrap()
        .set_len((16 << 20) + 1)
        .unwrap();
    let mut accepted = Vec::new();
    for flag in ["--trust-root", "--timestamp-root"] {
        let output = run(&["signatures", s(&input), flag, s(&oversized)]);
        if output.status.success()
            || !String::from_utf8_lossy(&output.stderr).contains("exceeds 16 MiB")
        {
            accepted.push(flag);
        }
    }
    let result = reader_ops::edit::certificate::TimestampServer::new(
        "http://timestamp.invalid",
        Some(&oversized),
    );
    if !result.is_err_and(|e| e.to_string().contains("exceeds 16 MiB")) {
        accepted.push("timestamp server root");
    }
    assert!(
        accepted.is_empty(),
        "oversized roots were not rejected: {accepted:?}"
    );
}

fn s(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn sign_twice_and_detect_changed_page_text() {
    let d = tmp("signatures");
    let input = fixture(&d);
    let first = d.join("first.pdf");
    let second = d.join("second.pdf");
    // The same self-signed P-256 test identity in both formats, valid from 2000 through 2099.
    let keys = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/signing");
    let p12 = keys.join("test.p12");
    let args = ["sign", "--p12", s(&p12), "--password-stdin", s(&input), "-o", s(&first)];
    let wrong = run_stdin(&args, b"wrong\n");
    assert!(!wrong.status.success());
    assert!(!first.exists(), "wrong password left a signed copy");

    let signed = run_stdin(&args, b"fixture\n");
    assert!(signed.status.success(), "{}", String::from_utf8_lossy(&signed.stderr));
    let original_revision = fs::read(&first).unwrap();
    // Choosing only a timestamp root must not opt inspection into signer trust.
    let inspected = json(&["signatures", s(&first), "--timestamp-root", s(&keys.join("test.pem"))]);
    assert_eq!(inspected["signatures"][0]["trust"], "not_checked");
    ok(&["sign", "--pem", s(&keys.join("test.pem")), s(&first), "-o", s(&second)]);
    let mut bytes = fs::read(&second).unwrap();
    assert!(bytes.starts_with(&original_revision), "second signing rewrote the first revision");

    let report = json(&["signatures", s(&second)]);
    assert_eq!(report["schema"], "reader.signatures/1");
    let signatures = report["signatures"].as_array().unwrap();
    assert_eq!(signatures.len(), 2, "{report}");
    for later in [true, false] {
        assert!(signatures.iter().any(|sig| sig["later_revision"] == later && sig["integrity"] == "valid"), "{report}");
    }
    let version = d.join("signed-version.pdf");
    let extract = ["signatures", s(&second), "--signed-version", "1", "-o", s(&version)];
    ok(&extract);
    assert_eq!(fs::read(&version).unwrap(), original_revision);
    assert!(!run(&extract).status.success(), "overwrote an existing file");
    fs::remove_file(&version).unwrap();

    // Change text covered by both signatures without shifting any PDF offsets.
    let text = b"Hello World";
    let at = bytes.windows(text.len()).position(|w| w == text).unwrap();
    bytes[at] = b'J';
    fs::write(&second, bytes).unwrap();
    let failed = run(&["signatures", s(&second), "--json"]);
    assert!(!failed.status.success());
    let report: serde_json::Value =
        serde_json::from_slice(&failed.stdout).unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&failed.stderr)));
    let signatures = report["signatures"].as_array().unwrap();
    assert_eq!(signatures.len(), 2, "{report}");
    assert!(signatures.iter().all(|sig| sig["integrity"] == "invalid"), "{report}");
    assert!(!run(&extract).status.success());
    assert!(!version.exists(), "published a revision with changed signed bytes");
}

#[test]
fn certify_then_collect_four_approvals() {
    let dir = tmp("certified-approvals");
    let mut pdf = fixture(&dir);
    assert_eq!(run(&["verify", s(&pdf)]).status.code(), Some(1));

    // Certification permits signing existing fields, not adding new ones.
    for i in 1..=4 {
        let area = format!("72,{},220,48", 200 + 60 * i);
        ok(&["form", "add", s(&pdf), "--in-place", "-p", "1", "--name", &format!("approval{i}"), "--type", "signature", "--box", &area]);
    }
    let mut fingerprints = Vec::new();
    for i in 0..5 {
        let name = format!("Signer {i}");
        let pem = dir.join(format!("{i}.pem"));
        let create = ["certs", "create", "--name", &name, "-o", s(&pem)];
        ok(&create);
        if i == 0 {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(fs::metadata(&pem).unwrap().permissions().mode() & 0o777, 0o600);
            }
            assert!(!run(&create).status.success(), "replaced the private identity");
        }
        let certs = json(&["certs", "list", "--cert", s(&pem)]);
        fingerprints.push(certs["certificates"][0]["fingerprint"].as_str().unwrap().to_owned());
        let next = dir.join(format!("{i}.pdf"));
        let field = format!("approval{i}");
        let mut args = vec!["sign", s(&pdf), "--cert", s(&pem), "-o", s(&next)];
        if i == 0 {
            args.extend(["--certify", "2", "--visible", "72,200,220,48", "--pades", "b-b"]);
        } else {
            args.extend(["--field", &field]);
        }
        ok(&args);
        pdf = next;
        if i == 0 {
            let untrusted = run(&["verify", s(&pdf), "--json"]);
            assert_eq!(untrusted.status.code(), Some(1));
            let report: serde_json::Value = serde_json::from_slice(&untrusted.stdout).unwrap();
            assert_eq!(report["signatures"][0]["trust"], "untrusted", "{report}");
            let trusted = json(&["verify", s(&pdf), "--trust-root", s(&pem)]);
            assert_eq!(trusted["signatures"][0]["doc_mdp"], 2, "{trusted}");
            assert_eq!(trusted["signatures"][0]["trust"], "trusted", "{trusted}");
        }
        fs::remove_file(pem).unwrap();
    }
    let report = json(&["signatures", s(&pdf)]);
    let signatures = report["signatures"].as_array().unwrap();
    assert_eq!(signatures.len(), 5, "{report}");
    assert_eq!(signatures.iter().filter(|sig| sig["later_revision"] == true).count(), 4, "{report}");
    for fingerprint in fingerprints {
        assert!(signatures.iter().any(|sig| sig["fingerprint"] == fingerprint && sig["integrity"] == "valid"), "{report}");
    }
}

/// The offset of the last cross-reference section, which a later revision's /Prev names.
fn last_xref(bytes: &[u8]) -> u64 {
    let text = String::from_utf8_lossy(bytes);
    let at = text.trim_end().rfind("startxref").expect("a startxref");
    text[at + 9..].trim().lines().next().and_then(|n| n.trim().parse().ok()).expect("a startxref offset")
}

/// Under DocMDP 2 a later revision may not redraw a page, whether it moves a box the page
/// inherits from its page-tree node or frees the page's content stream (a freed object reads
/// as null in the current revision), and whether the freeing section is a table or a stream.
#[test]
fn later_revisions_that_redraw_pages_are_forbidden() {
    let d = tmp("signatures-redrawn-pages");
    let base = d.join("base.pdf");
    fs::write(
        &base,
        pdf_bytes(&[
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Count 1 /Kids [3 0 R] /MediaBox [0 0 612 792] >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec(),
            stream_obj("", b"BT /F1 24 Tf 72 700 Td (Hello World) Tj ET"),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        ]),
    )
    .unwrap();
    let signed = d.join("signed.pdf");
    let pem = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/signing/test.pem");
    ok(&["sign", "--pem", s(&pem), "--certify", "2", s(&base), "-o", s(&signed)]);
    let bytes = fs::read(&signed).unwrap();
    let prev = last_xref(&bytes);
    let at = bytes.len();
    assert!(at < 65536, "the signed revision fits the stream's two offset bytes");

    let mut inherited = bytes.clone();
    inherited.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] /MediaBox [0 0 612 400] >>\nendobj\n");
    let xref = inherited.len();
    inherited.extend_from_slice(format!("xref\n2 1\n{at:010} 00000 n\r\ntrailer\n<< /Size 9 /Root 1 0 R /Prev {prev} >>\nstartxref\n{xref}\n%%EOF\n").as_bytes());

    let mut table = bytes.clone();
    table.extend_from_slice(format!("xref\n4 1\n0000000000 65535 f\r\ntrailer\n<< /Size 9 /Root 1 0 R /Prev {prev} >>\nstartxref\n{at}\n%%EOF\n").as_bytes());

    // A type 0 row frees object 4; the stream lists itself as object 9.
    let mut stream = bytes.clone();
    stream.extend_from_slice(format!("9 0 obj\n<< /Type /XRef /Size 10 /Root 1 0 R /Prev {prev} /W [1 2 1] /Index [4 1 9 1] /Length 8 >>\nstream\n").as_bytes());
    stream.extend_from_slice(&[0, 0, 0, 0, 1, (at >> 8) as u8, at as u8, 0]);
    stream.extend_from_slice(format!("\nendstream\nendobj\nstartxref\n{at}\n%%EOF\n").as_bytes());

    for (name, file) in [("inherited", inherited), ("table", table), ("stream", stream)] {
        let path = d.join(format!("{name}.pdf"));
        fs::write(&path, file).unwrap();
        let out = run(&["signatures", s(&path), "--json"]);
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{name}: {e}"));
        let sig = &report["signatures"][0];
        assert_eq!(sig["integrity"], "valid", "{name}: {report}");
        assert_eq!(sig["changes"]["page_content"], true, "{name}: {report}");
        assert_eq!(sig["changes"]["permissions"], "forbidden", "{name}: {report}");
        assert!(!out.status.success(), "{name}: {report}");
    }
}