//! The host's text recognition as a pill above the dock (DESIGN.md: bars and pills; errors): the
//! models' download or a batch with its share and Cancel, or what failed with Try again and Close.
//! It grows with its words on a narrow phone, never its corners, and keeps every button whole.
use super::*;

/// Sizes as the desktop's pill says them (`edit::document::size_text`).
fn size(n: u64) -> String {
    match n {
        n if n >= 1 << 20 => t::size_mb(reader_i18n::decimal(n as f64 / (1 << 20) as f64, 1)),
        n if n >= 1 << 10 => t::size_kb((n as f64 / 1024.).round()),
        n => t::size_bytes(n),
    }
}

impl<H: Host> Ui<'_, H> {
    /// 56 high at least, its radius half that; its buttons 48, 4 in, concentric.
    fn ocr_capsule(&self, width: f32) -> El {
        row().key("mobile-ocr").w(width).min_h(56.).center_y().pl(16.).pr(4.).py(4.).gap(8.).radius(28.).fill(self.k.c.bg_base).border(1., self.k.c.border_base)
    }

    fn ocr_words(&self, words: String) -> El {
        text(words).font(self.k.ty.ui.features("'tnum' 1")).color(self.k.c.text_base).wrap().min_w(0.)
    }

    fn ocr_action(&self, key: &'static str, label: &str, request: fn() -> Request) -> El {
        self.word(label, move |s| s.request(request())).key(key).radius(24.)
    }

    pub(super) fn ocr_pill(&self, prompt: &WebOcrPrompt, width: f32) -> El {
        let k = self.k;
        let busy = |label: String, share: f32| {
            let share = share.clamp(0., 1.);
            let line = row()
                .role("progressbar")
                .label(label.clone())
                .range_value(f64::from(share), 0., 1.)
                .w_full()
                .h(2.)
                .radius(1.)
                .clip_rounded(1.)
                .fill(k.c.border_base)
                .child(el().h_full().w_frac(share).fill(k.c.bg_accent));
            let lead = col().grow(1.).min_w(0.).gap(6.).child(self.ocr_words(label)).child(line);
            self.ocr_capsule(width).role("status").child(lead).child(self.ocr_action("mobile-ocr-cancel", t::cancel(), || Request::OcrCancel))
        };
        match prompt {
            WebOcrPrompt::Downloading { loaded, total } => {
                let label = if *total > 0 { t::ocr_web_downloading_size(size((*loaded).min(*total)), size(*total)) } else { t::ocr_web_downloading().to_string() };
                busy(label, if *total > 0 { *loaded as f32 / *total as f32 } else { 0. })
            }
            WebOcrPrompt::Batch { done, total, saving } => {
                let label = if *saving { t::ocr_web_preparing((*done).min(*total), *total) } else { t::ocr_web_recognising((done + 1).min(*total), *total) };
                busy(label, *done as f32 / (*total).max(1) as f32)
            }
            WebOcrPrompt::Saving => self.ocr_capsule(width).pr(16.).role("status").child(self.ocr_words(t::ocr_web_saving().into()).grow(1.).py(12.)),
            WebOcrPrompt::Error { kind, .. } => {
                let (title, about) = match kind {
                    WebOcrErrorKind::DownloadOffline => (t::ocr_web_download_failed(), Some(t::ocr_web_offline())),
                    WebOcrErrorKind::DownloadCorrupt => (t::ocr_web_download_failed(), Some(t::ocr_web_damaged())),
                    WebOcrErrorKind::DownloadFailed => (t::ocr_web_download_failed(), None),
                    WebOcrErrorKind::PageFailed => (t::ocr_web_page_failed(), None),
                    WebOcrErrorKind::SaveFailed => (t::ocr_web_save_failed(), None),
                };
                let words = col().grow(1.).min_w(0.).gap(2.).child(self.ocr_words(title.into())).children(about.map(|about| text(about).font(k.ty.small).color(k.c.text_muted).wrap().min_w(0.)));
                self.ocr_capsule(width)
                    .pl(12.)
                    .role("alert")
                    .child(icon(&ic::CIRCLE_EXCLAMATION, 20.).color(k.c.danger.fg))
                    .child(words)
                    .child(self.ocr_action("mobile-ocr-retry", t::ocr_models_try_again(), || Request::OcrRetry))
                    .child(self.glyph(t::close(), &ic::CLOSE, |s| s.request(Request::OcrDismiss)).key("mobile-ocr-close").radius(24.))
            }
        }
    }
}
