#!/bin/sh
set -eu
umask 022
# shellcheck source=scripts/package-common.sh
. "$(dirname -- "$0")/package-common.sh"

build_binary
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT HUP INT TERM

linuxdeploy=${LINUXDEPLOY:-"$target_dir/tools/linuxdeploy-x86_64.AppImage"}
case "$linuxdeploy" in
    /*) ;;
    *) linuxdeploy="$root/$linuxdeploy" ;;
esac
if [ ! -x "$linuxdeploy" ]; then
    mkdir -p "$(dirname -- "$linuxdeploy")"
    curl -fL --retry 3 https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage -o "$stage/linuxdeploy"
    install -m 755 "$stage/linuxdeploy" "$linuxdeploy"
fi

appdir="$stage/AppDir"
install_payload "$appdir/usr"
# linuxdeploy scans PDFium as well as the main executable for dependencies.
cd "$stage"
filename="Panelope-$version-x86_64.AppImage"
LDAI_OUTPUT="$filename" \
LDAI_UPDATE_INFORMATION='gh-releases-zsync|sett4|panelope|latest|Panelope-*-x86_64.AppImage.zsync' \
APPIMAGELAUNCHER_DISABLE=1 APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 VERSION="$version" \
    "$linuxdeploy" --appdir "$appdir" \
    --executable "$appdir/usr/bin/panelope" \
    --library "$appdir/usr/bin/libpdfium.so" \
    --desktop-file "$root/packaging/$app_id.desktop" \
    --icon-file "$root/packaging/$app_id.png" \
    --output appimage
install -m 755 "$stage/$filename" "$packages/$filename"
install -m 644 "$stage/$filename.zsync" "$packages/$filename.zsync"
printf '%s\n' "$packages/$filename" "$packages/$filename.zsync"
