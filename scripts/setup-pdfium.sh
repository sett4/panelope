#!/bin/sh
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
dest="$root/vendor/pdfium"
case "${1:-$(uname -s)-$(uname -m)}" in
    Linux-x86_64)
        platform=linux-x64
        library=lib/libpdfium.so
        digest=b4766a6bf2856efbcc6c3cc7d6ae9022bdc6bb36ddc1acdd92d1f1873f773f4b
        ;;
    win-x64)
        platform=win-x64
        dest="$dest/$platform"
        library=bin/pdfium.dll
        digest=836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6
        ;;
    *)
        echo "Use scripts/setup-pdfium.sh [win-x64] or set PDFIUM_LIB_PATH." >&2
        exit 1
        ;;
esac

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
archive="$tmp/pdfium-$platform.tgz"
curl -fL --retry 2 "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F8179/pdfium-$platform.tgz" -o "$archive"
printf '%s  %s\n' "$digest" "$archive" | sha256sum -c -
mkdir -p "$dest"
tar -xzf "$archive" -C "$dest" LICENSE VERSION "$library" licenses
printf 'Installed PDFium 8179: %s\n' "$dest/$library"
