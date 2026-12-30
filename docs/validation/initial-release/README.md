# Initial release acceptance testing

English | [日本語](README.ja.md)

Testing used Panelope 0.1.0, the root Cargo package, on Ubuntu 26.10 amd64. X11 tests ran on an isolated Xvfb server. Wayland tests ran in an isolated GNOME headless session. X11 image tests used software Vulkan rendering.

## Verified operations

| Area | Result |
| --- | --- |
| Image folders, CBZ, CBR, solid CB7, and PDF | Rendered the first and last pages |
| Single page and right-to-left spread | Displayed pages 2 and 3 on the right and left, respectively |
| Landscape splitting | Rendered the right half followed by the left half. Verified pixel colors with green and red test images |
| History, bookmarks, and reading progress | Resumed at the saved position at the end of the book after restarting |
| Automatic page advance | Rendered the first page of the next book 15 seconds after reaching the last page |
| X11 Nautilus | Dropped a CBZ, PDF, and image folder and rendered the first page |
| Wayland | Displayed a PDF and verified F11 and Esc at scale factors of 1.0, 1.25, and 2.0 |
| Debian package | Rendered a PDF using the extracted binary and bundled PDFium |

[Spread](spread.png) · [Landscape right half](split-right.png) · [Landscape left half](split-left.png) · [Resume](resume-after.png) · [Auto advance to next book](auto-next.png) · [Settings](settings-appearance.png)

[X11 drop log](x11-drop.log), [Wayland protocol log](wayland.log), and [PDF rendering log from the package](package-pdf.log).

## Cache during continuous reading

The release build read a 200-page CBZ containing 1200 × 1800-pixel images, advancing one page at a time from start to finish. This was a single run with software Vulkan and an image cache resolution of 1024 pixels.

- The log confirmed that all 200 pages rendered.
- The cache peaked at 265,768,960 bytes (253.5 MiB), within the configured limit of 256 MiB.
- Process RSS was nearly constant, from 865,880 KiB at page 125 to 866,008 KiB at page 200.

RSS includes software rendering, the application, and allocations beyond the image cache. This measurement was not used to estimate memory use on a physical GPU or during extended reading of large real-world books. [Cache log](cache.log)

## Tests

`cargo test --locked` verified that folders in natural sort order and ZIP archives yield equivalent images, opening starts at the selected image, spread planning handles covers, landscape pages, and the end of a book, and splitting follows the reading direction.

## Real-world comic files

The following five types were opened read-only from a comic folder specified by the user. The first, next, and last page rendered in each case.

| Input | Pages |
| --- | ---: |
| ZIP | 186 |
| RAR | 197 |
| 7z | 178 |
| PDF | 202 |
| JPEG folder | 205 |

The JPEG folder contained 205 macOS AppleDouble sidecar files corresponding to the image names, causing image decoding to fail on the first attempt. The test was repeated after filtering out `._` and `__MACOSX` sidecar files during page enumeration in both folders and archives. All 205 pages in the folder were read sequentially. The cache peaked at 268,079,104 bytes, within the 256 MiB limit. Process RSS grew from 781,892 KiB at page 125 to 820,668 KiB at page 200. A [follow-up on a physical GPU](../cache/README.md) measures repeated book changes with synthetic JPEGs.

The test materials omit comic images, library names, and file paths.

## Settings and file selection

- Switched to the [light theme](settings-light.png) and verified that the setting was saved.
- Used the GTK file picker portal to render pages after both [file selection](picker-file-result.png) and [folder selection](picker-folder-result.png). The GNOME portal appeared as a black window in isolated X11, so the operations were tested using the GTK portal.
- On GNOME Wayland, Panelope (release build, checkout `ed503c6`) opened a [red CBZ page](gnome-wayland-file.png) and a [green folder page](gnome-wayland-folder.png) in separate sessions. Use the two toolbar pickers with a single PNG in each book. In an isolated 1440 × 1080 Mutter session with software rendering, D-Bus showed FileChooser.OpenFile reaching Nautilus, with directory=true for the folder. Both responses returned code 0 and the expected URI. Each reader logged a frame for page 1. The document portal FUSE mount failed, so this covers local files outside Flatpak.
