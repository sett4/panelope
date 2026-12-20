# Page thumbnail validation

English | [日本語](README.ja.md)

## Objective

Confirm that readers of comics with hundreds of pages can generate and display only visible thumbnails and move to arbitrary pages.

![Navigated to page 211 of a 300-page CBZ](selected.png)

## Implementation

- GPUI's `uniform_list` creates a two-column thumbnail grid and virtualizes it by row.
- Limit image edge length to 128px. Reuse the existing Book for image folders, CBZ files and PDFs. PDFium renders directly at thumbnail dimensions.
- Select visible thumbnails after processing the reading page and prefetch requests. Decode only one item at a time, and reevaluate reading-page priority after each completion.
- Compare thumbnail results against the current book generation and visible range. When switching books, discard the cache and release textures.
- The image cache holds 64 items, with a maximum of 4 MiB of RGBA pixel data. If the cache is full, discard old results outside the visible range. If there are more than 64 thumbnails that fit on the screen, load the rest after scrolling.

The Pages button at the top toggles the panel, and clicking a thumbnail navigates to that page.

## Measurement results

One interaction test each was performed on the prototype and integrated binary using Ubuntu, GPUI 0.3.0, release builds, Xvfb 1280×900, and llvmpipe. Both produced the same counts and cache limits. The following are results from the integrated binary ([log](x11.log)).

| Item | Result |
| --- | --- |
| Open a 300-page CBZ and show Pages | Generated only the 10 initially visible pages, with the rest ungenerated |
| Scroll 200 times with the wheel | Generated 218 thumbnails, selected page 211, and displayed its main content |
| Cache limit | 64 images, peak pixel data 2,785,280 B (approximately 2.66 MiB) |
| Switch to 40-page PDF | Displayed new thumbnails from page 1, including rotated pages |
| Switch to 12-page image folder | Confirmed updates to both main content and thumbnails |
| Close Pages | Repositioned the content without losing the current page |

These cache byte counts represent the sum of `width × height × 4`, rather than process RSS or actual GPU memory usage. The input was numbered 800×1200 synthetic JPEGs. The displayed numbers and selection state were confirmed visually. We have not performed performance comparisons of decoding actual images, responsiveness during fast scrolling, or long-term memory use.

[Initial view](initial.png) · [PDF](pdf.png) · [Image folder](folder.png) · [Panel closed](hidden.png)

## Reproduction

Build in release mode from the repository root, then start an isolated Xvfb instance. Requires Python 3, Pillow, DejaVu Sans, XTest, ffmpeg, and xwininfo.

```sh
mise exec -- cargo build --release --locked --manifest-path poc/gpui-reader/Cargo.toml
Xvfb :104 -screen 0 1280x900x24 -nolisten tcp -ac &
display_pid=$!
DISPLAY=:104 python3 poc/gpui-reader/validation/thumbnails/check_x11.py "$(mktemp -d)"
kill "$display_pid"
```

To run normally on physical hardware, open any book and press the Pages button.

## Decision

Combining GPUI's virtual grid with the existing decode process worked for thumbnail display. During production implementation, consider using reduced-size decoding where the image decoder supports it, thumbnail prioritization and cancellation, cache reuse, and resolution adjustment based on width or GPU scale.
