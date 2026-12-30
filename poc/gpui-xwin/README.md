# Cross-compile GPUI for Windows

This standalone Linux experiment opens one GPUI 0.3.0 window. The default
build excludes GPUI Kit, PDFium, libarchive, and the Panelope application.

Run these commands from this directory with Rust, uv, LLVM 22, Wine (64-bit), curl, Python 3, and unzip installed.
Adjust the LLVM path for your distribution. The first build downloads the
Windows SDK and MSVC libraries.

```sh
rustup target add x86_64-pc-windows-msvc
uv tool install cargo-xwin==0.25.0
export PATH="$HOME/.local/bin:/usr/lib/llvm-22/bin:$PATH"
export GPUI_SHADERS_DIR="$PWD/target/gpui-shaders"
../../scripts/build-windows-shaders.sh
cargo xwin build --locked --target x86_64-pc-windows-msvc
file target/x86_64-pc-windows-msvc/debug/gpui-xwin.exe
```

Keep `GPUI_SHADERS_DIR` set for both builds. The script compiles the locked
renderer's HLSL with the Microsoft Windows SDK's `fxc.exe` under Wine. Without
these shaders, a debug build links but fails to open a window. A release
build fails during compilation.

Expect a PE32+ x86-64 GUI executable. To check rendering, run it on Windows
and look for “Hello from GPUI on Windows!”.

## GPUI Kit

Use the same setup to build the GPUI Kit variant with Panelope's assets
and title bar. The default build still uses GPUI alone.

```sh
cargo xwin build --locked --target x86_64-pc-windows-msvc --features gpui-kit --example kit
file target/x86_64-pc-windows-msvc/debug/examples/kit.exe
```

Run `kit.exe` on Windows. Check the title bar, the text “Hello from GPUI Kit
on Windows!” and the **Close** button. Click **Close** to dismiss the window.
