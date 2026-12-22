use crate::common::{json, ok, run, tmp};
use flate2::Compression;
use flate2::write::GzEncoder;
use std::io::Write;

#[test]
fn synctex_cli_forward_inverse_info_and_schema() {
    let dir = tmp("synctex");
    let (pdf, main_tex, ch1_tex) = (dir.join("doc.pdf"), dir.join("main.tex"), dir.join("chapters/ch01.tex"));
    std::fs::create_dir_all(ch1_tex.parent().unwrap()).unwrap();
    std::fs::write(&pdf, b"%PDF-1.4\n%%EOF\n").unwrap();
    std::fs::write(&main_tex, "% main\n").unwrap();
    std::fs::write(&ch1_tex, "% ch1\n").unwrap();
    let raw = format!(
        "SyncTeX Version:1\nInput:1:{d}/./main.tex\nOutput:pdf\nMagnification:1000\nUnit:1\nX Offset:0\nY Offset:0\nContent:\n\
         {{1\n[1,10:6578176,39469056:26312704,32890880,0\n(1,10:6578176,13156352:26312704,657818,328909\nx1,8:7893811,13156352\nx1,8:16445440,13156352\n)\n]\n}}1\n\
         Input:2:{d}/./chapters/ch01.tex\n\
         {{2\n[2,5:6578176,39469056:26312704,32890880,0\n(2,5:6578176,9867264:26312704,657818,328909\nx2,5:9867264,9867264\n)\n]\n}}2\nPostamble:\n",
        d = dir.display()
    );
    let mut enc = GzEncoder::new(Vec::new(), Compression::fast());
    enc.write_all(raw.as_bytes()).unwrap();
    std::fs::write(dir.join("doc.synctex.gz"), enc.finish().unwrap()).unwrap();

    let (pdf_s, main_s, ch1_s) = (pdf.to_str().unwrap(), main_tex.to_str().unwrap(), ch1_tex.to_str().unwrap());
    let sc = json(&["schema", "synctex"]);
    assert!(sc["type"].is_string() || sc["$schema"].is_string());

    let info = json(&["synctex", "info", pdf_s]);
    assert_eq!((&info["schema"], &info["op"], &info["version"], &info["page_count"]), (&serde_json::json!("reader.synctex/1"), &serde_json::json!("info"), &serde_json::json!(1), &serde_json::json!(2)));
    assert_eq!(info["inputs"].as_array().unwrap().len(), 2);

    let fwd = json(&["synctex", "forward", pdf_s, "-s", main_s, "-l", "8"]);
    assert_eq!((&fwd["schema"], &fwd["op"], &fwd["page"], &fwd["line"], &fwd["exact"]), (&serde_json::json!("reader.synctex/1"), &serde_json::json!("forward"), &serde_json::json!(1), &serde_json::json!(8), &serde_json::json!(true)));
    assert_eq!(fwd["rects"].as_array().unwrap().len(), 1);
    assert_eq!(json(&["synctex", "view", pdf_s, "--source", ch1_s, "--line", "5"])["page"], 2);

    let inv = json(&["synctex", "inverse", pdf_s, "-p", "1", "-x", "150", "-y", "198"]);
    assert_eq!(inv["line"], 8);
    assert!(inv["file"].as_str().unwrap().ends_with("main.tex"));
    assert!(ok(&["synctex", "edit", pdf_s, "-p", "2", "-x", "150", "-y", "148"]).trim().ends_with("ch01.tex:5"));

    let miss = run(&["synctex", "forward", pdf_s, "-s", "/does/not/exist.tex", "-l", "1", "--json"]);
    assert_eq!(miss.status.code(), Some(1));
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&miss.stderr).unwrap()["error"]["code"], "no_match");

    // Non-UTF-8 arguments must not panic in the CLI fast path (even for non-synctex subcommands).
    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let bad_arg = OsStr::from_bytes(b"/nonexistent/\xff.pdf");
        let out = std::process::Command::new(crate::common::bin())
            .arg("info")
            .arg(bad_arg)
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("panicked"), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    }
}
