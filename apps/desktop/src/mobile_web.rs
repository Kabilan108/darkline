//! Browser services for the touch surface. Selected once, before a desktop App or tabs exist.
mod recovery;
mod recents;

use crate::{boot, brand, chrome, drive, ocr, pwa};
use reader_mobile_view::{Appearance, Host, MobileView, Request, WebOcrPrompt};
use rune::{AppSpec, Cx, El, Tx};
use std::{cell::RefCell, collections::HashSet, rc::Rc};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen(inline_js = r#"
export function mobileSelected() {
  const view = new URLSearchParams(location.search).get('view');
  if (view === 'desktop' || view === 'mobile') return view === 'mobile';
  return matchMedia('(pointer: coarse)').matches ||
    (navigator.maxTouchPoints > 0 && Math.min(innerWidth,innerHeight) <= 1024);
}
export function mobileTablet() {
  try {
    const touch = matchMedia('(pointer: coarse)').matches || navigator.maxTouchPoints > 0;
    const screenMin = Math.min(screen.width || innerWidth, screen.height || innerHeight);
    return touch && screenMin >= 600;
  } catch { return false; }
}
let probe, dirty = false, gestureInset = 0, back = false;
let scheme, appearanceKey, darkPagesKey;
export function mobileInit() {
  scheme = matchMedia('(prefers-color-scheme: dark)');
  const scope = `reader-app:${new URL('./', document.baseURI).pathname}`;
  appearanceKey = `${scope}:appearance:v1`;
  darkPagesKey = `${scope}:dark-pages:v1`;
  probe = document.createElement('div');
  probe.style.cssText = 'position:fixed;visibility:hidden;pointer-events:none;padding:env(safe-area-inset-top) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left)';
  document.body.append(probe);
  // Only the page surface owns a long press. Leave browser editing menus on form inputs.
  const style = document.createElement('style');
  style.textContent = 'canvas { -webkit-touch-callout:none; -webkit-user-select:none; user-select:none; touch-action:none }';
  document.head.append(style);
  document.addEventListener('contextmenu', e => { if (e.target instanceof HTMLCanvasElement) e.preventDefault(); }, true);
  window.addEventListener('beforeunload', e => {if (dirty) {e.preventDefault(); e.returnValue = true;}});
  return scheme.matches;
}
export function mobileSystemDark() { return scheme.matches; }
export function mobileAppearance() {
  try { return localStorage.getItem(appearanceKey) || ''; } catch { return ''; }
}
export function mobileSetAppearance(value) {
  try { localStorage.setItem(appearanceKey, value); } catch {}
}
export function mobileDarkPages() {
  try { return localStorage.getItem(darkPagesKey) === 'true'; } catch { return false; }
}
export function mobileSetDarkPages(value) {
  try { localStorage.setItem(darkPagesKey, String(value)); } catch {}
}
export function mobileWatch(wake) {
  // The page came back, or another tab (the desktop view's Settings) wrote storage.
  const again = () => { back = true; wake(); };
  document.addEventListener('visibilitychange', () => { if (!document.hidden) again(); });
  window.addEventListener('storage', again);
  scheme.addEventListener('change', wake);
  window.addEventListener('resize', wake);
  window.addEventListener('orientationchange', wake);
  screen.orientation?.addEventListener('change', wake);
  window.visualViewport?.addEventListener('resize', wake);
  window.visualViewport?.addEventListener('scroll', wake);
}
export function mobileInsets(changed) {
  dirty = changed;
  const style = getComputedStyle(probe);
  const insets = Float32Array.from([style.paddingTop,style.paddingRight,style.paddingBottom,style.paddingLeft], parseFloat);
  // Mobile keyboards cover part of the layout viewport without resizing the canvas.
  const v = window.visualViewport;
  const covered = v ? innerHeight - v.offsetTop - v.height * v.scale : 0;
  // On edge-to-edge Chrome the visual viewport still includes the navigation strip
  // when the IME clears env(safe-area-inset-bottom) (24 CSS px on a Pixel 8a).
  if (covered <= 1) gestureInset = insets[2];
  else insets[2] = covered + gestureInset;
  return insets;
}
export function mobileCameBack() { const was = back; back = false; return was; }
export function mobileQuery() {return location.search;}
export async function mobileAction(kind,name,bytes,id,keys,exported,user) {
  try {
    if (kind === 'copy') return await navigator.clipboard.writeText(name);
    if (kind === 'external') { if (confirm('Open this link?\n' + name)) window.open(name,'_blank','noopener,noreferrer'); return; }
    if (kind === 'open' || kind === 'image') {
      const file = await new Promise(resolve => {
        const input = document.createElement('input');
        input.type = 'file';
        if (kind === 'image') input.accept = 'image/*';
        input.style.display = 'none';
        input.onchange = () => { const f = input.files[0]; input.remove(); resolve(f); };
        input.oncancel = () => { input.remove(); resolve(null); };
        document.body.append(input);
        input.click();
      });
      if (file) return [file.name,new Uint8Array(await file.arrayBuffer())];
      return;
    }
    if (kind === 'drive' || kind === 'upload') {
      if (kind === 'drive' && !id) {
        const source = prompt('Paste a Google Drive file link or ID');
        if (!source) return;
        id = source.match(/\/d\/([a-zA-Z0-9_-]+)/)?.[1] ?? source;
        if (!/^[a-zA-Z0-9_-]+$/.test(id)) throw new Error('Check the Google Drive file link.');
      }
      const drive = await import(new URL('./drive.js',document.baseURI).href);
      await drive.prepare(user);
      if (!drive.signedIn()) await drive.signIn();
      if (kind === 'upload') {
        await drive.upload(null,id || null,keys,name,bytes);
        return true;
      }
      const file = await drive.open(id,keys,exported);
      drive.forget();
      return [file.name,file.bytes];
    }
    const file = new File([bytes],name,{type:name.toLowerCase().endsWith('.pdf')?'application/pdf':'application/octet-stream'});
    if (kind === 'share' && navigator.canShare?.({files:[file]})) {await navigator.share({files:[file]});return;}
    if (kind === 'save' && typeof window.showSaveFilePicker === 'function') {
      const handle = await window.showSaveFilePicker({suggestedName:name});
      const stream = await handle.createWritable();
      await stream.write(file);
      await stream.close();
      return true;
    }
    const link = document.createElement('a');
    link.download = name;
    link.href = URL.createObjectURL(file);
    link.style.display = 'none';
    document.body.append(link);
    link.click();
    link.remove();
    setTimeout(() => URL.revokeObjectURL(link.href),60000);
    return true;
  } catch(e) {
    if (e.name !== 'AbortError' && e.code !== 'cancelled') throw e;
  }
}
"#)]
extern "C" {
    #[wasm_bindgen(js_name=mobileSelected)]
    pub fn selected() -> bool;
    #[wasm_bindgen(js_name=mobileTablet)]
    fn tablet() -> bool;
    #[wasm_bindgen(js_name=mobileInit)]
    fn init_browser() -> bool;
    #[wasm_bindgen(js_name=mobileSystemDark)]
    fn system_dark() -> bool;
    #[wasm_bindgen(js_name=mobileAppearance)]
    fn appearance() -> String;
    #[wasm_bindgen(js_name=mobileSetAppearance)]
    fn save_appearance(value: &str);
    #[wasm_bindgen(js_name=mobileDarkPages)]
    fn dark_pages_default() -> bool;
    #[wasm_bindgen(js_name=mobileSetDarkPages)]
    fn save_dark_pages_default(value: bool);
    #[wasm_bindgen(js_name=mobileWatch)]
    fn watch(callback: &JsValue);
    #[wasm_bindgen(js_name=mobileInsets)]
    fn insets(dirty: bool) -> Vec<f32>;
    #[wasm_bindgen(js_name=mobileCameBack)]
    fn came_back() -> bool;
    #[wasm_bindgen(js_name=mobileQuery)]
    fn query() -> String;
    #[wasm_bindgen(js_name=mobileAction)]
    fn action(kind: &str, name: &str, bytes: js_sys::Uint8Array, id: &str, keys: &str, exported: bool, user: &str) -> js_sys::Promise;
}

enum ResultEvent {
    File(String, Vec<u8>, Option<u64>),
    Saved(u64, u64, Option<u64>),
    Failed(String),
    DriveFailed(u64, bool),
    SignFont(Vec<u8>),
    SignImage(String, Vec<u8>),
}
struct Browser {
    reader: MobileView,
    events: Rc<RefCell<Vec<ResultEvent>>>,
    launch: Option<drive::Launch>,
    worker: Option<ocr::Ocr>,
    /// Documents handed to the recogniser, forgotten there once no tab holds them.
    ocr_docs: HashSet<u64>,
    signatures_gen: u64,
    recovery: recovery::Recovery,
    recents: recents::Store,
    appearance: Appearance,
    tab_layout: reader_core::tabs::TabLayout,
    dark_pages_default: bool,
    keep_recents: bool,
}
impl Host for Browser {
    fn mobile(&mut self) -> &mut MobileView {
        &mut self.reader
    }
}
fn init() -> Browser {
    crate::store::start();
    let mut reader = MobileView::new();
    reader.hold_home = true;
    reader.set_tablet_hint(tablet());
    let tab_layout = crate::store::state().get("tablet_tabs").unwrap_or(reader.tab_layout);
    reader.tab_layout = tab_layout;
    reader.set_signatures(crate::store::signatures_load(None));
    reader.brand = brand::NAME.into();
    reader.set_system_dark(init_browser());
    reader.set_appearance(Appearance::from_id(&appearance()));
    let dark_pages_default = dark_pages_default();
    reader.set_dark_pages_default(dark_pages_default);
    reader.whats_new = crate::whats_new::launch();
    reader.recognizes = true;
    // The desktop view's Keep recent files: off, what an earlier visit kept goes too.
    let keep_recents = crate::recents::enabled();
    reader.set_keep_recents(keep_recents);
    let launch = drive::launch(&query());
    if matches!(launch, Some(drive::Launch::Open { .. })) {
        reader.request(Request::DriveOpen);
    }
    if matches!(launch, Some(drive::Launch::Create { .. })) {
        let _ = reader.open("Untitled.pdf", reader_ops::edit::blank_pdf(595., 842.).into());
    }
    let chosen = reader.appearance;
    Browser {
        reader,
        events: Default::default(),
        launch,
        worker: None,
        ocr_docs: HashSet::new(),
        signatures_gen: crate::store::blobs_generation(),
        recovery: Default::default(),
        recents: Default::default(),
        appearance: chosen,
        tab_layout,
        dark_pages_default,
        keep_recents,
    }
}
fn setup(_: &mut Browser, w: rune::Waker) {
    boot::set_waker(w.clone());
    ocr::set_waker(w.clone());
    pwa::listen(move || w());
    let changed = Closure::<dyn Fn()>::new(boot::wake);
    watch(changed.as_ref());
    changed.forget();
    crate::edit::text_fonts::fetch();
}
fn view(b: &Browser, cx: &mut Cx<Browser>) -> El {
    // Sheets lay out against the bottom inset from `visualViewport`; latching the keyboard makes
    // Rune leave the canvas in place and reset iOS Safari's scroll drift.
    let _ = cx.keyboard_inset();
    b.reader.embedded::<Browser>(chrome::kit(b.reader.dark))
}
fn poll(b: &mut Browser, now: f64, tx: &mut Tx) -> bool {
    let s = &mut b.reader;
    let mut changed = false;
    if let Ok(values) = <[f32; 4]>::try_from(insets(s.any_dirty()))
        && s.insets != values
    {
        s.insets = values;
        changed = true;
    }
    if s.set_system_dark(system_dark()) {
        changed = true;
    }
    if s.tab_layout != b.tab_layout {
        b.tab_layout = s.tab_layout;
        let _ = crate::store::state().set("tablet_tabs", &b.tab_layout);
    }
    if s.appearance != b.appearance {
        b.appearance = s.appearance;
        save_appearance(s.appearance.id());
        changed = true;
    }
    if s.dark_pages_default() != b.dark_pages_default {
        b.dark_pages_default = s.dark_pages_default();
        save_dark_pages_default(b.dark_pages_default);
        changed = true;
    }
    // The switch turned here is written first, so a reload in the same poll reads it back.
    if s.keep_recents() != b.keep_recents {
        b.keep_recents = s.keep_recents();
        crate::recents::save_enabled(b.keep_recents);
        changed = true;
    }
    // Settings changed in another tab (the desktop view) while this one was away.
    if came_back() && crate::config::reload() {
        b.keep_recents = crate::recents::enabled();
        if s.keep_recents() != b.keep_recents {
            s.set_keep_recents(b.keep_recents);
            changed = true;
        }
    }
    let rev = crate::store::blobs_generation();
    if b.signatures_gen != rev {
        b.signatures_gen = rev;
        s.set_signatures(crate::store::signatures_load(None));
        changed = true;
    }
    b.events.borrow_mut().extend(pwa::launched().into_iter().map(|(name, bytes)| ResultEvent::File(name, bytes, None)));
    for event in b.events.take() {
        changed = true;
        match event {
            ResultEvent::File(name, bytes, group) => {
                if let Err(e) = s.open_bytes(name, bytes) {
                    s.report(format!("Couldn’t open this PDF. {e}"));
                } else if let (Some(id), Some(group)) = (s.active_tab_id(), group) {
                    s.set_tab_group(id, Some(group));
                    if s.tab_groups.iter().any(|g| g.id == group && g.collapsed) {
                        s.toggle_tab_group(group);
                    }
                }
            }
            ResultEvent::Saved(id, mark, group) => {
                if s.ack_saved(id, mark) && let Some(group) = group {
                    s.close_tab_group(group);
                }
            }
            ResultEvent::Failed(e) => s.report(e),
            ResultEvent::DriveFailed(id, saving) => {
                if id == s.document_key() {
                    s.drive_failed(saving);
                }
            }
            ResultEvent::SignFont(bytes) => s.set_sign_font(bytes),
            ResultEvent::SignImage(name, bytes) => s.set_sign_image(name, bytes),
        }
    }
    while let Some((request, group)) = s.take_group_request() {
        let saving = s.saving_request(&request);
        let sign_image = matches!(&request, Request::SignImage);
        let (kind, name, bytes) = match request {
            Request::Open => ("open", String::new(), vec![]),
            Request::Copy(text) => ("copy", text, vec![]),
            Request::External(url) => ("external", url, vec![]),
            Request::Download(name, data) => ("download", name, data),
            Request::Share(name, data) => ("share", drive::file_name(&name, "Document"), data),
            Request::Save(name, data) => ("save", drive::file_name(&name, "Document"), data),
            Request::DriveOpen => ("drive", String::new(), vec![]),
            Request::DriveSave(name, data) => ("upload", drive::file_name(&name, "Document"), data),
            Request::SignFont => {
                let events = b.events.clone();
                wasm_bindgen_futures::spawn_local(async move {
                    if let Some(bytes) = crate::web_assets::fetch_bytes("assets/DancingScript.ttf").await {
                        events.borrow_mut().push(ResultEvent::SignFont(bytes));
                    }
                    boot::wake();
                });
                continue;
            }
            Request::SignImage => ("image", String::new(), vec![]),
            Request::SignSave(id, sig) => {
                if let Err(e) = crate::store::signature_save(None, &id, &sig) {
                    s.report(format!("Couldn’t keep the signature. {e}"));
                }
                continue;
            }
            Request::SignDelete(id) => {
                crate::store::signature_remove(None, &id);
                continue;
            }
            Request::Ocr(doc) => {
                b.ocr_docs.insert(doc.id());
                b.worker.get_or_insert_with(Default::default).recognize_document(doc);
                continue;
            }
            Request::OcrCancel => {
                if let Some(ocr) = &mut b.worker {
                    if matches!(ocr.prompt(), Some(WebOcrPrompt::Downloading { .. })) {
                        ocr.stop_download();
                    } else {
                        ocr.stop_batch();
                    }
                }
                continue;
            }
            Request::OcrRetry => {
                if let Some(ocr) = &mut b.worker {
                    ocr.retry(s.document().cloned());
                }
                continue;
            }
            Request::OcrDismiss => {
                if let Some(ocr) = &mut b.worker {
                    ocr.dismiss();
                }
                continue;
            }
        };
        let (id, keys, exported, user) = match (&b.launch, kind) {
            (Some(drive::Launch::Open { files, exported, user }), "drive") => {
                (&*files[0].id, &*files[0].keys, *exported, user.as_deref().unwrap_or_default())
            }
            (Some(drive::Launch::Create { folder, keys, user }), "upload") => {
                (folder.as_deref().unwrap_or_default(), keys.as_str(), false, user.as_deref().unwrap_or_default())
            }
            _ => ("", "", false, ""),
        };
        let pending = action(kind, &name, js_sys::Uint8Array::from(bytes.as_slice()), id, keys, exported, user);
        let events = b.events.clone();
        let mark = s.revision();
        let document = s.document_key();
        wasm_bindgen_futures::spawn_local(async move {
            let event = match JsFuture::from(pending).await {
                Ok(v) if js_sys::Array::is_array(&v) => {
                    let a = js_sys::Array::from(&v);
                    let name = a.get(0).as_string().unwrap_or_default();
                    let bytes = js_sys::Uint8Array::new(&a.get(1)).to_vec();
                    if sign_image { ResultEvent::SignImage(name, bytes) } else { ResultEvent::File(name, bytes, group) }
                }
                Ok(v) if saving && v.as_bool() == Some(true) => ResultEvent::Saved(document, mark, group),
                Ok(_) => return,
                Err(_) if matches!(kind, "drive" | "upload") => ResultEvent::DriveFailed(document, saving),
                Err(e) => ResultEvent::Failed(pwa::string(&e, "message").unwrap_or_else(|| "Couldn’t complete this action. Try again.".into())),
            };
            events.borrow_mut().push(event);
            boot::wake();
        });
    }
    // Text in scans, as the desktop view recognises it: the view names the pages on screen once
    // one is a scan, so a text PDF never loads the recogniser or fetches its models.
    if let Some((doc, pages)) = s.ocr_pages() {
        b.ocr_docs.insert(doc.id());
        b.worker.get_or_insert_with(Default::default).view(doc, pages);
    }
    if let Some(ocr) = &mut b.worker {
        // Closed, or replaced by an edit (whose pages kept their words): its queued pages go.
        let open = s.document_ids();
        for id in b.ocr_docs.extract_if(|id| !open.contains(id)) {
            ocr.forget(id);
        }
        // The bridge wakes the app (`ocr::set_waker`) whenever it has news.
        let recognised = ocr.advance();
        changed |= s.ocr_recognised(&recognised);
        changed |= s.set_ocr_prompt(ocr.prompt());
    }
    if s.reading && s.serif && crate::reading::serif_gen() == 0 {
        crate::edit::text_fonts::fetch_serif();
    }
    // An IndexedDB read can install a document after the last input event.
    // Plan its first tiles in this poll; otherwise the paper stays blank until the next touch.
    changed |= b.recovery.poll(s, now, tx);
    changed |= b.recents.poll(s);
    changed | s.poll(now, tx)
}
pub fn run() {
    // The phone shares one memory limit with the canvas, Rune's textures, the
    // document and the editor. Bound the same caches as the native phone host.
    reader_core::set_display_list_budget(64 << 20);
    reader_core::set_glyph_budget(8 << 20);
    reader_core::set_default_text_index_budget(32 << 20);
    let spec = AppSpec { setup: Some(setup), poll: Some(poll), ..AppSpec::new(brand::NAME, (390., 844.), init, view) };
    rune::App::new(spec).run();
}
