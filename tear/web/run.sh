#!/bin/bash
# tear/web/run.sh [TEAR TEST FLAGS...]: the browser build's page under tear, in a headless Chromium
# on tear's clock: its loading screen (boot.system.ts), its service worker (sw.system.ts), and its
# OCR and certificate bridges (ocr.system.ts, sign.system.ts). The Rust suite is tear/run.sh;
# this one needs a JavaScript host and a browser:
#   bunx playwright-core install chromium-headless-shell   # once, if ~/.cache/ms-playwright has none
#   tear/web/run.sh --runs 200
#   tear/web/run.sh --test web-boot --plant-bug
#   tear/web/run.sh --test web-boot --bug-name stays-after-the-first-frame
#   tear/web/run.sh --test web-sw --bug-name takes-over-at-once
#   tear/web/run.sh --test web-ocr --plant-bug
#   tear/web/run.sh --test web-ocr --bug-name cached-spawns-a-worker
#   tear/web/run.sh --test web-sign --plant-bug
#   tear/web/run.sh --test web-sw --replay tpbt1_…
# The CLI and the browser host come from this folder's package.json, which pins them together.
set -eu
cd "$(dirname "$0")"
[ -d node_modules ] && [ ! bun.lock -nt node_modules ] || bun install --frozen-lockfile
exec ./node_modules/.bin/tear test boot.system.ts boot-skew.system.ts sw.system.ts ocr.system.ts sign.system.ts "$@"
