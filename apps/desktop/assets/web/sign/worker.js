// No document, key or credential is a URL. The only resources the worker
// reads are the app's own bundled, offline-cached module and PDF fonts.
import init, { assets, request } from "./sign.js";

async function resource(name) {
  const response = await fetch(new URL(`../assets/${name}`, import.meta.url));
  if (!response.ok) throw new Error("read");
  return new Uint8Array(await response.arrayBuffer());
}

let ready;
async function start() {
  const [, fonts, cmaps] = await Promise.all([
    init({ module_or_path: new URL("./sign_bg.wasm", import.meta.url) }),
    resource("standard-fonts.bin"),
    resource("cmaps.brotli"),
  ]);
  assets(fonts, cmaps);
}

self.onmessage = async ({ data: { job, meta, copies } }) => {
  try {
    ready ??= start();
    await ready;
    const result = request(meta, ...copies);
    self.postMessage({ job, result }, [result.buffer]);
  } catch (error) {
    // Only errors explicitly returned by the signing API may be displayed.
    self.postMessage({ job, error: typeof error === "string" ? error : "read" });
  } finally {
    for (const bytes of copies) bytes.fill(0);
  }
};
