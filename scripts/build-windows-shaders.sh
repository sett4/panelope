#!/bin/sh
# Run from a Cargo project that depends on GPUI 0.3.0.
set -eu
out=${GPUI_SHADERS_DIR:?Set GPUI_SHADERS_DIR to the shader output directory}
mkdir -p "$out"
out=$(cd "$out" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc > "$tmp/metadata.json"
renderer=$(python3 -c '
import json, pathlib, sys
[manifest] = [p["manifest_path"] for p in json.load(sys.stdin)["packages"]
              if p["name"] == "gpui_renderer_d3d11" and p["version"] == "0.3.0"]
print(pathlib.Path(manifest).parent)
' < "$tmp/metadata.json")
cp -f "$renderer/src/shaders.hlsl" "$tmp/shaders.hlsl"

# GPUI's build.rs writes empty debug shaders and rejects release builds on Linux.
# Use the same compiler and profiles as its Windows release build.
sdk=microsoft.windows.sdk.cpp
version=10.0.26100.9457
cd "$tmp"
curl -fsSL --retry 2 "https://api.nuget.org/v3-flatcontainer/$sdk/$version/$sdk.$version.nupkg" -o sdk.zip
echo '1c8b332abba402808880ddba4d70e663f834ded44cf4771a2c191e9485e7cdcd  sdk.zip' | sha256sum -c -
unzip -qj sdk.zip 'c/bin/10.0.26100.0/x64/fxc.exe' 'c/bin/10.0.26100.0/x64/d3dcompiler_47.dll'
export WINEDLLOVERRIDES='d3dcompiler_47=n;mscoree,mshtml,winemenubuilder.exe='
for module in quad opaque_quad shadow path_tile underline monochrome_sprite subpixel_sprite polychrome_sprite; do
    for stage in vs ps; do
        if [ "$stage" = vs ]; then entry=vertex; else entry=fragment; fi
        file="${module}_$stage.cso"
        wine ./fxc.exe /nologo /T "${stage}_4_1" /E "${module}_$entry" /Fo "$file" /O3 shaders.hlsl
        test "$(head -c 4 "$file")" = DXBC
    done
done
cp -f ./*.cso "$out/"
