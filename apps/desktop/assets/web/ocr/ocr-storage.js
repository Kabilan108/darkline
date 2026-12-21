// The OCR worker's models: the catalog, a download that checks every byte against its SHA-256
// while it streams, and the three places they can be kept, best first:
//   - OPFS: one file per model under "reader-ocr-models", written through a sync access handle
//     and moved into place in one rename, so a large model is never held twice in JS memory;
//   - the Cache API: one cache per deployment path, for a worker without OPFS;
//   - memory: private browsing, where neither survives the session.
// The cache name is deliberately not "reader-app:" (apps/desktop/assets/web/sw.js deletes every
// cache under that prefix when a new build takes over).

/** Where model files live, as <base>/<sha256>/<filename>. Stamped by scripts/web.sh. */
export const DEFAULT_MODEL_BASE = "%OCR_MODEL_BASE%";

const model = (filename, bytes, sha256) => ({ filename, bytes, sha256 });
const pair = (onnx, yml) => ({ onnx, yml });

// Deterministic FP16 wire weights and YAML configs published as the ocr-models release artifact
// (exact sizes and SHA-256s; FP16 halves download bytes with 0.00% CER loss on small_rec and
// >=0.999 det IoU in rten 0.28).
const M = {
  tinyDet: model("PP-OCRv6_tiny_det-fp16.onnx", 927431, "ff8cc3111288b0b1c2c364a5c9c0f4187278a701c9874718ce6eccbc00e76a8f"),
  tinyDetYml: model("PP-OCRv6_tiny_det.yml", 883, "3ac018be6f97499a08faa3bbdeb33640968d9307f6736d152902747a9f259593"),
  tinyRec: model("PP-OCRv6_tiny_rec-fp16.onnx", 2253959, "4831ab3e84fc176b8a0839da81076a550301a7468f3c3eb3e9b3cdb8e8721cad"),
  tinyRecYml: model("PP-OCRv6_tiny_rec.yml", 55571, "66170210bad538e83fff3c4a3867e547d6bf20b50d64b20347c4b913f3034ea1"),
  smallDet: model("PP-OCRv6_small_det-fp16.onnx", 4977468, "b53dc00c618e9c77d2602b815527d9c4ac74a4916b54971e4da9643bbc8364cc"),
  smallDetYml: model("PP-OCRv6_small_det.yml", 885, "193f435274bf9f0b5f71a929bbfbcf148282df7e633b34e7c373e8f44741b516"),
  smallRec: model("PP-OCRv6_small_rec-fp16.onnx", 10624362, "3d994c22285b8dba95d3e92add80191640054e92c316bb04b6b303a562947743"),
  smallRecYml: model("PP-OCRv6_small_rec.yml", 150579, "ab078671bb49f06228eadccd34f1bb501e157f7a047095ffb943ba81512c77d1"),
  arabicRec: model("arabic_PP-OCRv5_mobile_rec-fp16.onnx", 4040757, "c02343e2bc220ef58e608eeec727479577c000734e56acbbe32c4a918c5ac4af"),
  arabicRecYml: model("arabic_PP-OCRv5_mobile_rec.yml", 6165, "21368419e6c016c31db55d316d59e11c128e1913e6e6fe10287084710043d3a6"),
  docOri: model("PP-LCNet_x1_0_doc_ori-fp16.onnx", 3413141, "552057248332dde371c3685526fa3e3376e1a6bf5d69e2a340960222f114b659"),
  docOriYml: model("PP-LCNet_x1_0_doc_ori.yml", 766, "9e195eb729a8173588cd0e8a852c8b373aa606e79e77b4ac7d8346f5426caf26"),
};

const ARABIC = ["ar", "fa", "ur", "ug", "ps", "ku", "sd"];

/** The model sets a worker can ask for: a detector, a recogniser, and what they read. */
export const MODEL_PACKS = {
  // The default (3.24 MB raw): Latin script and Chinese; no Japanese kana.
  tiny: { det: pair(M.tinyDet, M.tinyDetYml), rec: pair(M.tinyRec, M.tinyRecYml) },
  // Chinese and Japanese (11.76 MB raw): tiny detector with small recogniser.
  cjk: { det: pair(M.tinyDet, M.tinyDetYml), rec: pair(M.smallRec, M.smallRecYml) },
  // Higher accuracy (15.75 MB raw): full-size detection and recognition pair.
  small: { det: pair(M.smallDet, M.smallDetYml), rec: pair(M.smallRec, M.smallRecYml) },
  // Arabic script (+4.05 MB raw), read by its own recogniser beside the chosen pair.
  arabic: {
    det: pair(M.tinyDet, M.tinyDetYml),
    rec: pair(M.tinyRec, M.tinyRecYml),
    extra: [{ ...pair(M.arabicRec, M.arabicRecYml), languages: ARABIC }],
  },
  // Page orientation classifier (+3.41 MB raw), for pages turned 90 or 270 degrees.
  orientation: { det: pair(M.tinyDet, M.tinyDetYml), rec: pair(M.tinyRec, M.tinyRecYml), orientation: M.docOri },
};

// Always derived from this module's own URL so the main thread (checkCached) and workers
// (loadFile) agree on the exact same Cache Storage bucket name.
const SCOPE = (() => {
  try {
    return new URL("./", import.meta.url).pathname;
  } catch {
    return "/";
  }
})();
const DIR = "reader-ocr-models";
const CACHE = `reader-models:${SCOPE}:v1`;

let probed = null;
let dir = null;
const memory = new Map();

/** "opfs", "cache" or "memory", decided once; every failure (including WebKit private
 *  browsing's UnknownError) moves down a tier rather than breaking OCR. */
export function probeStorage() {
  probed ??= (async () => ((await opfsUsable()) ? "opfs" : (await cacheUsable()) ? "cache" : "memory"))();
  return probed;
}

/** The tier models are kept in. */
export function getStorageTier() {
  return probeStorage();
}

/** Seed verified model bytes into this realm's memory tier (RAM-only reuse across workers). */
export function seedMemory(entries) {
  if (!entries) return;
  const pairs = entries instanceof Map ? entries.entries() : Object.entries(entries);
  for (const [key, bytes] of pairs) {
    if (bytes instanceof Uint8Array) memory.set(key, bytes);
  }
}

/** Move down one storage tier after a real write/quota failure so subsequent files don't repeat it. */
async function downgradeStorage(from) {
  if (from === "opfs") {
    dir = null;
    const next = (await cacheUsable()) ? "cache" : "memory";
    probed = Promise.resolve(next);
    return next;
  }
  probed = Promise.resolve("memory");
  return "memory";
}

async function modelsDir() {
  if (!dir) {
    if (!globalThis.navigator?.storage?.getDirectory) throw new Error("OPFS is not available");
    const root = await globalThis.navigator.storage.getDirectory();
    dir = await root.getDirectoryHandle(DIR, { create: true });
  }
  return dir;
}

async function opfsUsable() {
  try {
    const directory = await modelsDir();
    const handle = await directory.getFileHandle("probe", { create: true });
    const access = await handle.createSyncAccessHandle();
    try {
      access.truncate(0);
      access.write(new Uint8Array([0x6f, 0x63, 0x72, 0x73]), { at: 0 });
      access.flush();
      const read = new Uint8Array(4);
      if (access.read(read, { at: 0 }) !== 4 || read[0] !== 0x6f || read[3] !== 0x73) return null;
    } finally {
      access.close();
    }
    return true;
  } catch {
    return null;
  } finally {
    try {
      await dir?.removeEntry("probe");
    } catch {}
  }
}

async function cacheUsable() {
  try {
    if (!globalThis.caches) return null;
    const cache = await globalThis.caches.open(CACHE);
    const url = cacheUrl("probe");
    await cache.put(url, new Response("ocr"));
    const hit = await cache.match(url);
    const text = hit ? await hit.text() : null;
    await cache.delete(url);
    return text === "ocr";
  } catch {
    return null;
  }
}

function cacheUrl(key) {
  return new URL(`.ocr-models/${key}`, import.meta.url).href;
}

function urlFor(file, baseUrl) {
  return `${String(baseUrl).replace(/\/?$/, "/")}${file.sha256}/${file.filename}`;
}

function clonePack(spec) {
  return {
    det: { ...spec.det },
    rec: { ...spec.rec },
    extra: (spec.extra ?? []).map((extra) => ({ ...extra })),
    orientation: spec.orientation,
  };
}

function fromFiles(files) {
  const spec = { det: {}, rec: {}, extra: [], orientation: undefined };
  const extras = new Map();
  const extraFor = (pack) => {
    if (!extras.has(pack)) extras.set(pack, { languages: [] });
    return extras.get(pack);
  };
  for (const file of files) {
    switch (file.use) {
      case "det": spec.det.onnx = file; break;
      case "det-yml": spec.det.yml = file; break;
      case "rec": spec.rec.onnx = file; break;
      case "rec-yml": spec.rec.yml = file; break;
      case "orientation": spec.orientation = file; break;
      case "extra": {
        const extra = extraFor(file.pack ?? "");
        extra.onnx = file;
        if (file.languages) extra.languages = file.languages;
        break;
      }
      case "extra-yml": extraFor(file.pack ?? "").yml = file; break;
      default: throw new Error(`unknown file use ${file.use}`);
    }
  }
  spec.extra = [...extras.values()];
  return spec;
}

function prepare(spec, baseUrl) {
  const files = [];
  const seen = new Map();
  const add = (file) => {
    if (!file) return file;
    const key = file.key ?? `${file.sha256}-${file.filename}`;
    if (seen.has(key)) return seen.get(key);
    const prepared = { ...file, key, url: file.url ?? urlFor(file, baseUrl) };
    seen.set(key, prepared);
    files.push(prepared);
    return prepared;
  };
  const det = { onnx: add(spec.det?.onnx), yml: add(spec.det?.yml) };
  const rec = { onnx: add(spec.rec?.onnx), yml: add(spec.rec?.yml) };
  if (!det.onnx || !det.yml || !rec.onnx || !rec.yml) {
    throw new Error("a model set needs a detection and a recognition model, with their YAML");
  }
  const extra = (spec.extra ?? []).map((e) => ({ onnx: add(e.onnx), yml: add(e.yml), languages: e.languages ?? [] }));
  return { det, rec, extra, orientation: spec.orientation ? add(spec.orientation) : undefined, files };
}

/** What an init message means: the files to load, with their URLs, and which is which.
 *  `files` is a flat manifest of descriptors with a "use" ("det", "det-yml", "rec", "rec-yml",
 *  "extra", "extra-yml", "orientation"), replacing the named pack for tests and FP16 overrides. */
export function resolvePack({ pack = "tiny", extraPacks = [], orientation = false, files, baseUrl = DEFAULT_MODEL_BASE } = {}) {
  let spec;
  if (files) {
    spec = fromFiles(files);
  } else {
    const named = MODEL_PACKS[pack];
    if (!named) throw new Error(`unknown model pack ${pack}`);
    spec = clonePack(named);
    for (const extra of extraPacks) {
      const extraPack = MODEL_PACKS[extra];
      if (!extraPack) throw new Error(`unknown model pack ${extra}`);
      spec.extra.push(...(extraPack.extra ?? []).map((e) => ({ ...e })));
      spec.orientation ??= extraPack.orientation;
    }
    if (orientation) spec.orientation ??= MODEL_PACKS.orientation.orientation;
  }
  return prepare(spec, baseUrl);
}

function makeHasher(create) {
  if (create) return create();
  const chunks = [];
  return {
    update(chunk) {
      chunks.push(chunk);
    },
    digestHex() {
      return new Blob(chunks).arrayBuffer().then((buf) => crypto.subtle.digest("SHA-256", buf)).then(hex);
    },
  };
}

async function hexOf(hasher) {
  // ocr_bg.wasm's Sha256Hasher finalises synchronously; crypto.subtle's digest can't.
  return typeof hasher.finalizeHex === "function" ? hasher.finalizeHex() : await hasher.digestHex();
}

function hex(buffer) {
  return [...new Uint8Array(buffer)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function join(chunks, size) {
  const bytes = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) {
    bytes.set(chunk, at);
    at += chunk.byteLength;
  }
  return bytes;
}

async function collect(stream, createHasher) {
  const hasher = makeHasher(createHasher);
  const chunks = [];
  let size = 0;
  const reader = stream.getReader();
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    hasher.update(value);
    chunks.push(value);
    size += value.byteLength;
  }
  return { bytes: join(chunks, size), hex: await hexOf(hasher), size };
}

function matches(file, { size, hex }) {
  return (!file.bytes || size === file.bytes) && (!file.sha256 || hex === file.sha256);
}

async function readMemory(file, createHasher) {
  const bytes = memory.get(file.key);
  if (!bytes) return null;
  const hasher = makeHasher(createHasher);
  hasher.update(bytes);
  return { bytes, hex: await hexOf(hasher), size: bytes.byteLength };
}

async function readCached(file, createHasher) {
  const store = await probeStorage();
  if (store === "memory") {
    return readMemory(file, createHasher);
  }
  if (store === "cache") {
    let response;
    try {
      response = await (await globalThis.caches.open(CACHE)).match(cacheUrl(file.key));
    } catch {
      return readMemory(file, createHasher);
    }
    if (response?.body) return collect(response.body, createHasher);
    return readMemory(file, createHasher);
  }
  let handle;
  try {
    handle = await (await modelsDir()).getFileHandle(file.key);
  } catch {
    return readMemory(file, createHasher);
  }
  return collect((await handle.getFile()).stream(), createHasher);
}

// Read-only size lookup: checks OPFS (getFile works on the main thread too, unlike
// createSyncAccessHandle), then Cache Storage, then memory — so main-thread checkCached() finds
// models written by a worker to OPFS without spawning a worker.
async function storedSize(file) {
  if (globalThis.navigator?.storage?.getDirectory) {
    try {
      const directory = await modelsDir();
      return (await (await directory.getFileHandle(file.key)).getFile()).size;
    } catch {}
  }
  if (globalThis.caches) {
    try {
      const hit = await (await globalThis.caches.open(CACHE)).match(cacheUrl(file.key));
      if (hit) {
        const length = Number(hit.headers.get("content-length"));
        return Number.isFinite(length) && length > 0 ? length : (await hit.blob()).size;
      }
    } catch {}
  }
  return memory.get(file.key)?.byteLength ?? null;
}

async function readBytes(key) {
  const handle = await (await modelsDir()).getFileHandle(key);
  return new Uint8Array(await (await handle.getFile()).arrayBuffer());
}

async function removeCached(file) {
  const store = await probeStorage();
  if (store === "memory") {
    memory.delete(file.key);
    return;
  }
  if (store === "cache") {
    await (await globalThis.caches.open(CACHE)).delete(cacheUrl(file.key));
    return;
  }
  await (await modelsDir()).removeEntry(file.key).catch(() => {});
}

// Writes one file to `<key>.tmp` and renames it over the final name only after the whole file
// verified, so a cut-short download or a closed tab never leaves a file that looks complete.
async function openWriter(key) {
  const directory = await modelsDir();
  const tmp = `${key}.tmp`;
  await directory.removeEntry(tmp).catch(() => {});
  const handle = await directory.getFileHandle(tmp, { create: true });
  const access = await handle.createSyncAccessHandle();
  access.truncate(0);
  let at = 0;
  const writeAll = (chunk, offset) => {
    let written = 0;
    while (written < chunk.byteLength) {
      const count = access.write(chunk.subarray(written), { at: offset + written });
      if (!count) throw new Error("the model store accepted no bytes");
      written += count;
    }
  };
  return {
    write(chunk) {
      writeAll(chunk, at);
      at += chunk.byteLength;
    },
    async commit(to) {
      access.flush();
      access.close();
      await moveIntoPlace(directory, tmp, to);
    },
    async abort() {
      try {
        access.close();
      } catch {}
      await directory.removeEntry(tmp).catch(() => {});
    },
  };
}

async function moveIntoPlace(directory, from, to) {
  await directory.removeEntry(to).catch(() => {});
  const handle = await directory.getFileHandle(from);
  if (typeof handle.move === "function") {
    try {
      await handle.move(to);
      return;
    } catch {}
  }
  // An implementation without move(): copy through a sync handle, then drop the temporary.
  const source = await handle.getFile();
  const target = await (await directory.getFileHandle(to, { create: true })).createSyncAccessHandle();
  try {
    target.truncate(0);
    const reader = source.stream().getReader();
    let at = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      let written = 0;
      while (written < value.byteLength) {
        const count = target.write(value.subarray(written), { at: at + written });
        if (!count) throw new Error("the model store accepted no bytes");
        written += count;
      }
      at += value.byteLength;
    }
    target.flush();
  } finally {
    target.close();
  }
  await directory.removeEntry(from).catch(() => {});
}

async function writeCache(key, bytes) {
  const headers = { "content-type": "application/octet-stream", "content-length": String(bytes.byteLength) };
  await (await globalThis.caches.open(CACHE)).put(cacheUrl(key), new Response(bytes, { headers }));
}

/** Whether every file is already kept, by size (a digest is checked when one is loaded). */
export async function hasFiles(files) {
  for (const file of files) {
    const size = await storedSize(file).catch(() => null);
    if (size === null || (file.bytes && size !== file.bytes)) return false;
  }
  return true;
}

/** One file: a verified cached copy, or streamed from the network into storage and verified
 *  before it commits. `onProgress(deltaBytes)` counts the bytes loaded, cached or fetched. */
export async function loadFile(file, { baseUrl = DEFAULT_MODEL_BASE, signal, onProgress, createHasher, _fallback = false } = {}) {
  const cached = await readCached(file, createHasher).catch(() => null);
  if (cached) {
    if (matches(file, cached)) {
      onProgress?.(cached.size);
      return cached.bytes;
    }
    await removeCached(file).catch(() => {});
  }
  const coded = (code, message) => Object.assign(new Error(message), { code });
  let response;
  try {
    response = await fetch(file.url ?? urlFor(file, baseUrl), { signal, credentials: "omit", cache: "default" });
  } catch (error) {
    if (error?.name === "AbortError") throw error;
    throw coded("offline", `${file.filename}: ${error?.message ?? error}`);
  }
  if (!response.ok) throw coded("http", `${file.filename}: ${response.status} ${response.statusText}`);
  if (!response.body) throw coded("http", `${file.filename}: the response has no body`);
  let store = await probeStorage();
  let writer = null;
  if (store === "opfs") {
    writer = await openWriter(file.key).catch(() => null);
    if (!writer) store = await downgradeStorage("opfs");
  }
  const chunks = writer ? null : [];
  const hasher = makeHasher(createHasher);
  let size = 0;
  let reported = 0;
  let opfsError = false;
  try {
    const reader = response.body.getReader();
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      hasher.update(value);
      if (writer) {
        try {
          writer.write(value);
        } catch (error) {
          opfsError = true;
          throw error;
        }
      } else {
        chunks.push(value);
      }
      size += value.byteLength;
      reported += value.byteLength;
      onProgress?.(value.byteLength);
    }
    const digest = await hexOf(hasher);
    if (file.bytes != null && size !== file.bytes) {
      throw coded("corrupt", `${file.filename}: expected ${file.bytes} bytes, got ${size}`);
    }
    if (file.sha256 && digest !== file.sha256) throw coded("corrupt", `${file.filename}: SHA-256 mismatch`);
    if (writer) {
      try {
        await writer.commit(file.key);
        requestPersistence();
        return await readBytes(file.key);
      } catch (error) {
        opfsError = true;
        throw error;
      }
    }
    const bytes = join(chunks, size);
    if (store === "cache") {
      try {
        await writeCache(file.key, bytes);
        requestPersistence();
      } catch {
        await downgradeStorage("cache");
        memory.set(file.key, bytes);
      }
    } else {
      memory.set(file.key, bytes);
    }
    return bytes;
  } catch (error) {
    if (writer) await writer.abort();
    if (opfsError && !_fallback && !signal?.aborted) {
      await downgradeStorage("opfs");
      let skipped = 0;
      const resumeProgress = onProgress
        ? (delta) => {
            if (skipped + delta <= reported) {
              skipped += delta;
              return;
            }
            const fresh = delta - Math.max(0, reported - skipped);
            skipped += delta;
            if (fresh > 0) onProgress(fresh);
          }
        : undefined;
      return await loadFile(file, { baseUrl, signal, onProgress: resumeProgress, createHasher, _fallback: true });
    }
    throw error;
  }
}

// Never await this: Firefox keeps the promise pending while it shows its permission prompt.
function requestPersistence() {
  try {
    globalThis.navigator?.storage?.persist?.().catch(() => {});
  } catch {}
}

/** Every file, in order, deduplicated by key. Returns a Map from key to bytes. */
export async function loadFiles(files, options = {}) {
  const out = new Map();
  for (const file of files) {
    if (out.has(file.key)) continue;
    out.set(file.key, await loadFile(file, options));
  }
  return out;
}

/** Forget every kept model, in every tier. */
export async function clearStorage() {
  memory.clear();
  try {
    await globalThis.caches?.delete(CACHE);
  } catch {}
  try {
    if (globalThis.navigator?.storage?.getDirectory) {
      const root = await globalThis.navigator.storage.getDirectory();
      await root.removeEntry(DIR, { recursive: true });
    }
  } catch {}
  dir = null;
  probed = null;
}