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
APPIMAGELAUNCHER_DISABLE=1 APPIMAGE_EXTRACT_AND_RUN=1 ARCH=x86_64 VERSION="$version" \
    "$linuxdeploy" --appdir "$appdir" \
    --executable "$appdir/usr/bin/panelope" \
    --library "$appdir/usr/bin/libpdfium.so" \
    --desktop-file "$root/packaging/$app_id.desktop" \
    --icon-file "$root/packaging/$app_id.png" \
    --output appimage
set -- "$stage"/*.AppImage
[ "$#" -eq 1 ] && [ -f "$1" ]
install -m 755 "$1" "$packages/Panelope-$version-x86_64.AppImage"
printf '%s\n' "$packages/Panelope-$version-x86_64.AppImage"
