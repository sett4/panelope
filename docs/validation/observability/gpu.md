# Page turns on a Radeon RX 6600 XT

The release binary from the main checkout at `ed503c6` used RADV on a GNOME virtual monitor (1920 × 1200). The display was virtual, the GPU was physical. Each process had an AMD DRM client. Traced runs identified the device and rejected software rendering. [Raw samples](gpu.csv) include the first page and every book change.

## Reproduce

Use Ubuntu with GNOME Shell, Xwayland, Python 3 with PyGObject and Pillow, 7z, the AMDGPU driver and PDFium. Run from the repository root.

```sh
cargo build --release --locked
PDFIUM_LIB_PATH="$PWD/vendor/pdfium/lib/libpdfium.so" bash docs/validation/observability/gpu.sh target/release/panelope > /tmp/pages.csv
```

Append `wayland` or `x11` to select one backend. The launcher uses a private session bus, home and runtime directory. The X11 test uses Mutter's Xwayland display. The script exits unsuccessfully if traced runs contain errors, retaining the samples for investigation.

Each backend runs five pairs of fresh processes, diagnostics off then on. Space advances through CBZ, ZIP, 7z, CB7, PDF and a folder in that order. Each contains ten synthetic 1200 × 1800 pages. The archives and folder mix JPEG, PNG and WebP. The PDF uses Pillow's PDF writer.

- `save_us` starts before Mutter receives the key and ends when the expected book and page appear in library.json. This includes D-Bus, polling at 1 ms intervals and JSON parsing. The application saves progress before requesting the frame.
- `frame_us` measures the internal page request through GPUI's next-frame callback. Only traced runs supply this value. The script verifies the sequence of book epochs and page numbers.
- `rss_kib` samples VmRSS 100 ms after observing each save. These samples can miss peaks.
- `run_errors` repeats the process error count on each row. Empty cells indicate unavailable measurements.

## Results

The difference in save latency was smaller than run-to-run variation on Wayland. The 1 ms polling interval is close to the median. These measurements cannot establish the cost of diagnostics through presentation. Other isolated GNOME tests overlapped some trials.

All 20 processes reached all 60 positions. All ten traced processes reported 60 matching frame callbacks each. The CSV combines the Wayland phase with a separate X11 rerun after an interrupted combined run. Every X11 launch emitted one GPUI platform dependency error at startup, including with tracing off. The sanitized message omitted the cause. The X11 run exited unsuccessfully as intended. Treat its values as provisional. GPUI also emitted two dependency warnings per launch.

Each cell shows the median and range across five runs. For latency, each run contributes the median or nearest-rank p95 of its 54 within-book turns. RSS includes the first and last positions of the full sequence.

| Backend | Trace | Save p50 µs | Save p95 µs | Frame p50 µs | Frame p95 µs | First RSS MiB | Last RSS MiB |
|---|---|---|---|---|---|---|---|
| Wayland | Off | 1032.5 (969.5–1065.5) | 1189 (1152–3280) | | | 183.8 (182.8–184.2) | 414.3 (412.2–418.6) |
| Wayland | On | 998 (982.5–1047) | 1203 (1099–2252) | 3567.5 (3390–3708.5) | 8435 (5055–10588) | 183.6 (183.4–184.0) | 394.1 (390.4–413.8) |
| Xwayland | Off | 994 (993–1006.5) | 2093 (1220–2153) | | | 182.7 (182.5–183.3) | 415.4 (411.8–416.8) |
| Xwayland | On | 996 (986–1041) | 2101 (2054–2174) | 8782.5 (8363–9373.5) | 16186 (15938–16578) | 183.1 (182.5–183.3) | 414.5 (386.6–440.7) |

Before setting regression thresholds, investigate the X11 error and measure presentation independently of tracing. RAR/CBR, sustained reading, rapid switching, zoom and thumbnail scrolling remain untested in this comparison.
