#!/bin/sh
# Install on Linux, or make a .deb, .rpm or AppImage, from the release build. The names come from
# apps/desktop/src/brand.rs (NAME, BUNDLE_ID) and the CLI's [[bin]] name (scripts/brand.sh): the
# desktop entry, icon and Wayland app id are all BUNDLE_ID.
#   scripts/package-linux.sh install [PREFIX]   # default ~/.local
#   scripts/package-linux.sh uninstall [PREFIX] # what install put there, nothing else
#   scripts/package-linux.sh deb                # target/release/<cli>-<version>-linux-<arch>.deb
#   scripts/package-linux.sh rpm                # target/release/<cli>-<version>-linux-<arch>.rpm
#   scripts/package-linux.sh appimage           # target/release/<cli>-<version>-linux-<arch>.AppImage
# BIN_DIR=<dir> packages the binaries built there (reader-desktop and the CLI) instead of building
# them, and OUT=<dir> puts the package there; scripts/release-linux.sh does both.
# BUNDLE_OCR_MODELS=1 adds the PP-OCR detection and recognition models (31 MB) from
# crates/ocr/scripts/fetch-models.sh's directory; without them OCR looks in the user's cache.
# The .deb and .rpm are made with nfpm, as Hex makes its own, and the AppImage with appimagetool;
# both are fetched once into target/tools, pinned and checked. Nothing here publishes anything.
set -eu
cd "$(dirname "$0")/.."
ROOT=$PWD
. scripts/brand.sh
WHAT=${1:-install}

if [ "$WHAT" = uninstall ]; then
  BIN= # nothing to build
elif [ -n "${BIN_DIR:-}" ]; then
  BIN=$BIN_DIR
else
  cargo build --release -p reader-desktop -p reader-cli
  BIN=target/release
fi
mkdir -p "${OUT:-target/release}"
OUT=$(cd "${OUT:-target/release}" && pwd)
case "$(uname -m)" in
  x86_64) LABEL=x64 DEB_ARCH=amd64 ;;
  aarch64) LABEL=arm64 DEB_ARCH=arm64 ;;
  *) LABEL=$(uname -m) DEB_ARCH=$(uname -m) ;;
esac

# fetch <url> <sha256> <file>: downloads a build tool once, checked against its SHA-256.
fetch() {
  [ -f "$3" ] && return
  mkdir -p "$(dirname "$3")"
  curl -fsSL -o "$3.part" "$1"
  echo "$2  $3.part" | sha256sum -c - >/dev/null || { echo "$1 does not have the pinned SHA-256." >&2; rm -f "$3.part"; exit 1; }
  mv "$3.part" "$3"
}

. scripts/linux-desktop-entry.sh

# icons DIR: the app's hicolor icons (apps/desktop/assets/icon) under DIR, named BUNDLE_ID.
icons() {
  for size in 16 24 32 36 48 64 128 256 512; do
    install -Dm644 "apps/desktop/assets/icon/png/icon-$size.png" "$1/hicolor/${size}x${size}/apps/$ID.png"
  done
  install -Dm644 apps/desktop/assets/icon/icon.svg "$1/hicolor/scalable/apps/$ID.svg"
}

# stage ROOT PREFIX EXEC: binaries, desktop entry, icon and (optionally) OCR models under ROOT/PREFIX.
stage() {
  r="$1$2"
  install -Dm755 "$BIN/reader-desktop" "$r/bin/$APP"
  install -Dm755 "$BIN/$CLI" "$r/bin/$CLI"
  icons "$r/share/icons"
  install -d -m755 "$r/share/applications"
  desktop_entry "$3" > "$r/share/applications/$ID.desktop"
  if [ "${BUNDLE_OCR_MODELS:-0}" = 1 ]; then
    m="${READER_OCR_MODELS:-$HOME/.cache/reader-ocr/models}"
    mkdir -p "$r/share/$ID/ocr-models"
    for d in PP-OCRv6_small_det PP-OCRv6_small_rec; do cp -R "$m/$d" "$r/share/$ID/ocr-models/"; done
  fi
}

# package FORMAT: the .deb or .rpm, with nfpm (Hex's packaging/linux/nfpm.yaml, written here
# so the names come from brand.rs).
package() {
  case "$(uname -m)" in
    x86_64) fetch https://github.com/goreleaser/nfpm/releases/download/v2.48.0/nfpm_2.48.0_Linux_x86_64.tar.gz \
      6d7f9a28b2f397934403950fcbba83f598b08d02edbe79a0815b3b4897341750 target/tools/nfpm/nfpm.tar.gz ;;
    aarch64) fetch https://github.com/goreleaser/nfpm/releases/download/v2.48.0/nfpm_2.48.0_Linux_arm64.tar.gz \
      a9a75213763783b7669719e505474c748c5ad7dc66591a195619deb50f85c2f4 target/tools/nfpm/nfpm.tar.gz ;;
    *) echo "No nfpm for $(uname -m)." >&2; exit 1 ;;
  esac
  [ -x target/tools/nfpm/nfpm ] || tar -xzf target/tools/nfpm/nfpm.tar.gz -C target/tools/nfpm nfpm
  D=target/release/$1/$LOWER
  rm -rf "$D" && mkdir -p "$D"
  stage "$D/root" /usr "$APP"
  # Launchers find the entry and icon without waiting for the desktop to rescan (Hex's).
  cat > "$D/refresh-desktop.sh" <<'EOF'
#!/bin/sh
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
exit 0
EOF
  # Debian and RPM order a tilde before a release, and neither allows a hyphen in the upstream
  # version: 0.0.0-dev-42 is 0.0.0~dev.42, 0.2.0-beta.1 is 0.2.0~beta.1 (Hex's).
  pkg_version=$(printf '%s' "$VERSION" | sed -e 's/-/~/' -e 's/-/./g')
  {
    cat <<EOF
name: $LOWER
arch: $DEB_ARCH
platform: linux
version: "$pkg_version"
version_schema: none
release: "1"
section: text
priority: optional
maintainer: "${MAINTAINER:-$NAME maintainers <noreply@localhost>}"
license: MIT OR Apache-2.0
description: |-
  Fast PDF reader
  A native PDF reader with tabs, text selection, search and OCR, and $CLI,
  a command-line tool with JSON output for scripts.
scripts:
  postinstall: refresh-desktop.sh
  postremove: refresh-desktop.sh
contents:
EOF
    (cd "$D/root" && find . -type f | LC_ALL=C sort) | while IFS= read -r f; do
      mode=0644
      case "$f" in ./usr/bin/*) mode=0755 ;; esac
      printf '  - src: root/%s\n    dst: /%s\n    file_info:\n      mode: %s\n' "${f#./}" "${f#./}" "$mode"
    done
    # The binaries link only glibc and libgcc_s (glibc 2.34, scripts/release-linux.sh); Rune loads
    # Wayland, X11, xkbcommon, Vulkan and fontconfig at run time.
    cat <<EOF
overrides:
  deb:
    depends:
      - libc6 (>= 2.34)
      - libgcc-s1
    recommends:
      - libvulkan1
      - mesa-vulkan-drivers | nvidia-vulkan-icd
      - libwayland-client0
      - libxkbcommon0
      - libxkbcommon-x11-0
      - libfontconfig1
      - libx11-6
      - libx11-xcb1
      - libxcursor1
      - xdg-desktop-portal
  # Library names, so Fedora and openSUSE resolve them to their own packages (Hex's).
  rpm:
    recommends:
      - libvulkan.so.1()(64bit)
      - libwayland-client.so.0()(64bit)
      - libxkbcommon.so.0()(64bit)
      - libxkbcommon-x11.so.0()(64bit)
      - libfontconfig.so.1()(64bit)
      - libX11.so.6()(64bit)
      - libX11-xcb.so.1()(64bit)
      - libXcursor.so.1()(64bit)
      - xdg-desktop-portal
rpm:
  group: Applications/Publishing
  summary: Fast PDF reader
EOF
  } > "$D/nfpm.yaml"
  OUTFILE="$OUT/$CLI-$VERSION-linux-$LABEL.$1"
  rm -f "$OUTFILE"
  (cd "$D" && "$ROOT/target/tools/nfpm/nfpm" package --config nfpm.yaml --packager "$1" --target "$OUTFILE.part" >&2)
  mv "$OUTFILE.part" "$OUTFILE"
  echo "$OUTFILE"
}

case "$WHAT" in
install)
  PREFIX=${2:-$HOME/.local}
  stage "" "$PREFIX" "$PREFIX/bin/$APP"
  update-desktop-database "$PREFIX/share/applications" 2>/dev/null || true
  gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" 2>/dev/null || true
  echo "Installed $NAME $VERSION in $PREFIX: $APP and $CLI in $PREFIX/bin, the launcher entry $ID.desktop."
  echo "Remove it with: $0 uninstall ${2:+$PREFIX}"
  ;;
uninstall)
  PREFIX=${2:-$HOME/.local}
  rm -f "$PREFIX/bin/$APP" "$PREFIX/bin/$CLI" "$PREFIX/share/applications/$ID.desktop"
  rm -f "$PREFIX/share/icons/hicolor/"*"/apps/$ID.png" "$PREFIX/share/icons/hicolor/scalable/apps/$ID.svg"
  rm -rf "$PREFIX/share/$ID/ocr-models"
  rmdir "$PREFIX/share/$ID" 2>/dev/null || true
  update-desktop-database "$PREFIX/share/applications" 2>/dev/null || true
  gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" 2>/dev/null || true
  echo "Removed $NAME from $PREFIX (your settings and documents stay)."
  ;;
deb | rpm)
  package "$WHAT"
  ;;
appimage)
  ARCH=$(uname -m)
  A=target/release/AppDir
  rm -rf "$A"
  stage "$A" /usr "$APP"
  cp "$A/usr/share/applications/$ID.desktop" "$A/usr/share/icons/hicolor/scalable/apps/$ID.svg" "$A/"
  printf '#!/bin/sh\nHERE=$(dirname "$(readlink -f "$0")")\nexec "$HERE/usr/bin/%s" "$@"\n' "$APP" > "$A/AppRun"
  chmod +x "$A/AppRun"
  # appimagetool and the AppImage runtime it embeds, pinned (not published, not run from the AppDir).
  T=target/tools/appimagetool
  case "$ARCH" in
    x86_64) tool=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 runtime=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
    aarch64) tool=f0837e7448a0c1e4e650a93bb3e85802546e60654ef287576f46c71c126a9158 runtime=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
    *) echo "No AppImage tools for $ARCH." >&2; exit 1 ;;
  esac
  fetch "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-$ARCH.AppImage" "$tool" "$T/appimagetool-1.9.1-$ARCH"
  fetch "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-$ARCH" "$runtime" "$T/runtime-20251108-$ARCH"
  chmod +x "$T/appimagetool-1.9.1-$ARCH"
  OUTFILE="$OUT/$CLI-$VERSION-linux-$LABEL.AppImage"
  # No FUSE needed: the tool extracts itself.
  APPIMAGE_EXTRACT_AND_RUN=1 ARCH=$ARCH "$T/appimagetool-1.9.1-$ARCH" --no-appstream \
    --runtime-file "$T/runtime-20251108-$ARCH" "$A" "$OUTFILE" >/dev/null
  echo "$OUTFILE"
  ;;
*)
  echo "usage: $0 install [PREFIX] | uninstall [PREFIX] | deb | rpm | appimage" >&2
  exit 2
  ;;
esac
