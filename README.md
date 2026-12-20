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

### AppImage

Make the downloaded file executable and run it (version 0.1.0 shown).

```sh
chmod +x Panelope-0.1.0-x86_64.AppImage
./Panelope-0.1.0-x86_64.AppImage
```

The host needs FUSE and a Vulkan-compatible driver.

### Flatpak

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./Panelope-0.1.0-x86_64.flatpak
flatpak run io.github.sett4.panelope
```

Flatpak grants read-only access to host files for bookshelf browsing. Settings and reading records are stored in the app's own data directory. Install a newer bundle to update.

## Usage

Open a file or folder, or drop it onto the window. Opening an image reads the images in its folder in natural order.

When launched without a path, Panelope restores the previous bookshelf root. Disable **Restore bookshelf** in General settings to start in your home directory.

### Display language

Panelope supports Japanese and English. It follows the system language by default and falls back to English for unsupported languages. Change the display language under **Settings > General > Language**. The change takes effect immediately.

### Keyboard shortcuts

| Action | Keys |
| --- | --- |
| Previous or next page | Left or right arrow (follows reading direction) |
| Next or previous page | Space, Page Down or Page Up |
| First or last page | Home or End |
| Single page or spread | V |
| Auto advance (configurable interval) | A |
| Enter or leave fullscreen | F11 or Esc |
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
sudo apt install libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libfreetype-dev libvulkan1
./scripts/setup-pdfium.sh
cargo build --release --locked
./target/release/panelope /path/to/book.cbz
```

The executable is generated at `target/release/panelope` in the repository root.

## Packaging

Build Linux x86_64 AppImage and Flatpak bundles with the following scripts. Outputs are stored in `target/packages/`. Install the development dependencies above plus `libarchive-dev`, `libvulkan-dev`, `libwayland-dev`, `libfontconfig1-dev`, and `curl`. The scripts download PDFium if needed.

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
flatpak install --user target/packages/Panelope-0.1.0-x86_64.flatpak
flatpak run io.github.sett4.panelope
```

### GitHub Releases

Pushing a version tag matching `Cargo.toml` on `main` triggers GitHub Actions to build and publish both formats with SHA-256 checksums.

```sh
git switch main
git tag v0.1.0
git push origin v0.1.0
```

Use `./scripts/build-deb.sh` for local Debian packages.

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
