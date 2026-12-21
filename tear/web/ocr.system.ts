/**
 * The browser build's text recognition (apps/desktop/assets/web/ocr/ocr-bridge.js), under tear:
 * the real bridge, the real model store, and a worker whose URL decides what each page does
 * (stand-in/ocr-worker.js), while a stand-in host serves the models and the module. Every order a
 * trial tries has to keep the promises the page makes: a text PDF fetches nothing and starts no
 * worker; a page in view finishes before a batch; a cancelled job never comes back; a worker that
 * crashes or overruns is ended and replaced; a page past the memory high-water mark ends its
 * worker; a corrupt or missing model is a typed failure you can retry; and, as the app does, a
 * scanned page downloads the models by itself (nothing to accept), while a download the person
 * cancelled stays stopped until they ask again.
 *
 *   tear/web/run.sh --test web-ocr                      # the orders it can find
 *   tear/web/run.sh --test web-ocr --plant-bug          # and what they catch
 *   tear/web/run.sh --test web-ocr --bug-name cached-spawns-a-worker
 */
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { assert, choice, test, type Choice } from "@anomaly/tear/mbt";
import { browser } from "@anomaly/tear-browser";

const repo = (path: string) => new URL("../../" + path, import.meta.url);
const read = (path: string) => readFileSync(repo(path), "utf8");

/** A tiny, valid WebAssembly module (the header and version, nothing in it). */
const WASM = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
/** The model bodies: ASCII, so a stand-in response carries them byte for byte. */
const BODIES: Record<string, string> = {
  "det.onnx": "det-onnx-weights",
  "det.yml": "det: config",
  "rec.onnx": "rec-onnx-weights",
  "rec.yml": "rec: config",
};
const sha = (text: string) => createHash("sha256").update(text).digest("hex");
const MANIFEST = [
  { use: "det", filename: "det.onnx", bytes: BODIES["det.onnx"].length, sha256: sha(BODIES["det.onnx"]) },
  { use: "det-yml", filename: "det.yml", bytes: BODIES["det.yml"].length, sha256: sha(BODIES["det.yml"]) },
  { use: "rec", filename: "rec.onnx", bytes: BODIES["rec.onnx"].length, sha256: sha(BODIES["rec.onnx"]) },
  { use: "rec-yml", filename: "rec.yml", bytes: BODIES["rec.yml"].length, sha256: sha(BODIES["rec.yml"]) },
];

/**
 * The bugs --plant-bug and --bug-name plant: one edit each to the real ocr-bridge.js. Each is a
 * mistake the bridge could plausibly have made, and one an invariant here catches.
 */
const BUGS: Record<string, { why: string; from: string; to: string }> = {
  // Checking the cache with no page to recognise must not start anything: a worker here means a
  // text PDF pays for a download it never asked for.
  "cached-spawns-a-worker": {
    why: "checkCached starts a worker instead of only looking at what is kept",
    from: "  async checkCached(pack = this.pack) {\n    try {",
    to: "  async checkCached(pack = this.pack) {\n    this.pool.listen();\n    this.pool.spawn();\n    try {",
  },
  // A worker that keeps every page's buffers is the memory high-water mark's whole point.
  "keeps-a-full-worker": {
    why: "the memory high-water mark no longer ends a worker",
    from: "        if (slot.pagesDone >= this.bridge.profile.recyclePages || this.lastMemoryBytes >= this.bridge.profile.recycleBytes) {",
    to: "        if (slot.pagesDone >= this.bridge.profile.recyclePages && this.lastMemoryBytes >= this.bridge.profile.recycleBytes) {",
  },
  // A page in view must never wait for a batch page's worker to finish.
  "in-view-waits-for-the-batch": {
    why: "a page in view no longer preempts a batch page",
    from: "  preempt(priority) {\n    if (priority > 0) return;",
    to: "  preempt(priority) {\n    return;",
  },
  // The download's Cancel is the only say the person has now that nothing asks first.
  "cancel-keeps-downloading": {
    why: "cancelDownload forgets the download without stopping it",
    from: "  cancelDownload() {\n    this.download?.abort();\n    this.download = null;\n  }",
    to: "  cancelDownload() {\n    this.download = null;\n  }",
  },
  // A cancelled job's late result must never be applied.
  "cancelled-jobs-still-return": {
    why: "a cancelled job's result is applied",
    from: "        if (job.cancelled) {\n          this.settle(slot);\n          this.finish(job, \"reject\", coded(\"cancelled\", \"cancelled\"));\n          this.pump();\n          return;\n        }",
    to: "        if (false) {\n          this.settle(slot);\n          this.finish(job, \"reject\", coded(\"cancelled\", \"cancelled\"));\n          this.pump();\n          return;\n        }",
  },
};

function bridgeFor(bug: string | null): string {
  let source = read("apps/desktop/assets/web/ocr/ocr-bridge.js");
  if (bug === null) return source;
  const plant = BUGS[bug];
  if (plant === undefined) throw new Error("there is no planted bug called " + bug + ": " + Object.keys(BUGS).join(", "));
  if (!source.includes(plant.from)) throw new Error("the bug " + bug + " no longer applies to ocr-bridge.js: " + plant.why);
  return source.replace(plant.from, plant.to);
}

/** The harness: the real bridge through a little window, so an action starts work and returns. */
const harness = `<!doctype html><meta charset="utf-8"><script type="module">
const t = {
  bridge: null,
  log: [],
  cached: null,
  prepared: false,
  prepareError: null,
  async reset(a) {
    if (t.bridge) {
      t.bridge.terminateAll();
      try { await t.bridge.clearStorage(); } catch {}
    }
    globalThis.__readerOcrWorkerUrl = "/ocr/stand-in-worker.js" + (a.scenario ? "?scenario=" + encodeURIComponent(a.scenario) : "");
    globalThis.__readerOcrProfile = a.profile || {};
    const module = await import("/ocr/ocr-bridge.js");
    t.bridge = module.createOcrBridge();
    t.log = [];
    t.cached = null;
    t.prepared = false;
    t.prepareError = null;
    return true;
  },
  async checkCached() {
    t.cached = await t.bridge.checkCached("tiny");
    t.log.push({ type: "cached", value: t.cached });
    return t.cached;
  },
  // A scanned page, as the app meets it (ocr_web.rs): the cache is checked, and models not kept
  // yet download at once, with nothing to accept.
  async scan() {
    await t.checkCached();
    if (!t.cached) t.prepare();
    return true;
  },
  cancelDownload() { t.bridge.cancelDownload(); t.log.push({ type: "cancelDownload" }); return true; },
  prepare() {
    t.prepared = false;
    t.prepareError = null;
    t.log.push({ type: "prepare" });
    t.bridge.prepare({ pack: "tiny", onProgress: ({ loaded, total }) => t.log.push({ type: "progress", loaded, total }) })
      .then(() => { t.prepared = true; t.log.push({ type: "prepared" }); },
            (error) => { t.prepareError = { code: error?.code ?? "error", message: String(error?.message ?? error) }; t.log.push({ type: "prepareFailed", code: t.prepareError.code }); });
    return true;
  },
  job(a) {
    const width = 32, height = 32;
    const rgba = new Uint8Array(width * height * 4).fill(255);
    t.log.push({ type: "queued", id: a.id, priority: a.priority });
    t.bridge.recognize({ jobId: a.id, priority: a.priority, width, height, rgba, options: {}, transform: [1, 0, 0, 1, 0, 0], kind: "page" })
      .then(() => t.log.push({ type: "result", id: a.id }),
            (error) => t.log.push({ type: "error", id: a.id, code: error?.code ?? "error" }));
    return true;
  },
  cancel(a) { t.bridge.cancelJob(a.id); t.log.push({ type: "cancelled", id: a.id }); return true; },
  cancelAll() { t.bridge.cancelAll(); return true; },
  terminate() { t.bridge.terminateAll(); t.log.push({ type: "terminated" }); return true; },
  scenario(a) {
    globalThis.__readerOcrWorkerUrl = "/ocr/stand-in-worker.js?scenario=" + encodeURIComponent(a.name);
    t.bridge.terminateAll();
    t.log.push({ type: "scenario", name: a.name });
    return true;
  },
  done() { return true; },
  view() {
    return { stats: t.bridge ? t.bridge.stats() : null, log: t.log.slice(), cached: t.cached, prepared: t.prepared, prepareError: t.prepareError, bridge: Boolean(t.bridge), download: Boolean(t.bridge?.download), wasm: t.bridge?.wasmBytes ?? null, pack: t.bridge?.preparedPack ?? null, busy: t.bridge?.pool?.slots?.filter((slot) => slot.job)?.length ?? 0 };
  },
};
window.__t = t;
</script>`;

type Mode = "zero" | "priority" | "cancel" | "crash" | "memory" | "models" | "corrupt" | "offline" | "auto";
const MODES: Mode[] = ["zero", "priority", "cancel", "crash", "memory", "models", "corrupt", "offline", "auto"];

const PROFILES: Record<Mode, Record<string, number | boolean>> = {
  zero: {},
  priority: { maxWorkers: 1, interactiveWorkers: 1, pageTimeoutFloorMs: 20_000 },
  cancel: { maxWorkers: 2, interactiveWorkers: 1, pageTimeoutFloorMs: 20_000 },
  crash: { startTimeoutMs: 4_000, pageTimeoutFloorMs: 4_000 },
  memory: { recycleBytes: 1, recyclePages: 99 },
  models: {},
  corrupt: {},
  offline: {},
  auto: {},
};

const SCENARIOS: Record<Mode, string> = {
  zero: "normal",
  priority: "stubborn-800",
  cancel: "stubborn-800",
  crash: "crash",
  memory: "memory",
  models: "models",
  corrupt: "corrupt",
  offline: "offline",
  auto: "models",
};

type Do =
  | { kind: "reset"; scenario: string; profile: Record<string, number | boolean>; mode: Mode }
  | { kind: "checkCached" }
  | { kind: "scan" }
  | { kind: "cancelDownload" }
  | { kind: "prepare" }
  | { kind: "job"; id: number; priority: number }
  | { kind: "cancel"; id: number }
  | { kind: "cancelAll" }
  | { kind: "terminate" }
  | { kind: "scenario"; name: string }
  | { kind: "done" };

interface Entry {
  type: string;
  id?: number;
  priority?: number;
  code?: string;
  name?: string;
  loaded?: number;
  total?: number;
  value?: boolean;
}

interface Stats {
  activeWorkers: number;
  spawnedCount: number;
  terminatedCount: number;
  completedJobs: number;
  cancelledJobs: number;
  crashCount: number;
  degradationLevel: number;
  lastMemoryBytes: number;
  storageTier: string;
}

interface Snap {
  stats: Stats | null;
  log: Entry[];
  cached: boolean | null;
  prepared: boolean;
  prepareError: { code: string; message: string } | null;
  bridge: boolean;
  download: boolean;
  busy: number;
}

const files: Record<string, string> = {
  "index.html": harness,
  "ocr/ocr-bridge.js": bridgeFor(null),
  "ocr/ocr-storage.js": read("apps/desktop/assets/web/ocr/ocr-storage.js").replace("%OCR_MODEL_BASE%", "https://models.invalid/"),
  "ocr/stand-in-worker.js": readFileSync(new URL("stand-in/ocr-worker.js", import.meta.url), "utf8"),
};
for (const bug of Object.keys(BUGS)) {
  files[bug + ".html"] = harness.replace("/ocr/ocr-bridge.js", "/ocr/" + bug + "-bridge.js");
  files["ocr/" + bug + "-bridge.js"] = bridgeFor(bug);
}

const page = browser<void, Do, Snap>({
  files,
  url: (ctx) => (ctx.bug === null ? "/" : "/" + ctx.bug + ".html"),
  viewport: { width: 800, height: 600 },
  initScript: (ctx) => {
    const base = ctx.urls["cdn"].replace(/\/?$/, "/");
    return (
      "globalThis.__readerOcrBase = " + JSON.stringify(base) + ";" +
      "globalThis.__readerOcrWasmUrl = " + JSON.stringify(base + "ocr_bg.wasm") + ";" +
      "globalThis.__readerOcrManifest = " + JSON.stringify(MANIFEST) + ";"
    );
  },
  act: (p, action) => p.evaluate((a) => (window as unknown as { __t: Record<string, (x: unknown) => unknown> }).__t[a.kind](a), action),
  observe: (p) => p.evaluate(() => JSON.parse(JSON.stringify((window as unknown as { __t: { view(): unknown } }).__t.view())) as Snap),
});

/** One thing the model host does with a request the page made, a wait, or one the page does. */
type Act =
  | { env: { kind: "advance"; ms: number } }
  | { cdn: { call: string; part: "file" | "wrong" | "cut" } }
  | { page: Do };

interface State {
  mode: Mode | null;
  doneModes: Mode[];
  replied: number;
  wrongServed: boolean;
  cancelSent: boolean;
  waited: boolean;
  sent: number[];
  /** auto: the person cancelled the download, then asked again (Recognise text, Try again). */
  stopped: boolean;
  asked: boolean;
}

const MODEL_MODES: Mode[] = ["models", "corrupt", "offline", "auto"];

export default test<Act, State, { page: typeof page }, ["cdn"]>({
  id: "web-ocr",
  description: "the browser build's OCR bridge: a priority pool, its limits, and what it fetches",
  maxSteps: 160,
  bug: "cached-spawns-a-worker",
  hosts: { page },
  services: ["cdn"],
  links: { page: ["cdn"] },
  state: () => ({ mode: null, doneModes: [], replied: 0, wrongServed: false, cancelSent: false, waited: false, sent: [], stopped: false, asked: false }),
  choices(w): Choice<Act>[] {
    const out: Choice<Act>[] = [];
    const snap = w.snapshots.page as Snap | undefined;
    // Every trial checks the cold state first: a text PDF pays nothing.
    if (w.state.mode === null) {
      // The cold state comes first, always: it is the promise a text PDF relies on.
      const open = MODES.filter((mode) => !w.state.doneModes.includes(mode));
      const next = open.includes("zero") ? ["zero" as Mode] : open;
      for (const mode of next) {
        out.push(choice({ page: { kind: "reset", scenario: SCENARIOS[mode], profile: PROFILES[mode], mode } }, mode === "zero" ? 8 : 4));
      }
      return out;
    }
    const mode = w.state.mode;
    const log = snap?.log ?? [];
    const has = (type: string, id?: number) => log.some((entry) => entry.type === type && (id === undefined || entry.id === id));
    const sentCount = w.state.sent.length;
    const finish = (why: boolean) => {
      if (why) out.push(choice({ page: { kind: "done" } }, 20));
    };
    if (mode === "zero") {
      if (!has("cached", undefined) && sentCount === 0) out.push(choice({ page: { kind: "checkCached" } }, 20));
      finish(has("cached", undefined));
      if (!has("cached", undefined)) out.push(choice({ env: { kind: "advance", ms: 100 } }, 4));
      return out;
    }
    if (mode === "priority") {
      if (!has("queued", 2)) out.push(choice({ page: { kind: "job", id: 2, priority: 2 } }, 12));
      else if ((snap?.busy ?? 0) === 0) {
        // The batch page must actually be running before the page in view arrives.
        out.push(choice({ env: { kind: "advance", ms: 100 } }, 12));
      } else if (!has("queued", 1)) {
        out.push(choice({ page: { kind: "job", id: 1, priority: 0 } }, 20));
        return out;
      }
      finish(has("result", 1));
    } else if (mode === "cancel") {
      if (!has("queued", 10)) {
        out.push(choice({ page: { kind: "job", id: 10, priority: 0 } }, 16));
        return out;
      }
      if (!has("cancelled", 10)) {
        // The job must be running before it is cancelled, or the worker never sees it.
        if ((snap?.busy ?? 0) === 0) {
          out.push(choice({ env: { kind: "advance", ms: 100 } }, 12));
        } else {
          out.push(choice({ page: { kind: "cancel", id: 10 } }, 16));
          return out;
        }
        // An empty queue here still needs the module fetch below answered.
        for (const call of w.calls) {
          if (call.service === "cdn" && String(call.path).endsWith("ocr_bg.wasm")) out.push(choice({ cdn: { call: call.id, part: "file" } }, 10));
        }
        return out;
      }
      // Its worker's slow reply comes later: give it the chance a real one would have.
      if (!w.state.waited) {
        out.push(choice({ env: { kind: "advance", ms: 900 } }, 20));
        return out;
      }
      finish(true);
    } else if (mode === "crash") {
      if (!has("queued", 20)) out.push(choice({ page: { kind: "job", id: 20, priority: 0 } }, 16));
      else if (has("error", 20) && !has("scenario", undefined)) out.push(choice({ page: { kind: "scenario", name: "normal" } }, 16));
      else if (has("scenario", undefined) && !has("queued", 21)) out.push(choice({ page: { kind: "job", id: 21, priority: 0 } }, 16));
      finish(has("result", 21));
    } else if (mode === "memory") {
      if (!has("queued", 30)) out.push(choice({ page: { kind: "job", id: 30, priority: 0 } }, 16));
      else if (has("result", 30) && !has("queued", 31)) out.push(choice({ page: { kind: "job", id: 31, priority: 0 } }, 16));
      finish(has("result", 31));
    } else if (mode === "auto") {
      if (!has("cached", undefined) && sentCount === 0) {
        out.push(choice({ page: { kind: "scan" } }, 20));
        return out;
      }
      // Cancelled while it comes, or not; asked again once the cancel has landed, or not yet.
      if (snap?.download && !w.state.stopped) out.push(choice({ page: { kind: "cancelDownload" } }, 6));
      if (w.state.stopped && !w.state.asked && snap?.prepareError?.code === "cancelled") out.push(choice({ page: { kind: "prepare" } }, 4));
      finish(Boolean(snap?.prepared) || (w.state.stopped && !w.state.asked && snap?.prepareError?.code === "cancelled" && w.state.waited));
    } else if (MODEL_MODES.includes(mode)) {
      if (snap?.prepareError === null && snap?.prepared === false && sentCount === 0) out.push(choice({ page: { kind: "prepare" } }, 20));
      finish(Boolean(snap?.prepared) || snap?.prepareError !== null);
    }
    // A worker's own timer only moves with the clock.
    out.push(choice({ env: { kind: "advance", ms: 300 } }, 6));
    // The module every worker compiles (not a model: the cold state never asks for it).
    for (const call of w.calls) {
      if (call.service === "cdn" && mode !== "zero" && String(call.path).endsWith("ocr_bg.wasm")) out.push(choice({ cdn: { call: call.id, part: "file" } }, 10));
    }
    // The models: the page asks, the host answers, one file at a time.
    if (MODEL_MODES.includes(mode)) {
      for (const call of w.calls) {
        if (call.service !== "cdn" || String(call.path).endsWith("ocr_bg.wasm")) continue;
        if (mode === "offline") out.push(choice({ cdn: { call: call.id, part: "cut" } }, 14));
        else if (mode === "corrupt" && !w.state.wrongServed) out.push(choice({ cdn: { call: call.id, part: "wrong" } }, 14));
        else out.push(choice({ cdn: { call: call.id, part: "file" } }, 10));
      }
    }
    return out;
  },
  act(w, action) {
    if ("env" in action) {
      if (w.state.cancelSent) w.state.waited = true;
      w.env.advance(action.env.ms);
      return;
    }
    if ("page" in action) {
      if (action.page.kind === "reset") {
        w.state.mode = action.page.mode;
        w.state.sent = [];
        w.state.wrongServed = false;
        w.state.cancelSent = false;
        w.state.waited = false;
        w.state.stopped = false;
        w.state.asked = false;
      } else if (action.page.kind === "cancelDownload") {
        w.state.stopped = true;
        w.state.cancelSent = true;
        w.state.sent.push(-1);
      } else if (action.page.kind === "prepare" && w.state.stopped) {
        w.state.asked = true;
        w.state.sent.push(-1);
      } else if (action.page.kind === "cancel") {
        w.state.cancelSent = true;
        w.state.sent.push(-1);
      } else if (action.page.kind === "done") {
        if (w.state.mode !== null && !w.state.doneModes.includes(w.state.mode)) w.state.doneModes.push(w.state.mode);
        w.state.mode = null;
        w.state.sent = [];
        return;
      } else {
        w.state.sent.push(action.page.kind === "job" ? action.page.id : -1);
      }
      w.hosts.page.send(action.page);
      return;
    }
    const { call, part } = action.cdn;
    const open = w.calls.find((entry) => entry.id === call);
    if (open === undefined) throw new Error("the model host has no request " + call + " to answer");
    const path = String(open.path);
    const name = path.split("/").pop()?.split("?")[0] ?? "";
    w.state.replied++;
    if (name.endsWith("ocr_bg.wasm")) {
      w.services.cdn.reply(call, { status: 200, text: String.fromCharCode(...WASM), headers: { "content-type": "application/wasm", "access-control-allow-origin": "*" } });
      return;
    }
    if (part === "cut") {
      w.services.cdn.reply(call, { kind: "cut" });
      return;
    }
    const label = Object.keys(BODIES).find((file) => path.endsWith("/" + file));
    const body = label === undefined ? "not a model" : BODIES[label];
    const corrupt = part === "wrong" && !w.state.wrongServed && label !== undefined;
    if (corrupt) w.state.wrongServed = true;
    w.services.cdn.reply(call, { status: 200, text: corrupt ? body.replace(/.$/, "!") : body, headers: { "content-type": "application/octet-stream", "access-control-allow-origin": "*" } });
  },
  check(w) {
    const snap = w.snapshots.page as Snap | undefined;
    if (snap === undefined || snap.stats === null) return;
    const stats = snap.stats;
    const log = snap.log;
    // Workers are either worked or ended; nothing leaks between jobs.
    assert(stats.spawnedCount - stats.terminatedCount === stats.activeWorkers, "a-worker-is-either-running-or-ended");
    // Every result belongs to a job this bridge started, and only completed ones are counted.
    const results = log.filter((entry) => entry.type === "result");
    assert(stats.completedJobs >= results.length, "counts-what-it-returned");
    const mode = w.state.mode;
    if (mode === "zero" && log.some((entry) => entry.type === "cached")) {
      assert(stats.spawnedCount === 0, "cold-state-spawns-no-worker");
      assert(w.state.replied === 0, "cold-state-fetches-nothing");
    }
    if (mode === "priority" && results.length > 0) {
      assert(results[0]?.id === 1, "the-page-in-view-finishes-first");
      assert(stats.terminatedCount >= 1, "a-batch-worker-gives-way");
    }
    if (mode === "cancel" && w.state.waited) {
      assert(!results.some((entry) => entry.id === 10), "a-cancelled-job-never-returns-a-result");
      assert(stats.completedJobs === 0, "a-cancelled-job-is-never-counted-as-complete");
      const error = log.find((entry) => entry.type === "error" && entry.id === 10);
      if (error !== undefined) {
        assert(error.code === "cancelled", "cancelled-is-typed");
        assert(stats.cancelledJobs >= 1, "counts-what-it-cancelled");
      }
    }
    if (mode === "crash") {
      const errors = log.filter((entry) => entry.type === "error");
      if (errors.length > 0) {
        assert(stats.crashCount >= 1, "counts-the-crash");
        assert(stats.terminatedCount >= 1, "ends-a-crashed-worker");
        assert(errors.some((entry) => entry.code === "retry" || entry.code === "page_failed"), "says-the-page-failed");
      }
      if (results.some((entry) => entry.id === 21)) assert(stats.completedJobs >= 1, "recovers-after-a-crash");
    }
    if (mode === "memory" && results.length > 0) {
      assert(stats.terminatedCount >= 1, "memory-high-water-ends-the-worker");
      assert(stats.lastMemoryBytes > 0, "reports-the-memory-it-used");
    }
    if (mode === "corrupt" && snap.prepareError !== null) {
      assert(snap.prepareError.code === "corrupt", "a-corrupt-model-is-typed-corrupt");
      assert(w.state.replied > 0, "a-corrupt-model-was-asked-for");
    }
    if (mode === "offline" && snap.prepareError !== null) {
      assert(snap.prepareError.code === "offline" || snap.prepareError.code === "http", "an-unreachable-model-is-offline");
      assert(w.state.replied > 0, "offline-after-a-request");
    }
    if (mode === "models" && snap.prepared) assert(w.state.replied > 0, "a-download-asks-the-host");
    if (mode === "auto" && log.some((entry) => entry.type === "cached" && entry.value === false) && !w.state.stopped) {
      assert(snap.download || snap.prepared || snap.prepareError !== null, "a-scan-downloads-the-models-by-itself");
    }
    if (mode === "auto" && w.state.stopped && !w.state.asked) {
      assert(!snap.prepared, "a-cancelled-download-stays-stopped");
      assert(!snap.download, "a-cancelled-download-is-let-go");
    }
  },
});