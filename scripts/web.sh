#!/usr/bin/env bash
# The browser build: the desktop app through Rune's web target, with what a browser can't do
# turned off (apps/desktop/Cargo.toml's features: --no-default-features). Runs Rune's own build
# script from the revision the app pins, so the two never drift. A static folder, served as is.
#   scripts/web.sh                 # release, into target/web
#   scripts/web.sh --dev --out D   # Rune's web-build.sh options pass through
#   scripts/web.sh --opt           # smallest wasm: what the site deploys
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
# Calling the toolchain's own cargo directly skips rustup's proxy, so keep rustup's shims ahead
# of any system/Homebrew rustc and pin RUSTUP_TOOLCHAIN from rust-toolchain.toml for every cargo
# and rustc invocation (including web-build.sh, brand.sh, sccache, and host/registry crates built
# outside the repo where rust-toolchain.toml can't reach).
cargo_bin="${CARGO_HOME:-$HOME/.cargo}/bin"
[[ -x "$cargo_bin/cargo" ]] && export PATH="$cargo_bin:$PATH"
if [[ -z ${RUSTUP_TOOLCHAIN:-} ]] && toolchain=$(rustup show active-toolchain 2>/dev/null); then
  export RUSTUP_TOOLCHAIN=${toolchain%% *}
fi
cargo=${CARGO:-$(rustup which cargo 2>/dev/null || command -v cargo)}
manifest=$("$cargo" metadata --format-version 1 | python3 -c 'import json,sys; print(next(p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"] == "rune"))')
rune=$(dirname "$(dirname "$(dirname "$manifest")")")
out=target/web given=false watch=false dev=false opt=false names=false
args=()
while (($#)); do
  case $1 in
    --out) out=${2:?--out needs a directory}; given=true; args+=(--out "$2"); shift 2 ;;
    --watch) watch=true; args+=(--watch); shift ;;
    --dev) dev=true; args+=(--dev); shift ;;
    --names) names=true; args+=(--names); shift ;;
    # wasm-opt runs below instead of inside web-build.sh, which calls it without
    # --enable-exception-handling: wasm-bindgen 0.2.130 writes a `try_table` into its glue, and
    # wasm-opt refuses to validate a module using a feature it wasn't told about.
    --opt) opt=true; shift ;;
    *) args+=("$1"); shift ;;
  esac
done
$given || args+=(--out "$out")
build=(bash "$rune/scripts/web-build.sh" reader-desktop --no-default-features)
# --watch rebuilds until stopped, so its page stays Rune's own: no icon, titled Rune, and no fonts
# for editing page text to fall back to.
$watch && exec "${build[@]}" "${args[@]}"
# The page is this script's (apps/desktop/assets/web): the loading screen, the title and the icons.
build+=(--no-html)
# Keep the main download small. Use Rune's size preset for the optimized build, but let
# the pinned Binaryen below do the only wasm-opt pass, with exception handling enabled.
if $opt && ! $dev; then
  build+=(--size --opt-level none)
fi
$dev || export CARGO_PROFILE_RELEASE_LTO=${CARGO_PROFILE_RELEASE_LTO:-fat}
# Psychoscript budgets the native stack a compile may use at 16 KiB a nesting level in a build with
# debug assertions, and 1 KiB without, against 512 KiB; a wasm32 build has no thread to compile on.
# The PDF prelude's bound is 66 levels, so a `--dev` wasm build (assertions on) would refuse it and
# every document script would say so. No assertions for this profile (release's setting); the dev
# build stays unoptimized, which is what makes it fast.
$dev && export CARGO_PROFILE_WEB_DEV_DEBUG_ASSERTIONS=false
"${build[@]}" "${args[@]}"
if $opt; then
  # The pinned binaryen (scripts/install-binaryen.sh), not whatever wasm-opt is on PATH: an older
  # one doesn't know the features this module uses and refuses it. Set WASM_OPT to choose one.
  wasm_opt=${WASM_OPT:-$(bash scripts/install-binaryen.sh)/wasm-opt}
  keep=()
  $names && keep=(-g)
  # --converge repeats -Oz until a pass changes nothing: on this module that is ~29 KB less, at
  # about half a minute.
  flags=(--enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types
    --enable-exception-handling --enable-multivalue --enable-mutable-globals)
  "$wasm_opt" -Oz --converge ${keep[@]+"${keep[@]}"} "${flags[@]}" "$out/app_bg.wasm" -o "$out/app_bg.wasm.opt"
  # Stream the code and the initial memory image in parallel. Rust's wasm32 stack occupies
  # the first MiB. Extract only after --converge: running the pass twice loses the data.
  "$wasm_opt" ${keep[@]+"${keep[@]}"} "${flags[@]}" "$out/app_bg.wasm.opt" -o "$out/app_bg.wasm" \
    --separate-data-segments="$out/app.data" --pass-arg=separate-data-segments-global-base@1048576
  rm "$out/app_bg.wasm.opt"
fi
# The app's name and icon on the tab and the home screen, and the loading screen's own icon inline
# so it is there on the first frame (apps/desktop/assets/icon); what installs it (the manifest, its
# icons, the service worker and pwa.js beside it).
ROOT=$PWD
. scripts/brand.sh
icons=apps/desktop/assets/icon/png
web=apps/desktop/assets/web
# The browser OCR engine: a module of its own (crates/ocr-wasm), fetched only when text
# recognition is asked for, so app_bg.wasm carries neither OCR nor models. SIMD128 makes rten's
# GEMM 26-34x faster than without it, and the ocr-wasm profile gives it full optimisation; never
# relaxed-simd, which a browser may not implement.
ocr_profile=ocr-wasm
ocr_dir=$ocr_profile
if $dev; then
  ocr_profile=dev
  # cargo's dev profile lands in debug/, not dev/.
  ocr_dir=debug
fi
mkdir -p "$out/ocr"
RUSTFLAGS="-C target-feature=+simd128" "$cargo" build -p reader-ocr-wasm --target wasm32-unknown-unknown --profile "$ocr_profile"
bindgen=(--target web --out-dir "$out/ocr" --out-name ocr --no-typescript)
$dev || $names || bindgen+=(--remove-name-section)
wasm-bindgen "${bindgen[@]}" "$TARGET/wasm32-unknown-unknown/$ocr_dir/reader_ocr_wasm.wasm"
if $opt; then
  "$wasm_opt" -O3 ${keep[@]+"${keep[@]}"} --enable-simd --enable-bulk-memory \
    --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types \
    --enable-exception-handling --enable-multivalue --enable-mutable-globals \
    "$out/ocr/ocr_bg.wasm" -o "$out/ocr/ocr_bg.wasm.opt"
  # wasm-bindgen's own output is kept when wasm-opt makes it bigger.
  if [ "$(wc -c < "$out/ocr/ocr_bg.wasm.opt")" -lt "$(wc -c < "$out/ocr/ocr_bg.wasm")" ]; then
    mv "$out/ocr/ocr_bg.wasm.opt" "$out/ocr/ocr_bg.wasm"
  else
    rm "$out/ocr/ocr_bg.wasm.opt"
  fi
fi
# The worker and its model store beside the module, with the release service models are fetched
# from (the app's name comes from brand.sh, never written here).
sed "s|%OCR_MODEL_BASE%|https://anoma.ly/release/$LOWER/files/|g" \
  "$web/ocr/ocr-storage.js" > "$out/ocr/ocr-storage.js"
cp "$web/ocr/ocr-worker.js" "$web/ocr/ocr-bridge.js" "$out/ocr/"
# Local plugin engine: a separate module loaded only inside one dedicated Web Worker per enabled
# plugin (crates/plugins-wasm), so app_bg.wasm carries neither the plugin VM nor its shader
# compiler. The worker's linear memory is capped at 64 MiB at link time so one plugin cannot
# exhaust the tab; a worker is retired on fault or timeout and the next enable builds a fresh one.
plugins_profile=plugins-wasm
plugins_dir=$plugins_profile
if $dev; then
  plugins_profile=dev
  plugins_dir=debug
fi
mkdir -p "$out/plugins"
# As above for web-dev, use the release compiler's stack accounting in the worker.
CARGO_PROFILE_DEV_DEBUG_ASSERTIONS=false RUSTFLAGS="-C link-arg=--max-memory=67108864" "$cargo" build -p reader-plugins-wasm --target wasm32-unknown-unknown --profile "$plugins_profile"
bindgen=(--target web --out-dir "$out/plugins" --out-name plugins --no-typescript)
$dev || $names || bindgen+=(--remove-name-section)
wasm-bindgen "${bindgen[@]}" "$TARGET/wasm32-unknown-unknown/$plugins_dir/reader_plugins_wasm.wasm"
if $opt; then
  "$wasm_opt" -O3 ${keep[@]+"${keep[@]}"} --enable-bulk-memory \
    --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types \
    --enable-exception-handling --enable-multivalue --enable-mutable-globals \
    "$out/plugins/plugins_bg.wasm" -o "$out/plugins/plugins_bg.wasm.opt"
  if [ "$(wc -c < "$out/plugins/plugins_bg.wasm.opt")" -lt "$(wc -c < "$out/plugins/plugins_bg.wasm")" ]; then
    mv "$out/plugins/plugins_bg.wasm.opt" "$out/plugins/plugins_bg.wasm"
  else
    rm "$out/plugins/plugins_bg.wasm.opt"
  fi
fi
cp "$web/plugins/"* "$out/plugins/"
# Certificate parsing, authorization and signing must not block the page thread.
# The worker and its module are included in the same offline precache as the UI.
mkdir -p "$out/sign"
"$cargo" build -p reader-sign-wasm --target wasm32-unknown-unknown --profile "$plugins_profile"
bindgen=(--target web --out-dir "$out/sign" --out-name sign --no-typescript)
$dev || $names || bindgen+=(--remove-name-section)
wasm-bindgen "${bindgen[@]}" "$TARGET/wasm32-unknown-unknown/$plugins_dir/reader_sign_wasm.wasm"
if $opt; then
  "$wasm_opt" -Oz "${flags[@]}" ${keep[@]+"${keep[@]}"} "$out/sign/sign_bg.wasm" -o "$out/sign/sign_bg.wasm.opt"
  mv "$out/sign/sign_bg.wasm.opt" "$out/sign/sign_bg.wasm"
fi
cp "$web/sign/worker.js" "$out/sign/"
cp apps/desktop/assets/icon/favicon.svg "$icons/icon-16.png" "$icons/icon-32.png" "$icons/apple-touch-icon.png" \
  "$icons/icon-192.png" "$icons/icon-512.png" "$icons/icon-maskable-192.png" "$icons/icon-maskable-512.png" "$out/"
cp "$web/boot.js" "$web/notice.js" "$web/pwa.js" "$web/drive.js" "$out/"
# The fonts an edit of page text falls back to, which the browser build fetches after its first
# page rather than carry in app_bg.wasm (crates/ops/src/edit/chain.rs), with their licences.
mkdir -p "$out/fonts"
cp crates/ops/fonts/*.ttf.z crates/ops/fonts/LICENSE-*.txt "$out/fonts/"
# The app's other files, fetched beside app_bg.wasm instead of carried in it (src/web_assets.rs
# installs them): the interface's non-English words, which the page starts fetching first; the
# fourteen standard fonts a PDF may rely on, packed in `StandardFont`'s order (vendor/hayro-font);
# the cmaps of a CJK PDF without its own; and the script face typed signatures use.
"$cargo" run --quiet -p reader-i18n --example web_locales -- "$out/locales"
mkdir -p "$out/assets"
cp vendor/hayro-cmap/assets/cmaps.brotli "$out/assets/cmaps.brotli"
cp vendor/hayro-cmap/assets/LICENSE.txt "$out/assets/LICENSE-cmaps.txt"
cp vendor/hayro-font/assets/LICENSE_FOXIT "$out/assets/LICENSE_FOXIT"
cp apps/desktop/assets/DancingScript.ttf apps/desktop/assets/DancingScript-OFL.txt "$out/assets/"
python3 - "$out" <<'PY'
import pathlib, struct, sys
out = pathlib.Path(sys.argv[1])
# `StandardFont`'s order (vendor/hayro-font/src/standard_font.rs, `install_standard_fonts`).
names = [
    "FoxitSans.pfb", "FoxitSansBold.pfb", "FoxitSansItalic.pfb", "FoxitSansBoldItalic.pfb",
    "FoxitFixed.pfb", "FoxitFixedBold.pfb", "FoxitFixedItalic.pfb", "FoxitFixedBoldItalic.pfb",
    "FoxitSerif.pfb", "FoxitSerifBold.pfb", "FoxitSerifItalic.pfb", "FoxitSerifBoldItalic.pfb",
    "FoxitDingbats.pfb", "FoxitSymbol.pfb",
]
fonts = [(pathlib.Path("vendor/hayro-font/assets") / name).read_bytes() for name in names]
packed = b"DLF1" + b"".join(struct.pack("<I", len(font)) for font in fonts) + b"".join(fonts)
(out / "assets" / "standard-fonts.bin").write_bytes(packed)
PY
# Google Drive's Open with and New (src/drive): drive.js picks the site's OAuth client by host;
# READER_GOOGLE_CLIENT_ID stamps another into the page instead (a test's, a fork's).
google_client_id=${READER_GOOGLE_CLIENT_ID:-}
opt=$opt dev=$dev google_client_id=$google_client_id python3 - "$out" "$web" "$icons/icon-128.png" "$NAME" "$VERSION" <<'PY'
import base64, gzip, hashlib, html, json, os, pathlib, re, shutil, sys
out, web, icon, name, version = sys.argv[1:]
out, web = pathlib.Path(out), pathlib.Path(web)
sha = lambda b: hashlib.sha256(b).hexdigest()
wasm = (out / "app_bg.wasm").read_bytes()
wasm_sha = hashlib.sha256(wasm).hexdigest()
wasm_rel = f"wasm/{wasm_sha}/app_bg.wasm"
wasm_dir = out / "wasm"
if wasm_dir.exists():
    shutil.rmtree(wasm_dir)
(wasm_dir / wasm_sha).mkdir(parents=True, exist_ok=True)
(out / "app_bg.wasm").replace(out / wasm_rel)
page = (web / "index.html").read_text(encoding="utf-8")
# Keep the template's documentation out of the first response, before inserting any values.
page = re.sub(r"<!--.*?-->\n?", "", page, flags=re.S)
page = page.replace("%NAME%", html.escape(name))
page = page.replace("%ICON%", "data:image/png;base64," + base64.b64encode(pathlib.Path(icon).read_bytes()).decode())
page = page.replace("%WASM_BYTES%", str(len(wasm)))
page = page.replace("%WASM_PATH%", f"./{wasm_rel}")
page = page.replace("%GOOGLE_CLIENT_ID%", html.escape(os.environ["google_client_id"]))
modules = ["app.js"] + sorted(p.relative_to(out).as_posix() for p in (out / "snippets").rglob("*.js"))
# Match boot.js's fetch mode and credentials so its streaming compiler consumes the preload.
links = [f'<link rel="preload" as="fetch" crossorigin href="./{wasm_rel}">']
if os.environ["opt"] == "true":
    # A mismatched image would corrupt the instance. Pin it by digest, and install it
    # before wasm-bindgen starts Rust. The service worker precaches both as one build.
    image = (out / "app.data").read_bytes()
    integrity = "sha256-" + base64.b64encode(hashlib.sha256(image).digest()).decode()
    links.append('<link rel="preload" as="fetch" crossorigin href="./app.data">')
    glue = out / "app.js"
    js = glue.read_text(encoding="utf-8")
    start = "    wasm.__wbindgen_start();"
    if js.count(start) != 1 or not image:
        sys.exit("cannot install the initial memory image before wasm-bindgen starts")
    load = f"""const image = await fetch(new URL('./app.data', import.meta.url), {{ integrity: '{integrity}' }});
if (!image.ok) throw new Error(`app.data: ${{image.status}}`);
let initialMemory = new Uint8Array(await image.arrayBuffer());
"""
    install = """    new Uint8Array(wasm.memory.buffer, 1048576).set(initialMemory);
    initialMemory = null;
"""
    glue.write_text(load + js.replace(start, install + start), encoding="utf-8")
    print(f"{out}/app.data: {len(image):,} bytes raw, {len(gzip.compress(image, mtime=0)):,} bytes gzip")
links.extend(f'<link rel="modulepreload" href="./{html.escape(m)}">' for m in modules)
page = page.replace("%MODULES%", "\n".join(links))
manifest = (web / "manifest.webmanifest").read_text(encoding="utf-8").replace("%NAME%", json.dumps(name)[1:-1])
(out / "manifest.webmanifest").write_text(manifest, encoding="utf-8")
# The service worker's list (sw.js): every file the page can ask for, as site/build.sh deploys
# them (not wasm-bindgen's declarations, --watch's files or anything hidden), each with its
# SHA-256, which the worker checks before it keeps a build. The build's version is the app's and
# a digest of all of it, the worker's own code and the page included, so any change to a file is
# a new worker for the browser to find, and the page names the build it belongs to.
TYPES = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".wasm": "application/wasm",
         ".png": "image/png", ".webmanifest": "application/manifest+json", ".ttf": "font/ttf", ".woff2": "font/woff2",
         ".json": "application/json", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml"}
def served(p):
    rel = p.relative_to(out)
    # The OCR module and its models are fetched by the worker on demand; preinstalling them would
    # make every visit download them, and the offline cache keeps the app, not the models.
    if rel.parts[0] in ("ocr", "models") or p.name.endswith((".onnx", ".onnx.br", ".rten")):
        return False
    return p.is_file() and not any(part.startswith(".") for part in rel.parts) and str(rel) not in ("index.html", "sw.js", "reload.js") \
        and not p.name.endswith(".d.ts")
files = sorted((str(p.relative_to(out).as_posix()), sha(p.read_bytes())) for p in out.rglob("*") if served(p))
worker = (web / "sw.js").read_text(encoding="utf-8")
whole = hashlib.sha256(worker.encode() + b"\0" + page.encode())
for path, digest in files:
    whole.update(f"\0{path}\0{digest}".encode())
build = f"{version}+{whole.hexdigest()[:12]}"
page = page.replace("%VERSION%", html.escape(build))
(out / "index.html").write_text(page, encoding="utf-8")
entries = [{"path": "./", "sha256": sha(page.encode()), "type": TYPES[".html"]}]
entries += [{"path": path, "sha256": digest, "type": TYPES.get(pathlib.PurePosixPath(path).suffix, "application/octet-stream")} for path, digest in files]
worker = worker.replace("%VERSION%", build).replace("%PRECACHE%", json.dumps(entries, indent=2))
(out / "sw.js").write_text(worker, encoding="utf-8")
print(f"{out}: build {build}, {len(entries)} files for offline use")
if os.environ["dev"] == "true":
    sys.exit()
# app_bg.wasm is served from R2 behind the Worker (content-addressed under wasm/<sha256>/),
# so it is not bound by Workers Static Assets' 25 MiB per-file limit.
print(f"{out}/{wasm_rel}: {len(wasm):,} bytes raw, {len(gzip.compress(wasm, mtime=0)):,} bytes gzip")
ocr_wasm = (out / "ocr" / "ocr_bg.wasm").read_bytes()
print(f"{out}/ocr/ocr_bg.wasm: {len(ocr_wasm):,} bytes raw, {len(gzip.compress(ocr_wasm, mtime=0)):,} bytes gzip")
PY
