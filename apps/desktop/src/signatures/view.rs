use super::{Problem, SignatureReport, State, back, check_with, choose_root, close, preview};
use crate::{app::App, chrome};
use reader_i18n::t;
use reader_ops::edit::certificate::Verification;
use rune::{Color, Cursor, El, GrowthSpec, Key, KeyEvent, Tx, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, IconButton, IconButtonVariant, Kit, ScrollBar, Spinner};
use rune_theme_opencode::icons as ic;

pub(crate) fn dialog(s: &App, _: &Kit, layer: &mut Vec<El>, size: (f32, f32), insets: rune::ChromeInsets, reduced_motion: bool) {
    if let Some(page) = s.signatures.state.as_ref().filter(|st| st.current(s)).and_then(|st| st.preview.as_ref()) {
        preview::dialog(s, page, layer, [size.0, size.1], insets, reduced_motion);
    }
}

pub(crate) fn panel(s: &App, k: &Kit) -> Option<El> {
    let st = s.signatures.state.as_ref().filter(|st| st.current(s))?;
    let c = &k.c;
    let busy = st.job.is_some();
    let selected = st.selected();
    let (key, title, body) = match selected {
        Some(report) if st.certificate => ("signature-certificate", t::cert_pick(), certificate(st, &report.verification, k)),
        Some(report) => ("signature-details", t::signature_details(), details(st, report, k)),
        None => ("signature-list", t::signatures_title(), list(st, k)),
    };
    let mut head =
        row().key("signature-head").w_full().h(chrome::toolbar_h(s.large_icons)).px(if selected.is_none() { 14.0 } else { 8.0 }).center_y().gap(6.0);
    if selected.is_some() {
        let glyph = if reader_i18n::Language::current().rtl() { &ic::CHEVRON_RIGHT } else { &ic::CHEVRON_LEFT };
        head = head.child(
            IconButton::new(glyph)
                .variant(IconButtonVariant::GhostMuted)
                .label(t::back())
                .help(t::back())
                .on_press(back)
                .build(k)
                .key("signature-back"),
        );
    }
    head = head.child(text(title).font(k.ty.ui_medium).color(c.text_strong).truncate().min_w(0.0).shrink());
    if selected.is_none() && !st.reports.is_empty() {
        head = head.child(text(st.reports.len().to_string()).font(k.ty.ui.features(chrome::TNUM)).color(c.text_muted));
    }
    head = head.child(el().grow(1.0));
    if busy {
        head = head.child(Spinner::new().size(14.0).color(chrome::progress(k, c.text_muted)).build(k));
    }
    head = head.child(
        IconButton::new(&ic::XMARK_SMALL)
            .variant(IconButtonVariant::GhostMuted)
            .label(t::close())
            .help(t::close())
            .on_press(close)
            .build(k)
            .key("signature-close"),
    );
    let mut panel = col()
        .key("signature-panel")
        .role("complementary")
        .label(t::signatures_title())
        .h_full()
        .min_h(0.0)
        .instant_changes()
        .child(head)
        .on_mount(|_: &mut App, tx: &mut Tx| tx.focus_when_shown("signature-close", false))
        .on_key_preview(|s: &mut App, event: &KeyEvent, _: &mut Tx| {
            if event.key != Key::Escape {
                return false;
            }
            if s.signatures.state.as_ref().is_some_and(|st| st.selected.is_some()) {
                back(s);
            } else {
                close(s);
            }
            true
        });
    if let Some(tab) = s.tab() {
        panel = panel.child(text(clean(&tab.title)).font(k.ty.small).color(c.text_muted).truncate_middle().w_full().px(14.0).pb(10.0));
    }
    panel = panel.child(divider(k));
    if let Some(problem) = st.problem {
        let words = match problem {
            Problem::Read => t::signature_read_failed(),
            Problem::Changed => t::signature_changed(),
            Problem::Root => t::signature_root_failed(),
            Problem::Preview => t::signature_preview_failed(),
        };
        panel = panel.child(chrome::inline_error("signature-error", words.to_owned(), k).w_full().padding(12.0));
    }
    let content = col()
        .key(key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(Default::default())
        .scroll_edge_fade(12.0)
        .child(body.px(if selected.is_some() { 14.0 } else { 8.0 }).py(12.0))
        .scroll_bar(k);
    Some(panel.child(if busy { content.inert() } else { content }))
}

// A field or certificate subject can be arbitrary text. Keep it separate from
// verification statuses, even when it includes line breaks or bidi format controls:
// a directional mark (U+061C, U+200E, U+200F) flips a value shown with automatic
// direction, as an override does, and zero-width characters hide where it starts.
fn clean(s: &str) -> String {
    s.chars()
        .filter(|&c| {
            !c.is_control()
                && !matches!(c as u32, 0x61c | 0x180e | 0x200b..=0x200f | 0x2028..=0x202e | 0x2060..=0x206f | 0xfeff)
        })
        .take(2048)
        .collect()
}

fn field_name(report: &SignatureReport, i: usize) -> String {
    if report.field.is_empty() { t::sign_signature_n(i + 1) } else { clean(&report.field) }
}

fn list(st: &State, k: &Kit) -> El {
    let body = col().w_full().gap(8.0);
    if st.reports.is_empty() {
        return if st.problem.is_some() {
            body
        } else {
            let label = if st.job.is_some() { t::signature_checking() } else { t::signature_empty() };
            body.child(text(label).font(k.ty.ui).color(k.c.text_muted).role("status"))
        };
    }
    let dark = k.dark;
    let n = st.reports.len();
    let rows = col().w_full().growth(GrowthSpec::default()).virtual_rows(
        n,
        ROW_HEIGHT,
        |_: &App, i| format!("signature-row-{i}").into(),
        move |s: &App, i| {
            let Some(report) = s.signatures.state.as_ref().and_then(|st| st.reports.get(i)) else {
                return el();
            };
            list_row(report, i, chrome::kit(dark))
        },
    );
    body.child(rows)
}

const ROW_HEIGHT: f32 = 108.0;

fn list_row(report: &SignatureReport, i: usize, k: &Kit) -> El {
    let c = &k.c;
    let v = &report.verification;
    let (status, mark) = integrity(report, k);
    let field = field_name(report, i);
    let signer = if report.document_timestamp {
        t::signature_timestamp().to_owned()
    } else {
        clean(v.signer_name().unwrap_or(t::signature_unknown()))
    };
    let (coverage, coverage_ink) = coverage(report, k);
    let (trust, ink) = if report.document_timestamp { status_words(&v.timestamp, k) } else { signer_trust(v, k) };
    let trust = if report.document_timestamp { trust.to_owned() } else { format!("{}: {trust}", t::signature_trust()) };
    let label = format!("{field}, {signer}, {status}, {trust}, {coverage}");
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .shrink()
        .gap(3.0)
        .child(text(signer).font(k.ty.ui_medium).color(c.text_strong).truncate_middle())
        .child(text(field).font(k.ty.small).color(c.text_muted).truncate_middle())
        .child(text(status).font(k.ty.small_medium).color(c.text_base).truncate())
        .child(text(trust).font(k.ty.small).color(ink).truncate())
        .child(text(coverage).font(k.ty.small).color(coverage_ink).truncate());
    k.interactive(
        row()
            .w_full()
            .h(ROW_HEIGHT)
            .gap(10.0)
            .px(8.0)
            .center_y()
            .radius(k.radius.md)
            .child(mark)
            .child(words)
            .child(icon(&ic::CHEVRON_RIGHT, 16.0).color(c.icon_muted).mirror_in_rtl())
            .label(label)
            .role("button")
            .focusable(true)
            .press_on_return()
            .cursor(Cursor::Pointer)
            .focus_ring(2.0, 2.0, c.border_focus)
            .on_press(move |s: &mut App| {
                if let Some(st) = &mut s.signatures.state {
                    st.selected = Some(i);
                    st.problem = None;
                }
            }),
    )
}

fn integrity(report: &SignatureReport, k: &Kit) -> (&'static str, El) {
    let v = &report.verification;
    let (label, glyph, color) = match v.integrity.as_str() {
        "valid" if v.revocation == "revoked" => (t::signature_intact(), &ic::CIRCLE_EXCLAMATION, k.c.danger.icon),
        "valid" if report.valid() && v.trust == "trusted" => (t::signature_intact(), &ic::CIRCLE_CHECK, k.c.success.icon),
        "valid" => (t::signature_intact(), &ic::INFO, k.c.icon_muted),
        "invalid" if v.content_changed() => (t::signature_tampered(), &ic::CIRCLE_EXCLAMATION, k.c.danger.icon),
        "invalid" => (t::signature_invalid(), &ic::CIRCLE_EXCLAMATION, k.c.danger.icon),
        "unsupported" => (t::signature_unsupported(), &ic::WARNING, k.c.warning.icon),
        _ => (t::signature_unknown(), &ic::INFO, k.c.icon_muted),
    };
    (label, icon(glyph, 18.0).color(color).a11y_hidden())
}

fn coverage(r: &SignatureReport, k: &Kit) -> (&'static str, Color) {
    let c = &k.c;
    if r.coverage == "trailing_data" {
        return (t::sig_panel_trailing(), warning_text(k));
    }
    match r.changes.as_ref().map(|changes| changes.permissions.as_str()) {
        Some("forbidden") => (t::sig_panel_forbidden(), c.danger.fg),
        Some("permitted") => (t::sig_panel_permitted(), c.text_muted),
        Some("unknown") => (t::sig_panel_unclear(), warning_text(k)),
        _ => match r.later_revision {
            None => (t::signature_coverage_unknown(), c.text_muted),
            Some(true) => (t::signature_later(), c.text_muted),
            Some(false) => (t::signature_latest(), c.text_muted),
        },
    }
}

fn date(iso: &str) -> String {
    let Some((_, time)) = iso.split_once('T') else { return clean(iso) };
    let date = crate::edit::document::day_text(iso);
    let time = time.strip_suffix('Z').map_or_else(|| clean(time), |t| format!("{} UTC", clean(t)));
    t::date_time(clean(&date), time)
}

fn signer_trust(v: &Verification, k: &Kit) -> (&'static str, Color) {
    status_words(if v.revocation == "revoked" { "revoked" } else { &v.trust }, k)
}

// The light theme’s status tones are too pale for the small trust labels.
fn warning_text(k: &Kit) -> Color {
    if k.dark { k.c.warning.fg } else { Color::srgb(0x92400e) }
}

fn success_text(k: &Kit) -> Color {
    if k.dark { k.c.success.fg } else { Color::srgb(0x15743a) }
}

fn status_words(value: &str, k: &Kit) -> (&'static str, Color) {
    let c = &k.c;
    match value {
        "trusted" => (t::signature_trusted(), success_text(k)),
        "untrusted" => (t::signature_untrusted(), warning_text(k)),
        "revoked" => (t::sig_panel_revoked(), c.danger.fg),
        "good" => (t::sig_panel_good(), c.text_base),
        "not_checked" => (t::signature_unchecked(), c.text_muted),
        "absent" => (t::signature_absent(), c.text_muted),
        "valid" => (t::signature_verified(), success_text(k)),
        "invalid" => (t::signature_failed(), c.danger.fg),
        "unsupported" => (t::signature_not_supported(), warning_text(k)),
        _ => (t::signature_unknown(), c.text_muted),
    }
}

fn fact(k: &Kit, label: &'static str, words: impl Into<String>, ink: Color) -> El {
    let value = text(words.into()).font(k.ty.ui_medium).color(ink).dir(rune::Direction::Auto).w_full().wrap_anywhere().selectable(true);
    labelled(k, label, value)
}

fn labelled(k: &Kit, label: &'static str, value: El) -> El {
    row()
        .w_full()
        .gap(12.0)
        .child(text(label).font(k.ty.ui).color(k.c.text_muted).w_frac(0.36).wrap_anywhere())
        .child(col().w(0.0).grow(1.0).min_w(0.0).child(value))
}

fn hexadecimal(st: &State, k: &Kit, label: &'static str, value: &str, key: &'static str) -> El {
    let groups = value.as_bytes().chunks(4).map(String::from_utf8_lossy).collect::<Vec<_>>().join(" ");
    let raw = value.to_owned();
    let copied = st.copied == Some(key);
    let help = format!("{} · {label}", if copied { t::about_copied() } else { t::copy() });
    let copy = IconButton::new(if copied { &ic::CHECK } else { &ic::COPY })
        .variant(IconButtonVariant::Ghost)
        .label(help.clone())
        .help(help)
        .on_press(move |s: &mut App, tx: &mut Tx| {
            tx.copy(raw.clone());
            if let Some(st) = &mut s.signatures.state {
                st.copied = Some(key);
            }
        })
        .build(k)
        .key(key);
    let code = text(groups)
        .font(rune::TextStyle { size: 12.0, ..k.ty.mono })
        .color(k.c.text_base)
        .dir(rune::Direction::Ltr)
        .w(0.0)
        .min_w(0.0)
        .grow(1.0)
        .wrap_anywhere()
        .selectable(true);
    labelled(k, label, row().w_full().gap(4.0).child(code).child(copy))
}

fn flag(k: &Kit, label: &'static str, value: Option<bool>) -> El {
    let (words, color) = match value {
        Some(true) => (t::signature_yes(), k.c.text_base),
        Some(false) => (t::signature_no(), k.c.danger.fg),
        None => (t::signature_unknown(), k.c.text_muted),
    };
    fact(k, label, words, color)
}

fn divider(k: &Kit) -> El {
    el().w_full().h(1.0).fill(k.c.border_muted)
}

fn identity(st: &State, v: &Verification, k: &Kit) -> El {
    let (trust, ink) = signer_trust(v, k);
    let checked = match v.certificate_time_source.as_deref() {
        Some("timestamp") => t::signature_valid_at_timestamp(),
        Some("signing_time") => t::signature_valid_at_signing(),
        _ => t::signature_valid_now(),
    };
    let mut group = col().w_full().gap(8.0).child(fact(k, t::signature_trust(), trust, ink));
    if let Some(reason) = v.trust_reason.as_deref().filter(|_| v.revocation != "revoked") {
        let words = match reason {
            "system_root" => t::sig_panel_system(),
            "explicit_root" => t::sig_panel_explicit(),
            "invalid_usage" => t::sig_panel_usage(),
            "expired" => t::sig_panel_expired(),
            "not_yet_valid" => t::sig_panel_future(),
            "self_signed" => t::sig_panel_self(),
            "no_system_roots" => t::sig_panel_roots(),
            "untrusted_root" => t::sig_panel_root(),
            "missing_intermediate" => t::sig_panel_intermediate(),
            "unknown_issuer" => t::sig_panel_issuer(),
            _ => t::sig_panel_invalid(),
        };
        group = group.child(text(words).font(k.ty.small).color(k.c.text_muted).w_full().wrap());
    }
    if let Some(root) = &st.root {
        let display = root.file_name().unwrap_or_default().to_string_lossy().into_owned();
        group = group.child(
            row()
                .key("signature-root-file")
                .w_full()
                .gap(8.0)
                .center_y()
                .child(icon(&ic::FILE_DOCUMENT, 14.0).color(k.c.icon_muted))
                .child(
                    text(display)
                        .font(k.ty.small)
                        .color(k.c.text_muted)
                        .truncate_middle()
                        .min_w(0.0)
                        .shrink()
                        .help(root.display().to_string()),
                )
                .child(
                    Button::new(t::clear())
                        .variant(ButtonVariant::Ghost)
                        .on_press(|s: &mut App| check_with(s, None))
                        .build(k)
                        .key("signature-clear"),
                ),
        );
    }
    let (revocation, ink) = status_words(&v.revocation, k);
    group.child(flag(k, checked, v.certificate_valid)).child(flag(k, t::signature_permitted(), v.certificate_usage)).child(fact(
        k,
        t::signature_revocation(),
        revocation,
        ink,
    ))
}

fn details(st: &State, report: &SignatureReport, k: &Kit) -> El {
    let v = &report.verification;
    let c = &k.c;
    let (status_text, mark) = integrity(report, k);
    let (scope, ink) = coverage(report, k);
    let heading = row().w_full().gap(8.0).center_y().child(mark).child(
        col()
            .gap(3.0)
            .shrink()
            .min_w(0.0)
            .child(text(status_text).font(k.ty.ui_medium).color(c.text_strong).wrap())
            .child(text(scope).font(k.ty.small).color(ink).wrap()),
    );
    let source = match v.signing_time_source.as_deref() {
        Some("pdf") => t::signature_pdf_time(),
        Some("cms") => t::signature_cms_time(),
        _ => t::signature_time(),
    };
    let mut signed = col()
        .w_full()
        .gap(8.0)
        .child(fact(k, t::cert_field(), field_name(report, st.selected.unwrap_or_default()), c.text_base))
        .child(fact(k, t::signature_signer(), clean(v.signer_name().unwrap_or(t::signature_unknown())), c.text_base))
        .child(fact(k, source, v.signing_time.as_deref().map(date).unwrap_or_else(|| t::signature_unknown().to_owned()), c.text_base));
    for (label, value) in
        [(t::signature_reason(), &report.reason), (t::signature_location(), &report.location), (t::signature_contact(), &report.contact)]
    {
        if let Some(words) = value.as_ref().filter(|s| !s.is_empty()) {
            signed = signed.child(fact(k, label, clean(words), c.text_base));
        }
    }
    let mut signer = identity(st, v, k);
    if let Some(cert) = &v.certificate {
        signer = signer.child(fact(k, t::signature_end(), date(&cert.not_after), c.text_base));
    }
    let (label, ink) = status_words(&v.timestamp, k);
    let mut stamp = col().w_full().gap(8.0).child(fact(k, t::signature_timestamp(), label, ink));
    if v.timestamp == "valid"
        && let Some(when) = &v.timestamp_time
    {
        stamp = stamp.child(fact(k, t::signature_verified_time(), date(when), c.text_base));
    }
    if let Some(provider) = &v.timestamp_provider {
        stamp = stamp.child(fact(k, t::signature_provider(), clean(provider), c.text_base));
    }
    if v.ltv {
        stamp = stamp.child(fact(k, t::sig_panel_ltv(), t::signature_verified(), success_text(k)));
    }
    let mut body = col().w_full().gap(12.0).child(heading);
    if let Some([a, n, b, m]) = report.byte_range {
        // PDF ranges are offsets and lengths; show the inclusive byte positions.
        let range = |start: u64, len: u64| format!("{start}–{}", start.saturating_add(len).saturating_sub(1));
        let ranges = format!("{}, {}", range(a, n), range(b, m));
        let value = text(ranges)
            .font(k.ty.small.features(chrome::TNUM))
            .color(c.text_base)
            .dir(rune::Direction::Ltr)
            .w_full()
            .wrap_anywhere()
            .selectable(true);
        body = body.child(labelled(k, t::sig_panel_bytes(), value));
    }
    if let Some(permission) = report.doc_mdp {
        let changes = match permission {
            1 => t::sig_panel_none(),
            2 => t::sig_panel_forms(),
            3 => t::sig_panel_notes(),
            _ => t::signature_unknown(),
        };
        body = body.child(fact(k, t::sig_panel_changes(), changes, c.text_base));
    }
    if v.certificate.is_some() || (v.integrity == "valid" && report.signed_bytes.is_some()) {
        let mut actions = row().w_full().flex_wrap().gap(8.0);
        if v.certificate.is_some() {
            actions = actions.child(
                Button::new(t::signature_view_cert())
                    .variant(ButtonVariant::Outline)
                    .on_press(|s: &mut App| {
                        if let Some(st) = &mut s.signatures.state {
                            st.certificate = true;
                            st.problem = None;
                        }
                    })
                    .build(k)
                    .key("signature-view-cert"),
            );
        }
        if v.integrity == "valid" && report.signed_bytes.is_some() {
            actions = actions.child(
                Button::new(t::sig_panel_compare())
                    .variant(ButtonVariant::Outline)
                    .on_press(preview::open)
                    .build(k)
                    .key("signature-view-version"),
            );
        }
        body = body.child(actions);
    }
    if let Some(changes) = &report.changes {
        let mut diff = col().w_full().gap(8.0).child(fact(k, t::sig_diff_revisions(), changes.later_revisions.to_string(), c.text_base));
        for (label, names, ink) in [
            (t::signatures_title(), &changes.signatures, c.text_base),
            (t::signature_timestamp(), &changes.document_timestamps, c.text_base),
            (t::sig_diff_fields(), &changes.form_fields, c.text_base),
            (t::sig_diff_locked(), &changes.locked_fields, c.danger.fg),
        ] {
            if !names.is_empty() {
                let mut value = names.iter().take(8).map(|name| clean(name)).collect::<Vec<_>>().join(", ");
                if names.len() > 8 {
                    value.push_str(&format!(" … (+{})", names.len() - 8));
                }
                diff = diff.child(fact(k, label, value, ink));
            }
        }
        for (label, changed) in [
            (t::props_annots_label(), changes.annotations),
            (t::sig_diff_content(), changes.page_content),
            (t::sig_diff_evidence(), changes.dss),
            (t::sig_diff_other(), changes.other),
        ] {
            if changed {
                diff = diff.child(fact(k, label, t::signature_yes(), c.text_base));
            }
        }
        body = body.child(divider(k)).child(diff);
    }
    if !report.document_timestamp {
        body = body.child(divider(k)).child(signer).child(divider(k)).child(signed);
    }
    body.child(divider(k)).child(stamp)
}

fn certificate(st: &State, v: &Verification, k: &Kit) -> El {
    let Some(cert) = &v.certificate else { return el() };
    let c = &k.c;
    let mut group = col().w_full().gap(8.0);
    for (label, value) in [
        (t::meta_subject(), clean(&cert.subject)),
        (t::signature_issuer(), clean(&cert.issuer)),
        (t::signature_start(), date(&cert.not_before)),
        (t::signature_end(), date(&cert.not_after)),
    ] {
        group = group.child(fact(k, label, value, c.text_base));
    }
    group = group.child(hexadecimal(st, k, t::signature_serial(), &cert.serial, "signature-copy-serial"));
    if let Some(fingerprint) = &v.fingerprint {
        group = group.child(hexadecimal(st, k, t::signature_fingerprint(), fingerprint, "signature-copy-fingerprint"));
    }
    let trust = identity(st, v, k);
    let choose = Button::new(t::signature_root())
        .variant(ButtonVariant::Outline)
        .icon(&ic::FOLDER)
        .on_press(choose_root)
        .build(k)
        .key("signature-root");
    let mut body = col().w_full().gap(12.0).child(group).child(divider(k)).child(trust).child(
        col()
            .w_full()
            .gap(6.0)
            .child(row().child(choose))
            .child(text(t::sig_panel_root_hint()).font(k.ty.small).color(c.text_muted).wrap().w_full()),
    );
    if !v.chain.is_empty() {
        let items =
            v.chain.iter().map(|name| text(clean(name)).font(k.ty.small).color(c.text_base).wrap_anywhere().w_full().selectable(true));
        body = body
            .child(divider(k))
            .child(col().w_full().gap(6.0).child(text(t::signature_embedded()).font(k.ty.ui_medium).color(c.text_strong)).children(items));
    }
    body
}
