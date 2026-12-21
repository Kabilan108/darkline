//! Google Drive in the browser (`super`): the sign-in dialog, Drive's files opened, and saves of
//! them back to Drive, through assets/web/drive.js, imported once Drive opened the page. The
//! dialog asks before Google's sign-in window opens, since a browser lets a page open a window
//! only from a click.

use super::{File, Launch, file_name};
use crate::app::App;
use crate::brand::NAME;
use crate::chrome::Countdown;
use js_sys::{Array, Function, Promise, Reflect, Uint8Array};
use reader_i18n::{Msg, msg, t};
use rune::time::Instant;
use rune::{El, TextEdit, Transition, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, TextInput, Toast};
use rune_theme_opencode::icons;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::Duration;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};

/// Where drive.js notes, once the person signed in, that Drive is connected and the Drive user's
/// ID (localStorage; never the token, which stays in drive.js's memory): read here without loading
/// drive.js, for whether Drive is connected.
const KEPT: &str = "reader-drive-auth";

/// How long "Saved to Google Drive" stays.
const SHOWN: Duration = Duration::from_secs(4);

#[derive(Default)]
struct Drive {
    started: bool,
    /// A launch from Drive (`?state=`), not a visit.
    launched: bool,
    /// drive.js asked for (a launch, Save as (Drive)…).
    loading: bool,
    /// Drive is connected (`KEPT`): Save as (Drive)… is offered on any document, and Disconnect.
    /// It says nothing of a token: a new page has none until the person signs in.
    connected: bool,
    /// drive.js, once imported.
    module: Option<JsValue>,
    /// The Drive user Google's sign-in is offered for (the launch's `userId`).
    user: Option<String>,
    /// Operations waiting for the person to sign in (FIFO, coalesced per path/open kind): the
    /// dialog asks for the front while `!signing`, and signing in resumes every queued item.
    asks: VecDeque<Ask>,
    signing: bool,
    note: Option<Note>,
    /// The page's files that are Drive's, or go to Drive on their first save.
    places: HashMap<PathBuf, Place>,
    /// Open with's files still on their way.
    opening: usize,
    /// The active tab's Drive file, and whether the person may change it (`menu_title`).
    active: Option<bool>,
    /// What drive.js finished, for `poll`.
    done: Vec<Done>,
}

struct Place {
    /// None until a new file's first save makes it.
    id: Option<String>,
    /// The folder it's in, or a new one goes in (None: My Drive), and that folder's resource key
    /// header ("" without one); `keys`, the file's own.
    folder: Option<String>,
    folder_keys: String,
    keys: String,
    can_edit: bool,
    /// A save on its way, and the one after it (only the latest is kept): one at a time, so an
    /// older save never lands over a newer one and a new file's first save makes one file.
    sending: bool,
    next: Option<Vec<u8>>,
    /// Latest serialized bytes from a failed or cancelled Drive save, retained for Retry even if
    /// the tab reopened after redaction or already closed.
    failed: Option<Vec<u8>>,
    /// Tab edit revision when `failed` was recorded, so Retry knows whether newer edits exist and
    /// a confirmed retry clears the dirty mark.
    failed_rev: Option<u64>,
    /// Tab whose close is deferred until Drive acknowledges the in-flight save.
    close_tab: Option<u64>,
}

impl Drive {
    /// Queue an operation waiting for sign-in without overwriting concurrent auth failures.
    fn push_ask(&mut self, ask: Ask) {
        match ask {
            Ask::Save { path, bytes } => {
                for existing in &mut self.asks {
                    if let Ask::Save { path: p, bytes: b } = existing
                        && *p == path
                    {
                        *b = bytes;
                        return;
                    }
                }
                self.asks.push_back(Ask::Save { path, bytes });
            }
            Ask::Open { files, exported } => {
                for existing in &mut self.asks {
                    if let Ask::Open { files: list, exported: ex } = existing
                        && *ex == exported
                    {
                        for file in files {
                            if !list.iter().any(|f| f.id == file.id) {
                                list.push(file);
                            }
                        }
                        return;
                    }
                }
                self.asks.push_back(Ask::Open { files, exported });
            }
        }
    }
}

enum Ask {
    Open { files: Vec<File>, exported: bool },
    /// A save that needs a sign-in (the first, or the token's hour is up): its bytes wait here.
    Save { path: PathBuf, bytes: Vec<u8> },
}

enum Note {
    Busy(String),
    /// A confirmation that leaves on its own: saved, disconnected.
    Done(&'static str, Countdown),
    ReadOnly(String),
    Failed { title: String, why: String, retry: Option<Retry> },
}

#[derive(Clone)]
enum Retry {
    Open(Vec<File>, bool),
    Save(PathBuf),
}

/// drive.js's failure: its code (`cancelled`, `signIn`, `notPdf`, `failed`) and its words.
type Failure = (String, String);

enum Done {
    Loaded(Result<JsValue, Failure>),
    SignedIn(Result<(), Failure>),
    /// Its name, whether it may be changed, its folder and its bytes.
    Opened { file: File, exported: bool, got: Result<(String, bool, Option<String>, Vec<u8>), Failure> },
    Sent { path: PathBuf, bytes: Vec<u8>, got: Result<String, Failure> },
}

thread_local! {
    static DRIVE: RefCell<Drive> = RefCell::new(Drive::default());
}

fn with<R>(f: impl FnOnce(&mut Drive) -> R) -> R {
    DRIVE.with(|d| f(&mut d.borrow_mut()))
}

fn finish(done: Done) {
    with(|d| d.done.push(done));
    crate::boot::wake();
}

fn failure(e: JsValue) -> Failure {
    let field = |name: &str| Reflect::get(&e, &JsValue::from_str(name)).ok().and_then(|v| v.as_string());
    (field("code").unwrap_or_else(|| "failed".into()), field("message").or_else(|| e.as_string()).unwrap_or_default())
}

/// drive.js's `name`, called now (a sign-in has to start inside the click), its promise awaited later.
fn call(name: &str, args: &[JsValue]) -> Result<JsFuture, Failure> {
    let module = with(|d| d.module.clone()).ok_or_else(|| ("failed".to_string(), "drive.js isn't loaded".to_string()))?;
    let f: Function = Reflect::get(&module, &JsValue::from_str(name)).ok().and_then(|f| f.dyn_into().ok()).ok_or_else(|| ("failed".to_string(), format!("drive.js has no {name}")))?;
    let value = f.apply(&JsValue::UNDEFINED, &args.iter().collect::<Array>()).map_err(failure)?;
    Ok(JsFuture::from(Promise::resolve(&value)))
}

fn now(name: &str) -> Option<JsValue> {
    let module = with(|d| d.module.clone())?;
    let f: Function = Reflect::get(&module, &JsValue::from_str(name)).ok()?.dyn_into().ok()?;
    f.call0(&JsValue::UNDEFINED).ok()
}

fn signed_in() -> bool {
    now("signedIn").and_then(|v| v.as_bool()).unwrap_or(false)
}

fn opt(s: &Option<String>) -> JsValue {
    s.as_deref().map_or(JsValue::NULL, JsValue::from_str)
}

fn shown_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The launch, read once at the first frame; then what drive.js finished, and the toast's time.
pub fn poll(s: &mut App, tx: &mut Tx) -> bool {
    let mut changed = !with(|d| std::mem::replace(&mut d.started, true)) && start(s);
    let path = s.tab().map(|t| t.path.as_path());
    with(|d| d.active = path.and_then(|p| d.places.get(p)).map(|p| p.can_edit));
    for done in with(|d| std::mem::take(&mut d.done)) {
        settle(s, done);
        changed = true;
    }
    tick(tx) || changed
}

fn start(s: &mut App) -> bool {
    let search = Reflect::get(&js_sys::global(), &JsValue::from_str("location")).and_then(|l| Reflect::get(&l, &JsValue::from_str("search"))).ok().and_then(|v| v.as_string()).unwrap_or_default();
    let connected = kept();
    with(|d| d.connected = connected);
    let Some(launch) = super::launch(&search) else { return false };
    match launch {
        Launch::Open { files, exported, user } => with(|d| {
            d.user = user;
            d.push_ask(Ask::Open { files, exported });
        }),
        Launch::Create { folder, keys, user } => {
            // New: a blank PDF at once, New blank's; signing in waits for its first save.
            crate::start::new_blank(s);
            if let Some(tab) = s.tab() {
                let path = tab.path.clone();
                with(|d| {
                    d.places.insert(
                        path,
                        Place {
                            id: None,
                            folder,
                            folder_keys: keys,
                            keys: String::new(),
                            can_edit: true,
                            sending: false,
                            next: None,
                            failed: None,
                            failed_rev: None,
                            close_tab: None,
                        },
                    )
                });
            }
            with(|d| d.user = user);
        }
    }
    with(|d| d.launched = true);
    load();
    true
}

/// drive.js, imported once: on a launch from Drive, or once the person asks for Save as (Drive)….
fn load() {
    if with(|d| std::mem::replace(&mut d.loading, true)) {
        return;
    }
    spawn_local(async {
        let got = JsFuture::from(crate::web_assets::import("./drive.js")).await.map_err(failure);
        finish(Done::Loaded(got));
    });
}

fn storage() -> Option<JsValue> {
    Reflect::get(&js_sys::global(), &JsValue::from_str("localStorage")).ok().filter(|s| s.is_object())
}

fn storage_call(name: &str, args: &[JsValue]) -> Option<JsValue> {
    let storage = storage()?;
    let f: Function = Reflect::get(&storage, &JsValue::from_str(name)).ok()?.dyn_into().ok()?;
    f.apply(&storage, &args.iter().collect::<Array>()).ok()
}

/// Whether drive.js noted Drive as connected (storage the browser blocks: no). What an earlier
/// build kept there, the token among it, is rewritten to the note and the hint alone at once:
/// a token never stays in the browser's storage.
fn kept() -> bool {
    let Some(text) = storage_call("getItem", &[JsValue::from_str(KEPT)]).and_then(|v| v.as_string()) else { return false };
    let Ok(serde_json::Value::Object(kept)) = serde_json::from_str::<serde_json::Value>(&text) else {
        storage_call("removeItem", &[JsValue::from_str(KEPT)]);
        return false;
    };
    let hint = kept.get("hint").and_then(|h| h.as_str()).filter(|h| !h.is_empty());
    if kept.keys().any(|k| k != "connected" && k != "hint") {
        let note = match hint {
            Some(h) => serde_json::json!({ "connected": true, "hint": h }),
            None => serde_json::json!({ "connected": true }),
        };
        storage_call("setItem", &[JsValue::from_str(KEPT), JsValue::from_str(&note.to_string())]);
    }
    true
}

/// Mark every tab at `path` as unsaved again, opening an editor first if a redacted/reopened
/// save cleared it so `TabEdit::dirty()` reflects the failed upload.
fn mark_not_saved(s: &mut App, path: &Path) {
    let indices: Vec<usize> = s.tabs.iter().enumerate().filter(|(_, t)| t.path == path).map(|(i, _)| i).collect();
    for i in indices {
        if s.tabs[i].edit.editor.is_none() {
            crate::edit::editor_at(s, i);
        }
    }
    crate::edit::not_saved(s, path);
}

fn tab_rev(s: &App, path: &Path) -> Option<u64> {
    s.tabs.iter().find(|t| t.path == path).map(|t| t.edit.rev())
}

fn settle(s: &mut App, done: Done) {
    match done {
        Done::Loaded(Ok(module)) => {
            with(|d| d.module = Some(module));
            // A new file is open: a reload shouldn't make another.
            if with(|d| d.launched && d.asks.is_empty()) {
                now("forget");
            }
            let user = with(|d| d.user.clone());
            if let Ok(ready) = call("prepare", &[opt(&user)]) {
                spawn_local(async move {
                    if let Err(e) = ready.await {
                        tracing::warn!("Google's sign-in didn't load: {}", failure(e).1);
                    }
                });
            }
        }
        Done::Loaded(Err((_, why))) => {
            let mut failed_saves: Vec<PathBuf> = Vec::new();
            let asks = with(|d| {
                d.loading = false;
                std::mem::take(&mut d.asks)
            });
            for ask in asks {
                if let Ask::Save { path, bytes } = ask {
                    let rev = tab_rev(s, &path);
                    with(|d| {
                        if let Some(p) = d.places.get_mut(&path) {
                            p.failed = Some(bytes);
                            p.failed_rev = rev;
                            p.close_tab = None;
                        }
                    });
                    failed_saves.push(path);
                }
            }
            let retry = failed_saves.last().cloned().map(Retry::Save);
            with(|d| {
                d.places.retain(|_, p| p.failed.is_some());
                d.note = Some(Note::Failed { title: t::drive_unreachable().into(), why, retry });
            });
            for path in &failed_saves {
                mark_not_saved(s, path);
            }
            if !failed_saves.is_empty() {
                crate::updater::view::cancel_reload(s);
            }
        }
        Done::SignedIn(Ok(())) => {
            let asks = with(|d| {
                d.signing = false;
                d.connected = true;
                std::mem::take(&mut d.asks)
            });
            for ask in asks {
                run(ask);
            }
        }
        Done::SignedIn(Err((code, why))) => with(|d| {
            // The dialog again: the person can sign in or cancel.
            d.signing = false;
            if code != "cancelled" {
                d.note = Some(Note::Failed { title: t::drive_unreachable().into(), why, retry: None });
            }
        }),
        Done::Opened { file, exported, got: Ok((name, can_edit, folder, bytes)) } => {
            // Drive's PDF of a Google Docs file can't be saved back over it.
            let can_edit = can_edit && !exported;
            let name = file_name(&name, t::untitled());
            let path = crate::files::hold(&name, bytes);
            let last = with(|d| {
                d.opening = d.opening.saturating_sub(1);
                if !can_edit {
                    d.note = Some(Note::ReadOnly(name));
                } else if d.opening == 0 && matches!(d.note, Some(Note::Busy(_))) {
                    d.note = None;
                }
                d.places.insert(
                    path.clone(),
                    Place {
                        id: Some(file.id),
                        folder,
                        folder_keys: String::new(),
                        keys: file.keys,
                        can_edit,
                        sending: false,
                        next: None,
                        failed: None,
                        failed_rev: None,
                        close_tab: None,
                    },
                );
                d.opening == 0
            });
            s.open_path(path);
            if last {
                now("forget");
            }
        }
        Done::Opened { file, exported, got: Err((code, why)) } => with(|d| {
            d.opening = d.opening.saturating_sub(1);
            if code == "signIn" {
                d.note = None;
                d.push_ask(Ask::Open { files: vec![file], exported });
                return;
            }
            let (why, retry) = if code == "notPdf" { (t::drive_not_pdf(why), None) } else { (why, Some(Retry::Open(vec![file], exported))) };
            d.note = Some(Note::Failed { title: t::drive_open_failed().into(), why, retry });
        }),
        Done::Sent { path, bytes, got } => sent(s, path, bytes, got),
    }
}

fn sent(s: &mut App, path: PathBuf, bytes: Vec<u8>, got: Result<String, Failure>) {
    // Drive's answer is the file's ID, which later saves put in their paths: Drive's alphabet only.
    let got = got.and_then(|id| if super::valid(&id) { Ok(id) } else { Err(("failed".into(), format!("Drive answered with no file ID: {id:?}"))) });
    let cur_rev = tab_rev(s, &path);
    enum After {
        None,
        Upload(Vec<u8>),
        Confirmed { clean_rev: Option<u64>, close_tab: Option<u64> },
        Failed,
    }
    let after = with(|d| {
        let Some(place) = d.places.get_mut(&path) else { return After::None };
        place.sending = false;
        let next = place.next.take();
        match &got {
            Ok(id) => {
                place.id = Some(id.clone());
                place.failed = None;
                if let Some(next) = next {
                    return After::Upload(next);
                }
                d.note = Some(Note::Done(t::drive_saved(), Countdown::new(SHOWN, Instant::now())));
                let clean_rev = place.failed_rev.take();
                let close_tab = place.close_tab.take();
                After::Confirmed { clean_rev, close_tab }
            }
            Err((code, _)) if code == "signIn" => {
                d.note = None;
                d.push_ask(Ask::Save { path: path.clone(), bytes: next.unwrap_or(bytes) });
                After::None
            }
            Err((_, why)) => {
                place.failed = Some(next.unwrap_or(bytes));
                place.failed_rev = cur_rev;
                place.close_tab = None;
                d.note = Some(Note::Failed { title: t::drive_save_failed(shown_name(&path)), why: why.clone(), retry: Some(Retry::Save(path.clone())) });
                After::Failed
            }
        }
    });
    match after {
        After::Upload(next) => upload(path, next),
        After::Confirmed { clean_rev, close_tab } => {
            if let Some(rev) = clean_rev {
                let indices: Vec<usize> = s.tabs.iter().enumerate().filter(|(_, t)| t.path == path && t.edit.rev() == rev).map(|(i, _)| i).collect();
                for i in indices {
                    crate::edit::settle_clean(s, i);
                }
            }
            if let Some(tab_id) = close_tab
                && s.tabs.iter().find(|t| t.id == tab_id).is_some_and(|t| !t.edit.dirty())
            {
                s.close_tab_id(tab_id);
            }
        }
        After::Failed => {
            mark_not_saved(s, &path);
            crate::updater::view::cancel_reload(s);
        }
        After::None => {}
    }
}

fn run(ask: Ask) {
    match ask {
        Ask::Open { files, exported } => {
            with(|d| {
                d.opening += files.len();
                d.note = Some(Note::Busy(t::drive_opening().into()));
            });
            for file in files {
                let started = call("open", &[JsValue::from_str(&file.id), JsValue::from_str(&file.keys), JsValue::from_bool(exported)]);
                spawn_local(async move {
                    let got = match started {
                        Ok(p) => p.await.map_err(failure).and_then(|v| {
                            let field = |n: &str| Reflect::get(&v, &JsValue::from_str(n)).unwrap_or(JsValue::UNDEFINED);
                            let bytes = field("bytes").dyn_into::<Uint8Array>().map_err(|_| ("failed".to_string(), "no bytes".to_string()))?.to_vec();
                            let folder = field("folder").as_string().filter(|f| super::valid(f));
                            Ok((field("name").as_string().unwrap_or_default(), field("canEdit").as_bool().unwrap_or(false), folder, bytes))
                        }),
                        Err(e) => Err(e),
                    };
                    finish(Done::Opened { file, exported, got });
                });
            }
        }
        Ask::Save { path, bytes } => upload(path, bytes),
    }
}

/// What the dialog's waiting for, unless it can go now. Right after a click or a key (Save,
/// Save as (Drive)…) Google's window may open from it: no dialog asks first.
fn go(ask: Ask) {
    if with(|d| d.module.is_none()) {
        with(|d| d.push_ask(ask));
        load();
        return;
    }
    if signed_in() {
        run(ask);
        return;
    }
    let signing = with(|d| {
        d.push_ask(ask);
        d.signing
    });
    if !signing && now("canSignIn").and_then(|v| v.as_bool()).unwrap_or(false) {
        start_sign_in();
    }
}

fn upload(path: PathBuf, bytes: Vec<u8>) {
    let place = with(|d| {
        let p = d.places.get_mut(&path)?;
        if p.sending {
            return Some(None);
        }
        p.sending = true;
        let keys = if p.id.is_some() { &p.keys } else { &p.folder_keys };
        Some(Some((p.id.clone(), p.folder.clone(), keys.clone())))
    });
    let (id, folder, keys) = match place {
        None => return,
        // One on its way: this one goes after it.
        Some(None) => {
            with(|d| {
                if let Some(p) = d.places.get_mut(&path) {
                    p.next = Some(bytes);
                }
            });
            return;
        }
        Some(Some(p)) => p,
    };
    let name = shown_name(&path);
    with(|d| d.note = Some(Note::Busy(t::drive_saving(&name))));
    let started = call("upload", &[opt(&id), opt(&folder), JsValue::from_str(&keys), JsValue::from_str(&name), Uint8Array::from(&bytes[..]).into()]);
    spawn_local(async move {
        let got = match started {
            Ok(p) => p.await.map(|v| v.as_string().unwrap_or_default()).map_err(failure),
            Err(e) => Err(e),
        };
        finish(Done::Sent { path, bytes, got });
    });
}

/// A save of `path` (files/memory.rs, `deliver`): to Drive when it's a Drive file the person may
/// change, the sign-in asked first when the page has no token. False for any other file.
pub fn send(path: &Path, bytes: &[u8]) -> bool {
    if !writable(path) {
        return false;
    }
    let sending = with(|d| {
        if let Some(p) = d.places.get_mut(path) {
            p.failed = None;
            p.failed_rev = None;
            p.sending
        } else {
            false
        }
    });
    if sending { upload(path.to_path_buf(), bytes.to_vec()) } else { go(Ask::Save { path: path.to_path_buf(), bytes: bytes.to_vec() }) }
    true
}

/// Drive's Save as (Drive)… name or its sign-in question is up, or a sign-in is under way.
pub fn asking(s: &App) -> bool {
    s.drive_name.is_some() || with(|d| !d.asks.is_empty() || d.signing)
}

/// Whether saves of `path` go to Drive.
pub fn writable(path: &Path) -> bool {
    with(|d| d.places.get(path).is_some_and(|p| p.can_edit))
}

/// Whether `path` is Drive's New's file, which its first save makes in Drive.
pub fn new_place(path: &Path) -> bool {
    with(|d| d.places.get(path).is_some_and(|p| p.can_edit && p.id.is_none()))
}

/// Saves on their way to Drive, or waiting for a sign-in: leaving the page now would lose them.
pub fn sending() -> bool {
    with(|d| d.asks.iter().any(|a| matches!(a, Ask::Save { .. })) || d.places.values().any(|p| p.sending || p.next.is_some()))
}

/// Saves whose Drive upload failed or whose sign-in was cancelled and have not succeeded yet.
pub fn has_unsaved() -> bool {
    with(|d| d.places.values().any(|p| p.failed.is_some()))
}

/// Closing tab `i` while its Drive save is still in flight or waiting for sign-in: keep the tab
/// open until Drive acknowledges the save, so a failed upload never strands recovery.
pub fn defer_close(s: &mut App, i: usize) -> bool {
    let Some(tab) = s.tabs.get(i) else { return false };
    let path = &tab.path;
    let tab_id = tab.id;
    with(|d| {
        let pending_ask = d.asks.iter().any(|a| matches!(a, Ask::Save { path: p, .. } if p == path));
        let Some(place) = d.places.get_mut(path) else { return false };
        if place.sending || place.next.is_some() || pending_ask {
            place.close_tab = Some(tab_id);
            true
        } else {
            false
        }
    })
}

/// A tab finished closing (not deferred): if no other tab shows `path`, drop any retained failed
/// save bytes the person explicitly chose not to keep.
pub fn tab_closed(path: &Path, still_open: bool) {
    if still_open {
        return;
    }
    with(|d| {
        if let Some(p) = d.places.get_mut(path) {
            p.close_tab = None;
            if !p.sending && p.next.is_none() {
                p.failed = None;
                p.failed_rev = None;
            }
        }
    });
}

/// Whether any Drive place mappings are currently held.
pub fn has_places() -> bool {
    with(|d| !d.places.is_empty())
}

/// Paths that still have an in-flight, queued, or failed Drive save.
pub fn active_paths() -> Vec<PathBuf> {
    with(|d| {
        let mut paths: Vec<PathBuf> = d
            .places
            .iter()
            .filter(|(_, p)| p.sending || p.next.is_some() || p.failed.is_some())
            .map(|(path, _)| path.clone())
            .collect();
        for ask in &d.asks {
            if let Ask::Save { path, .. } = ask {
                paths.push(path.clone());
            }
        }
        paths
    })
}

/// Drop Drive place mappings no longer referenced by any live tab, recent entry, or pending op.
pub fn reclaim(live: &HashSet<PathBuf>) {
    with(|d| {
        let asked: HashSet<PathBuf> = d
            .asks
            .iter()
            .filter_map(|a| match a {
                Ask::Save { path, .. } => Some(path.clone()),
                Ask::Open { .. } => None,
            })
            .collect();
        d.places.retain(|p, place| live.contains(p) || place.sending || place.next.is_some() || place.failed.is_some() || asked.contains(p));
    });
}

/// Whether `path` is a Drive file, or goes to Drive on its first save.
pub fn on_drive(path: &Path) -> bool {
    with(|d| d.places.contains_key(path))
}

/// Whether `path` is a Drive file the person can only view: Save makes a copy of their own
/// (Save as (Drive)…).
pub fn read_only(path: &Path) -> bool {
    with(|d| d.places.get(path).is_some_and(|p| !p.can_edit))
}

/// On a Drive file's tab, File's Save and Save as say where they go: Save (Drive), or Save as
/// (Drive)… for a file the person can only view; Save as downloads.
pub fn menu_title(m: Msg) -> Option<&'static str> {
    let writable = with(|d| d.active)?;
    if m == msg::SAVE {
        Some(if writable { t::drive_menu_save() } else { t::drive_menu_save_as() })
    } else if m == msg::SAVE_AS {
        Some(t::drive_menu_download())
    } else {
        None
    }
}

/// Whether File offers Save as (Drive)… for `path`: a Drive file the person may change, or any
/// other once Drive is connected (a view-only file's Save is Save as (Drive)… already).
pub fn save_as_offered(path: &Path) -> bool {
    with(|d| d.places.get(path).map_or(d.connected, |p| p.can_edit))
}

pub fn connected() -> bool {
    with(|d| d.connected)
}

/// Disconnect Google Drive: the note gone from the browser and the token from drive.js's memory,
/// with no Google request (nothing loads for it); the next save to Drive signs in again.
pub fn disconnect(_: &mut App) {
    storage_call("removeItem", &[JsValue::from_str(KEPT)]);
    now("disconnect");
    with(|d| {
        d.connected = false;
        d.note = Some(Note::Done(t::drive_disconnected(), Countdown::new(SHOWN, Instant::now())));
    });
}

/// Save as (Drive)…: the name of the new file asked, the current one's with its stem selected;
/// drive.js and Google's sign-in load meanwhile.
pub fn save_as(s: &mut App) {
    let Some(path) = s.tab().filter(|t| t.doc.is_some()).map(|t| t.path.clone()) else { return };
    load();
    let name = file_name(&shown_name(&path), t::untitled());
    let stem = if name.to_ascii_lowercase().ends_with(".pdf") { name.len() - 4 } else { name.len() };
    let mut edit = TextEdit::new(name);
    edit.set_selection(0, stem);
    s.drive_name = Some(edit);
}

/// The name given: the tab saved as a new file of that name, in the folder of the one it came
/// from when the person may change that one, else in My Drive (a file shared to view only is
/// usually in a folder they can't add to). Saves of the tab go to the new file from then on.
fn save_named(s: &mut App) {
    let Some(typed) = s.drive_name.as_ref().map(|e| e.text.trim().to_string()).filter(|t| !t.is_empty()) else { return };
    s.drive_name = None;
    let i = s.active;
    let Some(from) = s.tabs.get(i).map(|t| t.path.clone()) else { return };
    // A file of this device's goes to My Drive.
    let (folder, folder_keys) = with(|d| d.places.get(&from).filter(|p| p.can_edit).map(|p| (p.folder.clone(), p.folder_keys.clone()))).unwrap_or_default();
    let path = crate::files::hold(&file_name(&typed, t::untitled()), Vec::new());
    with(|d| {
        d.places.insert(
            path.clone(),
            Place {
                id: None,
                folder,
                folder_keys,
                keys: String::new(),
                can_edit: true,
                sending: false,
                next: None,
                failed: None,
                failed_rev: None,
                close_tab: None,
            },
        )
    });
    if !crate::edit::save(s, i, Some(path.clone())) {
        with(|d| d.places.remove(&path));
        crate::files::remove(&path);
    }
}

/// Save as (Drive)…'s question: the new file's name, Cancel and Save.
pub fn name_dialog(s: &App, k: &Kit, layer: &mut Vec<El>) {
    let Some(edit) = &s.drive_name else { return };
    let input = TextInput::new(edit)
        .label(t::drive_save_as_name())
        .width(None)
        .autofocus()
        .on_edit(|s: &mut App| s.drive_name.get_or_insert_with(|| TextEdit::new("")))
        .on_submit(|s: &mut App, _: &mut Tx| save_named(s));
    let actions = rune::row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .child(rune::el().grow(1.0))
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(|s: &mut App| s.drive_name = None).build(k).key("drive-save-as-cancel"))
        .child(Button::new(t::save()).variant(ButtonVariant::Submit).shortcut("↩").on_press(save_named).build(k).key("drive-save-as-save").default_button());
    Dialog::new("drive-save-as", t::drive_save_as_title())
        .close_button(false)
        .description(t::drive_save_as_about())
        .width(420.0)
        .fit()
        .open(true)
        .on_close(|s: &mut App| s.drive_name = None)
        .child(rune::row().w_full().px(16.0).pb(4.0).child(input.build(k).key("drive-save-as-name").grow(1.0)))
        .child(actions)
        .build(k, layer);
}

fn sign_in(_: &mut App) {
    start_sign_in();
}

fn start_sign_in() {
    match call("signIn", &[]) {
        Ok(p) => {
            with(|d| d.signing = true);
            spawn_local(async move { finish(Done::SignedIn(p.await.map(|_| ()).map_err(failure))) });
        }
        Err((_, why)) => with(|d| d.note = Some(Note::Failed { title: t::drive_unreachable().into(), why, retry: None })),
    }
}

fn cancel(s: &mut App) {
    match with(|d| d.asks.pop_front()) {
        // The start screen, and a reload starts there too.
        Some(Ask::Open { .. }) => {
            if with(|d| d.asks.is_empty()) {
                now("forget");
            }
        }
        Some(Ask::Save { path, bytes }) => {
            let rev = tab_rev(s, &path);
            let open = rev.is_some();
            with(|d| {
                if let Some(p) = d.places.get_mut(&path) {
                    p.failed = Some(bytes);
                    p.failed_rev = rev;
                    p.close_tab = None;
                }
                if !open {
                    d.note = Some(Note::Failed {
                        title: t::drive_save_failed(shown_name(&path)),
                        why: t::drive_save_about().to_string(),
                        retry: Some(Retry::Save(path.clone())),
                    });
                }
            });
            mark_not_saved(s, &path);
            crate::updater::view::cancel_reload(s);
        }
        None => {}
    }
}

fn retry(s: &mut App, what: Retry) {
    with(|d| d.note = None);
    match what {
        Retry::Open(files, exported) => go(Ask::Open { files, exported }),
        Retry::Save(path) => {
            let tab_idx = s.tabs.iter().position(|t| t.path == path);
            let cur_rev = tab_idx.map(|i| s.tabs[i].edit.rev());
            // If the person edited the open tab since the failure, serialize and send the latest
            // state; otherwise reuse the retained bytes (covers post-redaction reopen and closed tabs).
            let retained = with(|d| {
                let p = d.places.get_mut(&path)?;
                let edited_since = cur_rev.is_some() && p.failed_rev != cur_rev;
                if edited_since { None } else { p.failed.take() }
            });
            if let Some(bytes) = retained {
                go(Ask::Save { path, bytes });
            } else if let Some(i) = tab_idx {
                crate::edit::save(s, i, None);
            }
        }
    }
}

fn tick(tx: &mut Tx) -> bool {
    let Some(until) = with(|d| match &d.note {
        Some(Note::Done(_, c)) => c.until,
        _ => None,
    }) else {
        return false;
    };
    let now = Instant::now();
    if now >= until {
        with(|d| d.note = None);
        return true;
    }
    tx.wake_after(until - now);
    false
}

/// Before Google's sign-in window: what it's for, Sign in with Google and Cancel.
pub fn dialog(_: &App, k: &Kit, layer: &mut Vec<El>) {
    let asked = with(|d| match (d.asks.front(), d.signing) {
        (Some(Ask::Open { .. }), false) => Some((t::drive_open_title().to_string(), t::drive_open_about(NAME))),
        (Some(Ask::Save { path, .. }), false) => Some((t::drive_save_title(shown_name(path)), t::drive_save_about().to_string())),
        _ => None,
    });
    let Some((title, about)) = asked else { return };
    let actions = rune::row()
        .w_full()
        .padding(16.0)
        .gap(8.0)
        .child(rune::el().grow(1.0))
        .child(Button::new(t::cancel()).variant(ButtonVariant::Ghost).on_press(cancel).build(k).key("drive-cancel"))
        .child(Button::new(t::drive_sign_in()).variant(ButtonVariant::Submit).shortcut("↩").on_press(sign_in).build(k).key("drive-sign-in").default_button());
    Dialog::new("drive", title).close_button(false).description(about).width(420.0).fit().open(true).on_close(cancel).child(actions).build(k, layer);
}

/// Drive's toast, bottom right where the others show: opening or saving, saved, view only, or
/// what failed.
pub fn toast(_: &App, k: &Kit, window_w: Option<f32>) -> Option<El> {
    let close = |_: &mut App| with(|d| d.note = None);
    let toast = with(|d| {
        Some(match d.note.as_ref()? {
            Note::Busy(words) => Toast::new("drive-toast", words.clone()).wrap_title(true).lead(rune_kit::Spinner::new().size(14.0).color(crate::chrome::progress(k, k.c.text_muted)).build(k)).build(k),
            Note::Done(words, c) => Toast::new("drive-toast", *words)
                .lead(rune::icon(&icons::CIRCLE_CHECK, 16.0).color(crate::chrome::progress(k, k.c.icon_base)))
                .on_close(close)
                .build(k)
                // The kit's toast is 320 pt wide, its corners 8.
                .child(c.line("drive-toast-time", 320.0, 8.0, k))
                .on_hover_change(|_: &mut App, over: bool, tx: &mut Tx| {
                    with(|d| {
                        if let Some(Note::Done(_, c)) = d.note.as_mut() {
                            c.hover(over, tx);
                        }
                    })
                }),
            Note::ReadOnly(name) => Toast::new("drive-toast", t::drive_read_only(name)).wrap_title(true).icon(k, &icons::LOCK).description(t::drive_read_only_about()).on_close(close).build(k),
            Note::Failed { title, why, retry: again } => {
                let toast = Toast::new("drive-toast", title.clone()).wrap_title(true).lead(rune::icon(&icons::WARNING, 16.0).color(k.c.danger.fg)).description(why.clone()).on_close(close);
                match again.clone() {
                    Some(what) => toast.action(k, t::drive_try_again(), true, move |s: &mut App, _: &mut Tx| retry(s, what.clone())),
                    None => toast,
                }
                .build(k)
            }
        })
    })?;
    let toast = toast.transition(Transition::asymmetric(Transition::none(), Transition::opacity()));
    Some(match window_w.filter(|w| *w <= 600.0) {
        Some(w) => toast.w((w - 32.0).max(0.0)).pin(Some(16.0), None, None, Some(16.0)),
        None => toast.pin(None, None, Some(32.0), Some(48.0)),
    })
}