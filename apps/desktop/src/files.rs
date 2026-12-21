//! Where documents come from and go to.
//!
//! With the `fs` feature, files on disk by their paths, as ever: read into snapshots for tabs,
//! saved beside the target and renamed over it, chosen in the system's dialogs (`disk`). Without
//! it (the browser), files arrive as handles from the browser's file picker or a drop and are held
//! in memory under a name that stands in for their path; a save goes back through the browser's
//! save picker, or as a download (`memory`). The rest of the app goes through these and doesn't
//! know which.

use std::path::Path;

pub(crate) fn open_tab(path: &Path, password: Option<&str>) -> reader_core::Result<reader_core::Document> {
    let bytes = tab_bytes(path).map_err(|e| reader_core::Error::new(reader_core::ErrorKind::Io, format!("{}: {e}", path.display())))?;
    reader_core::Document::from_bytes(bytes, password)
}

/// Number of leading bytes inspected for the `%PDF-` header (per ISO 32000-1, the header may
/// appear anywhere within the first 1024 bytes of a PDF file).
pub const PDF_HEADER_SNIFF_LEN: usize = 1024;

/// What a quick look at a file's start finds, for classifying an open failure (`chrome::Failure`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Missing,
    Denied,
    Folder,
    Empty,
    NotPdf,
    Pdf,
    Unreadable,
}

/// Whether `name` ends with `.pdf` (ASCII case-insensitive).
pub fn has_pdf_extension(name: &str) -> bool {
    Path::new(name).extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// Whether `bytes` contains a `%PDF-` header within the first [`PDF_HEADER_SNIFF_LEN`] bytes.
pub fn has_pdf_header(bytes: &[u8]) -> bool {
    let n = bytes.len().min(PDF_HEADER_SNIFF_LEN);
    bytes[..n].windows(5).any(|w| w == b"%PDF-")
}

/// Whether a file named `name` with leading bytes `head` should be accepted as a PDF candidate:
/// either its filename ends in `.pdf` or its content starts with a `%PDF-` header within the
/// first 1024 bytes.
pub fn is_pdf_candidate(name: &str, head: &[u8]) -> bool {
    has_pdf_extension(name) || has_pdf_header(head)
}

/// Ensure a suggested save filename ends with `.pdf` without doubling an existing `.pdf` suffix
/// (ASCII case-insensitive), so saving an opened extensionless PDF proposes `<name>.pdf`.
pub fn pdf_file_name(name: &str) -> String {
    if name.is_empty() || has_pdf_extension(name) {
        name.to_string()
    } else {
        format!("{name}.pdf")
    }
}

fn is_pdf_filter_entry(raw: &str) -> bool {
    let s = raw.trim();
    s.eq_ignore_ascii_case("application/pdf") || s.trim_start_matches(['*', '.']).eq_ignore_ascii_case("pdf")
}

/// Whether every filter entry in `options` is a PDF filter (and at least one entry is present).
pub fn is_pdf_only_options(options: &rune::FileDialogOptions) -> bool {
    let mut any = false;
    for (_, exts) in &options.filters {
        for raw in exts {
            any = true;
            if !is_pdf_filter_entry(raw) {
                return false;
            }
        }
    }
    any
}

fn accepts_pdf(options: &rune::FileDialogOptions) -> bool {
    options.filters.iter().any(|(_, exts)| exts.iter().any(|raw| is_pdf_filter_entry(raw)))
}

fn has_wildcard_filter(options: &rune::FileDialogOptions) -> bool {
    options.filters.iter().any(|(_, exts)| exts.iter().any(|raw| matches!(raw.trim(), "*" | "*.*" | "*/*")))
}

/// On desktop native open dialogs, append a wildcard (`"*"`) filter whenever the dialog accepts
/// PDFs so extensionless PDF files remain selectable across every OS: macOS `NSOpenPanel` lifts
/// its strict extension filter, while Windows (`*.*`) and Linux's XDG portal (`*`) keep PDF as
/// the default filter and expose an all-files fallback in the format menu.
pub fn native_open_options(mut options: rune::FileDialogOptions) -> rune::FileDialogOptions {
    if accepts_pdf(&options) && !has_wildcard_filter(&options) {
        options = options.filter("", &["*"]);
    }
    options
}

/// On macOS browsers, `<input type="file" accept=".pdf">` configures `NSOpenPanel` to grey out
/// PDF files that have no `.pdf` extension, and Rune's web bridge drops wildcard entries so adding
/// `"*"` still emits `accept=".pdf"`. Drop the filter on web open dialogs that accept PDFs so
/// extensionless PDFs remain selectable; non-PDFs are still rejected cleanly on open.
pub fn web_open_options(mut options: rune::FileDialogOptions) -> rune::FileDialogOptions {
    if accepts_pdf(&options) {
        options.filters.clear();
    }
    options
}

/// Filter already-read files (such as PWA launch-queue files) for PDF intake: keep every file that
/// ends in `.pdf` or contains `%PDF-` within its first 1024 bytes. If none match, return the first
/// rejected file truncated to its sniffed header so the viewer displays a clear "not a PDF" error
/// without retaining a huge non-PDF payload in memory.
pub fn filter_pdf_intake(files: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    let mut accepted = Vec::new();
    let mut first_rejected: Option<(String, Vec<u8>)> = None;
    for (name, mut bytes) in files {
        if is_pdf_candidate(&name, &bytes) {
            accepted.push((name, bytes));
        } else if first_rejected.is_none() {
            bytes.truncate(PDF_HEADER_SNIFF_LEN);
            first_rejected = Some((name, bytes));
        }
    }
    if !accepted.is_empty() { accepted } else { first_rejected.into_iter().collect() }
}

#[cfg(feature = "fs")]
pub mod watch;
#[cfg(feature = "fs")]
mod disk;
#[cfg(feature = "fs")]
pub use disk::*;

#[cfg(not(feature = "fs"))]
mod memory;
#[cfg(not(feature = "fs"))]
pub use memory::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_pdf() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"%PDF-1.4\n");
        let o1 = out.len();
        out.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");
        let o2 = out.len();
        out.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");
        let o3 = out.len();
        out.extend_from_slice(b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>\nendobj\n");
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 4\n0000000000 65535 f \n{o1:010} 00000 n \n{o2:010} 00000 n \n{o3:010} 00000 n \ntrailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
        );
        out
    }

    #[test]
    fn extensionless_pdf_intake_sniffing_and_picker_options() {
        let pdf = minimal_pdf();

        // Extensionless valid PDF is accepted and opens cleanly through core.
        assert!(!has_pdf_extension("quarterly-report"));
        assert!(is_pdf_candidate("quarterly-report", &pdf));
        assert!(is_pdf_candidate("2026.04.report", &pdf));
        let doc = reader_core::Document::from_bytes(pdf.clone(), None).expect("extensionless pdf opens");
        assert_eq!(doc.page_count(), 1);

        // Leading preamble before %PDF- within first 1024 bytes is accepted; past 1024 is rejected.
        let mut with_preamble = vec![b' '; 512];
        with_preamble.extend_from_slice(&pdf);
        assert!(is_pdf_candidate("report-no-ext", &with_preamble));

        let mut past_limit = vec![b'x'; 1024];
        past_limit.extend_from_slice(&pdf);
        assert!(!is_pdf_candidate("report-no-ext", &past_limit));

        // Non-PDF garbage and empty files without .pdf extension are rejected.
        let garbage = vec![b'A'; 4096];
        assert!(!is_pdf_candidate("notes", &garbage));
        assert!(!is_pdf_candidate("empty", b""));
        assert!(reader_core::Document::from_bytes(garbage.clone(), None).is_err());

        // Mixed intake keeps extensionless PDF and skips non-PDF sidecars.
        let mixed = filter_pdf_intake(vec![("notes.txt".into(), b"hello".to_vec()), ("quarterly-report".into(), pdf.clone())]);
        assert_eq!(mixed.len(), 1);
        assert_eq!(mixed[0].0, "quarterly-report");
        assert_eq!(mixed[0].1, pdf);

        // Non-PDF-only intake returns the first rejected file truncated to 1024 bytes for error reporting.
        let rejected = filter_pdf_intake(vec![("blob".into(), garbage)]);
        assert_eq!(rejected.len(), 1);
        assert_eq!(rejected[0].0, "blob");
        assert_eq!(rejected[0].1.len(), PDF_HEADER_SNIFF_LEN);
        assert!(!has_pdf_header(&rejected[0].1));

        // Web picker strips PDF filters so macOS doesn't grey out extensionless PDFs, while keeping non-PDF filters.
        let pdf_opts = rune::FileDialogOptions::new().filter("PDF", &["pdf"]);
        assert!(is_pdf_only_options(&pdf_opts));
        assert!(web_open_options(pdf_opts).filters.is_empty());

        let stamp_opts = rune::FileDialogOptions::new().filter("Images", &["png", "jpg", "pdf"]);
        assert!(!is_pdf_only_options(&stamp_opts));
        assert!(web_open_options(stamp_opts).filters.is_empty());

        let toml_opts = rune::FileDialogOptions::new().filter("TOML", &["toml"]);
        assert!(!is_pdf_only_options(&toml_opts));
        assert_eq!(web_open_options(toml_opts.clone()).filters.len(), 1);

        // Native picker adds wildcard fallback for PDF dialogs without breaking default PDF filter or non-PDF dialogs.
        let native_pdf = native_open_options(rune::FileDialogOptions::new().filter("PDF", &["pdf"]));
        assert_eq!(native_pdf.filters.len(), 2);
        assert_eq!(native_pdf.filters[0].1, vec!["pdf"]);
        assert_eq!(native_pdf.filters[1].1, vec!["*"]);
        assert_eq!(native_open_options(native_pdf).filters.len(), 2);
        assert_eq!(native_open_options(toml_opts).filters.len(), 1);

        // Save filename helper appends .pdf for extensionless PDFs without doubling .pdf.
        assert_eq!(pdf_file_name("quarterly-report"), "quarterly-report.pdf");
        assert_eq!(pdf_file_name("2026.04.report"), "2026.04.report.pdf");
        assert_eq!(pdf_file_name("report.pdf"), "report.pdf");
        assert_eq!(pdf_file_name("REPORT.PDF"), "REPORT.PDF");
        assert_eq!(pdf_file_name(""), "");
    }

    #[cfg(feature = "fs")]
    #[test]
    fn desktop_opens_extensionless_pdf_and_rejects_non_pdf_cleanly() {
        let dir = std::env::temp_dir().join(format!("reader-extless-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pdf_path = dir.join("quarterly-report");
        let bad_path = dir.join("not-a-pdf");
        std::fs::write(&pdf_path, minimal_pdf()).unwrap();
        std::fs::write(&bad_path, b"plain text, not a pdf").unwrap();

        assert!(is_pdf_file(&pdf_path));
        assert_eq!(probe(&pdf_path), Probe::Pdf);
        assert!(!is_pdf_file(&bad_path));
        assert_eq!(probe(&bad_path), Probe::NotPdf);

        let mut app = crate::app::init_headless();
        app.open_path(pdf_path.clone());
        let tab = app.tab().expect("extensionless pdf tab");
        assert!(tab.error.is_none(), "unexpected open error: {:?}", tab.error);
        assert_eq!(tab.doc.as_ref().expect("opened doc").page_count(), 1);
        assert_eq!(tab.title, "quarterly-report");

        app.open_path(bad_path.clone());
        let bad_tab = app.tab().expect("non-pdf tab");
        assert!(bad_tab.doc.is_none());
        assert_eq!(bad_tab.failure, Some(crate::chrome::Failure::NotPdf));

        let _ = std::fs::remove_dir_all(&dir);
    }
}