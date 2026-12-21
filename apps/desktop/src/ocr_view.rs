//! The browser build's text recognition prompt (`ocr::web_prompt`): a pill for how far the models'
//! download (which starts by itself on the first scanned page) or a batch is, and what went wrong.
//! Every build has it; only the browser's `web_prompt` ever returns one.

use crate::app::App;
use crate::chrome::{Details, Failed, TNUM};
use crate::ocr_types::{WebOcrErrorKind, WebOcrPrompt};
use reader_i18n::t;
use rune::{El, col, el, row, text};
use rune_kit::{Button, ButtonVariant, ControlSize, Kit};

/// The prompt's pill, for the viewer's pill row (`chrome::pills`' `below`).
pub fn pill(prompt: WebOcrPrompt, k: &Kit) -> Option<El> {
    let size = crate::edit::document::size_text;
    Some(match prompt {
        WebOcrPrompt::Downloading { loaded, total } => {
            let label = if total > 0 { t::ocr_web_downloading_size(size(loaded.min(total)), size(total)) } else { t::ocr_web_downloading().to_string() };
            let share = if total > 0 { loaded as f32 / total as f32 } else { 0.0 };
            busy("ocr-web-downloading", label, share, crate::ocr::cancel_download, k)
        }
        WebOcrPrompt::Batch { done, total, saving } => {
            // The page being read, from 1; saving counts those read.
            let label = if saving { t::ocr_web_preparing(done.min(total), total) } else { t::ocr_web_recognising((done + 1).min(total), total) };
            busy("ocr-web-batch", label, done as f32 / total.max(1) as f32, crate::ocr::cancel_batch, k)
        }
        WebOcrPrompt::Saving => crate::chrome::lifted(crate::chrome::note("ocr-web-saving".into(), t::ocr_web_saving(), k).role("status"), k),
        WebOcrPrompt::Error { kind, detail, details_open } => {
            let (title, about) = match kind {
                WebOcrErrorKind::DownloadOffline => (t::ocr_web_download_failed(), Some(t::ocr_web_offline())),
                WebOcrErrorKind::DownloadCorrupt => (t::ocr_web_download_failed(), Some(t::ocr_web_damaged())),
                WebOcrErrorKind::DownloadFailed => (t::ocr_web_download_failed(), None),
                WebOcrErrorKind::PageFailed => (t::ocr_web_page_failed(), None),
                WebOcrErrorKind::SaveFailed => (t::ocr_web_save_failed(), None),
            };
            crate::chrome::error_pill(
                Failed {
                    key: "ocr-web-error",
                    title: title.to_string(),
                    about: about.map(str::to_string),
                    fix: Some(crate::chrome::fix("ocr-web-retry", t::ocr_models_try_again(), |s: &mut App, _| crate::ocr::retry_error(s), k)),
                    details: (!detail.is_empty()).then_some(Details { why: detail, shown: details_open, toggle: crate::ocr::toggle_error_details }),
                    close: crate::ocr::dismiss_error,
                },
                k,
            )
        }
    })
}

/// A pill's words, wrapping on a narrow window.
fn words(words: String, k: &Kit) -> El {
    text(words).font(k.ty.small_medium.features(TNUM)).color(k.c.text_muted).wrap().shrink().min_w(0.0)
}

/// The capsule, as the error pill's (DESIGN.md: bars and pills): 28 pt, its items 4 in, on the base
/// surface, 16 from the sides; it grows with its words, never its corners.
fn capsule(key: &'static str, lead: El, k: &Kit) -> El {
    row().key(key).min_h(28.0).pl(12.0).pr(4.0).gap(6.0).radius(14.0).center_y().shrink().min_w(0.0).fill(k.c.bg_base).child(lead)
}

/// Work under way: its words and a thin line filling linearly, and Cancel.
fn busy(key: &'static str, label: String, share: f32, cancel: fn(&mut App), k: &Kit) -> El {
    let share = share.clamp(0.0, 1.0);
    let c = &k.c;
    let line = row()
        .key("ocr-web-line")
        .role("progressbar")
        .label(label.clone())
        .range_value(f64::from(share), 0.0, 1.0)
        .w_full()
        .h(2.0)
        .radius(1.0)
        .clip_rounded(1.0)
        .fill(c.border_muted)
        .child(el().h_full().w_frac(share).fill(c.bg_accent));
    let lead = col().shrink().min_w(0.0).py(5.0).gap(3.0).child(words(label, k)).child(line);
    let p = capsule(key, lead, k).role("status").child(Button::new(t::cancel()).variant(ButtonVariant::GhostMuted).control_size(ControlSize::Small).on_press(cancel).build(k).key(format!("{key}-cancel")));
    centred(p, k)
}

/// Lifted and centred in the pill row, 16 from the sides.
fn centred(p: El, k: &Kit) -> El {
    row().w_full().px(16.0).justify_center().child(k.elevate(p, &k.elevation.floating))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime};

    /// The pill row over the pages, as `viewer::pane` stacks it at the pages' foot.
    fn layout(prompt: WebOcrPrompt, size: (f32, f32)) -> Runtime<WebOcrPrompt> {
        fn view(prompt: &WebOcrPrompt, _: &mut Cx<WebOcrPrompt>) -> El {
            let k = crate::chrome::kit(false);
            col().w_full().h_full().justify_end().pb(12.0).children(pill(prompt.clone(), k))
        }
        let mut rt = Runtime::new(prompt, view, size, Env::new(false, 1.0));
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        rt
    }

    /// The download's pill (its Cancel the only say the person has, now that nothing asks first)
    /// and the error pill's fix keep their buttons whole and inside the window, on a phone and a
    /// desktop window, with their details open too.
    #[test]
    fn the_download_and_error_pills_keep_their_buttons_in_the_window() {
        let error = |details_open| WebOcrPrompt::Error { kind: WebOcrErrorKind::DownloadOffline, detail: "NetworkError when attempting to fetch resource.".into(), details_open };
        let cases = [
            (WebOcrPrompt::Downloading { loaded: 1_200_000, total: 5_700_000 }, &["ocr-web-downloading-cancel"][..]),
            (WebOcrPrompt::Batch { done: 3, total: 120, saving: false }, &["ocr-web-batch-cancel"][..]),
            (error(false), &["ocr-web-retry", "ocr-web-error-details", "ocr-web-error-close"][..]),
            (error(true), &["ocr-web-retry", "ocr-web-error-details", "ocr-web-error-close"][..]),
        ];
        for size in [(360.0, 780.0), (640.0, 700.0), (1280.0, 800.0)] {
            for (prompt, keys) in &cases {
                let rt = layout(prompt.clone(), size);
                let mut seen: Vec<[f32; 4]> = Vec::new();
                for key in *keys {
                    let r = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(*key)).map_or_else(|| panic!("{size:?} {prompt:?}: {key} is laid out"), |e| e.rect);
                    assert!(r[2] > 0.0 && r[3] > 0.0, "{size:?} {prompt:?}: {key} has no size ({r:?})");
                    assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= size.0 + 0.01 && r[1] + r[3] <= size.1 + 0.01, "{size:?} {prompt:?}: {key} ({r:?}) leaves the window");
                    assert!(!seen.iter().any(|o| r[0] < o[0] + o[2] && o[0] < r[0] + r[2] && r[1] < o[1] + o[3] && o[1] < r[1] + r[3]), "{size:?} {prompt:?}: {key} ({r:?}) overlaps another button");
                    seen.push(r);
                }
            }
        }
    }
}
