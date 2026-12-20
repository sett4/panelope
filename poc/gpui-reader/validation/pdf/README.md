# PDF reading validation using PDFium

English | [日本語](README.ja.md)

We added PDF support to the GPUI PoC to confirm whether the reader could offer the same controls for PDFs as for folders and CBZ archives.

![Spread containing an image page and a vector/text page](spread.png)

## Technical configuration

- PDFium chromium/8179 (160.0.8179.0), Linux x86_64 build.
- Rust binding pdfium-render 0.9.8.
- A dedicated PDFium thread opens the document, obtains page counts, renders pages, and releases resources sequentially.
- PDF pages are listed in document order. Page navigation, GPUI rendering, and prefetching are shared with image books.
- Resolution is calculated from the screen size and zoom in 512-pixel increments, with the longest edge limited to 4096 pixels. The cache key includes page number and resolution.
- The existing image remains visible when switching to a higher resolution, until the new rendering is ready. The application does not rasterize all pages in advance.

The Linux library was obtained from the [PDFium 8179 release](https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium%2F8179), and its published SHA-256 was verified. The distribution's license files are extracted alongside it. The Rust dynamic binding uses [pdfium-render](https://docs.rs/pdfium-render/0.9.8/pdfium_render/).

### Initialization validation

The first prototype disabled pdfium-render 0.9.8's thread_safe feature, so PDFium was not initialized and terminated during the first page render. A GDB stack trace identified the failure during PDFium page loading. The code of Pdfium::new in that version confirmed that initialization depends on the feature.

After enabling the feature, the configuration continued to confine PDFium objects to a dedicated thread. The fixed build completed the following rendering and interaction tests.

## Functional tests

| Item | Result |
| --- | --- |
| PDF containing text and vectors | Display successful |
| Scanned PDF containing only JPEGs | Display successful |
| Internal page order | Confirmed forward, backward, and rapid navigation in a 40-page PDF |
| Spread | Displayed pages 2 and 3 in the correct physical order for RTL |
| Page rotation | Displayed a page with 90-degree rotation as landscape |
| Rerendering when zooming | Rerendered the same page from 1024×1536 to 2048×3072 |
| Book switching | Successfully switched PDF to CBZ, CBZ to PDF, and PDF to another PDF |
| Corrupt PDF | Reported an error and did not terminate |
| Password-protected PDF | Reported that it was unsupported and did not terminate |
| PDFium missing | Reported a library loading error and did not terminate |

Spread, rotation, image-only PDFs, and zoom screens were operated and captured in an isolated Xvfb environment. Diagnostic-mode testing for zoom, spreads, rapid page turns, and book switching was also performed on a physical GPU. [Zoom screenshot](zoom.png)

## Measurements on a physical GPU

| Item | Conditions |
| --- | --- |
| GPU | AMD Radeon RX 6600 XT (RADV), confirmed through GPUI that rendering was not software-based |
| Window | Ubuntu, Wayland |
| Build | Rust 1.100.0, GPUI 0.3.0, release |
| Mixed PDF | 40 pages, approximately 174 KiB, vectors, text, and images, PDF page size 400×600 pt |
| Scanned PDF | 40 pages, approximately 88.7 MiB, source images 2400×3600 JPEG, page size 400×600 pt |
| Render resolution | Normal reading 1024×1536 (1536×1024 for landscape pages), zoom 2048×3072 |
| Trials | For each PDF, five alternating trials each with prefetching disabled and enabled. Same process; application cache cleared when reopening the book |
| Operation | 20 forward moves, 8 backward moves, 12 rapid moves at 5 ms intervals. Normal movement 180 ms after frame completion notification |
| Cache | 256 MiB, decode or rasterize one page at a time |
| Measurement | Image readiness, GPUI frame completion callback, /proc and DRM memory counters |

### Forward page turns

| Metric | Mixed PDF, no prefetch | Mixed PDF, prefetch | Scanned PDF, no prefetch | Scanned PDF, prefetch |
| --- | ---: | ---: | ---: | ---: |
| Successful frames | 100/100 | 100/100 | 100/100 | 100/100 |
| Cache hits | 0/100 | 100/100 | 0/100 | 100/100 |
| Median time until images ready | 5.6 ms | 0.026 ms | 32.6 ms | 0.026 ms |
| Median of trial medians for frame completion time | 19.2 ms | 15.7 ms | 49.1 ms | 16.2 ms |
| Range of trial medians for the same metric | 18.6–25.9 ms | 12.7–17.2 ms | 36.5–49.3 ms | 9.4–17.9 ms |
| Peak pixel cache size | 138 MiB | 162 MiB | 132 MiB | 150 MiB |

For scanned PDFs, page rasterization by PDFium took longer than in the mixed-PDF test. A prefetch hit removed that rasterization wait from the page turn. The measurements ended at the frame completion callback. They do not measure physical presentation on the monitor or GPU rendering alone. Individual times for reading, rasterization, and GPU transfer were not measured.

All trials displayed the correct page, 25, following rapid navigation, and stayed within the cache limit. No decode errors or timeouts occurred.

### Memory

| Metric | Mixed PDF | Scanned PDF |
| --- | ---: | ---: |
| Peak process RSS (VmHWM) | 305.2 MiB | 365.6 MiB |
| Maximum observed DRM resident VRAM | 197.3 MiB | 177.2 MiB |

Memory measurements cover the entire process across all trials, including zoom and switching books. The pixel cache cap and process memory are distinct metrics. Since PDF render resolutions differ from earlier CBZ tests that decoded source images directly, we do not compare speed or memory directly between formats.

## Launch and reproduction

From the repository root, open the [mixed.pdf](mixed.pdf) validation fixture. Where PDFium has already been acquired, the existing binary can open the file.

```bash
./poc/gpui-reader/target/release/panelope-poc poc/gpui-reader/validation/pdf/mixed.pdf
```

On a new environment, fetch the library and rebuild using the following commands.

```bash
./poc/gpui-reader/setup-pdfium.sh
mise exec -- cargo build --locked --release --manifest-path poc/gpui-reader/Cargo.toml
```

Generating test PDFs requires Python Pillow. To generate an image-only 40-page PDF, supply a validation CBZ containing RGB JPEGs.

```bash
python3 poc/gpui-reader/make_pdf_fixture.py /tmp/panelope-pdf
python3 poc/gpui-reader/verify.py --output-dir /tmp/panelope-pdf-mixed --fixture /tmp/panelope-pdf/mixed.pdf --trials 10
python3 poc/gpui-reader/make_pdf_fixture.py /tmp/panelope-pdf --scan-cbz /path/to/validation.cbz
python3 poc/gpui-reader/verify.py --output-dir /tmp/panelope-pdf-scan --fixture /tmp/panelope-pdf/scan-book.pdf --trials 10
```

- Mixed PDF [measurement data](mixed-result.json) and [run log](mixed-navigation.log)
- Scanned PDF [measurement data](scan-result.json) and [run log](scan-navigation.log)
- [PDF fixture generation script](../../make_pdf_fixture.py)

This validation used synthetic fixtures. Complex PDFs in real libraries, password input, extended reading sessions, and distribution packages containing native libraries remain topics for future validation.
