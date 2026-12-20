#!/bin/sh
set -eu
umask 022
# shellcheck source=scripts/package-common.sh
. "$(dirname -- "$0")/package-common.sh"

runtime=26.08
sdk=org.freedesktop.Sdk
platform=org.freedesktop.Platform
if ! flatpak info "$sdk//$runtime" >/dev/null 2>&1 || ! flatpak info "$platform//$runtime" >/dev/null 2>&1; then
    echo "Install the SDK first: flatpak install --user flathub $sdk//$runtime $platform//$runtime" >&2
    exit 1
fi
build_binary
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT HUP INT TERM

flatpak build-init --arch=x86_64 "$stage/build" "$app_id" "$sdk" "$platform" "$runtime"
install_payload "$stage/build/files"
# Check ABI and shared libraries against the selected runtime before exporting.
# shellcheck disable=SC2016
flatpak build --runtime "$stage/build" sh -ec '
    for binary in /app/bin/panelope /app/bin/libpdfium.so; do
        dependencies=$(ldd "$binary" 2>&1) || { echo "$dependencies" >&2; exit 1; }
        printf "%s\n" "$dependencies"
        if printf "%s\n" "$dependencies" | grep -q "not found"; then exit 1; fi
    done
'
flatpak build-finish --command=panelope \
    --share=ipc --socket=wayland --socket=fallback-x11 --device=dri \
    --filesystem=host:ro "$stage/build"
flatpak build-export "$stage/repo" "$stage/build" stable
flatpak build-bundle --arch=x86_64 \
    --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    "$stage/repo" "$stage/Panelope.flatpak" "$app_id" stable
install -m 644 "$stage/Panelope.flatpak" "$packages/Panelope-$version-x86_64.flatpak"
printf '%s\n' "$packages/Panelope-$version-x86_64.flatpak"
