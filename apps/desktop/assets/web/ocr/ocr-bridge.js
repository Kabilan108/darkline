// The page's side of text recognition: one model download, a pool of workers that recognise pages
// off its thread, and a scheduler that keeps the page in view ahead of a batch. Loaded only when a
// page turns out to be a scan (or the person asks for every page), so a text PDF never fetches it.
//
// Priorities: 0 is the page on screen, 1 the pages either side of it, 2 a batch, a save or a
// search. One worker serves 0 and 1; 2 may use up to maxWorkers, and a 0 that arrives while every
// worker is busy with 2 cancels the lowest one and, if it doesn't stop within 250 ms, ends it and
// starts a new one from the compiled module (~50 ms).
//
// A worker is ended after a page or after some memory: a WebAssembly module's heap never shrinks,
// so a long batch would otherwise keep every page's buffers. The next job starts a fresh one.
//
// Tests (tear/web/ocr.system.ts) drive this file with overrides, never changing the defaults:
//   __readerOcrBase, __readerOcrManifest, __readerOcrWorkerUrl, __readerOcrWasmUrl,
//   __readerOcrProfile.

import { DEFAULT_MODEL_BASE, clearStorage, getStorageTier, hasFiles, loadFiles, resolvePack, seedMemory } from "./ocr-storage.js";

const MIB = 1024 * 1024;
/** How long a P2 worker gets to stop before it is ended for a page in view. */
const PREEMPT_MS = 250;
/** A page's median time, times this, is the least a page may take before the watchdog ends it. */
const TIMEOUT_FACTOR = 4;

const now = () => (globalThis.performance?.now?.() ?? Date.now());

/** What this device can do: a phone gets one worker, smaller renders and a quicker recycle. */
export function detectProfile() {
  const navigator = globalThis.navigator ?? {};
  const ua = String(navigator.userAgent ?? "");
  const touchMac = /Macintosh/.test(ua) && (navigator.maxTouchPoints ?? 0) > 1;
  const ios = /iPhone|iPad|iPod/.test(ua) || touchMac;
  const coarse = globalThis.matchMedia?.("(pointer: coarse)")?.matches === true;
  const cores = navigator.hardwareConcurrency || 4;
  const memory = navigator.deviceMemory || 8;
  if (ios || coarse || cores <= 4 || memory <= 4) {
    return {
      mobile: true,
      maxWorkers: 1,
      interactiveWorkers: 1,
      dpi: 150,
      maxPixels: 6_000_000,
      maxSide: 3000,
      detMaxSide: 1024,
      recyclePages: 4,
      recycleBytes: 256 * MIB,
      idleMs: 60_000,
      startTimeoutMs: 25_000,
      pageTimeoutFloorMs: 60_000,
    };
  }
  return {
    mobile: false,
    maxWorkers: Math.max(2, Math.min(3, Math.floor(cores / 2))),
    interactiveWorkers: 1,
    dpi: 150,
    maxPixels: 12_000_000,
    maxSide: 4000,
    detMaxSide: 1280,
    recyclePages: 10,
    recycleBytes: 512 * MIB,
    idleMs: 45_000,
    startTimeoutMs: 20_000,
    pageTimeoutFloorMs: 30_000,
  };
}

function coded(code, message) {
  return Object.assign(new Error(message), { code });
}

function failure(error) {
  if (error?.name === "AbortError") return coded("cancelled", "cancelled");
  if (error?.code) return error;
  return coded("error", String(error?.message ?? error));
}

/** The median of up to the last 20 page times, in ms (0 before one is known). */
function median(values) {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const middle = sorted.length >> 1;
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

/** Normalize job IDs across the WASM/JS boundary so BigInt (u64) and Number keys always match. */
function normalizeJobId(id) {
  return typeof id === "bigint" ? Number(id) : id;
}

/** A copy of `rgba` whose buffer can be transferred without detaching the caller's. */
function transferable(rgba) {
  if (rgba.byteOffset === 0 && rgba.byteLength === rgba.buffer.byteLength) return rgba;
  return new Uint8Array(rgba);
}

export class OcrBridge {
  constructor(options = {}) {
    this.profile = Object.freeze({ ...detectProfile(), ...(globalThis.__readerOcrProfile ?? {}), ...(options.profile ?? {}) });
    this.pack = options.pack ?? "tiny";
    this.preparedPack = null;
    this.preparePromise = null;
    this.download = null;
    this.wasmModule = null;
    this.wasmCompiling = null;
    this.wasmBytes = null;
    this.storageTier = null;
    this.memoryModels = null;
    this.pool = new OcrPool(this);
  }

  packOptions(pack = this.pack) {
    const options = { pack, baseUrl: globalThis.__readerOcrBase ?? DEFAULT_MODEL_BASE };
    if (globalThis.__readerOcrManifest) options.files = globalThis.__readerOcrManifest;
    return options;
  }

  resolve(pack = this.pack) {
    return resolvePack(this.packOptions(pack));
  }

  workerUrl() {
    return globalThis.__readerOcrWorkerUrl ?? new URL("./ocr-worker.js", import.meta.url).href;
  }

  wasmUrl() {
    return globalThis.__readerOcrWasmUrl ?? new URL("./ocr_bg.wasm", import.meta.url).href;
  }

  /** Whether every model file is already kept, without a worker or a byte from the network. */
  async checkCached(pack = this.pack) {
    try {
      const cached = await hasFiles(this.resolve(pack).files);
      if (cached) this.preparedPack = pack;
      return cached;
    } catch {
      return false;
    } finally {
      this.storageTier ??= await getStorageTier().catch(() => null);
    }
  }

  /** Compiles ocr_bg.wasm once: every worker after the first starts from the cached module. */
  compileWasm() {
    if (this.wasmModule) return Promise.resolve(this.wasmModule);
    if (this.wasmCompiling) return this.wasmCompiling;
    this.wasmCompiling = (async () => {
      let module = null;
      try {
        const response = await fetch(this.wasmUrl(), { credentials: "same-origin" });
        if (!response.ok) throw coded("http", `ocr_bg.wasm: ${response.status} ${response.statusText}`);
        const length = Number(response.headers.get("content-length"));
        if (Number.isFinite(length) && length > 0) this.wasmBytes = length;
        const type = response.headers.get("content-type") ?? "";
        if (typeof WebAssembly.compileStreaming === "function" && /application\/wasm/.test(type)) {
          try {
            module = await WebAssembly.compileStreaming(response.clone());
          } catch {
            module = null;
          }
        }
        if (!module) {
          const bytes = await response.arrayBuffer();
          this.wasmBytes = bytes.byteLength;
          try {
            module = await WebAssembly.compile(bytes);
          } catch (error) {
            throw coded("corrupt", `ocr_bg.wasm: ${error?.message ?? error}`);
          }
        }
      } catch (error) {
        this.wasmModule = null;
        throw error?.code ? error : coded("offline", String(error?.message ?? error));
      }
      this.wasmModule = module;
      return module;
    })().finally(() => {
      this.wasmCompiling = null;
    });
    return this.wasmCompiling;
  }

  /** Fetches and checks the models once (a cached copy loads no bytes), reporting progress. The
   *  download runs in a worker of its own: that is where OPFS's synchronous files are available,
   *  so the page never holds a model twice and a slow network never blocks a frame. */
  prepare({ pack = this.pack, onProgress, signal } = {}) {
    this.pool.listen();
    if (this.preparedPack === pack) return Promise.resolve({ cached: true, loaded: 0, total: 0 });
    if (this.preparePromise) return this.preparePromise;
    const files = this.resolve(pack).files;
    const total = files.reduce((sum, file) => sum + (file.bytes ?? 0), 0);
    // Create the abort controller before WASM compilation so cancelDownload() during compileWasm()
    // aborts immediately and prevents spawning the download worker or applying a stale completion.
    const controller = new AbortController();
    let worker = null;
    const abort = () => {
      controller.abort();
      try {
        worker?.terminate();
      } catch {}
    };
    this.download = { abort };
    if (signal?.aborted) abort();
    signal?.addEventListener("abort", abort, { once: true });
    let onCompileAbort = null;
    const waitAbort = new Promise((_, reject) => {
      onCompileAbort = () => reject(coded("cancelled", "cancelled"));
      if (controller.signal.aborted) onCompileAbort();
      else controller.signal.addEventListener("abort", onCompileAbort, { once: true });
    });
    waitAbort.catch(() => {});
    const promise = (async () => {
      try {
        if (controller.signal.aborted || signal?.aborted) throw coded("cancelled", "cancelled");
        const module = await Promise.race([this.compileWasm(), waitAbort]).finally(() => {
          if (onCompileAbort) controller.signal.removeEventListener("abort", onCompileAbort);
        });
        if (controller.signal.aborted || signal?.aborted) throw coded("cancelled", "cancelled");
        worker = new Worker(this.workerUrl(), { type: "module", name: "ocr-download" });
        return await new Promise((resolve, reject) => {
          let last = 0;
          let settled = false;
          const finish = (how, value) => {
            if (settled) return;
            settled = true;
            try {
              worker?.terminate();
            } catch {}
            worker = null;
            if (how === "resolve") resolve(value);
            else reject(value);
          };
          controller.signal.addEventListener("abort", () => finish("reject", coded("cancelled", "cancelled")), { once: true });
          if (signal?.aborted || controller.signal.aborted) return finish("reject", coded("cancelled", "cancelled"));
          worker.onmessage = (event) => {
            const message = event.data;
            if (controller.signal.aborted || signal?.aborted) return finish("reject", coded("cancelled", "cancelled"));
            if (message?.type === "progress") {
              const at = now();
              if (message.loaded >= (message.total ?? total) || at - last >= 65) {
                last = at;
                onProgress?.({ loaded: message.loaded, total: message.total ?? total });
              }
            } else if (message?.type === "ready") {
              if (message.storageTier) this.storageTier = message.storageTier;
              if (message.modelBytes) {
                this.memoryModels = message.modelBytes;
                seedMemory(message.modelBytes);
              }
              this.preparedPack = pack;
              onProgress?.({ loaded: total, total });
              finish("resolve", { cached: false, loaded: total, total });
            } else if (message?.type === "error") {
              finish("reject", coded(message.code ?? "error", message.message ?? "the models did not arrive"));
            }
          };
          worker.onerror = (event) => {
            event?.preventDefault?.();
            finish("reject", coded("offline", event?.message ?? "the download worker failed"));
          };
          worker.onmessageerror = () => finish("reject", coded("corrupt", "the download worker's message could not be read"));
          const initMsg = {
            type: "init",
            id: 0,
            pack,
            baseUrl: globalThis.__readerOcrBase ?? DEFAULT_MODEL_BASE,
            wasmModule: module,
            returnModelBytes: true,
          };
          if (globalThis.__readerOcrManifest) initMsg.files = globalThis.__readerOcrManifest;
          worker.postMessage(initMsg);
        });
      } catch (error) {
        throw failure(error);
      } finally {
        signal?.removeEventListener("abort", abort);
        if (this.download?.abort === abort) this.download = null;
        try {
          worker?.terminate();
        } catch {}
        worker = null;
      }
    })().finally(() => {
      if (this.preparePromise === promise) this.preparePromise = null;
    });
    this.preparePromise = promise;
    return promise;
  }
  /** Stops a download in progress (the files that landed verified stay). */
  cancelDownload() {
    this.download?.abort();
    this.download = null;
  }

  recognize({ jobId, priority = 2, width, height, rgba, options, transform, kind = "page" }) {
    return this.pool.recognize({ jobId, priority, width, height, rgba, options, transform, kind });
  }

  cancelJob(jobId) {
    this.pool.cancelJob(jobId);
  }

  cancelAll() {
    this.pool.cancelAll();
  }

  terminateAll() {
    this.pool.terminateAll();
  }

  clearStorage() {
    this.preparedPack = null;
    this.memoryModels = null;
    return clearStorage();
  }

  stats() {
    return this.pool.stats();
  }
}

/** The workers, the queue and the priority scheduler. */
class OcrPool {
  constructor(bridge) {
    this.bridge = bridge;
    this.slots = [];
    this.queue = [];
    this.jobs = new Map();
    this.nextSlot = 1;
    this.nextJob = 1;
    this.nextMessage = 1;
    this.pageTimes = [];
    this.failures = [];
    this.initFailures = 0;
    this.degradationLevel = 0;
    this.lastMemoryBytes = 0;
    this.spawnBlockedUntil = 0;
    this.idleTimer = null;
    this.hidden = false;
    this.splitJobs = new Map();
    this.counters = { spawned: 0, terminated: 0, completed: 0, cancelled: 0, crashes: 0 };
    this.listeners = false;
  }

  listen() {
    if (this.listeners) return;
    this.listeners = true;
    globalThis.addEventListener?.("visibilitychange", () => {
      this.hidden = Boolean(globalThis.document?.hidden);
      if (this.hidden) {
        for (const job of [...this.queue]) {
          if (job.kind !== "save") this.cancelJob(job.id);
        }
        this.armIdle(10_000);
      }
    });
    globalThis.addEventListener?.("pagehide", () => this.terminateAll());
  }

  stats() {
    return {
      activeWorkers: this.slots.filter((slot) => !slot.dead).length,
      spawnedCount: this.counters.spawned,
      terminatedCount: this.counters.terminated,
      completedJobs: this.counters.completed,
      cancelledJobs: this.counters.cancelled,
      crashCount: this.counters.crashes,
      degradationLevel: this.degradationLevel,
      lastMemoryBytes: this.lastMemoryBytes,
      storageTier: this.bridge.storageTier ?? "unknown",
    };
  }

  recognize(input) {
    this.listen();
    if (this.degradationLevel >= 2 && !input.noSplit && input.height >= 256) {
      return this.recognizeSplit(input);
    }
    const job = {
      id: normalizeJobId(input.jobId ?? this.nextJob++),
      priority: Math.max(0, Math.min(2, input.priority | 0)),
      width: input.width | 0,
      height: input.height | 0,
      rgba: input.rgba,
      options: normalizeOptions(input.options),
      transform: normalizeTransform(input.transform),
      kind: input.kind ?? "page",
      seq: this.nextJob++,
      cancelled: false,
      slot: null,
      timer: null,
      preemptTimer: null,
      preempting: false,
      promise: null,
      resolve: null,
      reject: null,
    };
    if (!Number.isFinite(job.width) || !Number.isFinite(job.height) || job.width <= 0 || job.height <= 0 || !job.rgba) {
      return Promise.reject(coded("error", "a page needs a size and its pixels"));
    }
    job.promise = new Promise((resolve, reject) => {
      job.resolve = resolve;
      job.reject = reject;
    });
    this.jobs.set(job.id, job);
    this.queue.push(job);
    this.pump();
    return job.promise;
  }

  cancelJob(id) {
    id = normalizeJobId(id);
    const strips = this.splitJobs.get(id);
    if (strips) {
      this.splitJobs.delete(id);
      for (const strip of strips) this.cancelJob(strip);
      return;
    }
    const job = this.jobs.get(id);
    if (!job) return;
    this.counters.cancelled++;
    job.cancelled = true;
    this.queue = this.queue.filter((queued) => queued !== job);
    const slot = job.slot;
    if (slot) {
      try {
        slot.worker.postMessage({ type: "cancel", id: job.id });
      } catch {}
      // A worker that ignores the cancel is ended rather than left holding the slot.
      job.cancelTimer = setTimeout(() => {
        if (slot.job === job) this.terminateSlot(slot);
      }, 2_000);
    }
    this.finish(job, "reject", coded("cancelled", "cancelled"));
  }

  cancelAll() {
    for (const job of [...this.jobs.values()]) this.cancelJob(job.id);
  }

  terminateAll() {
    for (const job of [...this.jobs.values()]) {
      job.cancelled = true;
      this.finish(job, "reject", coded("cancelled", "cancelled"));
    }
    this.splitJobs.clear();
    this.queue = [];
    for (const slot of [...this.slots]) this.terminateSlot(slot);
    this.clearIdle();
  }

  revive() {
    this.spawnBlockedUntil = 0;
    this.initFailures = 0;
  }

  pump() {
    if (this.queue.length === 0) {
      this.armIdle();
      return;
    }
    this.clearIdle();
    this.queue.sort((a, b) => a.priority - b.priority || a.seq - b.seq);
    for (;;) {
      const job = this.queue[0];
      if (!job) return;
      const slot = this.slots.find((s) => s.ready && !s.dead && s.job === null);
      if (!slot) {
        const cap = job.priority <= 1 ? this.bridge.profile.interactiveWorkers : this.bridge.profile.maxWorkers;
        const live = this.slots.filter((s) => !s.dead).length;
        if (live < cap) {
          const wait = this.spawnBlockedUntil - now();
          if (wait > 0) {
            this.armRetry(wait);
          } else {
            try {
              this.spawn();
            } catch (error) {
              this.handleInitFailure(failure(error));
            }
          }
          return;
        }
        if (job.priority <= 1) this.preempt(job.priority);
        return;
      }
      this.queue.shift();
      this.assign(slot, job);
    }
  }

  /** Ends a P2 job's worker when a P0 waits for every worker: cancel first, then, after 250 ms,
   *  terminate. The ended job is rejected as preempted so the caller can ask again. */
  preempt(priority) {
    if (priority > 0) return;
    const busy = this.slots.filter((s) => !s.dead && s.job !== null);
    if (busy.length === 0) return;
    const p2 = busy.filter((s) => s.job.priority === 2 && s.job.kind !== "save").sort((a, b) => b.job.seq - a.job.seq).pop();
    if (!p2) return;
    const job = p2.job;
    if (job.preempting) return;
    job.preempting = true;
    try {
      p2.worker.postMessage({ type: "cancel", id: job.id });
    } catch {}
    job.preemptTimer = setTimeout(() => {
      if (p2.job === job && !p2.dead) {
        job.cancelled = true;
        this.finish(job, "reject", coded("preempted", "a page in view preempted this one"));
        this.terminateSlot(p2);
        this.pump();
      }
    }, PREEMPT_MS);
  }

  spawn() {
    const slot = { id: this.nextSlot++, worker: null, ready: false, job: null, pagesDone: 0, dead: false, initId: 0, watchdog: null, arm: null };
    try {
      slot.worker = new Worker(this.bridge.workerUrl(), { type: "module", name: `ocr-${slot.id}` });
    } catch (error) {
      this.spawnBlockedUntil = now() + this.backoff();
      throw failure(error);
    }
    slot.worker.onmessage = (event) => this.onMessage(slot, event.data);
    slot.worker.onerror = (event) => {
      event?.preventDefault?.();
      this.failSlot(slot, coded("crash", event?.message ?? "the worker failed"));
    };
    slot.worker.onmessageerror = () => this.failSlot(slot, coded("crash", "the worker's message could not be read"));
    this.slots.push(slot);
    this.counters.spawned++;
    this.init(slot);
    return slot;
  }

  async init(slot) {
    let module;
    try {
      module = await this.bridge.compileWasm();
    } catch (error) {
      this.failSlot(slot, failure(error));
      return;
    }
    if (slot.dead) return;
    const options = this.bridge.packOptions();
    try {
      this.bridge.resolve();
    } catch (error) {
      this.failSlot(slot, failure(error));
      return;
    }
    const id = this.nextMessage++;
    slot.initId = id;
    const initMsg = {
      type: "init",
      id,
      pack: options.pack,
      baseUrl: options.baseUrl,
      wasmModule: module,
      returnModelBytes: !this.bridge.memoryModels,
    };
    if (options.files) initMsg.files = options.files;
    if (this.bridge.memoryModels) initMsg.modelBytes = this.bridge.memoryModels;
    slot.worker.postMessage(initMsg);
    this.arm(slot, id, this.bridge.profile.startTimeoutMs, "init");
  }

  assign(slot, job) {
    slot.job = job;
    job.slot = slot;
    job.started = now();
    const budget = this.budgetFor();
    job.timer = setTimeout(() => this.timeout(slot, job), budget);
    const options = { ...job.options };
    if (this.degradationLevel >= 1) {
      options.detect_max_side = Math.min(options.detect_max_side ?? 1024, 1024);
    }
    const bytes = transferable(job.rgba);
    job.rgba = null;
    try {
      slot.worker.postMessage(
        { type: "recognize", id: job.id, width: job.width, height: job.height, rgba: bytes, options, transform: job.transform },
        [bytes.buffer],
      );
    } catch (error) {
      this.failSlot(slot, failure(error));
    }
  }

  onMessage(slot, message) {
    if (!message || slot.dead) return;
    const job = slot.job;
    switch (message.type) {
      case "ready":
        if (message.id !== slot.initId) return;
        this.clearArm(slot);
        this.initFailures = 0;
        if (message.storageTier) this.bridge.storageTier = message.storageTier;
        if (message.modelBytes && !this.bridge.memoryModels) {
          this.bridge.memoryModels = message.modelBytes;
          seedMemory(message.modelBytes);
        }
        slot.ready = true;
        this.pump();
        return;
      case "progress":
        return;
      case "cancelled":
        if (!job || message.id !== job.id) return;
        this.clearArm(slot);
        this.settle(slot);
        if (job.cancelled) this.finish(job, "reject", coded("cancelled", "cancelled"));
        else this.finish(job, "reject", coded("preempted", "the worker stopped this page"));
        this.pump();
        return;
      case "result":
        if (!job || message.id !== job.id) return;
        this.clearArm(slot);
        if (job.cancelled) {
          this.settle(slot);
          this.finish(job, "reject", coded("cancelled", "cancelled"));
          this.pump();
          return;
        }
        this.counters.completed++;
        this.failures = [];
        this.degradationLevel = 0;
        this.spawnBlockedUntil = 0;
        this.pageTimes.push(now() - job.started);
        if (this.pageTimes.length > 20) this.pageTimes.shift();
        this.lastMemoryBytes = Number(message.memoryBytes ?? 0);
        slot.pagesDone++;
        this.settle(slot);
        this.finish(job, "resolve", { json: message.json, memoryBytes: this.lastMemoryBytes });
        if (slot.pagesDone >= this.bridge.profile.recyclePages || this.lastMemoryBytes >= this.bridge.profile.recycleBytes) {
          this.terminateSlot(slot);
        }
        this.pump();
        return;
      case "error": {
        const error = coded(message.code ?? "error", message.message ?? "the worker failed");
        if (!job || message.id !== job.id) {
          this.settle(slot);
          this.failSlot(slot, error);
          return;
        }
        this.clearArm(slot);
        this.settle(slot);
        this.recordFailure();
        if (job.cancelled) this.finish(job, "reject", coded("cancelled", "cancelled"));
        else this.finish(job, "reject", this.degraded(error));
        this.pump();
        return;
      }
      default:
        return;
    }
  }

  budgetFor() {
    return Math.max(this.bridge.profile.pageTimeoutFloorMs, TIMEOUT_FACTOR * median(this.pageTimes));
  }

  settle(slot) {
    if (slot.job) {
      if (slot.job.timer) clearTimeout(slot.job.timer);
      if (slot.job.preemptTimer) clearTimeout(slot.job.preemptTimer);
      if (slot.job.cancelTimer) clearTimeout(slot.job.cancelTimer);
      slot.job.timer = null;
      slot.job.slot = null;
      slot.job = null;
    }
  }

  finish(job, how, value) {
    if (job.done) return;
    job.done = true;
    if (job.timer) clearTimeout(job.timer);
    if (job.preemptTimer) clearTimeout(job.preemptTimer);
    if (job.cancelTimer) clearTimeout(job.cancelTimer);
    job.timer = null;
    job.rgba = null;
    this.jobs.delete(job.id);
    if (how === "resolve") job.resolve(value);
    else job.reject(value);
  }

  /** L2: two half pages with 64 px of overlap, their words in page space merged back into one. */
  async recognizeSplit(input) {
    const width = input.width;
    const split = Math.floor(input.height / 2);
    const overlap = Math.min(64, split);
    const topHeight = Math.min(input.height, split + overlap);
    const bottomY = Math.max(0, split - overlap);
    const bottomHeight = input.height - bottomY;
    const base = normalizeJobId(input.jobId);
    const topId = base + "#top";
    const bottomId = base + "#bottom";
    this.splitJobs.set(base, [topId, bottomId]);
    const common = { ...input, noSplit: true };
    const top = this.recognize({ ...common, jobId: topId, height: topHeight, rgba: input.rgba.subarray(0, topHeight * width * 4), transform: shifted(input.transform, 0) });
    const bottom = this.recognize({ ...common, jobId: bottomId, height: bottomHeight, rgba: input.rgba.subarray(bottomY * width * 4), transform: shifted(input.transform, bottomY) });
    try {
      const [a, b] = await Promise.all([top, bottom]);
      return mergeLayers(a, b, split, input);
    } finally {
      this.splitJobs.delete(base);
    }
  }

  timeout(slot, job) {
    if (slot.dead || slot.job !== job) return;
    this.counters.crashes++;
    this.recordFailure();
    job.timer = null;
    this.finish(job, "reject", this.degraded(coded("timeout", "a page took too long")));
    this.terminateSlot(slot);
    this.pump();
  }

  failSlot(slot, error) {
    if (slot.dead) return;
    const duringInit = !slot.ready && !slot.job;
    this.counters.crashes++;
    const job = slot.job;
    this.settle(slot);
    if (job) this.finish(job, "reject", this.degraded(error));
    this.terminateSlot(slot);
    if (duringInit) {
      this.handleInitFailure(error);
      return;
    }
    this.recordFailure();
    this.pump();
  }

  /** Cap consecutive worker startup failures so queued jobs reject cleanly instead of looping forever. */
  handleInitFailure(error) {
    this.initFailures++;
    const maxAttempts = this.bridge.profile.maxInitFailures ?? 3;
    if (this.initFailures >= maxAttempts) {
      if (this.retryTimer) {
        clearTimeout(this.retryTimer);
        this.retryTimer = null;
      }
      this.spawnBlockedUntil = 0;
      this.initFailures = 0;
      const err = coded("page_failed", error?.message ?? "the worker could not start");
      for (const queued of this.queue.splice(0)) {
        this.finish(queued, "reject", err);
      }
      return;
    }
    this.recordFailure();
    this.pump();
  }

  /** L0 default, L1 a smaller detector, L2 half pages, L3 give up on this page for now. */
  recordFailure() {
    const at = now();
    this.failures = this.failures.filter((t) => at - t < 300_000);
    this.failures.push(at);
    this.degradationLevel = Math.min(3, this.failures.length);
    const wait = this.backoff();
    this.spawnBlockedUntil = now() + wait;
    this.armRetry(wait);
  }

  armRetry(ms) {
    if (this.retryTimer) clearTimeout(this.retryTimer);
    this.retryTimer = setTimeout(() => {
      this.retryTimer = null;
      this.pump();
    }, Math.max(1, ms));
  }

  degraded(error) {
    if (this.degradationLevel >= 3) return coded("page_failed", error.message ?? "the page could not be read");
    return coded("retry", error.message ?? "the page failed once");
  }

  backoff() {
    return Math.min(30_000, 250 * 2 ** Math.max(0, this.failures.length - 1) + Math.random() * 250);
  }

  terminateSlot(slot) {
    if (slot.dead) return;
    slot.dead = true;
    this.slots = this.slots.filter((s) => s !== slot);
    if (slot.job) {
      if (slot.job.timer) clearTimeout(slot.job.timer);
      if (slot.job.preemptTimer) clearTimeout(slot.job.preemptTimer);
      if (slot.job.cancelTimer) clearTimeout(slot.job.cancelTimer);
      slot.job.slot = null;
      slot.job = null;
    }
    try {
      slot.worker.terminate();
    } catch {}
    this.counters.terminated++;
    this.armIdle();
  }

  arm(slot, id, ms, kind) {
    this.clearArm(slot);
    slot.arm = { id, kind };
    slot.watchdog = setTimeout(() => {
      if (slot.dead) return;
      if (kind === "init" && slot.initId === id && !slot.ready) {
        this.failSlot(slot, coded("crash", "the worker did not start"));
      }
    }, ms);
  }

  clearArm(slot) {
    if (slot.watchdog) clearTimeout(slot.watchdog);
    slot.watchdog = null;
    slot.arm = null;
  }

  armIdle(ms) {
    if (this.idleTimer) clearTimeout(this.idleTimer);
    if (this.slots.length === 0) return;
    const wait = ms ?? (this.hidden ? 10_000 : this.bridge.profile.idleMs);
    this.idleTimer = setTimeout(() => {
      this.idleTimer = null;
      if (this.queue.length > 0 || this.slots.some((s) => s.job !== null)) return;
      for (const slot of [...this.slots]) this.terminateSlot(slot);
    }, wait);
  }

  clearIdle() {
    if (this.idleTimer) clearTimeout(this.idleTimer);
    this.idleTimer = null;
  }
}

/** A transform for a strip that starts at pixel row `dy` of the image. */
function shifted(transform, dy) {
  if (!Array.isArray(transform) || transform.length !== 6) return transform;
  const [a, b, c, d, e, f] = transform;
  return [a, b, c, d, e + c * dy, f + d * dy];
}

function blockCenterY(block) {
  const quad = block?.quad;
  if (!Array.isArray(quad) || quad.length < 4) return 0;
  return (Number(quad[0]?.[1] ?? 0) + Number(quad[3]?.[1] ?? 0)) / 2;
}

/** Two strips' layers as one page: the top's blocks above the split, the bottom's below it. */
function mergeLayers(top, bottom, split, input) {
  const a = JSON.parse(top.json);
  const b = JSON.parse(bottom.json);
  const splitY = Array.isArray(input.transform) && input.transform.length === 6
    ? input.transform[3] * split + input.transform[5]
    : split;
  const blocks = [...(a.blocks ?? []).filter((block) => blockCenterY(block) < splitY), ...(b.blocks ?? []).filter((block) => blockCenterY(block) >= splitY)];
  blocks.sort((x, y) => blockCenterY(x) - blockCenterY(y));
  const merged = { ...a, width: input.width, height: input.height, blocks };
  if (input.transform) merged.transform = input.transform;
  return { json: JSON.stringify(merged), memoryBytes: Math.max(top.memoryBytes ?? 0, bottom.memoryBytes ?? 0) };
}

function normalizeOptions(options) {
  if (!options) return {};
  if (typeof options === "string") {
    try {
      return JSON.parse(options);
    } catch {
      return {};
    }
  }
  return typeof options === "object" ? { ...options } : {};
}

function normalizeTransform(transform) {
  if (!transform) return undefined;
  if (typeof transform === "string") {
    try {
      return JSON.parse(transform);
    } catch {
      return undefined;
    }
  }
  return transform;
}

/** A fresh controller for one test run (tear/web/ocr.system.ts), or a page's singleton. */
export function createOcrBridge(options) {
  return new OcrBridge(options);
}

globalThis.__readerOcr ??= createOcrBridge();