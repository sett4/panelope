# Panelope

English | [日本語](README.ja.md)

**Fast, fluid comic reading on Linux.**

Panelope is a native comic reader for Linux, built with Rust and GPUI. GPU-accelerated rendering and page prefetching keep reading responsive.

[Download from GitHub Releases](https://github.com/sett4/panelope/releases/latest)

![Panelope bookshelf and two-page view](docs/validation/initial-release/spread.png)

## Features

- **Fluid page turns.** Asynchronous image processing, page prefetching, and a bounded image cache.
- **Native Linux GUI.** GPU-accelerated rendering with Wayland, X11, and HiDPI support.
- **Comic-focused layouts.** Single-page and spread views, right-to-left and left-to-right reading, single cover and landscape pages, landscape splitting, and spread offset correction.
- **Distraction-free reading.** Collapsible sidebar, fullscreen mode, and light and dark themes.
- **Seamless reading.** Bookshelf, page turns across volumes, thumbnails, history, bookmarks, reading progress, and resume.
- **Wide format support.** Image folders, JPEG, PNG, WebP, ZIP, CBZ, RAR, CBR, 7z, CB7, and PDF.

## Installation

Download an AppImage or Flatpak bundle for Linux x86_64 from [GitHub Releases](https://github.com/sett4/panelope/releases/latest). Ubuntu is the primary target.

### Windows x64 (experimental)

Extract the entire `Panelope-<version>-windows-x64.zip` from [GitHub Releases](https://github.com/sett4/panelope/releases/latest) into a writable folder and run `panelope.exe`. Keep both DLLs beside it. Panelope checks for updates on startup every three days. In **Settings → General → App update**, download the update and choose **Restart Panelope**. Windows PowerShell replaces the app and its bundled files after Panelope exits.

### AppImage

In the download directory, set `version` to match the filename, then make the AppImage executable and run it.

```sh
version=0.3.0
chmod +x "Panelope-$version-x86_64.AppImage"
"./Panelope-$version-x86_64.AppImage"
```

The host needs FUSE and a Vulkan-compatible driver.

Panelope checks for updates on startup if at least three days have passed since the last update check. Open **Settings → General → App update** to check manually, download and install an available update, then restart. The AppImage must be in a writable directory. Your library and reading history are preserved. AppImage managers that support update metadata can also use the published .zsync file.

### Flatpak

In the download directory, set `version` to match the downloaded bundle.

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
version=0.3.0
flatpak install --user "./Panelope-$version-x86_64.flatpak"
flatpak run io.github.sett4.panelope
```

Flatpak grants read-only access to host files for bookshelf browsing. Settings and reading records are stored in the app's own data directory. Install a newer bundle to update.

## Usage

Open a file or folder, or drop it onto the window. Opening an image reads the images in its folder in natural order.

When launched without a path, Panelope restores the previous bookshelf root. Disable **Restore bookshelf** in General settings to start in your home directory. To resume reading at the last saved page on startup, enable **Restore last book** in the same settings panel.

Reading status markers appear in the bookshelf tree and file list. Right-click a file in the bookshelf and choose **Open Containing Folder** to locate it in your file manager.

### Display language

Panelope supports Japanese and English. It follows the system language by default and falls back to English for unsupported languages. Change the display language under **Settings > General > Language**. The change takes effect immediately.

### Keyboard shortcuts

| Action | Keys |
| --- | --- |
| Previous or next page | Left or right arrow (follows reading direction) |
| Next page | Space or Page Down |
| Previous page | Page Up |
| Adjust spread by one page | Shift + page navigation key, arrow button or scroll |
| First or last page | Home or End |
| Single page or spread | V |
| Auto advance (configurable interval) | A |
| Toggle fullscreen | F11 |
| Close the auto-advance menu or exit fullscreen | Esc |
| Zoom in or out | Ctrl+scroll, + or − |
| Reset fit | 1 |

Use the arrow next to the play button to select the auto-advance interval. The default is 15 seconds. The selected interval is saved in the app settings.

### Settings and reading records

Settings, reading records, and session state are stored as JSON.

| Data | Default file |
| --- | --- |
| Settings | `$XDG_CONFIG_HOME/panelope/settings.json` (~/.config/panelope/settings.json) |
| History, bookmarks, progress, per-book settings | `$XDG_DATA_HOME/panelope/library.json` (~/.local/share/panelope/library.json) |
| Last bookshelf root, book, window state | `$XDG_STATE_HOME/panelope/session.json` (~/.local/state/panelope/session.json) |

Select **Resume** in History to return to your saved page.

## Development

The Rust version is specified in `mise.toml`. Install the Ubuntu development dependencies and build.

```sh
sudo apt install curl libarchive-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libfreetype-dev libvulkan-dev libwayland-dev libfontconfig1-dev
mise run dev
```

On Linux x86_64, `mise run dev` downloads PDFium to `vendor/pdfium/` on first use. If you set `PDFIUM_LIB_PATH`, it uses that library. Run `mise run dev -- /path/to/book.pdf` to open a book.

To build and run the release version:

```sh
./scripts/setup-pdfium.sh
cargo build --release --locked
./target/release/panelope /path/to/book.cbz
```

The executable is generated at `target/release/panelope` in the repository root.

## Packaging

Build Linux x86_64 AppImage and Flatpak bundles with the following scripts. Outputs are stored in `target/packages/`. The release workflow installs `flatpak` and `desktop-file-utils` in addition to the development dependencies above. The scripts download PDFium if needed.

### AppImage

```sh
./scripts/build-appimage.sh
```

The AppImage script downloads linuxdeploy to `target/tools/` on first use. Set `LINUXDEPLOY=/path/to/linuxdeploy` to use a local copy. Release AppImages are built on Ubuntu 24.04 for compatibility.

### Flatpak

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub org.freedesktop.Sdk//26.08 org.freedesktop.Platform//26.08
./scripts/build-flatpak.sh
version=$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n 1)
flatpak install --user "target/packages/Panelope-$version-x86_64.flatpak"
flatpak run io.github.sett4.panelope
```

### Debian

Use `./scripts/build-deb.sh` for local Debian packages.

### Windows x64 ZIP (experimental)

Cross-build from Linux x86_64 using the Rust toolchain in `mise.toml`, uv, Clang/LLVM 22 with LLD, CMake, Ninja, 64-bit Wine, Xvfb, xauth, Python 3, curl, jq, tar, xz, zip and unzip. Adjust the LLVM path for your distribution.

```sh
rustup target add x86_64-pc-windows-msvc
uv tool install cargo-xwin==0.25.0
export PATH="$HOME/.local/bin:/usr/lib/llvm-22/bin:$PATH"
xvfb-run -a ./scripts/build-windows.sh
```

The script compiles GPUI's 16 shaders with the Windows SDK's `fxc.exe` under Wine, sets `GPUI_SHADERS_DIR` and runs `cargo xwin build --locked --release --target x86_64-pc-windows-msvc`. It bundles [PDFium 8179](https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium%2F8179) and [libarchive 3.8.12](https://github.com/libarchive/libarchive/releases/tag/v3.8.12) with statically linked zlib, bzip2, liblzma and Zstandard. Notices are in `licenses/`.

Extract all of `target/packages/Panelope-<version>-windows-x64.zip` on Windows and launch `panelope.exe`. Keep `archive.dll` and `pdfium.dll` beside it. `PDFIUM_LIB_PATH` overrides the path to the PDFium DLL. Settings go to `%APPDATA%\Panelope\settings.json`. The library, session and logs go to `%LOCALAPPDATA%\Panelope`.

For a test build, append `--with-tests` to the script command. Copy `target/packages/panelope-tests.exe` into the extracted folder and run `.\panelope-tests.exe --include-ignored` in PowerShell there. The test executable stays outside the ZIP. Check text rendering and interaction separately on Windows.

### GitHub Releases

See the [release guide](docs/release.md) for the README review, version update, and publishing steps.

## Design

- [Design documentation](docs/design/README.md)
- [Requirements](docs/design/requirements.md)
- [UI design](docs/design/ui-design.md)
- [Internationalization design](docs/design/i18n.md)
- [Technical prototypes](poc/gpui-reader/README.md)
- [Research notes](docs/research/README.md)
- [Initial release validation](docs/validation/initial-release/README.md)

See [Contributing](CONTRIBUTING.md) for the project's documentation language policy. Panelope uses Rust, GPUI, GPUI Kit, PDFium, and libarchive. The GPUI Linux 0.3.0 X11 drag-and-drop fix is vendored in `vendor/gpui_platform_linux`.

## License

[Apache License 2.0](LICENSE)
