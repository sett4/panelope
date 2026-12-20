#!/bin/sh
set -eu
umask 022
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)
target_dir=${CARGO_TARGET_DIR:-"$root/target"}
case "$target_dir" in
    /*) ;;
    *) target_dir="$root/$target_dir" ;;
esac
pdfium="$root/vendor/pdfium"
if [ ! -f "$pdfium/lib/libpdfium.so" ]; then
    echo "PDFium がありません。scripts/setup-pdfium.sh を実行してください。" >&2
    exit 1
fi
if [ "$(uname -m)" != x86_64 ]; then
    echo "現在のパッケージは amd64 向けです。" >&2
    exit 1
fi
cargo build --release --locked
stage=$(mktemp -d)
chmod 755 "$stage"
trap 'rm -rf "$stage"' EXIT HUP INT TERM
mkdir -p "$stage/DEBIAN" "$stage/usr/bin" "$stage/usr/lib/panelope" "$stage/usr/share/applications" "$stage/usr/share/doc/panelope/pdfium"
install -m 755 "$target_dir/release/panelope" "$stage/usr/lib/panelope/panelope"
install -m 644 "$pdfium/lib/libpdfium.so" "$stage/usr/lib/panelope/libpdfium.so"
ln -s ../lib/panelope/panelope "$stage/usr/bin/panelope"
cp -rf "$pdfium/LICENSE" "$pdfium/VERSION" "$pdfium/licenses" "$stage/usr/share/doc/panelope/pdfium/"
install -m 644 vendor/gpui_platform_linux/LICENSE-APACHE "$stage/usr/share/doc/panelope/gpui-platform-linux-LICENSE-APACHE"
cat > "$stage/DEBIAN/control" <<CONTROL
Package: panelope
Version: $version
Architecture: amd64
Maintainer: Panelope
Section: graphics
Priority: optional
Depends: libc6, libgcc-s1, libarchive13t64 | libarchive13, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libvulkan1, libwayland-client0, libfontconfig1, libfreetype6
Recommends: mesa-vulkan-drivers, xdg-desktop-portal
Description: Desktop comic reader
 Panelope reads image folders, comic archives, and PDF documents.
CONTROL
cat > "$stage/usr/share/applications/panelope.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Panelope
Comment=Comic reader
Comment[ja]=漫画リーダー
Exec=panelope %f
Icon=application-x-cbz
Terminal=false
Categories=Graphics;Viewer;
MimeType=application/vnd.comicbook+zip;application/vnd.comicbook-rar;application/zip;application/vnd.rar;application/x-7z-compressed;application/pdf;
DESKTOP
mkdir -p "$target_dir/packages"
dpkg-deb --root-owner-group --build "$stage" "$target_dir/packages/panelope_${version}_amd64.deb"
