#!/usr/bin/env bash
# make-dmg.sh <app> <dmg>: the installer disk image, <Name>.app beside an Applications link in the
# window apps/desktop/assets/dmg draws (its background.tiff and DS_Store, made by render.sh), with
# the app's icon as the volume's. scripts/release-macos.sh makes the build's DMG with it, and
# sign-macos.sh remakes it around the signed app. As in Hex's sign-macos.sh, the window's files
# are data, copied in for Finder to read, and the app is copied, never run.
. "$(dirname "$0")/lib.sh"

app=$1
dmg=$2
assets="$release_root/apps/desktop/assets"
for file in "$assets/dmg/background.tiff" "$assets/dmg/DS_Store" "$assets/icon/icon.icns"; do
  { [ -f "$file" ] && [ ! -L "$file" ]; } || die "make-dmg.sh needs $file."
done
work=$(mktemp -d)
trap 'hdiutil detach -quiet "$work/mnt" 2> /dev/null || true; rm -rf "$work"' EXIT
stage="$work/stage"
mkdir "$stage"
/usr/bin/ditto "$app" "$stage/$NAME.app"
ln -s /Applications "$stage/Applications"
cp "$assets/dmg/background.tiff" "$stage/.background.tiff"
cp "$assets/dmg/DS_Store" "$stage/.DS_Store"
cp "$assets/icon/icon.icns" "$stage/.VolumeIcon.icns"
# macOS CI runners intermittently hit exit 16 (Resource busy) when Spotlight or
# diskimages-helper holds a freshly staged or mounted volume briefly.
retry_hdiutil() {
  local attempt
  for attempt in 1 2 3 4 5; do
    if hdiutil "$@"; then return 0; fi
    [ "$attempt" -lt 5 ] || return 1
    sleep 3
  done
}

# Read-write first, to mark the volume as having a custom icon, then compressed.
retry_hdiutil create -quiet -ov -fs HFS+ -format UDRW -volname "$NAME" -srcfolder "$stage" "$work/rw.dmg"
retry_hdiutil attach -quiet -nobrowse -noautoopen -mountpoint "$work/mnt" "$work/rw.dmg"
SetFile -a C "$work/mnt"
rm -rf "$work/mnt/.fseventsd"
sync
retry_hdiutil detach -quiet "$work/mnt" || hdiutil detach -quiet -force "$work/mnt"
rm -f "$dmg"
retry_hdiutil convert -quiet -ov "$work/rw.dmg" -format UDZO -o "$dmg"
