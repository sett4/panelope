#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
target=x86_64-pc-windows-msvc
dir=${CARGO_TARGET_DIR:-target}
mkdir -p "$dir/packages"
dir=$(cd "$dir" && pwd)
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)
name=Panelope-$version-windows-x64
stage=$(mktemp -d "$dir/windows.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
payload="$stage/$name"
mkdir -p "$payload/licenses/pdfium"

export GPUI_SHADERS_DIR="$dir/gpui-shaders"
export RUSTFLAGS="-C target-feature=+crt-static -C link-arg=/DEBUG:NONE"
if [ -n "${PANELOPE_NATIVE_DIR:-}" ]; then
    export GPUI_SHADERS_DIR="$PANELOPE_NATIVE_DIR/shaders"
    cp -f "$PANELOPE_NATIVE_DIR/archive/archive.dll" "$payload/"
    cp -rf "$PANELOPE_NATIVE_DIR/archive/licenses/." "$payload/licenses/"
else
    scripts/build-windows-shaders.sh
    scripts/build-windows-libarchive.sh "$payload"
fi
scripts/setup-pdfium.sh win-x64
pdfium=vendor/pdfium/win-x64
cp -f "$pdfium/bin/pdfium.dll" "$payload/"
cp -rf "$pdfium/LICENSE" "$pdfium/VERSION" "$pdfium/licenses" "$payload/licenses/pdfium/"
cp -f LICENSE "$payload/"
assets=$(cargo metadata --locked --format-version 1 --filter-platform "$target" |
    jq -er '.packages[] | select(.name == "gpui-kit-assets") | .manifest_path')
cp -f "$(dirname "$assets")/LICENSE-LUCIDE" "$payload/licenses/"

cargo xwin build --locked --release --target "$target"
cp -f "$dir/$target/release/panelope.exe" "$payload/"

# A successful link alone does not guarantee that GPUI can draw a window.
python3 - "$GPUI_SHADERS_DIR" "$payload/panelope.exe" <<'PY'
from pathlib import Path
import sys

shaders = list(Path(sys.argv[1]).glob("*.cso"))
exe = Path(sys.argv[2]).read_bytes()
if len(shaders) != 16:
    sys.exit("Expected 16 GPUI shader objects")
for shader in shaders:
    bytecode = shader.read_bytes()
    if not bytecode.startswith(b"DXBC") or bytecode not in exe:
        sys.exit(f"Missing compiled shader in panelope.exe: {shader.name}")
PY

# Check the ZIP contents before publishing. PDFium loads dynamically.
for binary in "$payload"/*.exe "$payload"/*.dll; do
    llvm-readobj --file-headers --coff-imports "$binary" > "$stage/pe.txt"
    grep -q 'Machine: IMAGE_FILE_MACHINE_AMD64' "$stage/pe.txt"
    if [ "$binary" = "$payload/panelope.exe" ]; then
        grep -q 'Subsystem: IMAGE_SUBSYSTEM_WINDOWS_GUI' "$stage/pe.txt"
        grep -qi 'Name: archive.dll' "$stage/pe.txt"
        # GPUI loads the icon group with resource ID 1.
        llvm-readobj --coff-resources "$binary" > "$stage/resources.txt"
        grep -A4 "Type: GROUP_ICON" "$stage/resources.txt" | grep -q "Name: (ID 1)"
        grep -A3 "Type: ICON " "$stage/resources.txt" | grep -q "Number of ID Entries: 9$"
    fi
    sed -n 's/^  Name: //p' "$stage/pe.txt" | tr '[:upper:]' '[:lower:]' |
        while read -r dll; do
            case "$dll" in
                api-ms-win-*|advapi32.dll|archive.dll|bcrypt.dll|bcryptprimitives.dll|\
                combase.dll|comctl32.dll|crypt32.dll|d3d11.dll|dcomp.dll|dwmapi.dll|dwrite.dll|\
                dxgi.dll|gdi32.dll|icuuc.dll|imm32.dll|kernel32.dll|ntdll.dll|\
                ole32.dll|oleaut32.dll|shell32.dll|uiautomationcore.dll|user32.dll|\
                userenv.dll|winmm.dll|ws2_32.dll) ;;
                *) echo "Unexpected import in $binary: $dll" >&2; exit 1 ;;
            esac
        done
done

if [ "${1:-}" = --with-tests ]; then
    cargo xwin test --locked --release --target "$target" --no-run \
        --message-format=json-render-diagnostics > "$stage/tests.jsonl"
    tests=$(jq -er 'select(.reason == "compiler-artifact" and .profile.test and .target.name == "panelope") | .executable' "$stage/tests.jsonl")
    cp -f "$tests" "$dir/packages/panelope-tests.exe"
fi

(cd "$stage" && zip -qr "$name.zip" "$name" && unzip -tq "$name.zip")
mv -f "$stage/$name.zip" "$dir/packages/"
echo "$dir/packages/$name.zip"
