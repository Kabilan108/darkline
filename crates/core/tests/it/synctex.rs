use flate2::Compression;
use flate2::write::GzEncoder;
use reader_core::synctex::SyncTexIndex;
use std::io::Write;
use std::path::Path;

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::fast());
    enc.write_all(data).unwrap();
    enc.finish().unwrap()
}

// 6578176 sp == 100.0 bp; 657818 sp == 10.0 bp; 328909 sp == 5.0 bp.
const SAMPLE: &[u8] = br#"SyncTeX Version:1
Input:1:/proj/./main.tex
Input:2:/usr/local/texlive/texmf-dist/tex/latex/base/article.cls
Output:pdf
Magnification:1000
Unit:1
X Offset:0
Y Offset:0
Content:
<99
(1,50:0,0:6578176,657818,0
x1,50:1315635,0
)
>
{1
[1,10:6578176,39469056:26312704,32890880,0
(1,10:6578176,13156352:26312704,657818,328909
x1,10:6578176,13156352
k1,8:7893811,13156352:657818
x1,8:9867264,=
x1,8:16445440,13156352
x1,9:19734528,13156352
k1,10:32890880,13156352:657818
g1,10:32890880,13156352
)
(1,12:13156352,19734528:6578176,1315635,657818
(1,12,5:14471987,19734528:1973453,657818,328909
$1,12,5:14471987,19734528
)
(1,12,18:17103258,19734528:1973453,657818,328909
$1,12,18:17103258,19734528
)
)
f99:6578176,26312704
]
}1
Input:3:/proj/./chapters/ch01.tex
{2
[3,5:6578176,39469056:26312704,32890880,0
(3,5:6578176,9867264:26312704,657818,328909
x3,5:7235994,9867264
x3,5:13156352,9867264
)
]
}2
Postamble:
Count:12
"#;

fn index(raw: &[u8]) -> SyncTexIndex {
    SyncTexIndex::from_bytes(raw, Path::new("/proj").to_path_buf()).unwrap()
}

#[test]
fn synctex_forward_and_inverse_search() {
    let gz = gzip(SAMPLE);
    let idx = index(&gz);
    let info = idx.info();
    assert_eq!((info.version, info.output.as_str(), info.page_count, info.inputs.len()), (1, "pdf", 2, 3));
    assert_eq!(info.inputs[0].path, Path::new("/proj/main.tex"));
    assert_eq!(info.inputs[2].path, Path::new("/proj/chapters/ch01.tex"));
    assert_eq!(index(SAMPLE).info(), info);

    // Line 8 inside a paragraph of mixed lines, anchored at its kern's left edge.
    let f8 = idx.forward(Path::new("/proj/main.tex"), 8, None).unwrap();
    assert_eq!((f8.page, f8.line, f8.exact, f8.rects.len()), (0, 8, true, 1));
    let r = f8.rects[0];
    assert!((r.x0 - 100.0).abs() < 0.05 && (r.x1 - 500.0).abs() < 0.05 && (r.y0 - 190.0).abs() < 0.05 && (r.y1 - 205.0).abs() < 0.05);
    assert!((f8.point.x - 110.0).abs() < 0.1);

    // A line with only scaffolding falls back to the nearest line with content.
    assert_eq!(idx.forward(Path::new("main.tex"), 10, None).map(|m| (m.line, m.exact)), Some((9, false)));
    assert_eq!(idx.forward(Path::new("main"), 11, None).map(|m| (m.line, m.exact)), Some((12, false)));

    // Columns, a placed form, and a project moved elsewhere.
    assert!((idx.forward(Path::new("/proj/main.tex"), 12, Some(5)).unwrap().rects[0].x0 - 220.0).abs() < 0.1);
    assert!((idx.forward(Path::new("/proj/main.tex"), 12, Some(18)).unwrap().rects[0].x0 - 260.0).abs() < 0.1);
    let f50 = idx.forward(Path::new("/proj/main.tex"), 50, None).unwrap();
    assert!((f50.rects[0].x0 - 100.0).abs() < 0.1 && (f50.rects[0].y0 - 390.0).abs() < 0.1);
    assert_eq!(idx.forward(Path::new("chapters/ch01.tex"), 5, None).unwrap().page, 1);
    assert_eq!(idx.forward(Path::new("/other/checkout/chapters/ch01.tex"), 5, None).unwrap().page, 1);

    let inv8 = idx.inverse(0, 150.0, 198.0).unwrap();
    assert_eq!((inv8.file.as_path(), inv8.line), (Path::new("/proj/main.tex"), 8));
    assert_eq!(idx.inverse(0, 310.0, 198.0).unwrap().line, 9);
    let inv12 = idx.inverse(0, 270.0, 298.0).unwrap();
    assert_eq!((inv12.line, inv12.column), (12, Some(18)));
    assert_eq!(idx.inverse(0, 125.0, 395.0).unwrap().line, 50);
    let inv_p2 = idx.inverse(1, 200.0, 148.0).unwrap();
    assert_eq!((inv_p2.file.as_path(), inv_p2.line), (Path::new("/proj/chapters/ch01.tex"), 5));
    assert!(idx.inverse(0, f32::NAN, 1.0).is_none());
}

#[test]
fn synctex_discover_busy_and_quoted() {
    let dir = std::env::temp_dir().join(format!("reader-synctex-disc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let pdf = dir.join("my doc.pdf");
    std::fs::write(&pdf, b"%PDF-1.4\n").unwrap();
    std::fs::write(dir.join("my doc.synctex(busy)"), b"partial").unwrap();
    assert!(reader_core::synctex::is_busy(&pdf));
    assert_eq!(reader_core::synctex::discover(&pdf), None);
    // TeX quotes a name with spaces where the file system takes quotes (not on Windows).
    #[cfg(not(windows))]
    {
        let quoted = dir.join("\"my doc\".synctex.gz");
        std::fs::write(&quoted, gzip(SAMPLE)).unwrap();
        assert_eq!(reader_core::synctex::discover(&pdf).as_deref(), Some(quoted.as_path()));
    }
    let unquoted = dir.join("my doc.synctex.gz");
    std::fs::write(&unquoted, gzip(SAMPLE)).unwrap();
    assert_eq!(reader_core::synctex::discover(&pdf).as_deref(), Some(unquoted.as_path()));
    assert_eq!(SyncTexIndex::open(&unquoted).unwrap().info().page_count, 2);
    let _ = std::fs::remove_dir_all(&dir);
}

// Security review of #550 (C1): a page, input or form number near u32::MAX sized a dense table by
// it (32 GiB for `{4294967295`). Numbers are hash keys now.
#[test]
fn synctex_huge_numbers_are_keys_not_sizes() {
    let raw = b"SyncTeX Version:1\nInput:4294967295:/proj/a.tex\nContent:\n<4294967295\nx4294967295,1:0,0\n>\n{4294967295\n(4294967295,1:0,0:6578176,657818,0\nx4294967295,1:0,0\n)\nf4294967295:0,0\n}4294967295\nPostamble:\n";
    let idx = index(raw);
    assert_eq!(idx.info().page_count, 1);
    assert_eq!(idx.forward(Path::new("/proj/a.tex"), 1, None).unwrap().page, 4_294_967_294);
    assert_eq!(idx.inverse(4_294_967_294, 10.0, 0.0).unwrap().line, 1);
}

// Security review of #550 (H1, H2): `&data[30..29]` on a sheet cut short after a CR, and
// `&page_hboxes[2..0]` for sheets out of order with a gap.
#[test]
fn synctex_cut_short_and_out_of_order_sheets() {
    for raw in [&b"SyncTeX Version:1\nContent:\r{1\r{"[..], b"SyncTeX Version:1\r\nContent:\r\n{1\r\n{", b"SyncTeX Version:1\nContent:\n{1\n(1,1:0,0:", b"SyncTeX Version:1\nContent:\n}1\n>\n<\n{\n{0\n"] {
        assert!(SyncTexIndex::from_bytes(raw, Path::new("/proj").to_path_buf()).is_ok());
    }
    let ooo = b"SyncTeX Version:1\nInput:1:/proj/a.tex\nContent:\n{3\n(1,3:0,6578176:6578176,657818,0\nx1,3:0,6578176\n)\n(1,4:0,13156352:6578176,657818,0\nx1,4:0,13156352\n)\n}3\n{1\n(1,1:0,6578176:6578176,657818,0\nx1,1:0,6578176\n)\n}1\nPostamble:\n";
    let idx = index(ooo);
    assert_eq!(idx.inverse(0, 10.0, 95.0).unwrap().line, 1);
    assert!(idx.inverse(1, 10.0, 95.0).is_none());
    assert_eq!(idx.inverse(2, 10.0, 95.0).unwrap().line, 3);
}

// Security review of #550 (C2): forms placing themselves or each other looped, and a chain of forms
// each placing the next twice (180 bytes) expanded 2^31 times. A form is indexed once, a placement
// that closes a cycle is dropped, and the rest of the file still works.
#[test]
fn synctex_form_cycles_and_doubling_chains_stay_linear() {
    let self_cycle = b"SyncTeX Version:1\nInput:1:/proj/a.tex\nContent:\n<1\nf1:0,0\n(1,3:0,6578176:6578176,657818,0\nx1,3:0,6578176\n)\n>\n{1\nf1:0,0\n}1\n";
    let idx = index(self_cycle);
    assert_eq!(idx.inverse(0, 10.0, 95.0).unwrap().line, 3);
    let mutual = b"SyncTeX Version:1\nInput:1:/proj/a.tex\nContent:\n<1\nf2:0,0\n>\n<2\nf1:0,0\n(1,4:0,6578176:6578176,657818,0\nx1,4:0,6578176\n)\n>\n{1\nf1:0,0\n}1\n";
    let idx = index(mutual);
    assert_eq!(idx.forward(Path::new("/proj/a.tex"), 4, None).unwrap().page, 0);
    assert_eq!(idx.inverse(0, 10.0, 95.0).unwrap().line, 4);

    // 31 levels, each placing the next twice (and once at a different spot): 3^31 placements.
    let mut dag = String::from("SyncTeX Version:1\nInput:1:/proj/a.tex\nContent:\n");
    for k in 1u32..32 {
        dag.push_str(&format!("<{k}\nf{n}:0,0\nf{n}:0,0\nf{n}:{k},{k}\n>\n", n = k + 1));
    }
    dag.push_str("<32\n(1,1:0,6578176:6578176,657818,0\nx1,1:0,6578176\n)\n>\n{1\nf1:0,0\n}1\n");
    let idx = index(dag.as_bytes());
    assert_eq!(idx.forward(Path::new("/proj/a.tex"), 1, None).unwrap().page, 0);
    assert_eq!(idx.inverse(0, 10.0, 95.0).unwrap().line, 1);
    assert_eq!(idx.inverse(0, 900.0, 900.0).unwrap().line, 1);

    // A deep chain of forms is followed to the end: no depth cap.
    let mut chain = String::from("SyncTeX Version:1\nInput:1:/proj/a.tex\nContent:\n");
    for k in 1u32..200 {
        chain.push_str(&format!("<{k}\nf{n}:65536,0\n>\n", n = k + 1));
    }
    chain.push_str("<200\n(1,77:6578176,6578176:6578176,657818,0\nx1,77:6578176,6578176\n)\n>\n{1\nf1:0,0\n}1\n");
    let m = index(chain.as_bytes()).forward(Path::new("/proj/a.tex"), 77, None).unwrap();
    assert!((m.rects[0].x0 - (100.0 + 199.0 * 65536.0 / (65536.0 * 72.27 / 72.0))).abs() < 0.01);
}

// Security review of #550 (M1): the gzip trailer's size (ISIZE) sized a 256 MiB buffer before
// inflating, and a FIFO in place of the file hung the open. Nothing is sized from the trailer, a
// line too long to be a record is skipped without being held, and only regular files are read.
#[test]
fn synctex_gzip_trailer_long_lines_and_fifos() {
    let mut forged = gzip(SAMPLE);
    let n = forged.len();
    forged[n - 4..].copy_from_slice(&u32::MAX.to_le_bytes());
    let _ = SyncTexIndex::from_bytes(&forged, Path::new("/proj").to_path_buf());
    assert!(SyncTexIndex::from_bytes(&gzip(b"SyncTeX Version:1\nContent:\n")[..20], Path::new("/proj").to_path_buf()).is_err());
    assert!(SyncTexIndex::from_bytes(b"not synctex", Path::new("/proj").to_path_buf()).is_err());

    let mut long = b"SyncTeX Version:1\nInput:1:/proj/a.tex\nContent:\n{1\nx1,1:".to_vec();
    long.resize(long.len() + (1 << 20), b'9');
    long.extend_from_slice(b"\n(1,2:0,6578176:6578176,657818,0\nx1,2:0,6578176\n)\n}1\n");
    assert_eq!(index(&gzip(&long)).inverse(0, 10.0, 95.0).unwrap().line, 2);

    #[cfg(unix)]
    {
        let dir = std::env::temp_dir().join(format!("reader-synctex-fifo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("doc.synctex");
        let c = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(fifo.as_os_str())).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        assert!(SyncTexIndex::open(&fifo).is_err());
        assert_eq!(reader_core::synctex::discover(&dir.join("doc.pdf")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// Security review of this change (Cobalt): an input tag given again was searched once per
// definition (forward search's hits multiplied); repeated `[`, pages and boxes each cost a record
// however often written; leaves under thousands of open `[` and `]` under thousands of open `(`
// scanned the whole stack each; and many boxes of one line were compared pairwise.
#[test]
fn synctex_repeats_and_runs_cost_what_they_hold() {
    let mut raw = String::from("SyncTeX Version:1\n");
    for _ in 0..2000 {
        raw.push_str("Input:1:/proj/old.tex\n");
    }
    raw.push_str("Input:1:/proj/a.tex\nContent:\n");
    for _ in 0..2000 {
        raw.push_str("{1\n}1\n");
    }
    raw.push_str("{1\n");
    for _ in 0..20_000 {
        raw.push_str("[\n");
    }
    raw.push_str("(1,1:0,6578176:6578176,657818,0\n");
    for i in 0..20_000 {
        raw.push_str(&format!("x1,1:{},6578176\nx1,2:{},6578176\n", i * 3, i * 3 + 1));
    }
    raw.push_str(")\n");
    for i in 0..20_000 {
        raw.push_str(&format!("(1,3:{},13156352:65536,657818,0\n", i * 70_000));
    }
    for _ in 0..20_000 {
        raw.push_str("]\n");
    }
    for _ in 0..20_000 {
        raw.push_str("(1,4:0,19734528:6578176,657818,0\nx1,4:0,19734528\n)\n");
    }
    for i in 0..20_000 {
        raw.push_str(&format!("(1,5:{},26312704:65536,657818,0\n)\n", i * 70_000));
    }
    raw.push_str("}1\n");
    let gz = gzip(raw.as_bytes());
    let idx = index(&gz);
    let info = idx.info();
    assert_eq!((info.page_count, info.inputs.len(), info.inputs[0].path.as_path()), (1, 1, Path::new("/proj/a.tex")));
    assert_eq!(idx.forward(Path::new("/proj/a.tex"), 1, None).map(|m| m.rects.len()), Some(1));
    // 20,000 boxes of line 3 each inside the last: the outermost shows it.
    assert_eq!(idx.forward(Path::new("/proj/a.tex"), 3, None).map(|m| m.rects.len()), Some(1));
    assert_eq!(idx.forward(Path::new("/proj/a.tex"), 5, None).map(|m| m.rects.len()), Some(20_000));
    assert_eq!(idx.forward(Path::new("/proj/a.tex"), 4, None).map(|m| m.rects.len()), Some(1));
    assert_eq!(idx.inverse(0, 50.0, 295.0).map(|m| m.line), Some(4));
}
