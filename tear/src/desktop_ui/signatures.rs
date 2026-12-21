//! Signing a copy and inspecting it through the desktop commands, form widgets and dialogs.
//! The host answers Rune's native pickers with the CLI's test identity and a trial-local PDF.
use super::{Desktop, FRAME, Pdf, Rt, Snap, field_index, page, page_text, settle, stream};
use crate::common;
use reader_desktop::rune::{FileDialogKind, Key, KeyEvent, Mods, Tx};
use reader_ops::Bytes;
use reader_ops::edit::{self, certificate};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tear_host::{Choice, Failure, Host, HostCtx, Hosts, Test, TestInfo, World};

const HOST: &str = "desktop-ui-signatures";
const BUG: &str = "desktop-ui-signed-copy-in-background";
const ORIGINAL: &str = "approval.pdf";
const FILLED: &str = "filled.pdf";
const COPY: &str = "approved.pdf";
const REASON: &str = "Reviewed";
// A right-to-left mark flips a paragraph shown with automatic direction. The PDF keeps
// what was typed; the panel shows the reason without it.
const TYPED_REASON: &str = "\u{200F}Reviewed";

pub(super) struct Signatures;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Action {
    FillAndSave,
    Sign,
    SignField,
    PickFile,
    PickPem,
    Local,
    CancelPicker,
    WrongPassword,
    Unlock,
    ChangeIdentity,
    Reason,
    Certify(u8),
    ToggleTimestamp,
    CancelSave,
    FailSave(bool),
    SaveCopy,
    CancelSigning,
    SwitchTab,
    ShowSignatures,
    Toolbar,
    HideSignatures,
    InspectField,
    InspectRow,
    ViewCertificate,
    ChooseRoot,
    ClearRoot,
    ViewVersion,
    TurnPage,
    Back,
    Close,
    // Fixed sequences from the trial's first step, each ending the trial: a failed save
    // re-placed and then left for another tab; an encrypted document asked to be signed.
    RetryAfterPlacing,
    EncryptedRefused,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Screen {
    #[default]
    Document,
    Source,
    Credentials,
    Options,
    List,
    Details,
    Certificate,
    Version,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Provider {
    #[default]
    Pkcs12,
    Pem,
    Local,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(super) struct Model {
    screen: Screen,
    field: bool,
    provider: Provider,
    certify: Option<u8>,
    bad_password: bool,
    reason: bool,
    timestamp: bool,
    failed: bool,
    rewritten: bool,
    appended: bool,
    saved: bool,
    on_copy: bool,
    root: bool,
    second_page: bool,
    scenario: Option<Action>,
}

impl Test for Signatures {
    type State = Model;
    type Action = Action;

    fn info(&self) -> TestInfo {
        TestInfo {
            id: HOST.into(),
            description: Some(
                "Certificate signing from a command or field, cancellation, retry, saved copy, signatures, trust and signed pages".into(),
            ),
            max_steps: Some(20),
            bug: Some(BUG.into()),
            ..Default::default()
        }
    }

    fn hosts(&self) -> Hosts {
        Hosts::new().host(HOST, Signatures)
    }

    fn state(&self) -> Model {
        Model::default()
    }

    fn choices(&self, w: &World<'_, Model>) -> Vec<Choice<Action>> {
        use Action::*;
        let m = &*w.state;
        if m.scenario.is_some() {
            return Vec::new();
        }
        let mut choices = match m.screen {
            Screen::Document if !m.saved => {
                vec![Choice::exact(Sign).weight(4), Choice::exact(SignField).weight(5), Choice::exact(ShowSignatures).weight(2)]
            }
            Screen::Document => {
                let mut c = vec![Choice::exact(ShowSignatures).weight(5), Choice::exact(SwitchTab).weight(2)];
                if m.on_copy {
                    c.push(Choice::exact(Toolbar).weight(3));
                }
                if m.on_copy && m.field {
                    c.push(Choice::exact(InspectField).weight(4));
                }
                c
            }
            Screen::Source => vec![
                Choice::exact(PickFile).weight(7),
                Choice::exact(PickPem).weight(3),
                Choice::exact(Local).weight(3),
                Choice::exact(CancelPicker),
                Choice::exact(CancelSigning),
            ],
            Screen::Credentials if m.provider != Provider::Pkcs12 => vec![Choice::exact(Unlock).weight(8), Choice::exact(CancelSigning)],
            Screen::Credentials => {
                vec![Choice::exact(Unlock).weight(8), Choice::exact(WrongPassword).weight(3), Choice::exact(CancelSigning)]
            }
            // Exercise the server controls without ever contacting a timestamp service.
            Screen::Options if m.timestamp => vec![Choice::exact(ToggleTimestamp).weight(5), Choice::exact(CancelSigning)],
            Screen::Options => {
                let mut c = vec![
                    Choice::exact(SaveCopy).weight(9),
                    Choice::exact(CancelSave).weight(2),
                    Choice::exact(ChangeIdentity),
                    Choice::exact(ToggleTimestamp).weight(2),
                    Choice::exact(CancelSigning),
                ];
                if m.certify.is_none() {
                    for permission in 1..=3 {
                        c.push(Choice::exact(Certify(permission)).weight(2));
                    }
                }
                if !m.reason {
                    c.push(Choice::exact(Reason).weight(8));
                }
                c
            }
            Screen::List if !m.on_copy => vec![Choice::exact(Close)],
            Screen::List => vec![Choice::exact(InspectRow).weight(7), Choice::exact(Close)],
            Screen::Details => vec![
                Choice::exact(ViewCertificate).weight(5),
                Choice::exact(ViewVersion).weight(4),
                Choice::exact(Back),
                Choice::exact(Close),
            ],
            Screen::Certificate => vec![
                Choice::exact(if m.root { ClearRoot } else { ChooseRoot }).weight(4),
                Choice::exact(Back).weight(3),
                Choice::exact(Close),
            ],
            Screen::Version => vec![Choice::exact(TurnPage).weight(3), Choice::exact(Back).weight(4)],
        };
        if m.screen == Screen::Document && ((!m.saved && !m.rewritten) || (m.on_copy && !m.appended && matches!(m.certify, Some(2 | 3)))) {
            choices.push(Choice::exact(FillAndSave).weight(6));
        }
        if m.screen == Screen::Options && !m.timestamp && !m.failed {
            choices.push(Choice::exact(FailSave(false)).weight(3));
            choices.push(Choice::exact(FailSave(true)).weight(2));
        }
        if matches!(m.screen, Screen::List | Screen::Details | Screen::Certificate) {
            choices.push(Choice::exact(HideSignatures));
            if m.saved {
                choices.push(Choice::exact(SwitchTab));
            }
        }
        if m.screen == Screen::Document && !m.saved && !m.rewritten && !m.failed {
            choices.extend([RetryAfterPlacing, EncryptedRefused].map(Choice::exact));
        }
        choices
    }

    fn act(&self, w: &mut World<'_, Model>, action: Action) -> Result<(), Failure> {
        use Action::*;
        let m = &mut *w.state;
        match action {
            FillAndSave if m.on_copy => m.appended = true,
            FillAndSave => m.rewritten = true,
            FailSave(_) => m.failed = true,
            ChangeIdentity => m.failed = false,
            Sign | SignField => m.field = matches!(action, SignField),
            PickPem => m.provider = Provider::Pem,
            Local => m.provider = Provider::Local,
            WrongPassword => m.bad_password = true,
            Certify(level) => {
                m.failed = false;
                m.certify = Some(level);
            }
            Unlock => m.bad_password = false,
            Reason => m.reason = true,
            ToggleTimestamp => {
                m.failed = false;
                m.timestamp = !m.timestamp;
            }
            SaveCopy => {
                m.failed = false;
                m.saved = true;
                m.on_copy = true;
            }
            CancelSigning => *m = Model { rewritten: m.rewritten, ..Default::default() },
            SwitchTab => {
                m.on_copy = !m.on_copy;
                m.root = false;
            }
            ChooseRoot => m.root = true,
            ClearRoot | Close | HideSignatures => m.root = false,
            ViewVersion => m.second_page = false,
            TurnPage => m.second_page = !m.second_page,
            RetryAfterPlacing | EncryptedRefused => m.scenario = Some(action),
            _ => {}
        }
        m.screen = match action {
            Sign | SignField | CancelPicker => Screen::Source,
            PickFile | PickPem | Local | ChangeIdentity | WrongPassword => Screen::Credentials,
            Unlock | Reason | Certify(_) | ToggleTimestamp | CancelSave | FailSave(_) => Screen::Options,
            FillAndSave | SaveCopy | CancelSigning | SwitchTab | Close | HideSignatures => Screen::Document,
            ShowSignatures | Toolbar => Screen::List,
            InspectRow | InspectField => Screen::Details,
            ViewCertificate | ChooseRoot | ClearRoot => Screen::Certificate,
            ViewVersion | TurnPage => Screen::Version,
            Back if m.screen == Screen::Details => Screen::List,
            Back => Screen::Details,
            RetryAfterPlacing | EncryptedRefused => Screen::Document,
        };
        w.send(HOST, (action, *w.state));
        Ok(())
    }
}

fn approval() -> Vec<u8> {
    let mut pdf = Pdf::new();
    pdf.str(1, "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [8 0 R 9 0 R] >> >>");
    pdf.str(2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>");
    pdf.str(3, page(600.0, 800.0, 7, 5, &[8, 9]));
    pdf.str(4, page(600.0, 800.0, 7, 6, &[]));
    pdf.str(5, stream(&page_text("Approval"), ""));
    pdf.str(6, stream(&page_text("Appendix"), ""));
    pdf.str(7, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
    pdf.str(8, "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Approval) /Rect [60 550 300 630] /P 3 0 R /F 4 >>");
    pdf.str(9, "<< /Type /Annot /Subtype /Widget /FT /Btn /T (agree) /V /Off /Rect [60 490 82 512] /P 3 0 R /F 4 /AS /Off /AP << /N << /Yes 10 0 R /Off 11 0 R >> >> >>");
    pdf.str(10, stream("0 g 2 2 18 18 re f", "/Type /XObject /Subtype /Form /BBox [0 0 22 22]"));
    pdf.str(11, stream("", "/Type /XObject /Subtype /Form /BBox [0 0 22 22]"));
    pdf.finish()
}

impl Host for Signatures {
    type App = Desktop;
    type Action = (Action, Model);
    type Reply = ();
    type Snap = ();

    fn open(&self, ctx: &HostCtx) -> Result<Desktop, Failure> {
        let dir = common::trial_dir(ctx, HOST)?;
        let path = dir.join(ORIGINAL);
        common::ok(HOST, std::fs::write(&path, approval()))?;
        let desktop = Desktop::start(dir)?;
        common::ok(
            HOST,
            desktop.run(move |rt| {
                rt.state.open_path(path);
                settle(rt);
                Ok(Snap::default())
            }),
        )?;
        Ok(desktop)
    }

    fn act(&self, app: &mut Desktop, (action, m): Self::Action, ctx: &HostCtx) -> Result<(), Failure> {
        let dir = app.dir.clone();
        let planted = ctx.bug.as_deref() == Some(BUG);
        let empty_pane = ctx.bug.as_deref() == Some("signature-empty-pane");
        app.run(move |rt| {
            match action {
                Action::RetryAfterPlacing => retry_after_placing(rt, &dir)?,
                Action::EncryptedRefused => encrypted_refused(rt, &dir)?,
                _ => perform(rt, action, &dir, empty_pane)?,
            }
            if planted && matches!(action, Action::SaveCopy) {
                // The copy opened, but the user is still looking at the unsigned original.
                rt.state.activate(0);
                settle(rt);
            }
            check(rt, &dir, action, m)?;
            Ok(Snap::default())
        })
        .map_err(|e| Failure::assert(format!("{HOST}/{action:?}"), e))?;
        Ok(())
    }
}

fn command(rt: &mut Rt, id: &str) -> Result<(), String> {
    let cmd = reader_desktop::commands::by_id(id).ok_or_else(|| format!("no command {id}"))?;
    if !cmd.is_enabled(&rt.state) {
        return Err(format!("command {id} unavailable"));
    }
    cmd.run(&mut rt.state, &mut Tx::default());
    settle(rt);
    Ok(())
}

fn click(rt: &mut Rt, key: &str) -> Result<(), String> {
    rt.try_click(key).map_err(|e| format!("{key}: {e}"))?;
    settle(rt);
    Ok(())
}

fn type_into(rt: &mut Rt, key: &str, text: &str) -> Result<(), String> {
    click(rt, key)?;
    for ch in text.chars() {
        rt.key(KeyEvent { key: Key::Text(ch.to_string()), mods: Mods::default() });
    }
    settle(rt);
    Ok(())
}

fn choose(rt: &mut Rt, kind: FileDialogKind, ext: &str, path: Option<PathBuf>) -> Result<(), String> {
    let (actual, options) = rt.file_dialog().ok_or("no file picker")?;
    if actual != kind || !options.filters.iter().any(|(_, exts)| exts.iter().any(|e| e == ext)) {
        return Err(format!("expected {kind:?} for {ext}, got {actual:?} {:?}", options.filters));
    }
    rt.resolve_file_dialog(path).map_err(|e| e.to_string())?;
    settle(rt);
    Ok(())
}

// Signing, verification and preview rendering run on the app's workers. Pump the real
// window until it publishes their result rather than assuming a frame count or a delay.
fn until(rt: &mut Rt, done: impl Fn(&Rt) -> bool) -> Result<(), String> {
    let start = Instant::now();
    while !done(rt) {
        if let Some(e) = &rt.state.edit.error {
            return Err(e.clone());
        }
        if rt.find("signature-error").is_some() || rt.find("signature-page-error").is_some() {
            return Err("signature panel reported a failure".into());
        }
        if start.elapsed() > Duration::from_secs(10) {
            return Err("signature job did not finish".into());
        }
        std::thread::yield_now();
        rt.frame(FRAME);
    }
    settle(rt);
    Ok(())
}

fn check_compare_first_frame(rt: &Rt, planted: bool) -> Result<(), String> {
    let elements = rt.elements();
    let keys = ["signature-signed-page", "signature-current-page"];
    let mut local = [[0.0_f32; 4]; 2];
    for (side, key) in keys.into_iter().enumerate() {
        let pane = elements
            .iter()
            .find(|e| !e.exiting && e.key.as_deref() == Some(key))
            .ok_or_else(|| format!("the first comparison frame has no {key} pane"))?;
        if pane.rect[2] <= 0.0 || pane.rect[3] <= 0.0 {
            return Err(format!("the first comparison frame's {key} pane is {:?}", pane.rect));
        }
        let image = elements
            .iter()
            .find(|e| !e.exiting && e.role == "img" && e.path.contains(key))
            .ok_or_else(|| format!("the first comparison frame has no page in {key}"))?;
        // Planted: the old current pane was built from measured_size() before the first layout,
        // which leaves its page at the zero pane's tiny fit instead of filling the pane.
        let rect = if planted && side == 1 { [0.0; 4] } else { image.rect };
        if !rect.iter().all(|v| v.is_finite()) || rect[2] <= pane.rect[2] * 0.5 || rect[3] <= pane.rect[3] * 0.5 {
            return Err(format!("the first comparison frame's {key} page is {rect:?} in pane {:?}", pane.rect));
        }
        local[side] = [rect[0] - pane.rect[0], rect[1] - pane.rect[1], rect[2], rect[3]];
    }
    if (0..4).any(|i| (local[0][i] - local[1][i]).abs() > 1.0) {
        return Err(format!("the first comparison frame's two panes differ: {:?} vs {:?}", local[0], local[1]));
    }
    Ok(())
}

fn perform(rt: &mut Rt, a: Action, dir: &Path, planted: bool) -> Result<(), String> {
    use Action::*;
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../apps/cli/tests/fixtures/signing");
    match a {
        FillAndSave => {
            let i = field_index(&rt.state, "agree").ok_or("missing checkbox")?;
            click(rt, &format!("form-{i}-0"))?;
            if !rt.state.tab().is_some_and(|t| t.edit.dirty()) {
                return Err("form change not applied".into());
            }
            if rt.state.active == 0 {
                super::key(rt, Key::Text("s".into()), Mods { shift: true, ..super::primary_mod() });
                choose(rt, FileDialogKind::Save, "pdf", Some(dir.join(FILLED)))?;
            } else {
                command(rt, "save")?;
            }
            command(rt, "undo")?;
            if !rt.state.tab().is_some_and(|t| t.edit.dirty()) {
                return Err("undo did not leave the saved form".into());
            }
            command(rt, "redo")
        }
        Sign => command(rt, "sign-with-a-certificate"),
        SignField | InspectField => {
            let i = field_index(&rt.state, "Approval").ok_or("missing Approval field")?;
            click(rt, &format!("form-{i}-0"))?;
            if matches!(a, InspectField) {
                until(rt, |rt| rt.find("signature-view-cert").is_some())?;
            }
            Ok(())
        }
        PickFile | PickPem | CancelPicker => {
            click(rt, "cert-ok")?;
            let ext = if matches!(a, PickPem) { "pem" } else { "p12" };
            choose(rt, FileDialogKind::Open, ext, (!matches!(a, CancelPicker)).then(|| fixtures.join(format!("test.{ext}"))))
        }
        Local => click(rt, "cert-local"),
        WrongPassword | Unlock => {
            if rt.find("cert-local-name").is_some() {
                click(rt, "cert-local-name")?;
                super::mod_key(rt, 'a');
                rt.key(KeyEvent { key: Key::Text("Reviewer".into()), mods: Mods::default() });
                settle(rt);
            } else if rt.find("cert-key-row").is_none() {
                type_into(rt, "cert-secret", if matches!(a, Unlock) { "fixture" } else { "wrong" })?;
            }
            click(rt, "cert-ok")?;
            until(rt, |rt| rt.find("cert-error").is_some() || rt.find("cert-reason").is_some())
        }
        ChangeIdentity => click(rt, "cert-back"),
        Reason => type_into(rt, "cert-reason", TYPED_REASON),
        Certify(level) => {
            click(rt, "cert-purpose-trigger")?;
            click(rt, &format!("cert-purpose-option-{level}"))
        }
        ToggleTimestamp => click(rt, "cert-add-time"),
        CancelSave | FailSave(_) | SaveCopy => {
            if rt.find("cert-service").is_some() {
                return Err("timestamp must be off for an offline save".into());
            }
            click(rt, "cert-ok")?;
            let path = match a {
                SaveCopy => Some(dir.join(COPY)),
                FailSave(true) => {
                    // Switch documents as soon as the picker dispatches the save.
                    let other = dir.join("other.pdf");
                    std::fs::write(&other, approval()).map_err(|e| e.to_string())?;
                    rt.resolve_file_dialog(Some(dir.join(ORIGINAL))).map_err(|e| e.to_string())?;
                    rt.frame(FRAME);
                    rt.state.open_path(other);
                    settle(rt);
                    until(rt, |rt| rt.find("cert-error-pill").is_some())?;
                    click(rt, "cert-retry")?;
                    rt.state.close_tab(1);
                    settle(rt);
                    return Ok(());
                }
                FailSave(false) => Some(dir.join(ORIGINAL)),
                _ => None,
            };
            choose(rt, FileDialogKind::Save, "pdf", path)?;
            if matches!(a, FailSave(_)) {
                until(rt, |rt| rt.find("cert-error").is_some())?;
            }
            if matches!(a, SaveCopy) {
                until(rt, |rt| rt.state.tabs.len() == 2)?;
            }
            Ok(())
        }
        CancelSigning => click(rt, "cert-cancel"),
        SwitchTab => {
            let id = rt.state.tabs.iter().enumerate().find(|(i, _)| *i != rt.state.active).ok_or("no other tab")?.1.id;
            click(rt, &format!("t-{id}"))
        }
        HideSignatures => command(rt, "signatures"),
        ShowSignatures | Toolbar => {
            if matches!(a, Toolbar) {
                click(rt, "signatures")?;
            } else {
                command(rt, "signatures")?;
            }
            until(rt, |rt| {
                rt.find("signature-row-0").is_some()
                    || rt.elements().iter().any(|e| !e.exiting && !e.inert && e.role == "status" && e.path.contains("signature-list"))
            })
        }
        InspectRow => click(rt, "signature-row-0"),
        ViewCertificate => click(rt, "signature-view-cert"),
        ChooseRoot => {
            click(rt, "signature-root")?;
            choose(rt, FileDialogKind::Open, "pem", Some(fixtures.join("test.pem")))?;
            until(rt, |rt| rt.find("signature-clear").is_some())
        }
        ClearRoot => {
            click(rt, "signature-clear")?;
            until(rt, |rt| rt.find("signature-clear").is_none())
        }
        ViewVersion => {
            // Click without settling: the frame on which the split first appears must already
            // show both panes' pages at full fit, before layout feedback can repair them.
            rt.try_click("signature-view-version").map_err(|e| format!("signature-view-version: {e}"))?;
            let start = Instant::now();
            while rt.find("signature-split").is_none() {
                if let Some(e) = &rt.state.edit.error {
                    return Err(e.clone());
                }
                if rt.find("signature-error").is_some() || rt.find("signature-page-error").is_some() {
                    return Err("signature panel reported a failure".into());
                }
                if start.elapsed() > Duration::from_secs(10) {
                    return Err("signature preview did not finish".into());
                }
                std::thread::yield_now();
                rt.frame(FRAME);
            }
            check_compare_first_frame(rt, planted)?;
            settle(rt);
            Ok(())
        }
        TurnPage => {
            let button = if rt.find("signature-next").is_some() { "signature-next" } else { "signature-previous" };
            click(rt, button)?;
            until(rt, |rt| rt.find(button).is_none())
        }
        Back if rt.find("signature-split").is_some() => click(rt, "signature-version-tools/signature-back"),
        Back => click(rt, "signature-back"),
        Close => click(rt, "signature-close"),
        RetryAfterPlacing | EncryptedRefused => Err("a fixed sequence runs on its own".into()),
    }
}

fn check(rt: &Rt, dir: &Path, action: Action, m: Model) -> Result<(), String> {
    use Screen::*;
    match m.scenario {
        Some(Action::RetryAfterPlacing) => return check_retry(rt, dir),
        Some(Action::EncryptedRefused) => return check_encrypted(rt, dir),
        _ => {}
    }
    let s = &rt.state;
    if s.tabs.len() != 1 + usize::from(m.saved) || s.active != usize::from(m.on_copy) {
        return Err(format!("{} tabs, active {}; expected saved={}, on copy={}", s.tabs.len(), s.active, m.saved, m.on_copy));
    }
    let source = if m.rewritten { FILLED } else { ORIGINAL };
    for (tab, file) in s.tabs.iter().zip([source, COPY]) {
        if tab.path != dir.join(file) || tab.edit.dirty() || tab.doc.as_ref().map(|d| d.page_count()) != Some(2) {
            return Err(format!("expected clean two-page {file}, got {}", tab.path.display()));
        }
        let widget = tab.edit.fields.iter().find(|f| f.name == "Approval").and_then(|f| f.widgets.first()).ok_or("no approval widget")?;
        let signed = file == COPY && m.field;
        let signable = !signed && (file == source || m.certify != Some(1));
        if widget.signed != signed || widget.signable != signable {
            return Err(format!("{file}: expected signed={signed}, got signed={} signable={}", widget.signed, widget.signable));
        }
    }
    if std::fs::read(dir.join(ORIGINAL)).map_err(|e| e.to_string())? != approval() || dir.join(COPY).exists() != m.saved {
        return Err("original changed or copy published at the wrong step".into());
    }
    if matches!(action, Action::SaveCopy) {
        let bytes = std::fs::read(dir.join(COPY)).map_err(|e| e.to_string())?;
        if !bytes.starts_with(&std::fs::read(dir.join(source)).map_err(|e| e.to_string())?) {
            return Err("signature did not cover the saved file".into());
        }
        let pdf = s.tab().and_then(|t| t.doc.as_ref()).and_then(|doc| doc.engine_file()).ok_or("copy did not open")?;
        let doc = edit::open_engine(pdf, None, None).map_err(|e| e.to_string())?;
        let reports = certificate::verify(&doc, &certificate::Trust::default()).map_err(|e| e.to_string())?;
        let [report] = reports.as_slice() else { return Err(format!("expected one signature, got {}", reports.len())) };
        let signer = report.verification.signer_name().unwrap_or_default();
        if !signer.contains(if m.provider == Provider::Local { "Reviewer" } else { "Test Signer" }) {
            return Err(format!("wrong signer for {:?}: {signer}", m.provider));
        }
        if !report.valid()
            || report.later_revision != Some(false)
            || report.doc_mdp != m.certify
            || (report.field == "Approval") != m.field
            || report.reason.as_deref().unwrap_or_default() != if m.reason { TYPED_REASON } else { "" }
        {
            return Err(format!(
                "expected {m:?}, got field {} permission {:?} reason {:?} coverage {}",
                report.field, report.doc_mdp, report.reason, report.coverage
            ));
        }
    }
    let screen = m.screen;
    let signing = matches!(screen, Source | Credentials | Options);
    let panel = matches!(screen, List | Details | Certificate | Version);
    let details = matches!(screen, Details | Version);
    for (key, expected) in [
        ("cert-cancel", signing),
        ("cert-ok", signing),
        ("cert-source", matches!(screen, Source | Credentials)),
        ("cert-local-name", screen == Credentials && m.provider == Provider::Local),
        ("cert-secret", screen == Credentials && m.provider != Provider::Local),
        ("cert-key-row", screen == Credentials && m.provider == Provider::Pem),
        ("cert-error", m.bad_password || m.failed),
        ("cert-purpose-row", screen == Options),
        ("cert-reason", screen == Options),
        ("cert-field-row", screen == Options && !m.field),
        ("cert-service", m.timestamp),
        ("signatures", m.on_copy),
        ("signature-panel", panel),
        ("signature-close", panel),
        ("signature-back", matches!(screen, Details | Certificate | Version)),
        ("signature-list", screen == List),
        ("signature-details", details),
        ("signature-certificate", screen == Certificate),
        ("signature-row-0", screen == List && m.on_copy),
        ("signature-row-1", false),
        ("signature-view-cert", details),
        ("signature-view-version", details),
        ("signature-copy-fingerprint", screen == Certificate),
        ("signature-clear", m.root && (details || screen == Certificate)),
        ("signature-split", screen == Version),
        ("signature-signed-page", screen == Version),
        ("signature-current-page", screen == Version),
        ("signature-next", screen == Version && !m.second_page),
        ("signature-previous", screen == Version && m.second_page),
        ("signature-error", false),
        ("signature-page-error", false),
    ] {
        if rt.find(key).is_some() != expected {
            return Err(format!("{screen:?}: expected {key} visible={expected}"));
        }
    }
    if screen == Credentials
        && m.provider != Provider::Local
        && !rt.elements().iter().any(|e| e.path.contains("cert-secret") && rt.element_is_secure(&e.path))
    {
        return Err("password entry is not secure".into());
    }
    if screen == Details
        && m.reason
        && !rt.elements().iter().any(|e| !e.exiting && e.path.contains("signature-details") && e.text.as_deref() == Some(REASON))
    {
        return Err("signature details lost the reason".into());
    }
    if rt.file_dialog().is_some() || s.edit.error.is_some() {
        return Err(format!("unexpected picker or action failure: {:?}", s.edit.error));
    }
    Ok(())
}

// ---- Fixed sequences ----

const OTHER: &str = "other.pdf";
const SECRET: &str = "secret.pdf";
const SIGNED: &str = "signed.pdf";
const PASSWORD: &str = "let-in";

// A failed save keeps its retry with its document, also when the signature is being
// placed again at the moment the person switches to another tab.
fn retry_after_placing(rt: &mut Rt, dir: &Path) -> Result<(), String> {
    perform(rt, Action::Sign, dir, false)?;
    perform(rt, Action::PickFile, dir, false)?;
    perform(rt, Action::Unlock, dir, false)?;
    // The open original can't be replaced by its signed copy: the save fails.
    click(rt, "cert-ok")?;
    choose(rt, FileDialogKind::Save, "pdf", Some(dir.join(ORIGINAL)))?;
    until(rt, |rt| rt.find("cert-error").is_some())?;
    click(rt, "cert-details")?;
    click(rt, "cert-ok")?;
    until(rt, |rt| !rt.elements().iter().any(|e| !e.exiting && e.path.contains("cert-ok")))?;
    let other = dir.join(OTHER);
    std::fs::write(&other, approval()).map_err(|e| e.to_string())?;
    rt.state.open_path(other);
    settle(rt);
    if rt.find("cert-error-pill").is_none() {
        return Err("switching tabs while placing dropped the failed save's retry".into());
    }
    rt.state.activate(0);
    settle(rt);
    Ok(())
}

// An encrypted document is refused before any certificate, PIN or server is asked for:
// the appended signature couldn't keep its encryption.
fn encrypted_refused(rt: &mut Rt, dir: &Path) -> Result<(), String> {
    let secret = dir.join(SECRET);
    let plain = edit::open(Arc::new(Bytes::Owned(approval())), None, None).map_err(|e| e.to_string())?;
    let options = edit::SaveOptions {
        mode: edit::SaveMode::Rewrite,
        new_file: true,
        encrypt: Some(edit::EncryptOptions {
            user_password: PASSWORD.into(),
            owner_password: PASSWORD.into(),
            print: true,
            print_high_quality: true,
            modify: true,
            copy: true,
            annotate: true,
            fill_forms: true,
            accessibility: true,
            assemble: true,
            encrypt_metadata: true,
        }),
        ..Default::default()
    };
    plain.save(&secret, false, &options).map_err(|e| e.to_string())?;
    rt.state.open_path(secret);
    until(rt, |rt| rt.find("open-pw").is_some())?;
    type_into(rt, "open-pw", PASSWORD)?;
    click(rt, "open-pw-ok")?;
    until(rt, |rt| rt.state.tab().is_some_and(|t| t.doc.is_some()))?;
    command(rt, "sign-with-a-certificate")?;
    if rt.find("cert-ok").is_some() || rt.file_dialog().is_some() {
        return Err("the encrypted document reached the signing steps".into());
    }
    if rt.find("cert-error").is_none() {
        return Err("the encrypted document was refused without saying why".into());
    }
    click(rt, "cert-cancel")
}

fn clean_tab(t: &reader_desktop::tab::Tab, dir: &Path, file: &str) -> bool {
    t.path == dir.join(file) && !t.edit.dirty() && t.doc.as_ref().is_some_and(|d| d.page_count() == 2)
}

fn check_tabs(rt: &Rt, dir: &Path, files: &[&str], active: usize) -> Result<(), String> {
    let s = &rt.state;
    if s.tabs.len() != files.len() || s.active != active || !s.tabs.iter().zip(files).all(|(t, f)| clean_tab(t, dir, f)) {
        return Err(format!("{} tabs, active {}; expected {files:?}, active {active}", s.tabs.len(), s.active));
    }
    if std::fs::read(dir.join(ORIGINAL)).map_err(|e| e.to_string())? != approval() {
        return Err("the original changed".into());
    }
    if rt.file_dialog().is_some() || s.edit.error.is_some() {
        return Err(format!("unexpected picker or action failure: {:?}", s.edit.error));
    }
    Ok(())
}

fn check_retry(rt: &Rt, dir: &Path) -> Result<(), String> {
    check_tabs(rt, dir, &[ORIGINAL, OTHER], 0)?;
    if dir.join(COPY).exists() || rt.find("cert-error-pill").is_some() || rt.find("cert-secret").is_some() {
        return Err("a copy appeared, or the retry stayed a pill or kept its PIN".into());
    }
    if rt.find("cert-cancel").is_none() || rt.find("cert-error").is_none() {
        return Err("the retry did not come back with its document".into());
    }
    Ok(())
}

fn check_encrypted(rt: &Rt, dir: &Path) -> Result<(), String> {
    check_tabs(rt, dir, &[ORIGINAL, SECRET], 1)?;
    if dir.join(SIGNED).exists() || rt.find("cert-cancel").is_some() {
        return Err("the encrypted document was signed or its dialog left open".into());
    }
    Ok(())
}