// tear/web/run.sh --test web-sign [--plant-bug]
// Set READER_SIGN_WEB to a built web directory to use its Wasm and fonts.
import { readFileSync } from "node:fs";
import { assert, choice, test, type Choice } from "@anomaly/tear/mbt";
import { browser } from "@anomaly/tear-browser";

const read = (path: string) => readFileSync(new URL("../../apps/desktop/" + path, import.meta.url), "utf8");
const bridge = /#\[wasm_bindgen\(inline_js = r#"([\s\S]*?)"#\)\]/.exec(read("src/sign_bridge.rs"))?.[1];
if (!bridge) throw new Error("missing inline signing bridge");
const cancel = 'for (const pending of s.pending.values()) pending.reject("read");';
if (!bridge.includes(cancel)) throw new Error("the pending-on-close bug no longer applies");

// The two calls an empty session can make without a certificate: verify an unsigned
// document, and try to sign with an identity it hasn't loaded.
const standIn = `
export default function init() {}
export function assets() {}
export function request(meta, pdf) {
  const {op} = JSON.parse(meta);
  if (op === "sign") throw "credentials";
  if (op !== "verify" || !new TextDecoder().decode(pdf).startsWith("%PDF-")) throw "read";
  return new TextEncoder().encode("[]");
}`;

// A one-page, unsigned PDF, including its cross-reference table.
function unsigned() {
  let pdf = "%PDF-1.4\n";
  let xref = "xref\n0 4\n0000000000 65535 f \n";
  for (const [i, body] of [
    "/Type /Catalog /Pages 2 0 R",
    "/Type /Pages /Kids [3 0 R] /Count 1",
    "/Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources <<>>",
  ].entries()) {
    xref += String(pdf.length).padStart(10, "0") + " 00000 n \n";
    pdf += `${i + 1} 0 obj\n<<${body}>>\nendobj\n`;
  }
  return pdf + xref + `trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n${pdf.length}\n%%EOF\n`;
}

const harness = `<!doctype html><script type="module">
import { openSession, closeSession, send } from "./bridge.js";
const workers = [], ids = [], results = [];
const pdf = new TextEncoder().encode(${JSON.stringify(unsigned())});
const empty = new Uint8Array();
const verify = {op: "verify"};
const sign = {op: "sign", fingerprint: "missing", details: false, reason: "", location: ""};

// Run the actual module worker. Hold its replies just before the bridge sees
// them, so tear can deliver them in any order, even after a dialog closes.
window.Worker = class extends Worker {
  held = new Map();
  ended = false;
  constructor(...args) {
    super(...args);
    workers.push(this);
  }
  postMessage(...args) {
    if (!this.receive) {
      this.receive = this.onmessage;
      this.onmessage = e => this.held.set(e.data.job, () => this.receive(e));
    }
    super.postMessage(...args);
  }
  terminate() {
    this.ended = true;
    super.terminate();
  }
};

function request(slot, index, meta) {
  results[slot][index] = null;
  send(ids[slot], JSON.stringify(meta), pdf, empty, empty, empty).then(
    bytes => results[slot][index] = new TextDecoder().decode(bytes),
    error => results[slot][index] = error,
  );
}
function start(slot) {
  results[slot] = [];
  // Both workers number their jobs from one. Give matching jobs different outcomes.
  const calls = slot === 1 ? [sign, verify] : [verify, sign];
  calls.forEach((meta, index) => request(slot, index, meta));
}
window.trial = {
  act({kind, slot, cause, job}) {
    if (kind === "open") ids.push(openSession(), openSession());
    if (kind === "start") { start(0); start(1); }
    if (kind === "reset") {
      if (cause === "close") closeSession(ids[slot]);
      else workers[slot][cause](new Event(cause.slice(2)));
      request(slot, 2, verify);
      ids.push(openSession());
      start(2);
    }
    if (kind === "deliver") workers[slot].held.get(job)();
    if (kind === "close") ids.forEach(closeSession);
  },
  view() { return { ended: workers.map(w => w.ended), results }; },
};
</script>`;

type Act =
  | { kind: "open" | "start" | "close" }
  | { kind: "reset"; slot: number; cause: "close" | "onerror" | "onmessageerror" }
  | { kind: "deliver"; slot: number; job: number };

interface Snap {
  ended: boolean[];
  results: (string | null)[][];
}
interface Trial {
  act(a: Act): void;
  view(): Snap;
}

const page = browser<void, Act, Snap>({
  dir: process.env.READER_SIGN_WEB,
  files: {
    "index.html": harness,
    "pending-on-close.html": harness.replace("./bridge.js", "./broken.js"),
    "bridge.js": bridge,
    "broken.js": bridge.replace(cancel, ""),
    "sign/worker.js": read("assets/web/sign/worker.js"),
    ...(!process.env.READER_SIGN_WEB && {
      "sign/sign.js": standIn,
      "assets/standard-fonts.bin": "fonts",
      "assets/cmaps.brotli": "cmaps",
    }),
  },
  url: ctx => ctx.bug === null ? "/" : "/" + ctx.bug + ".html",
  act: (p, action) => p.evaluate(a => (window as unknown as { trial: Trial }).trial.act(a), action),
  observe: p => p.evaluate(() => (window as unknown as { trial: Trial }).trial.view()),
});

interface State {
  opened: boolean;
  reset: number | null;
  delivered: boolean[][];
  closed: boolean;
}

const step = (page: Act) => choice({ page });

export default test<{ page: Act }, State, { page: typeof page }>({
  id: "web-sign",
  description: "certificate workers belong to one dialog and each reply to one request",
  bug: "pending-on-close",
  hosts: { page },
  maxSteps: 10,
  state: () => ({ opened: false, reset: null, delivered: [], closed: false }),
  choices({ state }) {
    if (!state.opened) return [step({ kind: "open" })];
    if (!state.delivered.length) return [step({ kind: "start" })];
    const out: Choice<{ page: Act }>[] = [];
    if (state.reset === null) {
      for (const slot of [0, 1]) {
        for (const cause of ["close", "onerror", "onmessageerror"] as const) {
          out.push(step({ kind: "reset", slot, cause }));
        }
      }
      return out;
    }
    for (const [slot, jobs] of state.delivered.entries()) {
      for (const [index, done] of jobs.entries()) {
        if (!done) out.push(step({ kind: "deliver", slot, job: index + 1 }));
      }
    }
    if (!out.length && !state.closed) out.push(step({ kind: "close" }));
    return out;
  },
  act({ state, hosts }, { page: action }) {
    if (action.kind === "open") state.opened = true;
    if (action.kind === "start") state.delivered.push([false, false], [false, false]);
    if (action.kind === "reset") {
      state.reset = action.slot;
      state.delivered.push([false, false]);
    }
    if (action.kind === "deliver") state.delivered[action.slot][action.job - 1] = true;
    if (action.kind === "close") state.closed = true;
    hosts.page.send(action);
  },
  check({ state, snapshots }) {
    const snap = snapshots.page as Snap;
    assert(snap.ended.length === state.delivered.length, "one-lazy-worker-per-session");
    for (const [slot, jobs] of state.delivered.entries()) {
      const reset = slot === state.reset;
      assert(snap.ended[slot] === (reset || state.closed), "only-ended-sessions-lose-their-worker");
      const results = snap.results[slot];
      if (reset) {
        assert(results[0] === "read" && results[1] === "read", "closing-rejects-all-pending-requests");
        assert(results[2] === "read", "closed-session-cannot-restart");
      } else {
        const expected = slot === 1 ? ["credentials", "[]"] : ["[]", "credentials"];
        for (const [index, done] of jobs.entries()) {
          assert(results[index] === (done ? expected[index] : null), "reply-reaches-only-its-own-request");
        }
      }
    }
  },
});
