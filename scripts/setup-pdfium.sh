#!/bin/sh
set -eu

if [ "$(uname -m)" != x86_64 ] || [ "$(uname -s)" != Linux ]; then
    echo "This script only supports Linux x86_64. Set PDFIUM_LIB_PATH to a compatible library on other platforms." >&2
    exit 1
fi

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
dest="$root/vendor/pdfium"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT HUP INT TERM
archive="$tmp/pdfium-linux-x64.tgz"

curl -fL --retry 2 'https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F8179/pdfium-linux-x64.tgz' -o "$archive"
printf '%s  %s\n' b4766a6bf2856efbcc6c3cc7d6ae9022bdc6bb36ddc1acdd92d1f1873f773f4b "$archive" | sha256sum -c -
mkdir -p "$dest"
tar -xzf "$archive" -C "$dest" LICENSE VERSION lib/libpdfium.so licenses
printf 'Installed PDFium 8179: %s\n' "$dest/lib/libpdfium.so"
