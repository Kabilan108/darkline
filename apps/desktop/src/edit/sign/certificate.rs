//! Certificate signing is a save of a separate copy. The visual signature picker shares
//! the normal placement gesture, but never commits an unsigned stamp to the editor.
use super::{fit, library, open_create, paper_box};
use crate::app::App;
use reader_i18n::t;
use reader_ops::edit::certificate::{self, Identity, LongTerm, Options, Placement, Source, TimestampServer};
use rune::{El, FileDialogOptions, TextEdit, Tx, col, el, row, text};
use rune_kit::{
    Button, ButtonVariant, Checkbox, ControlSize, Dialog, Field, Kit, SegmentedControl, Select, SelectAppearance, SelectOption, TextInput,
};
use rune_theme_opencode::icons as ic;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver},
};
use zeroize::{Zeroize, Zeroizing};

#[derive(Default)]
pub(in crate::edit) struct State {
    tab: Option<u64>,
    revision: u64,
    target: Option<String>,
    source: Provider,
    store: Store,
    file: Option<PathBuf>,
    key_file: Option<PathBuf>,
    local_name: TextEdit,
    secret: TextEdit,
    tokens: Vec<certificate::Token>,
    token: usize,
    choices: Vec<Choice>,
    identity: usize,
    can_certify: bool,
    certify: Option<u8>,
    fields: Vec<String>,
    field: usize,
    pub(super) artwork: usize,
    pub(super) show_details: bool,
    reason: TextEdit,
    location: TextEdit,
    pub(super) placing: bool,
    pub(super) placed: Option<(usize, [f64; 4])>,
    url: TextEdit,
    timestamp: bool,
    custom: bool,
    root: Option<PathBuf>,
    crls: Vec<PathBuf>,
    archive: bool,
    menu: Option<&'static str>,
    error: Option<String>,
    // The document can't be signed: the dialog says why and offers only Cancel.
    refused: bool,
    missing_pin: bool,
    bad_password: bool,
    invalid_url: bool,
    job: Option<Receiver<Result<Outcome, String>>>,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Provider {
    #[default]
    File,
    Card,
    Local,
    #[cfg(any(windows, target_os = "macos"))]
    System,
}

#[derive(Default, PartialEq)]
enum Store {
    #[default]
    Unchecked,
    #[cfg(any(windows, target_os = "macos"))]
    Empty,
    Opening,
}

struct Choice {
    name: String,
    needs_pin: bool,
    details: String,
    fingerprint: String,
    key: Arc<Mutex<Identity>>,
}

enum Outcome {
    Tokens(Vec<certificate::Token>),
    Loaded {
        choices: Vec<Choice>,
        fields: Vec<String>,
        can_certify: bool,
    },
    NoIdentities,
    #[cfg(any(windows, target_os = "macos"))]
    StoreOpened(bool),
    Signed(PathBuf),
}

impl State {
    pub(super) fn active(&self) -> bool {
        self.tab.is_some()
    }

    pub(super) fn is_for(&self, tab: u64) -> bool {
        self.tab == Some(tab)
    }

    pub(super) fn visible(&self, s: &App) -> bool {
        !self.placing && s.tab().is_some_and(|t| self.tab == Some(t.id))
    }

    fn clear_secret(&mut self) {
        self.secret.text.zeroize();
        self.secret = TextEdit::default();
    }

    fn set_key_file(&mut self, path: Option<PathBuf>) {
        self.key_file = path;
        self.error = None;
        self.bad_password = false;
        self.clear_secret();
    }

    fn needs_position(&self) -> bool {
        self.field == 0 && (self.show_details || self.artwork > 0) && self.placed.is_none()
    }

    pub(super) fn saving(&self) -> bool {
        self.job.is_some() && !self.choices.is_empty()
    }

    fn work(&mut self, job: impl FnOnce() -> Result<Outcome, String> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.menu = None;
        self.error = None;
        self.bad_password = false;
        if let Err(e) = crate::background::spawn("sign", move || {
            let _ = tx.send(job());
            crate::boot::wake();
        }) {
            self.job = None;
            self.error = Some(t::cert_failure(e));
        }
    }
}

pub(crate) fn open(s: &mut App) {
    begin(s, None);
}

pub(crate) fn open_field(s: &mut App, name: String) {
    begin(s, Some(name));
}

fn begin(s: &mut App, target: Option<String>) {
    if s.edit.sg.cert.active() || !super::super::commit_typing(s) {
        return;
    }
    super::super::markup::set_tool(s, super::Tool::Select);
    let Some(editor) = super::super::editor(s) else { return };
    // Signing appends to the file, and an appended update can't keep its encryption.
    // Refuse before a PIN, a token or a timestamp server is asked for anything.
    let refused = editor.doc.source(0).trailer.encrypted;
    if !refused {
        library(s);
    }
    if let Some(tab) = s.tab() {
        s.edit.sg.cert = State {
            tab: Some(tab.id),
            revision: tab.edit.rev(),
            show_details: target.is_some(),
            target,
            refused,
            error: refused.then(|| t::cert_encrypted().into()),
            ..Default::default()
        };
    }
}

pub(super) fn close(s: &mut App) {
    let st = &mut s.edit.sg.cert;
    if st.saving() {
        return;
    }
    st.clear_secret();
    *st = State::default();
    super::close_create(s);
}

pub(super) fn placed(s: &mut App, page: usize, rect: [f64; 4]) {
    let st = &mut s.edit.sg.cert;
    st.placing = false;
    st.placed = Some((page, rect));
}

// Keep the retry with the document it belongs to, including when the user switches
// tabs just after a failure arrives. A PIN must be entered again.
fn keep_retry(s: &mut App) {
    let mut retry = std::mem::take(&mut s.edit.sg.cert);
    retry.clear_secret();
    if let Some(origin) = s.tabs.iter_mut().find(|t| Some(t.id) == retry.tab) {
        origin.edit.signing_retry = Some(Box::new(retry));
    }
}

pub(super) fn poll(s: &mut App) -> super::Poll {
    if !s.edit.sg.cert.active()
        && let Some(retry) = s.tab_mut().and_then(|t| t.edit.signing_retry.take())
    {
        s.edit.sg.cert = *retry;
        return super::Poll::Changed;
    }
    let tab = s.tab().map(|t| t.id);
    let st = &mut s.edit.sg.cert;
    if st.active() && st.tab != tab && !st.saving() {
        // Leaving ends a placement, including one re-placing a failed save: that
        // retry, error and choices included, still goes with its document.
        if st.placing {
            st.placing = false;
            s.edit.sg.placing = None;
        }
        if !st.choices.is_empty() && st.error.is_some() {
            keep_retry(s);
        } else {
            close(s);
        }
        return super::Poll::Changed;
    }
    let Some(job) = &st.job else { return super::Poll::Idle };
    let result = match job.try_recv() {
        Ok(result) => result,
        Err(mpsc::TryRecvError::Empty) => return super::Poll::Idle,
        Err(e) => Err(e.to_string()),
    };
    st.job = None;
    st.store = Store::Unchecked;
    match result {
        Ok(Outcome::Tokens(tokens)) => {
            st.tokens = tokens;
            st.token = 0;
        }
        Ok(Outcome::Loaded { choices, fields, can_certify }) => {
            if let Some(name) = &st.target {
                let Some(i) = fields.iter().position(|f| f == name) else {
                    st.error = Some(t::cert_changed().to_string());
                    return super::Poll::Changed;
                };
                st.field = i + 1;
            }
            st.choices = choices;
            st.fields = fields;
            st.can_certify = can_certify;
            st.clear_secret();
        }
        #[cfg(any(windows, target_os = "macos"))]
        Ok(Outcome::NoIdentities) if st.source == Provider::System => st.store = Store::Empty,
        Ok(Outcome::NoIdentities) => st.error = Some(t::cert_no_eligible().to_string()),
        #[cfg(any(windows, target_os = "macos"))]
        Ok(Outcome::StoreOpened(opened)) => {
            st.store = Store::Empty;
            if !opened {
                st.error = Some(t::cert_store_failed().to_owned());
            }
        }
        Ok(Outcome::Signed(path)) => {
            let foreground = st.tab == tab;
            close(s);
            if foreground {
                s.open_path(path);
            } else {
                s.open_in_background(path);
            }
        }
        Err(e) if !st.choices.is_empty() => {
            st.error = Some(t::cert_failure(e));
            if st.tab != tab {
                keep_retry(s);
            }
            return super::Poll::SaveFailed;
        }
        Err(e) => {
            st.bad_password = st.source == Provider::File && st.choices.is_empty();
            st.error = Some(if st.bad_password { t::cert_open_failed().to_owned() } else { t::cert_failure(e) });
        }
    }
    super::Poll::Changed
}

pub(crate) fn error_pill(s: &App, k: &Kit) -> Option<El> {
    let tab = s.tabs.iter().find(|t| t.edit.signing_retry.is_some())?;
    let id = tab.id;
    let title = tab.edit.signing_retry.as_ref()?.error.clone()?;
    let fix = Button::new(t::img_export_try_again())
        .variant(ButtonVariant::Ghost)
        .control_size(ControlSize::Small)
        .on_press(move |s: &mut App| {
            if let Some(i) = s.tabs.iter().position(|t| t.id == id) {
                s.activate(i);
            }
        })
        .build(k)
        .key("cert-retry");
    Some(crate::chrome::error_pill(
        crate::chrome::Failed {
            key: "cert-error-pill",
            title,
            about: Some(tab.title.clone()),
            fix: Some(fix),
            details: None,
            close: |s| {
                if let Some(t) = s.tabs.iter_mut().find(|t| t.edit.signing_retry.is_some()) {
                    t.edit.signing_retry = None;
                }
            },
        },
        k,
    ))
}

fn selected_file(k: &Kit, path: &Path, pick: fn(&mut App, &mut Tx)) -> El {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let choose = t::stamps_choose_file();
    let font = k.ty.ui;
    Button::new(format!("{choose} {name}"))
        .variant(ButtonVariant::Outline)
        .control_size(ControlSize::Large)
        .icon(&ic::FILE_DOCUMENT)
        .label_with(move |_, ink| {
            text(name).font(font).color(ink).dir(rune::Direction::Ltr).truncate_middle().grow(1.0).shrink().min_w(0.0)
        })
        .trailing(text(choose).font(k.ty.small_medium).color(k.c.text_muted))
        .help(path.display().to_string())
        .on_press(pick)
        .build(k)
}

fn optional_file(
    k: &Kit,
    key: &'static str,
    label: &'static str,
    path: Option<&Path>,
    pick: fn(&mut App, &mut Tx),
    clear: fn(&mut App),
) -> El {
    let controls = row().w_full().gap(8.0).center_y();
    match path {
        Some(path) => controls
            .child(selected_file(k, path, pick).grow(1.0).shrink().min_w(0.0).key(key))
            .child(Button::new(t::clear()).variant(ButtonVariant::Ghost).on_press(clear).build(k).key(format!("{key}-clear"))),
        None => controls.child(Button::new(label).variant(ButtonVariant::Outline).icon(&ic::FOLDER).on_press(pick).build(k).key(key)),
    }
}

fn pick_root(_: &mut App, tx: &mut Tx) {
    let options = FileDialogOptions { title: t::cert_root().into(), ..Default::default() }.filter("PEM", &["pem", "crt"]);
    crate::files::ask_open(tx, options, |s, paths, _| {
        if let Some(path) = paths.into_iter().next() {
            s.edit.sg.cert.root = Some(path);
            s.edit.sg.cert.error = None;
        }
    });
}

fn pick_crls(_: &mut App, tx: &mut Tx) {
    let options = FileDialogOptions { title: t::cert_sign_new_crls().into(), ..Default::default() }.filter("CRL", &["crl", "der"]);
    crate::files::ask_open(tx, options, |s, paths, _| {
        let st = &mut s.edit.sg.cert;
        if st.timestamp && st.job.is_none() {
            for path in paths {
                if !st.crls.contains(&path) {
                    st.crls.push(path);
                }
            }
        }
    });
}

fn read_crls(paths: &[PathBuf]) -> Result<Vec<Vec<u8>>, String> {
    // Match the signing provider's limits before retaining the files in memory.
    if paths.len() > 64 {
        return Err(t::cert_sign_new_crl_limit().to_owned());
    }
    let mut remaining = 32 << 20;
    let mut lists = Vec::with_capacity(paths.len());
    for path in paths {
        let mut bytes = Vec::new();
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        file.take(remaining + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        remaining = remaining.checked_sub(bytes.len() as u64).ok_or_else(|| t::cert_sign_new_crl_limit().to_owned())?;
        lists.push(bytes);
    }
    Ok(lists)
}

fn pkcs12(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("p12") || ext.eq_ignore_ascii_case("pfx"))
}

fn pick_key(_: &mut App, tx: &mut Tx) {
    let options = FileDialogOptions { title: t::cert_sign_new_key().into(), add_to_recent: false, ..Default::default() }
        .filter("PEM / DER", &["pem", "key", "der", "pk8"]);
    crate::files::ask_open(tx, options, |s, paths, tx| {
        let st = &mut s.edit.sg.cert;
        if st.source == Provider::File
            && st.file.is_some()
            && let Some(path) = paths.into_iter().next()
        {
            st.set_key_file(Some(path));
            tx.focus_when_shown("cert-secret", false);
        }
    });
}

fn pick_file(s: &mut App, tx: &mut Tx) {
    let kind = s.edit.sg.cert.source;
    let options = FileDialogOptions { title: t::cert_title().into(), add_to_recent: false, ..Default::default() };
    let options = if kind == Provider::File {
        options.filter("PKCS#12 / PEM / DER", &["p12", "pfx", "pem", "crt", "cer", "der"])
    } else {
        options.filter("PKCS#11", &["dll", "so", "dylib"])
    };
    crate::files::ask_open(tx, options, move |s, paths, tx| {
        let st = &mut s.edit.sg.cert;
        if st.active()
            && st.source == kind
            && let Some(path) = paths.into_iter().next()
        {
            st.file = Some(path);
            st.set_key_file(None);
            if kind == Provider::File {
                tx.focus_when_shown("cert-secret", false);
            }
        }
    });
}

fn find_tokens(s: &mut App) {
    let st = &mut s.edit.sg.cert;
    let Some(module) = st.file.clone() else { return };
    if st.source == Provider::Card && st.job.is_none() {
        st.work(move || match certificate::tokens(&module) {
            Ok(tokens) if tokens.is_empty() => Ok(Outcome::NoIdentities),
            Ok(tokens) => Ok(Outcome::Tokens(tokens)),
            Err(e) => Err(e.to_string()),
        });
    }
}

fn signing_document(s: &mut App) -> Option<reader_ops::edit::EditDoc> {
    let tab = s.tab()?;
    match tab.edit.editor.as_ref()?.signature_edit(&tab.path) {
        Ok((doc, _)) => Some(doc),
        Err(e) => {
            s.edit.sg.cert.error = Some(t::cert_failure(e));
            None
        }
    }
}

fn load(s: &mut App, tx: &mut Tx) {
    let Some(doc) = signing_document(s) else { return };
    let st = &mut s.edit.sg.cert;
    if st.job.is_some() {
        return;
    }
    let source = match (st.source, st.file.clone()) {
        (Provider::File, Some(path)) if pkcs12(&path) => Some(Source::Pkcs12(path)),
        (Provider::File, Some(certificates)) => Some(Source::Pem { certificates, key: st.key_file.clone() }),
        (Provider::Local, _) => {
            let name = st.local_name.text.trim();
            if name.is_empty() || name.chars().count() > 45 {
                st.error = Some(if name.is_empty() { t::sign_need_name() } else { t::cert_sign_new_name_limit() }.to_owned());
                tx.focus_when_shown("cert-local-name", false);
                return;
            }
            None
        }
        (Provider::Card, Some(module)) if !st.tokens.is_empty() => {
            let token = &st.tokens[st.token];
            if token.needs_pin && st.secret.text.is_empty() {
                st.missing_pin = true;
                tx.focus_when_shown("cert-secret", false);
                return;
            }
            Some(Source::Pkcs11Login { module, token: token.name.clone() })
        }
        (Provider::Card, Some(path)) => Some(Source::Pkcs11(path)),
        #[cfg(any(windows, target_os = "macos"))]
        (Provider::System, _) => Some(Source::System),
        _ => return pick_file(s, tx),
    };
    let local_name = st.local_name.text.trim().to_owned();
    let pw = Zeroizing::new(st.secret.text.clone());
    st.clear_secret();
    st.work(move || {
        let loaded = match source {
            Some(source) => source.identities(&pw),
            None => certificate::create_local(&local_name).and_then(|pem| Identity::from_pem(&pem, None, "")),
        };
        let ids = match loaded {
            Ok(ids) if ids.is_empty() => return Ok(Outcome::NoIdentities),
            Ok(ids) => ids,
            Err(e) if e.is::<certificate::NoIdentities>() => return Ok(Outcome::NoIdentities),
            Err(e) => return Err(e.to_string()),
        };
        let choices = ids
            .into_iter()
            .map(|id| {
                let name = match &id.token {
                    Some(token) => format!("{} · {token}", id.display_name()),
                    None => id.display_name(),
                };
                Choice {
                    name: format!("{name} · {}", &id.fingerprint[..12]),
                    needs_pin: id.needs_pin,
                    details: t::cert_issuer(id.issuer_name(), &id.expires[..10]),
                    fingerprint: id.fingerprint.clone(),
                    key: Arc::new(Mutex::new(id)),
                }
            })
            .collect();
        Ok(Outcome::Loaded { choices, fields: certificate::unsigned_fields(&doc), can_certify: !doc.is_signed() })
    });
}

fn back(s: &mut App) {
    let st = &mut s.edit.sg.cert;
    st.clear_secret();
    st.tokens.clear();
    st.choices.clear();
    st.missing_pin = false;
    st.invalid_url = false;
    st.identity = 0;
    st.crls.clear();
    st.archive = false;
    st.field = 0;
    st.menu = None;
    st.error = None;
}

fn save(s: &mut App, tx: &mut Tx) {
    let Some(tab) = s.tab() else { return };
    let id = tab.id;
    let revision = tab.edit.rev();
    let st = &s.edit.sg.cert;
    if st.tab != Some(id) || st.job.is_some() {
        return;
    }
    if st.revision != revision {
        s.edit.sg.cert.error = Some(t::cert_changed().to_string());
        return;
    }
    if st.needs_position() {
        crate::reading::leave(s);
        crate::arrange::leave_grid(s);
        super::super::crop::close(s);
        crate::snapshot::close(s);
        s.edit.sg.placing = s.edit.sg.cert.artwork.checked_sub(1);
        s.edit.sg.cert.placing = true;
        return;
    }
    if st.timestamp && st.custom && !TimestampServer::valid_url(st.url.text.trim()) {
        s.edit.sg.cert.invalid_url = true;
        tx.focus_when_shown("cert-url", false);
        return;
    }
    if st.choices.get(st.identity).is_some_and(|choice| choice.needs_pin) && st.secret.text.is_empty() {
        s.edit.sg.cert.missing_pin = true;
        tx.focus_when_shown("cert-secret", false);
        return;
    }
    let stem = tab.path.file_stem().unwrap_or_default().to_string_lossy();
    let options = FileDialogOptions { title: t::cert_title().into(), file_name: Some(t::cert_filename(stem)), ..Default::default() }
        .filter("PDF", &["pdf"]);
    crate::files::ask_save(tx, options, move |s, path, _| {
        let Some(tab) = s.tab().filter(|t| t.id == id) else { return };
        if tab.edit.rev() != revision {
            s.edit.sg.cert.error = Some(t::cert_changed().to_string());
            return;
        }
        let Some(doc) = signing_document(s) else { return };
        let sg = &mut s.edit.sg;
        let st = &mut sg.cert;
        if st.tab != Some(id) || st.job.is_some() {
            return;
        }
        let Some(choice) = st.choices.get(st.identity) else { return };
        let key = choice.key.clone();
        let sig = st.artwork.checked_sub(1).and_then(|i| sg.library.as_ref()?.get(i)).map(|a| a.sig.clone());
        let placement = if st.field > 0 {
            Placement::Field(st.fields[st.field - 1].clone())
        } else if let Some((page, rect)) = st.placed {
            Placement::New { page, rect }
        } else {
            Placement::Invisible
        };
        let pin = Zeroizing::new(st.secret.text.clone());
        st.clear_secret();
        let url = st.timestamp.then(|| if st.custom { st.url.text.trim() } else { TimestampServer::DIGICERT_URL }.to_owned());
        let root = if st.custom { st.root.clone() } else { None };
        let certify = st.certify;
        let crls = st.crls.clone();
        let archive = st.archive;
        let (reason, location, show_details) = (st.reason.text.clone(), st.location.text.clone(), st.show_details);
        st.work(move || {
            let timestamp = url.map(|url| TimestampServer::new(&url, root.as_deref())).transpose().map_err(|e| e.to_string())?;
            let long_term =
                if timestamp.is_some() && !crls.is_empty() { Some(LongTerm { crls: read_crls(&crls)?, ocsps: vec![], archive }) } else { None };
            let identity = key.lock().map_err(|e| e.to_string())?;
            let pin = (!pin.is_empty()).then_some(pin.as_str());
            let options = Options {
                certify,
                pkcs7: false,
                long_term: long_term.as_ref(),
                identity: &identity,
                pin,
                timestamp: timestamp.as_ref(),
                placement,
                appearance: sig.as_ref(),
                reason: &reason,
                location: &location,
                contact: "",
                show_details,
            };
            certificate::sign_copy(doc, &path, options).map_err(|e| e.to_string())?;
            Ok(Outcome::Signed(path))
        });
    });
}

fn secret(st: &State, k: &Kit, label: &'static str, submit: fn(&mut App, &mut Tx)) -> El {
    let input = TextInput::new(&st.secret)
        .secure()
        .invalid(st.missing_pin || st.bad_password)
        .label(label)
        .width(None)
        .on_edit(|s: &mut App| &mut s.edit.sg.cert.secret)
        .on_change(|s: &mut App, _: &mut Tx| {
            s.edit.sg.cert.error = None;
            s.edit.sg.cert.missing_pin = false;
            s.edit.sg.cert.bad_password = false;
        })
        .on_submit(submit);
    Field::new().label(label).control(input.build(k).key("cert-secret")).build(k).key("cert-credentials")
}

fn hint(words: impl Into<String>, k: &Kit) -> El {
    text(words.into()).font(k.ty.small).color(k.c.text_muted).wrap().w_full()
}

fn unlock(st: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let picker =
        Picker { key: "cert-token", label: t::cert_card(), values: st.tokens.iter().map(|t| t.name.clone()).collect(), index: st.token };
    let mut body = col()
        .key("cert-token-body")
        .w_full()
        .gap(12.0)
        .child(picker.build(st, k, layer, |s, i| {
            let st = &mut s.edit.sg.cert;
            st.token = i;
            st.missing_pin = false;
            st.clear_secret();
        }))
        .child(hint(t::cert_token_hint(), k));
    if st.tokens[st.token].needs_pin {
        body = body.child(secret(st, k, t::cert_pin(), load));
        if st.missing_pin {
            body = body.child(crate::chrome::inline_error("cert-pin-error", t::cert_pin_needed().to_owned(), k).w_full());
        }
    }
    body
}

#[cfg(target_os = "macos")]
fn open_store() -> bool {
    std::process::Command::new("/usr/bin/open").args(["-b", "com.apple.keychainaccess"]).status().is_ok_and(|s| s.success())
}

#[cfg(windows)]
fn open_store() -> bool {
    // certmgr opens the current user's store, the same scope as the signing provider.
    let system = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("System32");
    let console = system.join("certmgr.msc");
    system.is_absolute() && console.is_file() && std::process::Command::new(system.join("mmc.exe")).arg(console).spawn().is_ok()
}

#[cfg(any(windows, target_os = "macos"))]
fn empty_store(st: &State, k: &Kit) -> El {
    #[cfg(target_os = "macos")]
    let (about, open) = (t::cert_keychain_hint(), t::cert_open_keychain());
    #[cfg(windows)]
    let (about, open) = (t::cert_windows_hint(), t::cert_open_windows());
    let icon = if st.store == Store::Opening {
        rune_kit::Spinner::new().size(12.0).color(crate::chrome::progress(k, k.c.text_muted)).build(k)
    } else {
        rune::icon(&ic::ARROW_UP_RIGHT, 12.0).color(k.c.icon_faint)
    };
    let action = Button::new(open)
        .variant(ButtonVariant::Outline)
        .trailing(icon)
        .on_press(|s: &mut App| {
            let st = &mut s.edit.sg.cert;
            st.work(|| Ok(Outcome::StoreOpened(open_store())));
            if st.job.is_some() {
                st.store = Store::Opening;
            }
        })
        .build(k)
        .key("cert-open-store");
    col()
        .key("cert-empty-store")
        .w_full()
        .gap(4.0)
        .child(text(t::cert_store_empty()).font(k.ty.ui_medium).color(k.c.text_strong).wrap().w_full())
        .child(hint(about, k))
        .child(row().mt(4.0).child(action))
}

fn source(st: &State, k: &Kit) -> El {
    let providers = [
        (Provider::File, t::menu_file()),
        (Provider::Card, t::cert_card()),
        (Provider::Local, t::cert_sign_new_local()),
        #[cfg(windows)]
        (Provider::System, "Windows"),
        #[cfg(target_os = "macos")]
        (Provider::System, "Keychain"),
    ];
    let selected = providers.iter().position(|(p, _)| *p == st.source);
    let pick = SegmentedControl::new(&providers.map(|(_, label)| label), selected)
        .width(Some(448.0))
        .label(t::cert_source())
        .segment_key(2, "cert-local")
        .on_pick(move |s: &mut App, i, tx: &mut Tx| {
            let st = &mut s.edit.sg.cert;
            if st.source != providers[i].0 {
                st.source = providers[i].0;
                st.store = Store::Unchecked;
                st.file = None;
                st.set_key_file(None);
                if st.source == Provider::Local {
                    if st.local_name.text.is_empty() {
                        st.local_name = TextEdit::new(t::cert_sign_new_signer());
                        st.local_name.anchor = 0;
                    }
                    tx.focus_when_shown("cert-local-name", false);
                }
            }
        });
    let mut body = col().key("cert-source-body").w_full().gap(12.0).child(pick.build(k).key("cert-source"));
    #[cfg(any(windows, target_os = "macos"))]
    if st.store != Store::Unchecked {
        body = body.child(empty_store(st, k));
    }
    if st.source == Provider::Local {
        let input = TextInput::new(&st.local_name)
            .label(t::sign_name())
            .placeholder(t::sign_your_name())
            .invalid(st.error.is_some())
            .width(None)
            .on_edit(|s: &mut App| &mut s.edit.sg.cert.local_name)
            .on_change(|s: &mut App, _: &mut Tx| {
                let st = &mut s.edit.sg.cert;
                st.error = (st.local_name.text.trim().chars().count() > 45).then(|| t::cert_sign_new_name_limit().to_owned());
            })
            .on_submit(load);
        return body
            .child(hint(t::cert_sign_new_local_hint(), k))
            .child(Field::new().label(t::sign_name()).control(input.build(k).key("cert-local-name")).build(k).key("cert-name-row"));
    }
    if st.source == Provider::Card {
        body = body.child(hint(t::cert_module(), k).key("cert-module"));
    } else if st.source == Provider::File && st.file.is_none() {
        body = body.child(hint(t::cert_sign_new_formats(), k));
    }
    if let Some(path) = &st.file {
        body = body.child(selected_file(k, path, pick_file).w_full().key("cert-file"));
        if st.source == Provider::File {
            if !pkcs12(path) {
                let key = optional_file(k, "cert-key", t::cert_sign_new_key(), st.key_file.as_deref(), pick_key, |s| {
                    s.edit.sg.cert.set_key_file(None);
                });
                body = body.child(key.key("cert-key-row"));
            }
            body = body.child(secret(st, k, t::password(), load));
        } else if st.source == Provider::Card {
            body = body
                .child(Button::new(t::cert_private()).variant(ButtonVariant::Outline).on_press(find_tokens).build(k).key("cert-private"));
        }
    }
    body
}

struct Picker {
    key: &'static str,
    label: &'static str,
    values: Vec<String>,
    index: usize,
}

impl Picker {
    fn build(self, st: &State, k: &Kit, layer: &mut Vec<El>, choose: fn(&mut App, usize)) -> El {
        let Self { key, label, values, index } = self;
        // A PDF can name a field exactly like one of our menu actions.
        let count = values.len();
        let options = values.into_iter().enumerate().map(|(i, label)| SelectOption::new(i.to_string(), label));
        let select = Select::options(key, options)
            .appearance(SelectAppearance::Field)
            .width(448.0)
            .match_trigger_width()
            .label(label)
            .current(Some(&index.to_string()))
            .open(st.menu == Some(key))
            .on_toggle(move |s: &mut App| {
                let st = &mut s.edit.sg.cert;
                st.menu = (st.menu != Some(key)).then_some(key);
            })
            .on_close(move |s: &mut App| {
                if s.edit.sg.cert.menu == Some(key) {
                    s.edit.sg.cert.menu = None;
                }
            })
            .on_choose(move |s: &mut App, v: &str, _: &mut Tx| {
                s.edit.sg.cert.menu = None;
                s.edit.sg.cert.error = None;
                if let Ok(i) = v.parse::<usize>()
                    && i < count
                {
                    choose(s, i);
                }
            });
        Field::new().label(label).control(select.build(k, layer)).build(k).key(format!("{key}-row"))
    }
}

fn details(s: &App, k: &Kit, layer: &mut Vec<El>) -> El {
    let st = &s.edit.sg.cert;
    let label = if st.source == Provider::Local { t::cert_sign_new_local_cert() } else { t::cert_pick() };
    let picker = Picker { key: "cert-id", label, values: st.choices.iter().map(|c| c.name.clone()).collect(), index: st.identity };
    let id = &st.choices[st.identity];
    let identity = picker.build(st, k, layer, |s, i| {
        s.edit.sg.cert.identity = i;
        s.edit.sg.cert.missing_pin = false;
        s.edit.sg.cert.clear_secret();
    });
    let mut body =
        col().key("cert-details-body").w_full().gap(12.0).child(
            col().key("cert-holder").w_full().gap(4.0).child(identity).child(hint(id.details.clone(), k).help(id.fingerprint.clone())),
        );
    if id.needs_pin {
        body = body.child(secret(st, k, t::cert_pin(), save));
        if st.missing_pin {
            body = body.child(crate::chrome::inline_error("cert-pin-error", t::cert_pin_needed().to_owned(), k).w_full());
        }
    }
    if st.can_certify {
        let picker = Picker {
            key: "cert-purpose",
            label: t::cert_sign_new_kind(),
            values: [t::cert_sign_new_approve(), t::cert_sign_new_lock(), t::cert_sign_new_forms(), t::cert_sign_new_notes()]
                .map(str::to_owned)
                .into(),
            index: usize::from(st.certify.unwrap_or_default()),
        };
        body = body.child(picker.build(st, k, layer, |s, i| s.edit.sg.cert.certify = (i != 0).then_some(i as u8)));
    }
    if st.target.is_none() && !st.fields.is_empty() {
        let values = std::iter::once(t::cert_new().to_owned()).chain(st.fields.iter().cloned()).collect();
        let picker = Picker { key: "cert-field", label: t::cert_field(), values, index: st.field };
        body = body.child(picker.build(st, k, layer, |s, i| {
            s.edit.sg.cert.field = i;
            s.edit.sg.cert.placed = None;
        }));
    }
    let saved = s.edit.sg.library.as_deref().unwrap_or_default();
    let mut values = vec![t::cert_no_art().to_owned()];
    values.extend((1..=saved.len()).map(t::sign_signature_n));
    values.push(t::sign_create().to_owned());
    let picker = Picker { key: "cert-art", label: t::cert_artwork(), values, index: st.artwork };
    body = body.child(picker.build(st, k, layer, |s, i| {
        if i > library(s).len() {
            open_create(s);
        } else {
            s.edit.sg.cert.artwork = i;
            s.edit.sg.cert.placed = None;
        }
    }));
    let mut preview = row().key("cert-appearance-preview").w_full().center_y().gap(8.0);
    let thumbnail = st.artwork.checked_sub(1).and_then(|i| saved.get(i)).and_then(|s| s.thumb.as_ref());
    if let Some(thumb) = thumbnail {
        let [w, h] = fit(thumb, [200.0, 36.0]);
        preview = preview.child(
            paper_box("cert-preview", k).size(216.0, 48.0).center().child(el().size(w, h).pixels(&thumb.0).label(t::stamp_preview())),
        );
    }
    if let Some((page, _)) = st.placed {
        preview = preview.child(text(t::page_n(page + 1)).font(k.ty.small).color(k.c.text_muted)).child(
            Button::new(t::sign_place())
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| s.edit.sg.cert.placed = None)
                .build(k)
                .key("cert-move"),
        );
    }
    if thumbnail.is_some() || st.placed.is_some() {
        body = body.child(preview);
    }
    body = body.child(
        Checkbox::new(st.show_details)
            .label(t::cert_details())
            .on_toggle(|s: &mut App| {
                let st = &mut s.edit.sg.cert;
                st.show_details = !st.show_details;
                st.placed = None;
            })
            .build(k)
            .key("cert-details"),
    );
    let mut metadata = row().key("cert-metadata").w_full().gap(12.0);
    for (tag, label, value) in [("cert-reason", t::cert_reason(), &st.reason), ("cert-location", t::cert_location(), &st.location)] {
        let input = TextInput::new(value).label(label).width(None).on_edit(move |s: &mut App| {
            let st = &mut s.edit.sg.cert;
            if tag == "cert-reason" { &mut st.reason } else { &mut st.location }
        });
        metadata = metadata.child(Field::new().label(label).control(input.build(k).key(tag)).build(k).key(format!("{tag}-row")).w(218.0));
    }
    body = body.child(metadata);
    body = body.child(
        Checkbox::new(st.timestamp)
            .label(t::cert_add_time())
            .on_toggle(|s: &mut App| {
                let st = &mut s.edit.sg.cert;
                st.timestamp = !st.timestamp;
                st.invalid_url = false;
                st.error = None;
            })
            .build(k)
            .key("cert-add-time"),
    );
    if !st.timestamp {
        return body;
    }
    let picker = Picker {
        key: "cert-server",
        label: t::cert_server(),
        values: vec!["DigiCert".into(), t::cert_custom().into()],
        index: usize::from(st.custom),
    };
    body = body.child(
        col()
            .w_full()
            .gap(4.0)
            .key("cert-service")
            .child(picker.build(st, k, layer, |s, i| {
                let st = &mut s.edit.sg.cert;
                st.custom = i == 1;
                st.invalid_url = false;
            }))
            .child(hint(t::cert_time_privacy(), k)),
    );
    if st.custom {
        body = body.child(custom_server(st, k));
    }
    if st.source != Provider::Local {
        body = body.child(validation(st, k));
    }
    body
}

fn custom_server(st: &State, k: &Kit) -> El {
    let mut body = col().key("cert-custom-server").w_full().gap(12.0);
    let input = TextInput::new(&st.url)
        .invalid(st.invalid_url)
        .label(t::cert_url())
        .width(None)
        .on_edit(|s: &mut App| &mut s.edit.sg.cert.url)
        .on_change(|s: &mut App, _: &mut Tx| {
            s.edit.sg.cert.error = None;
            s.edit.sg.cert.invalid_url = false;
            s.edit.sg.cert.root = None;
        });
    body = body.child(Field::new().label(t::cert_url()).control(input.build(k).key("cert-url")).build(k).key("cert-timestamp"));
    if st.invalid_url {
        body = body.child(crate::chrome::inline_error("cert-url-error", t::cert_bad_url().to_owned(), k).w_full());
    } else if !st.url.text.trim().is_empty() {
        let root = optional_file(k, "cert-root", t::cert_root(), st.root.as_deref(), pick_root, |s| s.edit.sg.cert.root = None);
        body = body.child(root.key("cert-authority"));
    }
    body
}

fn validation(st: &State, k: &Kit) -> El {
    let mut controls = row().key("cert-crl-files").w_full().gap(8.0).center_y().child(
        Button::new(t::cert_sign_new_crls())
            .variant(ButtonVariant::Outline)
            .icon(&ic::FOLDER)
            .on_press(pick_crls)
            .build(k)
            .key("cert-crls"),
    );
    if !st.crls.is_empty() {
        let names = st.crls.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy()).collect::<Vec<_>>().join(" · ");
        controls = controls
            .child(text(names.clone()).help(names).font(k.ty.small).color(k.c.text_muted).truncate_middle().grow(1.0).shrink().min_w(0.0))
            .child(
                Button::new(t::clear())
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut App| {
                        s.edit.sg.cert.crls.clear();
                        s.edit.sg.cert.archive = false;
                    })
                    .build(k)
                    .key("cert-crls-clear"),
            );
    }
    let mut body = col().key("cert-validation").w_full().gap(4.0).child(controls).child(hint(t::cert_sign_new_lt(), k));
    if !st.crls.is_empty() {
        body = body.child(
            Checkbox::new(st.archive)
                .label(t::cert_sign_new_archive())
                .on_toggle(|s: &mut App| s.edit.sg.cert.archive = !s.edit.sg.cert.archive)
                .build(k)
                .mt(8.0)
                .key("cert-archive"),
        );
    }
    body
}

pub(super) fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let st = &s.edit.sg.cert;
    let Some(tab) = s.tab().filter(|t| st.tab == Some(t.id)) else {
        return;
    };
    if st.placing || s.edit.sg.create.is_some() {
        return;
    }
    let ready = !st.choices.is_empty();
    let busy = st.job.is_some();
    let unlocking = !st.tokens.is_empty();
    let mut body = if st.refused {
        col().w_full()
    } else if ready {
        details(s, k, layer)
    } else if unlocking {
        unlock(st, k, layer)
    } else {
        source(st, k)
    };
    if !ready && let Some(e) = &st.error {
        body = body.child(crate::chrome::inline_error("cert-error", e.clone(), k).w_full());
    }
    let mut actions = row().w_full().gap(8.0).center_y();
    if (ready || unlocking) && !busy {
        actions = actions.child(Button::new(t::back()).variant(ButtonVariant::Ghost).on_press(back).build(k).key("cert-back"));
    }
    actions = actions.child(el().grow(1.0));
    if !busy || !ready {
        actions = actions.child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(close).build(k).key("cert-cancel"));
    }
    let (label, act): (_, fn(&mut App, &mut Tx)) = if ready {
        (if st.needs_position() { t::sign_place() } else { t::cert_save() }, save)
    } else if unlocking {
        (t::password_unlock(), load)
    } else if st.store != Store::Unchecked {
        (t::cert_check_again(), load)
    } else if st.source == Provider::Local {
        (t::cert_sign_new_generate(), load)
    } else {
        let pick = matches!(st.source, Provider::File | Provider::Card) && st.file.is_none();
        (if pick { t::stamps_choose_file() } else { t::scan_continue() }, load)
    };
    let working = busy && st.store != Store::Opening;
    if !st.refused {
        actions = actions.child(crate::chrome::busy_button(label, working, ButtonVariant::Submit, k).on_press(act).build(k).key("cert-ok"));
    }
    // Signing options can scroll. Keep a failed save in view beside the retry action.
    if ready && let Some(e) = &st.error {
        actions = col().w_full().gap(8.0).child(crate::chrome::inline_error("cert-error", e.clone(), k).w_full()).child(actions);
    }
    Dialog::new("certificate", t::cert_title())
        .description(match &st.target {
            Some(name) => t::cert_about_field(name, &tab.title),
            None => t::cert_about(&tab.title),
        })
        .width(480.0)
        .fit()
        .open(true)
        .close_button(false)
        .close_disabled(busy && ready)
        .on_close(close)
        .body_scrollable(true)
        .child(if busy { body.inert() } else { body }.px(16.0).pb(12.0))
        .footer(actions)
        .build(k, layer);
}
