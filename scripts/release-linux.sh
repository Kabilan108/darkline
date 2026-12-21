#!/bin/sh
# Builds the Linux release for this machine's architecture (x64 or arm64) as the Release
# workflow's build-linux jobs publish it, into dist/ or <out>:
#   <cli>-<v>-linux-<arch>.tar.gz        <cli>, <lower>-desktop, its desktop entry and icon
#   <cli>-<v>-linux-<arch>-musl.tar.gz   <cli> alone, static: Alpine, containers, older glibc
#   <cli>-<v>-linux-<arch>.deb, .rpm     /usr/bin/<cli> and <lower>-desktop, desktop entry, icon
#   <cli>-<v>-linux-<arch>.AppImage      the app in one file
#   install.sh, SHA256SUMS               the install script and the checksums it checks
# The glibc build runs in manylinux_2_34 (AlmaLinux 9, glibc 2.34), so it runs on any
# distribution with glibc 2.34 or newer (rune-host calls glibc's gettid, added in glibc 2.30;
# manylinux_2_34 is the lowest maintained manylinux baseline with it), and the static one with
# musl-gcc in Debian 12; both in Docker, with this machine's Rust toolchain mounted read-only.
# Then it checks what Deadbolt's build jobs check: the binaries link only glibc and libgcc_s,
# need no glibc newer than 2.34, the CLI holds none of the app and runs on AlmaLinux 9 minimal
# (no desktop libraries), and the musl CLI is static. READER_VERSION stamps a release version
# first (scripts/set-crate-version.sh; CI
# does, and never commits it). CARGO_BUILD_JOBS limits the build's jobs.
#
#   scripts/release-linux.sh [<out>]
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
[ -z "${READER_VERSION:-}" ] || scripts/set-crate-version.sh "$ROOT" "$READER_VERSION"
. scripts/brand.sh
mkdir -p "${1:-dist}"
out=$(cd "${1:-dist}" && pwd)
PROFILE=${PROFILE:-dist}
v=$VERSION
case "$(uname -m)" in
  x86_64)
    label=x64 loader=ld-linux-x86-64.so.2
    builder=quay.io/pypa/manylinux_2_34_x86_64:2026.12.11-1@sha256:022042a7dbcc4050204697f37ca473b7196606c57946e32d88b04011afec4e8d
    ;;
  aarch64)
    label=arm64 loader=ld-linux-aarch64.so.1
    builder=quay.io/pypa/manylinux_2_34_aarch64:2026.12.11-1@sha256:e23618cb8640de1f505de4f7db58c2b0dd6eb5268340c51190d17d33a46d3254
    ;;
  *) echo "Linux releases are x86_64 or aarch64, not $(uname -m)." >&2; exit 1 ;;
esac
musl_builder=debian:12@sha256:d74df7598108a173a621eda4d58a2adbf850b2d9a9d81bc2cca1a6c21174a880
runner=almalinux:9-minimal@sha256:4af44be4e5e2a369bec919a213a7c372207f5532f33fff29634ea272ec85b46e
musl=$(uname -m)-unknown-linux-musl
for command in docker rustup readelf objdump strings; do
  command -v "$command" >/dev/null 2>&1 || { echo "Linux release builds need $command." >&2; exit 1; }
done
rm -f "$out/$CLI-$v-linux-$label".* "$out/$CLI-$v-linux-$label-musl.tar.gz" "$out/install.sh" "$out/SHA256SUMS"

# The pinned toolchain (rust-toolchain.toml) and its musl target, mounted into the builders.
rustup target add "$musl" >&2
toolchain=$(dirname "$(dirname "$(rustup which cargo)")")
# Made here, so Docker doesn't make target/ as root.
mkdir -p target/linux
# The container may have neither git nor the checkout's .git directory (a worktree).
export READER_COMMIT="${READER_COMMIT:-$(git rev-parse --short=10 HEAD 2>/dev/null || echo unknown)}"
export READER_COMMIT_DATE="${READER_COMMIT_DATE:-$(git show -s --format=%cs HEAD 2>/dev/null || :)}"
# build <image> <setup> <cargo arguments>: cargo in <image> as root, with its own CARGO_HOME
# under target/linux (nothing of the user's), then the files handed back to the user.
build() {
  image=$1 setup=$2
  shift 2
  docker run --rm -v "$ROOT:/src" -w /src -v "$toolchain:$toolchain:ro" \
    -e TOOLCHAIN="$toolchain/bin" -e HOST_ID="$(id -u):$(id -g)" -e CARGO_BUILD_JOBS -e RUSTC_WRAPPER= \
    -e READER_VERSION -e READER_RELEASE_SEQUENCE -e READER_COMMIT -e READER_COMMIT_DATE \
    -e CARGO_HOME=/src/target/linux/cargo-home -e "CC_$(echo "$musl" | tr - _)=musl-gcc" \
    "$image" bash -euo pipefail -c "$setup"'
      export PATH="$TOOLCHAIN:$PATH"
      status=0
      cargo "$@" || status=$?
      chown -R "$HOST_ID" target/linux
      exit "$status"' cargo "$@"
}
# Linked against, then dropped as unused (--as-needed): Rune loads libxkbcommon at run time.
# Built sequentially so two fat-LTO links do not peak RAM together on 16 GB arm64 runners.
build "$builder" 'dnf install -y -q libxkbcommon-devel' \
  build --locked --profile "$PROFILE" -p reader-desktop --target-dir target/linux/gnu \
  --message-format=json-render-diagnostics > target/linux/desktop.json
# --version also matches on a source build. Check what build.rs passed to rustc for
# this invocation, not a possibly stale build/*/output from a previous release.
if [ -n "${READER_VERSION:-}" ] && ! grep -Fq '["READER_RELEASE_BUILD","1"]' target/linux/desktop.json; then
  echo "Desktop $v was built without update checks." >&2
  exit 1
fi
build "$builder" 'dnf install -y -q libxkbcommon-devel' \
  build --locked --profile "$PROFILE" -p reader-cli --target-dir target/linux/gnu
# The app without its optional GPU renderer still builds: nothing else compiles that feature
# set (the stubs in apps/desktop/src/gpu.rs fall behind otherwise).
build "$builder" 'dnf install -y -q libxkbcommon-devel' \
  check --locked -p reader-desktop --no-default-features --target-dir target/linux/gnu
# C code (blake3) for the musl target goes through musl-gcc.
build "$musl_builder" 'apt-get update -qq && apt-get install -y -qq gcc musl-tools > /dev/null' \
  build --locked --profile "$PROFILE" -p reader-cli --target "$musl" --target-dir target/linux/musl
gnu=target/linux/gnu/$PROFILE
static=target/linux/musl/$musl/$PROFILE

# Only glibc and libgcc_s, none newer than 2.34: every desktop library is loaded at run time.
for bin in "$gnu/$CLI" "$gnu/reader-desktop"; do
  for lib in $(readelf -dW "$bin" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p'); do
    case "$lib" in
      "$loader" | libc.so.6 | libm.so.6 | libdl.so.2 | libpthread.so.0 | librt.so.1 | libutil.so.1 | libgcc_s.so.1) ;;
      *) echo "$bin needs $lib, beyond glibc and libgcc_s." >&2; exit 1 ;;
    esac
  done
  newest=$(objdump -T "$bin" | grep -o 'GLIBC_[0-9.]*' | sort -uV | tail -1)
  if [ "$(printf '%s\nGLIBC_2.34\n' "$newest" | sort -V | tail -1)" != GLIBC_2.34 ]; then
    echo "$bin needs $newest, newer than glibc 2.34." >&2
    exit 1
  fi
done
# naga (pure-Rust WGSL validator for CLI plugins) embeds gfx-rs/wgpu URLs and extension names;
# check for actual wgpu runtime / rune_gpu symbols rather than the bare substring.
if strings "$gnu/$CLI" | grep -qE 'wgpu_core|wgpu_hal|rune_gpu|wgpu::'; then
  echo "$CLI has the app (wgpu) in it." >&2
  exit 1
fi
# The CLI on a glibc 2.34 system with no display and no desktop libraries.
docker run --rm -v "$ROOT/$gnu/$CLI:/check/$CLI:ro" "$runner" /check/"$CLI" --version | grep -qxF "$CLI $v" ||
  { echo "$CLI does not run on AlmaLinux 9 minimal, or is not version $v." >&2; exit 1; }
# Static (x86_64 musl links static-pie, which file(1) doesn't call "statically linked"): no
# program interpreter, no shared libraries.
if readelf -lW "$static/$CLI" | grep -q 'Requesting program interpreter' || readelf -dW "$static/$CLI" | grep -q '(NEEDED)'; then
  echo "The musl $CLI is not static." >&2
  exit 1
fi
"$static/$CLI" --version | grep -qxF "$CLI $v" || { echo "The musl $CLI is not version $v." >&2; exit 1; }

scripts/package-cli.sh "$v" "linux-$label" "$gnu" "$out" >/dev/null
scripts/package-cli.sh "$v" "linux-$label-musl" "$static" "$out" >/dev/null
for what in deb rpm appimage; do
  BIN_DIR=$gnu OUT=$out scripts/package-linux.sh "$what" >/dev/null
done
bash .github/release/render-install.sh "$out/install.sh"
sha256_sums "$out"
ls -l "$out" >&2
