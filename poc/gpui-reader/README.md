# Panelope GPUI PoC

English | [日本語](README.ja.md)

An independent proof of concept to determine whether Rust and GPUI can support the core operations of a comic reader for Ubuntu.

![Two-page CBZ spread](screenshots/spread-rtl.png)

## Launch

```bash
mise install
cd poc/gpui-reader
mise exec -- cargo run --locked -- /path/to/book.cbz
```

The argument may be a bookshelf root folder, image file, image folder, ZIP or CBZ archive, or PDF. A folder containing images directly is also opened as a book. Without an argument, the bookshelf displays the home directory.

This PoC uses GPUI 0.3.0, GPUI Kit 1.0.0, and Rust 1.100.0. The Rust version is managed in [mise.toml](../../mise.toml) at the repository root. You can run `cargo run` directly if mise is already active in your shell.

Building with the X11 backend on Ubuntu requires development libraries for xcb, xkbcommon, xkbcommon-x11, and FreeType. The libxkbcommon-x11 runtime library was already installed in this environment, so the build used a linker symlink in a temporary directory. The standard development package `libxkbcommon-x11-dev` eliminates that workaround.

Reading PDFs requires the native PDFium library. On the first run, execute `./poc/gpui-reader/setup-pdfium.sh` from the repository root. It is already installed in the existing validation environment.

## New UI prototype

Launch the [interactive prototype based on the UI design guide](validation/ui-prototype/README.md) with `PANELOPE_UI_PROTOTYPE=1`.

## Controls

| Control | Action |
| --- | --- |
| Shelf | Show or hide the bookshelf |
| Pages | Toggle page thumbnails and click one to navigate |
| Drop external files | Open CBZ, PDF, or an image folder |
| Root… / Up | Select the bookshelf root / move to the parent folder |
| Bookshelf folder / CBZ or PDF | Expand or collapse / open a book |
| Bookshelf Open | Open the selected image folder or file |
| Open file / Open folder | Select an input source |
| Previous / Next | Move to the previous or next frame |
| Single / Spread | Switch between single-page and spread views |
| RTL / LTR | Change reading direction |
| − / ＋ / 100% | Zoom out, zoom in, or fit to the window |
| Left/right arrows, Space, PageUp / PageDown | Navigate pages |
| Home / End | First or last page |
| Ctrl+scroll | Zoom |
| Drag | Pan a zoomed image |
| F11 / Esc | Toggle or exit fullscreen |

## Implementation scope

- Load JPEG, PNG, WebP, folders, and ZIP or CBZ archives with natural ordering.
- Bookshelf using GPUI Kit Tree, asynchronous directory scanning, and an indicator for the open book.
- Page thumbnails in a virtual two-column grid. Generate only thumbnails in the visible range and manage them in a 64-image cache.
- External file drag and drop using GPUI ExternalPaths.
- Render PDF pages in page order using PDFium. Support images, text, vectors, and page rotation, and rerender when zoom changes.
- Single-page and spread views. The spread view displays the cover alone, then combines pages in pairs.
- Decode images on a worker and convert them to GPUI RenderImage objects.
- Identify books and render requests, and discard results for old books or obsolete prefetch requests. Decode one page at a time.
- Prefetch neighboring frames with a 256 MiB decoded-page cache.
- Limit the longest side of textures to 4096 pixels and release evicted textures.
- Limit each input to 64 MiB and set dimension and memory allocation limits for the image decoder.

At this stage, the viewer does not implement password-protected PDFs, RAR or 7z archives, spread detection for landscape images, or persistent history. RAR and 7z have been validated separately using Rust and libarchive.

## Validation results

| Item | Result |
| --- | --- |
| Rust 1.100.0 / GPUI 0.3.0 | Build succeeded |
| Wayland / X11 | Confirmed window launch and CBZ page loading |
| Folder / CBZ | Displayed the same test images in the same natural order |
| Spread | Displayed two pages and reversed their physical positions when switching RTL and LTR |
| Zoom | Visually confirmed enlargement from 100% to 125% |
| Large image | Decoded and displayed a scaled-down 4000×6000 JPEG |
| Long book | Opened a 200-page CBZ, moved from first to last page, and returned to the first page |

Spread, zoom, high-resolution, and long-book operations were tested in isolated Xvfb and software Vulkan environments. Subsequent validation used a physical Radeon RX 6600 XT to compare prefetching on and off and collect memory measurements. Dragging was also tested separately. Long-term memory measurements and detailed file picker tests remain future work. See the additional technical validation for fullscreen and scaling.

See [Prefetch and image cache validation](validation/README.md), [PDF validation](validation/pdf/README.md), and [Bookshelf and folder tree validation](validation/bookshelf/README.md) for results and reproduction instructions.

Additional validation is available for [Thumbnails](validation/thumbnails/README.md), [Drag and drop](validation/drag-drop/README.md), [Fullscreen and HiDPI](validation/display/README.md), and [RAR and 7z](validation/archives/README.md).

See [docs/design/README.md](../../docs/design/README.md) for design documentation.
