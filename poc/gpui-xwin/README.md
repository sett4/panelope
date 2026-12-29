# Cross-compile GPUI for Windows

This standalone Linux experiment opens one GPUI 0.3.0 window. It excludes
GPUI Kit, PDFium, libarchive, and the Panelope application.

Run these commands from this directory with Rust, uv, and LLVM 22 installed.
Adjust the LLVM path for your distribution. The first build downloads the
Windows SDK and MSVC libraries.

```sh
rustup target add x86_64-pc-windows-msvc
uv tool install cargo-xwin==0.25.0
export PATH="$HOME/.local/bin:/usr/lib/llvm-22/bin:$PATH"
cargo xwin build --target x86_64-pc-windows-msvc
file target/x86_64-pc-windows-msvc/debug/gpui-xwin.exe
```

Expect a PE32+ x86-64 GUI executable. To check rendering, run it on Windows
and look for “Hello from GPUI on Windows!”.
