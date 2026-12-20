# shellcheck shell=sh
# Shared by the Linux binary packaging scripts.
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root" || exit 1
app_id=io.github.sett4.panelope
# shellcheck disable=SC2034
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)
target_dir=${CARGO_TARGET_DIR:-"$root/target"}
case "$target_dir" in
    /*) ;;
    *) target_dir="$root/$target_dir" ;;
esac
pdfium="$root/vendor/pdfium"
packages="$target_dir/packages"

build_binary() {
    if [ "$(uname -s)" != Linux ] || [ "$(uname -m)" != x86_64 ]; then
        echo 'These packages require Linux x86_64.' >&2
        exit 1
    fi
    if [ ! -f "$pdfium/lib/libpdfium.so" ]; then
        "$root/scripts/setup-pdfium.sh"
    fi
    cargo build --release --locked
    mkdir -p "$packages"
}

install_payload() {
    prefix=$1
    mkdir -p "$prefix/bin" "$prefix/share/applications" \
        "$prefix/share/icons/hicolor/256x256/apps" "$prefix/share/metainfo" "$prefix/share/licenses/panelope/pdfium"
    install -m 755 "$target_dir/release/panelope" "$prefix/bin/panelope"
    install -m 644 "$pdfium/lib/libpdfium.so" "$prefix/bin/libpdfium.so"
    install -m 644 "$root/packaging/$app_id.desktop" "$prefix/share/applications/"
    install -m 644 "$root/packaging/$app_id.png" "$prefix/share/icons/hicolor/256x256/apps/"
    install -m 644 "$root/packaging/$app_id.metainfo.xml" "$prefix/share/metainfo/"
    install -m 644 "$root/LICENSE" "$prefix/share/licenses/panelope/"
    install -m 644 "$root/vendor/gpui_platform_linux/LICENSE-APACHE" "$prefix/share/licenses/panelope/gpui-platform-linux-LICENSE-APACHE"
    cp -rf "$pdfium/LICENSE" "$pdfium/VERSION" "$pdfium/licenses" "$prefix/share/licenses/panelope/pdfium/"
}
