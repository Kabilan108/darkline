//! Browser certificate dialogs. Picked keys live only in this dialog; the signed
//! bytes go straight to a new save handle, never through the document's provider.
use crate::{app::App, chrome, edit, files};
use reader_core::Document;
use reader_i18n::t;
use reader_ops::edit::certificate::{self, SignatureReport};
#[cfg(not(target_arch = "wasm32"))]
use reader_ops::edit::certificate::{Identity, Options, Placement, Trust};
use rune::{El, FileDialogOptions, FileHandle, TextEdit, Tx, col, el, row, text};
use rune_kit::{Button, ButtonVariant, Checkbox, Dialog, Field, Kit, SegmentedControl, Select, SelectAppearance, SelectOption, TextInput};
#[cfg(target_arch = "wasm32")]
use serde_json::json;
#[cfg(not(target_arch = "wasm32"))]
use std::{path::Path, sync::Mutex};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
};
use zeroize::{Zeroize, Zeroizing};

#[cfg(target_arch = "wasm32")]
#[path = "sign_bridge.rs"]
mod bridge;

// Share the native inspection screens, including the read-only signed revision.
#[path = "signatures/preview.rs"]
mod preview;
#[path = "signatures/view.rs"]
mod view;

#[derive(Default)]
pub(crate) struct Viewer {
    state: Option<State>,
    zoom: rune_kit::ImageZoom,
    form: Form,
}

struct State {
    tab: u64,
    revision: u64,
    doc: Document,
    session: Arc<()>,
    #[cfg(target_arch = "wasm32")]
    worker: bridge::Session,
    signing: bool,
    reports: Vec<SignatureReport>,
    root: Option<PathBuf>,
    #[cfg(target_arch = "wasm32")]
    root_bytes: Option<Arc<Zeroizing<Vec<u8>>>>,
    selected: Option<usize>,
    certificate: bool,
    copied: Option<&'static str>,
    preview: Option<preview::Page>,
    problem: Option<Problem>,
    job: Option<Receiver<Result<Outcome, Problem>>>,
    // The document can't be signed: the dialog says why and offers only Cancel.
    refused: bool,
}

#[derive(Default)]
struct Form {
    pem: bool,
    file: Option<Picked>,
    key: Option<Picked>,
    secret: TextEdit,
    choices: Vec<Choice>,
    identity: usize,
    can_certify: bool,
    certify: Option<u8>,
    fields: Vec<String>,
    field: usize,
    details: bool,
    reason: TextEdit,
    location: TextEdit,
    menu: Option<Menu>,
    error: Option<String>,
}

impl Drop for Form {
    fn drop(&mut self) {
        self.secret.text.zeroize();
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Identity,
    Purpose,
    Field,
}

struct Choice {
    label: String,
    issuer: String,
    fingerprint: String,
    #[cfg(not(target_arch = "wasm32"))]
    key: Arc<Mutex<Identity>>,
}

struct Picked {
    name: String,
    bytes: Arc<Zeroizing<Vec<u8>>>,
}

#[derive(Clone, Copy)]
enum Input {
    Archive,
    Certificates,
    Key,
    Root,
}

enum Outcome {
    Reports(Vec<SignatureReport>, Option<Picked>),
    #[cfg(target_arch = "wasm32")]
    Revision {
        bytes: Vec<u8>,
        password: Option<Zeroizing<String>>,
        page: usize,
    },
    Page(preview::Page),
    Picked(Input, Picked),
    Loaded {
        choices: Vec<Choice>,
        fields: Vec<String>,
        can_certify: bool,
    },
    Signed(FileHandle, Vec<u8>),
    Failure(String),
}

#[cfg(target_arch = "wasm32")]
enum Inspection {
    Verify(Option<Picked>),
    Revision { index: usize, page: usize },
}

#[derive(Clone, Copy)]
enum Problem {
    Changed,
    Read,
    Root,
    Preview,
}

impl State {
    fn current(&self, s: &App) -> bool {
        s.tab()
            .is_some_and(|t| t.id == self.tab && t.edit.rev() == self.revision && t.doc.as_ref().is_some_and(|d| d.id() == self.doc.id()))
    }

    fn selected(&self) -> Option<&SignatureReport> {
        self.reports.get(self.selected?)
    }

    #[cfg(target_arch = "wasm32")]
    fn request(&mut self, job: impl AsyncFnOnce(u32) -> Result<Outcome, Problem> + 'static) {
        if self.job.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.problem = None;
        // Only the dialog owns the worker. Closing it cancels even an in-flight request.
        let id = self.worker.id();
        let session = Arc::downgrade(&self.session);
        wasm_bindgen_futures::spawn_local(async move {
            if session.upgrade().is_none() {
                return;
            }
            let result = job(id).await;
            if session.upgrade().is_some() && tx.send(result).is_ok() {
                crate::boot::wake();
            }
        });
    }

    #[cfg(target_arch = "wasm32")]
    fn inspect(&mut self, path: PathBuf, op: Inspection) {
        let doc = self.doc.clone();
        let (meta, root) = match &op {
            Inspection::Verify(file) => (json!({"op": "verify"}), file.as_ref().map(|f| f.bytes.clone())),
            Inspection::Revision { index, .. } => (json!({"op": "revision", "index": index}), self.root_bytes.clone()),
        };
        self.request(async move |id| {
            let source = doc.engine_file();
            let held;
            let pdf = match source.as_ref() {
                Some(pdf) => pdf.data().as_ref(),
                None => {
                    // After Save the viewer can still display an overlay for Undo.
                    // The browser file table owns the exact saved revision.
                    held = files::read(&path).map_err(|_| Problem::Read)?;
                    &held
                }
            };
            let password = edit::document::password(&path).map(Zeroizing::new);
            let secret = password.as_ref().map_or(&[][..], |p| p.as_bytes());
            let data = root.as_ref().map_or(&[][..], |b| b.as_slice());
            let bytes = bridge::request(id, meta, pdf, data, &[], secret).await.map_err(|e| match e.as_str() {
                "root" => Problem::Root,
                _ if matches!(op, Inspection::Revision { .. }) => Problem::Preview,
                _ => Problem::Read,
            })?;
            match op {
                Inspection::Verify(file) => Ok(Outcome::Reports(serde_json::from_slice(&bytes).map_err(|_| Problem::Read)?, file)),
                Inspection::Revision { page, .. } => Ok(Outcome::Revision { bytes, password, page }),
            }
        });
    }

    fn work(&mut self, job: impl FnOnce() -> Result<Outcome, Problem> + Send + 'static) {
        if self.job.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.problem = None;
        let session = Arc::downgrade(&self.session);
        if crate::background::spawn("web-signatures", move || {
            if session.upgrade().is_some() {
                let _ = tx.send(job());
                crate::boot::wake();
            }
        })
        .is_err()
        {
            self.job = None;
            self.problem = Some(Problem::Read);
        }
    }
}

pub(crate) fn active(s: &App) -> bool {
    s.signatures.state.as_ref().is_some_and(|st| st.current(s))
}

pub(crate) fn close(s: &mut App) {
    *s.signatures = Viewer::default();
}

pub(crate) fn sign(s: &mut App) {
    begin(s, true);
}

pub(crate) fn open(s: &mut App) {
    begin(s, false);
}

fn begin(s: &mut App, signing: bool) {
    edit::sign::reset(s);
    if active(s) || !edit::commit_typing(s) {
        return;
    }
    close(s);
    let mut refused = false;
    if signing {
        edit::markup::set_tool(s, edit::markup::Tool::Select);
        let Some(editor) = edit::editor(s) else { return };
        // As on the desktop: an appended update can't keep the file's encryption.
        refused = editor.doc.source(0).trailer.encrypted;
    }
    let Some(tab) = s.tab() else { return };
    let Some(doc) = tab.doc.clone() else { return };
    let changed = !signing && tab.edit.dirty();
    s.signatures.state = Some(State {
        tab: tab.id,
        revision: tab.edit.rev(),
        doc,
        session: Arc::new(()),
        #[cfg(target_arch = "wasm32")]
        worker: bridge::Session::new(),
        signing,
        reports: Vec::new(),
        root: None,
        #[cfg(target_arch = "wasm32")]
        root_bytes: None,
        selected: None,
        certificate: false,
        copied: None,
        preview: None,
        problem: changed.then_some(Problem::Changed),
        job: None,
        refused,
    });
    if !signing && !changed {
        check_with(s, None);
    }
}

pub(crate) fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let Some(st) = s.signatures.state.as_ref() else { return false };
    if !st.current(s) {
        close(s);
        return true;
    }
    let moving = st.preview.is_some() && s.signatures.zoom.poll(tx.clock(), tx);
    let Some(rx) = &st.job else { return moving };
    let result = match rx.try_recv() {
        Ok(result) => result,
        Err(mpsc::TryRecvError::Empty) => return moving,
        Err(mpsc::TryRecvError::Disconnected) => Err(Problem::Read),
    };
    let Some(st) = &mut s.signatures.state else { return false };
    st.job = None;
    let form = &mut s.signatures.form;
    match result {
        Ok(Outcome::Reports(reports, root)) => {
            st.reports = reports;
            #[cfg(target_arch = "wasm32")]
            {
                st.root_bytes = root.as_ref().map(|file| file.bytes.clone());
            }
            st.root = root.map(|file| PathBuf::from(file.name));
        }
        #[cfg(target_arch = "wasm32")]
        Ok(Outcome::Revision { bytes, password, page }) => preview::show(st, bytes, password, page),
        Ok(Outcome::Page(rendered)) => {
            st.preview = Some(rendered);
            s.signatures.zoom.reset();
            tx.focus_when_shown(rune_kit::image_zoom::KEY, false);
        }
        Ok(Outcome::Picked(Input::Root, root)) => check_with(s, Some(root)),
        Ok(Outcome::Picked(kind, file)) => {
            if matches!(kind, Input::Key) {
                form.key = Some(file);
            } else {
                form.file = Some(file);
                form.key = None;
                form.secret.text.zeroize();
                form.secret = TextEdit::default();
            }
            tx.focus_when_shown("web-sign-password", false);
        }
        Ok(Outcome::Loaded { choices, fields, can_certify }) => {
            *form = Form::default();
            form.choices = choices;
            form.fields = fields;
            form.can_certify = can_certify;
        }
        Ok(Outcome::Signed(target, bytes)) => {
            close(s);
            let name = target.name().to_owned();
            files::write_target(&target, bytes, move |s, result| {
                if let Err(e) = result {
                    s.edit.error = Some(t::cant_save(name, e));
                }
            });
        }
        Ok(Outcome::Failure(message)) => form.error = Some(message),
        Err(problem) => st.problem = Some(problem),
    }
    true
}

#[cfg(not(target_arch = "wasm32"))]
fn snapshot(doc: &Document, path: &Path) -> Result<reader_ops::edit::EditDoc, Problem> {
    let password = edit::document::password(path).map(Zeroizing::new);
    let Some(pdf) = doc.engine_file() else {
        let bytes = files::bytes(path).map_err(|_| Problem::Read)?;
        return reader_ops::edit::open(Arc::new(bytes), password.as_deref().map(String::as_str), None).map_err(|_| Problem::Read);
    };
    reader_ops::edit::open_engine(pdf, password.as_ref().map(|pw| pw.as_str()), None).map_err(|_| Problem::Read)
}

fn check_with(s: &mut App, root: Option<Picked>) {
    if !active(s) {
        return;
    }
    let Some(path) = s.tab().map(|t| t.path.clone()) else { return };
    let Some(st) = &mut s.signatures.state else { return };
    #[cfg(target_arch = "wasm32")]
    st.inspect(path, Inspection::Verify(root));
    #[cfg(not(target_arch = "wasm32"))]
    let doc = st.doc.clone();
    #[cfg(not(target_arch = "wasm32"))]
    st.work(move || {
        let trust = match &root {
            Some(file) => Trust::from_der(&file.bytes).map_err(|_| Problem::Root)?,
            None => Trust::default(),
        };
        let pdf = snapshot(&doc, &path)?;
        let reports = certificate::verify(&pdf, &trust).map_err(|_| Problem::Read)?;
        Ok(Outcome::Reports(reports, root))
    });
}

fn back(s: &mut App) {
    let Some(st) = &mut s.signatures.state else { return };
    st.problem = None;
    st.copied = None;
    st.job = None;
    if st.preview.take().is_some() {
        return;
    }
    if st.certificate {
        st.certificate = false;
    } else {
        st.selected = None;
    }
}

fn choose_root(s: &mut App, tx: &mut Tx) {
    pick(s, tx, Input::Root);
}

fn pick(s: &mut App, tx: &mut Tx, kind: Input) {
    let Some(st) = &s.signatures.state else { return };
    let session = Arc::downgrade(&st.session);
    let (label, extensions): (_, &[&str]) = match kind {
        Input::Archive => (t::cert_file(), &["p12", "pfx"]),
        Input::Certificates => (t::cert_pick(), &["pem", "crt", "cer", "der"]),
        Input::Key => (t::web_sign_key(), &["key", "pem", "der", "p8"]),
        Input::Root => (t::signature_root(), &["pem", "crt", "cer", "der"]),
    };
    let options = FileDialogOptions { title: label.into(), ..Default::default() }.filter(label, extensions);
    tx.pick_file(options, move |s: &mut App, result, _| {
        if session.upgrade().is_none() || !active(s) {
            return;
        }
        let Some(st) = &mut s.signatures.state else { return };
        if st.job.is_some() {
            return;
        }
        let handle = match result {
            Ok(Some(handle)) => handle,
            Ok(None) => return,
            Err(_) => {
                st.problem = Some(if st.signing { Problem::Read } else { Problem::Root });
                return;
            }
        };
        // Avoid the document cache even transiently. Read at most the signing
        // backend's 16 MiB limit plus one byte to distinguish a truncated input.
        const LIMIT: usize = 16 << 20;
        let name = handle.name().to_owned();
        let (done, rx) = mpsc::channel();
        st.problem = None;
        st.job = Some(rx);
        s.signatures.form.error = None;
        let finish = move |read: std::io::Result<Vec<u8>>| {
            let outcome = match read.map(Zeroizing::new) {
                Ok(bytes) if !bytes.is_empty() && bytes.len() <= LIMIT => {
                    Ok(Outcome::Picked(kind, Picked { name, bytes: Arc::new(bytes) }))
                }
                _ if matches!(kind, Input::Root) => Err(Problem::Root),
                _ => Ok(Outcome::Failure(t::cert_open_failed().into())),
            };
            let _ = done.send(outcome);
            crate::boot::wake();
        };
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move { finish(handle.read_range(0, LIMIT + 1).await) });
        #[cfg(not(target_arch = "wasm32"))]
        finish(handle.read_range_bytes(0, LIMIT + 1));
    });
}

#[cfg(target_arch = "wasm32")]
async fn signing_request(
    id: u32,
    doc: &reader_ops::edit::EditDoc,
    meta: serde_json::Value,
    data: &[u8],
    key: &[u8],
    secret: &[u8],
) -> Result<Vec<u8>, String> {
    let pdf = certificate::browser_input(doc).map_err(t::cert_failure)?;
    bridge::request(id, meta, &pdf, data, key, secret).await.map_err(|error| match error.as_str() {
        "no_identities" => t::cert_no_eligible().into(),
        "credentials" => t::cert_open_failed().into(),
        "read" => t::cert_failure(t::open_unreadable()),
        _ => t::cert_failure(error),
    })
}

#[cfg(target_arch = "wasm32")]
fn loaded(bytes: &[u8]) -> Result<Outcome, Problem> {
    #[derive(serde::Deserialize)]
    struct Certificate {
        name: String,
        issuer: String,
        expires: String,
        fingerprint: String,
    }

    #[derive(serde::Deserialize)]
    struct Loaded {
        choices: Vec<Certificate>,
        fields: Vec<String>,
        can_certify: bool,
    }

    let Loaded { choices, fields, can_certify } = serde_json::from_slice(bytes).map_err(|_| Problem::Read)?;
    if choices.is_empty() {
        return Ok(Outcome::Failure(t::cert_no_eligible().into()));
    }
    let choices = choices
        .into_iter()
        .map(|id| Choice {
            label: format!("{} · {:.12}", id.name, id.fingerprint),
            issuer: t::cert_issuer(id.issuer, edit::document::day_text(&id.expires)),
            fingerprint: id.fingerprint,
        })
        .collect();
    Ok(Outcome::Loaded { choices, fields, can_certify })
}

fn signing_document(s: &App) -> Result<reader_ops::edit::EditDoc, String> {
    let tab = s.tab().ok_or_else(|| t::open_unreadable().to_owned())?;
    if !tab.edit.dirty() && tab.doc.as_ref().is_some_and(|doc| doc.engine_file().is_none()) {
        let bytes = files::bytes(&tab.path).map_err(t::cert_failure)?;
        return reader_ops::edit::open(Arc::new(bytes), None, None).map_err(t::cert_failure);
    }
    tab.edit.editor.as_ref().map(|ed| ed.doc.clone()).ok_or_else(|| t::open_unreadable().to_owned())
}

fn load(s: &mut App, tx: &mut Tx) {
    if !active(s) {
        return;
    }
    let pem = s.signatures.form.pem;
    let Some(file) = &s.signatures.form.file else {
        return pick(s, tx, if pem { Input::Certificates } else { Input::Archive });
    };
    let doc = match signing_document(s) {
        Ok(doc) => doc,
        Err(error) => {
            s.signatures.form.error = Some(error);
            return;
        }
    };
    let bytes = file.bytes.clone();
    let form = &mut s.signatures.form;
    let Some(st) = &mut s.signatures.state else { return };
    let key = form.key.as_ref().map(|f| f.bytes.clone());
    let password = Zeroizing::new(form.secret.text.clone());
    form.error = None;
    #[cfg(target_arch = "wasm32")]
    st.request(async move |id| {
        let meta = json!({"op": "load", "pem": pem});
        let key = key.as_ref().map_or(&[][..], |b| b.as_slice());
        match signing_request(id, &doc, meta, &bytes, key, password.as_bytes()).await {
            Ok(result) => loaded(&result),
            Err(message) => Ok(Outcome::Failure(message)),
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    st.work(move || {
        let ids = if pem {
            Identity::from_pem(&bytes, key.as_ref().map(|b| b.as_slice()), &password)
        } else {
            Identity::from_pkcs12(&bytes, &password)
        };
        let ids = match ids {
            Ok(ids) if !ids.is_empty() => ids,
            Err(e) if !e.is::<certificate::NoIdentities>() => return Ok(Outcome::Failure(t::cert_open_failed().into())),
            _ => return Ok(Outcome::Failure(t::cert_no_eligible().into())),
        };
        let choices = ids
            .into_iter()
            .map(|id| Choice {
                label: format!("{} · {:.12}", id.display_name(), id.fingerprint),
                issuer: t::cert_issuer(id.issuer_name(), edit::document::day_text(&id.expires)),
                fingerprint: id.fingerprint.clone(),
                key: Arc::new(Mutex::new(id)),
            })
            .collect();
        Ok(Outcome::Loaded { choices, fields: certificate::unsigned_fields(&doc), can_certify: !doc.is_signed() })
    });
}

fn save(s: &mut App, tx: &mut Tx) {
    let Some(st) = &s.signatures.state else { return };
    if !st.current(s) || st.job.is_some() {
        return;
    }
    let Some(tab) = s.tab() else { return };
    let session = Arc::downgrade(&st.session);
    let stem = tab.path.file_stem().unwrap_or_default().to_string_lossy();
    let options = FileDialogOptions { title: t::cert_title().into(), file_name: Some(t::cert_filename(stem)), ..Default::default() }
        .filter("PDF", &["pdf"]);
    tx.pick_save_file(options, move |s: &mut App, result, _| {
        if session.upgrade().is_none() || !active(s) {
            return;
        }
        let target = match result {
            Ok(Some(target)) => target,
            Ok(None) => return,
            Err(e) => {
                s.signatures.form.error = Some(t::cert_failure(e));
                return;
            }
        };
        let doc = match signing_document(s) {
            Ok(doc) => doc,
            Err(error) => {
                s.signatures.form.error = Some(error);
                return;
            }
        };
        let Some(st) = &mut s.signatures.state else { return };
        let form = &mut s.signatures.form;
        let Some(choice) = form.choices.get(form.identity) else { return };
        #[cfg(target_arch = "wasm32")]
        let fingerprint = choice.fingerprint.clone();
        #[cfg(not(target_arch = "wasm32"))]
        let key = choice.key.clone();
        let field = form.field.checked_sub(1).map(|i| form.fields[i].clone());
        let show_details = field.is_some() && form.details;
        let certify = form.certify;
        let reason = form.reason.text.clone();
        let location = form.location.text.clone();
        form.error = None;
        form.menu = None;
        #[cfg(target_arch = "wasm32")]
        st.request(async move |id| {
            let meta = json!({
                "op": "sign",
                "fingerprint": fingerprint,
                "field": field,
                "details": show_details,
                "certify": certify,
                "reason": reason,
                "location": location,
            });
            Ok(match signing_request(id, &doc, meta, &[], &[], &[]).await {
                Ok(bytes) => Outcome::Signed(target, bytes),
                Err(message) => Outcome::Failure(message),
            })
        });
        #[cfg(not(target_arch = "wasm32"))]
        st.work(move || {
            let identity = key.lock().map_err(|_| Problem::Read)?;
            let options = Options {
                identity: &identity,
                pin: None,
                timestamp: None,
                placement: field.map_or(Placement::Invisible, Placement::Field),
                appearance: None,
                reason: &reason,
                location: &location,
                contact: "",
                show_details,
                certify,
                pkcs7: false,
                long_term: None,
            };
            Ok(match certificate::sign_bytes(doc, options) {
                Ok(bytes) => Outcome::Signed(target, bytes),
                Err(e) => Outcome::Failure(t::cert_failure(e)),
            })
        });
    });
}

fn hint(k: &Kit, words: impl Into<String>) -> El {
    text(words.into()).font(k.ty.small).color(k.c.text_muted).wrap().w_full()
}

fn choose(k: &Kit, file: Option<&Picked>, kind: Input, label: &'static str, key: &'static str) -> El {
    let button =
        Button::new(label).variant(ButtonVariant::Outline).on_press(move |s: &mut App, tx: &mut Tx| pick(s, tx, kind)).build(k).key(key);
    let mut row = row().w_full().gap(8.0).center_y().child(button);
    if let Some(file) = file {
        row = row.child(text(file.name.clone()).font(k.ty.ui).color(k.c.text_base).truncate_middle().min_w(0.0).shrink());
    }
    row
}

fn source(form: &Form, k: &Kit) -> El {
    let modes = SegmentedControl::new(&[t::cert_file(), t::web_sign_format()], Some(usize::from(form.pem)))
        .width(Some(448.0))
        .label(t::cert_source())
        .on_pick(|s: &mut App, i, _: &mut Tx| {
            let form = &mut s.signatures.form;
            if form.pem != (i == 1) {
                *form = Form::default();
                form.pem = i == 1;
            }
        });
    let mut body = col().w_full().gap(12.0).child(modes.build(k).key("web-sign-mode")).child(hint(k, t::web_sign_local()));
    if form.file.is_none() {
        return body;
    }
    let kind = if form.pem { Input::Certificates } else { Input::Archive };
    body = body.child(choose(k, form.file.as_ref(), kind, t::stamps_choose_file(), "web-sign-file"));
    if form.pem {
        let mut key = choose(k, form.key.as_ref(), Input::Key, t::web_sign_key(), "web-sign-key");
        if form.key.is_some() {
            key = key.child(
                Button::new(t::clear())
                    .variant(ButtonVariant::Ghost)
                    .on_press(|s: &mut App| {
                        s.signatures.form.key = None;
                        s.signatures.form.error = None;
                    })
                    .build(k)
                    .key("web-sign-clear"),
            );
        }
        body = body.child(hint(k, t::web_sign_pem())).child(key);
    }
    let input = TextInput::new(&form.secret)
        .secure()
        .invalid(form.error.as_deref() == Some(t::cert_open_failed()))
        .label(t::password())
        .width(None)
        .on_edit(|s: &mut App| &mut s.signatures.form.secret)
        .on_change(|s: &mut App, _: &mut Tx| s.signatures.form.error = None)
        .on_submit(load);
    body.child(Field::new().label(t::password()).control(input.build(k).key("web-sign-password")).build(k))
}

fn select(k: &Kit, layer: &mut Vec<El>, form: &Form, menu: Menu) -> El {
    let (key, label, index, labels): (_, _, _, Vec<&str>) = match menu {
        Menu::Identity => ("web-sign-id", t::cert_pick(), form.identity, form.choices.iter().map(|c| c.label.as_str()).collect()),
        Menu::Purpose => (
            "web-sign-purpose",
            t::cert_sign_new_kind(),
            usize::from(form.certify.unwrap_or_default()),
            vec![t::cert_sign_new_approve(), t::cert_sign_new_lock(), t::cert_sign_new_forms(), t::cert_sign_new_notes()],
        ),
        Menu::Field => (
            "web-sign-field",
            t::cert_field(),
            form.field,
            std::iter::once(t::web_sign_invisible()).chain(form.fields.iter().map(String::as_str)).collect(),
        ),
    };
    let count = labels.len();
    let options = labels.into_iter().enumerate().map(|(i, label)| SelectOption::new(i.to_string(), label));
    let control = Select::options(key, options)
        .appearance(SelectAppearance::Field)
        .width(448.0)
        .label(label)
        .current(Some(&index.to_string()))
        .open(form.menu == Some(menu))
        .on_toggle(move |s: &mut App| {
            let form = &mut s.signatures.form;
            form.menu = (form.menu != Some(menu)).then_some(menu);
        })
        .on_close(move |s: &mut App| {
            if s.signatures.form.menu == Some(menu) {
                s.signatures.form.menu = None;
            }
        })
        .on_choose(move |s: &mut App, value: &str, _: &mut Tx| {
            let form = &mut s.signatures.form;
            form.menu = None;
            if let Ok(i) = value.parse::<usize>()
                && i < count
            {
                form.error = None;
                match menu {
                    Menu::Identity => form.identity = i,
                    Menu::Purpose => form.certify = (i != 0).then_some(i as u8),
                    Menu::Field => {
                        form.field = i;
                        form.details = i > 0;
                    }
                }
            }
        })
        .build(k, layer);
    Field::new().label(label).control(control).build(k).key(format!("{key}-row"))
}

fn details(form: &Form, k: &Kit, layer: &mut Vec<El>) -> El {
    let choice = &form.choices[form.identity];
    let mut body = col().w_full().gap(12.0).child(select(k, layer, form, Menu::Identity)).child(hint(k, choice.issuer.clone())).child(
        col().w_full().gap(4.0).child(hint(k, t::signature_fingerprint())).child(
            text(choice.fingerprint.clone())
                .font(k.ty.small)
                .color(k.c.text_base)
                .dir(rune::Direction::Ltr)
                .wrap_anywhere()
                .w_full()
                .selectable(true),
        ),
    );
    if form.can_certify {
        body = body.child(select(k, layer, form, Menu::Purpose));
    }
    if form.fields.is_empty() {
        body = body.child(hint(k, t::web_sign_invisible()));
    } else {
        body = body.child(select(k, layer, form, Menu::Field));
    }
    if form.field > 0 {
        body = body.child(
            Checkbox::new(form.details)
                .label(t::cert_details())
                .on_toggle(|s: &mut App| {
                    let form = &mut s.signatures.form;
                    form.details = !form.details;
                })
                .build(k)
                .key("web-sign-details"),
        );
    }
    for (key, label, value) in
        [("web-sign-reason", t::cert_reason(), &form.reason), ("web-sign-location", t::cert_location(), &form.location)]
    {
        let input = TextInput::new(value).label(label).width(None).on_edit(move |s: &mut App| {
            let form = &mut s.signatures.form;
            if key == "web-sign-reason" { &mut form.reason } else { &mut form.location }
        });
        body = body.child(Field::new().label(label).control(input.build(k).key(key)).build(k).key(format!("{key}-row")));
    }
    body
}

pub(crate) fn dialog(s: &App, k: &Kit, layer: &mut Vec<El>, size: (f32, f32), insets: rune::ChromeInsets, reduced_motion: bool) {
    let Some(st) = s.signatures.state.as_ref().filter(|st| st.current(s)) else { return };
    if !st.signing {
        if st.preview.is_some() {
            return view::dialog(s, k, layer, size, insets, reduced_motion);
        }
        if let Some(panel) = view::panel(s, k) {
            Dialog::new("web-sign-verify", t::web_sign_verify())
                .header(false)
                .width(480.0)
                .height((size.1 - 32.0).clamp(0.0, 600.0))
                .open(true)
                .on_close(close)
                .child(panel.w_full())
                .build(k, layer);
        }
        return;
    }
    let Some(tab) = s.tab() else { return };
    let form = &s.signatures.form;
    let ready = !form.choices.is_empty();
    let busy = st.job.is_some();
    let mut body = if st.refused {
        col().w_full()
    } else if ready {
        details(form, k, layer)
    } else {
        source(form, k)
    };
    let refusal = st.refused.then(t::cert_encrypted);
    if let Some(words) = refusal.or(form.error.as_deref()).or_else(|| st.problem.map(|_| t::cert_open_failed())) {
        body = body.child(chrome::inline_error("web-sign-error", words.to_owned(), k).w_full());
    }
    let mut actions = row().w_full().gap(8.0).center_y();
    if ready && !busy {
        actions = actions.child(
            Button::new(t::back())
                .variant(ButtonVariant::Ghost)
                .on_press(|s: &mut App| {
                    #[cfg(target_arch = "wasm32")]
                    if let Some(st) = &mut s.signatures.state {
                        // Going back discards the unlocked identities before choosing another file.
                        st.worker = bridge::Session::new();
                    }
                    s.signatures.form = Form::default();
                })
                .build(k)
                .key("web-sign-back"),
        );
    }
    let (label, action): (_, fn(&mut App, &mut Tx)) = if ready {
        (t::web_sign_save(), save)
    } else if form.file.is_some() {
        (t::scan_continue(), load)
    } else {
        (t::stamps_choose_file(), load)
    };
    actions = actions
        .child(el().grow(1.0))
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(close).build(k).key("web-sign-cancel"));
    if !st.refused {
        actions = actions.child(chrome::busy_button(label, busy, ButtonVariant::Submit, k).on_press(action).build(k).key("web-sign-ok"));
    }
    Dialog::new("web-sign", t::cert_title())
        .description(t::cert_about(&tab.title))
        .width(480.0)
        .fit()
        .open(true)
        .close_button(false)
        .on_close(close)
        .body_scrollable(true)
        .child(if busy { body.inert() } else { body }.px(16.0).pb(12.0))
        .footer(actions)
        .build(k, layer);
}
