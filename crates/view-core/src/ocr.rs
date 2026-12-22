//! The browser build's side of text recognition: the states its prompt shows and the errors it can
//! report, shared by every build and both browser surfaces (the desktop's pill in
//! `apps/desktop/src/ocr_view.rs`, the phone's in `reader-mobile-view`), so neither needs a `cfg`.

/// What the browser build says about text recognition: how far the models' download is (it
/// starts by itself on the first scanned page, as on the desktop), what it is recognising, or
/// what went wrong.
#[derive(Clone, Debug, PartialEq)]
pub enum WebOcrPrompt {
    Downloading { loaded: u64, total: u64 },
    /// A batch (Recognise All, a save or a search), `done` pages of `total`.
    Batch { done: usize, total: usize, saving: bool },
    /// The searchable PDF is being written.
    Saving,
    Error { kind: WebOcrErrorKind, detail: String, details_open: bool },
}

/// What kind of failure a browser OCR prompt reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebOcrErrorKind {
    DownloadOffline,
    DownloadCorrupt,
    DownloadFailed,
    PageFailed,
    SaveFailed,
}

impl WebOcrErrorKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::DownloadOffline => "download-offline",
            Self::DownloadCorrupt => "download-corrupt",
            Self::DownloadFailed => "download-failed",
            Self::PageFailed => "page-failed",
            Self::SaveFailed => "save-failed",
        }
    }
}