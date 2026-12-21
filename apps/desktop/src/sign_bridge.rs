//! One isolated worker per open signing or verification session. The worker
//! owns any unlocked identity and dies with the dialog, including on tab close.
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen(inline_js = r#"
let next = 0;
const sessions = new Map();
export function openSession() {
  const id = ++next;
  sessions.set(id, { pending: new Map(), counter: 0 });
  return id;
}
export function closeSession(id) {
  const s = sessions.get(id);
  if (!s) return;
  sessions.delete(id);
  s.worker?.terminate();
  for (const pending of s.pending.values()) pending.reject("read");
  s.pending.clear();
}
export function send(id, meta, pdf, data, key, secret) {
  return new Promise((resolve, reject) => {
    const s = sessions.get(id);
    if (!s) return reject("read");
    if (!s.worker) {
      const worker = new Worker(new URL("./sign/worker.js", document.baseURI), {type: "module"});
      worker.onmessage = ({data: {job, result, error}}) => {
        const pending = s.pending.get(job);
        if (!pending) return;
        s.pending.delete(job);
        if (error) pending.reject(error);
        else pending.resolve(result);
      };
      worker.onerror = worker.onmessageerror = () => closeSession(id);
      s.worker = worker;
    }
    const job = ++s.counter;
    const copies = [pdf, data, key, secret].map(bytes => bytes.slice());
    s.pending.set(job, {resolve, reject});
    try {
      s.worker.postMessage({job, meta, copies}, copies.map(c => c.buffer));
    } catch {
      copies.forEach(bytes => bytes.fill(0));
      closeSession(id);
    }
  });
}
"#)]
extern "C" {
    #[wasm_bindgen(js_name = openSession)]
    fn open_session() -> u32;
    #[wasm_bindgen(js_name = closeSession)]
    fn close_session(id: u32);
    fn send(id: u32, meta: &str, pdf: &[u8], data: &[u8], key: &[u8], secret: &[u8]) -> js_sys::Promise;
}

pub(super) struct Session(u32);

impl Session {
    pub(super) fn new() -> Self {
        Self(open_session())
    }

    pub(super) fn id(&self) -> u32 {
        self.0
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        close_session(self.0);
    }
}

pub(super) async fn request(
    id: u32,
    meta: serde_json::Value,
    pdf: &[u8],
    data: &[u8],
    key: &[u8],
    secret: &[u8],
) -> Result<Vec<u8>, String> {
    let response = JsFuture::from(send(id, &meta.to_string(), pdf, data, key, secret))
        .await
        .map_err(|e| e.as_string().unwrap_or_else(|| "read".into()))?;
    // The worker transferred an owned Uint8Array. Constructing another JS
    // array here would copy the entire signed document before the Wasm copy.
    Ok(response.dyn_into::<js_sys::Uint8Array>().map_err(|_| "read")?.to_vec())
}
