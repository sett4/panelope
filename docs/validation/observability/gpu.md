# Reader performance on a Radeon RX 6600 XT

## Wayland display measurements

Panelope `92cb1be` ran on Ubuntu 26.10, GNOME Shell 51.0 and RADV (Mesa 26.2.4). The capture used a private 1920 × 1200, 60 Hz Mutter virtual monitor, PipeWire 1.6.8 and GStreamer 1.28.7. The release executable's SHA-256 was `241555f7b65c9f24c139618ff572bba6f47d1ab524802a87c242f900fd72fe9f`.

### Reproduce the short checks

Use Python 3 with Pillow, PyGObject and the GStreamer bindings, the GStreamer PipeWire plugin, WirePlumber with its policy profile, GNOME Shell, 7z, libarchive, PDFium 8179 and an AMD GPU. Run one workload at a time from the repository root. The launcher creates a fresh home, D-Bus session and PipeWire server. Use the default window size, theme and display scale because the probes sample fixed coordinates.

```sh
set -e
cargo build --release --locked
export PDFIUM_LIB_PATH="$PWD/vendor/pdfium/lib/libpdfium.so"
results=$(mktemp -d)
for workload in burst paced formats zoom thumbnails
do
    GPU_WORKLOAD="$workload" bash docs/validation/observability/gpu.sh \
        target/release/panelope wayland > "$results/$workload.csv"
done
python3 docs/validation/observability/compare.py "$results"/*.csv
```

Each workload uses three pairs of fresh processes. Pair 2 starts with diagnostics enabled. Pairs 1 and 3 start with diagnostics disabled. Each process must have an AMD DRM client. Traced runs must report a hardware GPU and a complete session through `--summarize-logs` after Alt+F4. Diagnostic errors, rejected cache insertions, a page cache above 256 MiB or more than 64 cached thumbnails fail the run.

### How to read the samples

`capture_us` runs from the start of the D-Bus input call until the first matching monitor buffer arrives at the GStreamer sink. Both timestamps use the same monotonic clock. The measurement includes input delivery, compositing and capture transport. Physical display scanout lies outside the measurement. The [monitor probes](monitor.py) identify synthetic colors at two points on the page, measure zoomed width or check eight thumbnail cells. They run independently of the application logs.

The page-turn files include the initial position, which has no input latency. `input_us` is relative to that first check. `save_us` ends when the expected record appears in `library.json`. `frame_us` measures a separate internal callback on traced runs. A newer request can supersede a pending callback. Blank times indicate an unobserved event. RSS comes from the reader's `VmRSS` after the specified wait and can miss transient peaks.

### Switching under load

Both tests send Space through 60 single-page CBZs, each with a distinct solid-color JPEG. Each input follows the previous save by the specified wait. A final 400 ms lets the last book settle. All 720 saved positions were correct across both tests.

- [25 ms wait](burst.csv). The monitor identified 2–7 books per process including the first. Of 177 switches per setting, 9 appeared with tracing off and 10 with tracing on. All six processes showed the final book 62.4–79.5 ms after the last input. Traced runs recorded 4, 3 and 2 callbacks including startup. The callback count alone undercounts the observed pages.
- [100 ms wait](paced.csv). All 60 books appeared in order in each of the six processes. All three traced runs recorded 60 matching callbacks each.

For the 25 ms workload, check every save and require the final page and final traced callback. Intermediate images may be skipped. Compare coverage separately because computing percentiles only from images that appeared would bias the result.

### Formats and controls

- [Formats](formats.csv). Each process read ten pages each from CBZ, ZIP, 7z, CB7, PDF, RAR, CBR and an image folder. All 480 saved positions matched the monitor sequence. The archives and folder mix JPEG, PNG and WebP. RAR and CBR contain the same RAR5 bytes, generated with the [stored-entry fixture code](../../../poc/gpui-reader/validation/archives/make_fixture.py). This measures archive access with no RAR compression. The 100 ms wait starts after each save. For within-book latency, exclude the first page of each book. Each extension contributes 27 turns per trace setting. RAR medians were 27.70 ms off and 27.61 ms on. CBR medians were 27.54 ms off and 27.69 ms on.
- [Zoom](zoom.csv). The test presses `=` and `-` to visit 125%, 156.25%, 125%, 100%, 80% and 100% three times per process. The page must reach the scaled width of the 465 px fit image within 3 px. This measures the first matching geometry. Higher-resolution decoding can finish later.
- [Thumbnails](thumbnails.csv). The test opens Pages for an 84-page CBZ and scrolls three rows at a time, 12 times down and 12 times back. The monitor must show the correct eight consecutive thumbnails and keep page 1 in the reader. The expected range moves from 1–8 to 73–80 and back. Both controls tests wait 100 ms after each match before sampling RSS.

### Regression baseline

All 30 processes passed the required checks. The pooled medians with tracing on and off differed by less than 0.2 ms for each workload below. The three pairs provide a hardware-specific reference. They cannot resolve sub-millisecond effects reliably on this 60 Hz monitor.

The count per row pools the three processes for one setting. Latencies are milliseconds to the first matching capture. P95 uses the nearest rank. RSS shows the median first and last samples across three processes in MiB, followed by the largest sample from any of them.

| Workload | Trace | Count | Median | P95 | Max | RSS first → last | RSS peak | Review at (ms) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| Switching, 100 ms | Off | 177 | 74.28 | 99.14 | 104.35 | 130.6 → 424.5 | 425.6 | 118.39 |
| Switching, 100 ms | On | 177 | 74.12 | 95.92 | 104.38 | 130.7 → 374.4 | 398.8 | 117.40 |
| Within-book turns | Off | 216 | 27.61 | 39.58 | 58.99 | 184.5 → 418.0 | 419.1 | 66.80 |
| Within-book turns | On | 216 | 27.78 | 38.89 | 60.33 | 184.6 → 416.6 | 417.9 | 63.51 |
| Zoom | Off | 54 | 23.80 | 24.50 | 25.25 | 129.5 → 143.5 | 143.9 | 41.92 |
| Zoom | On | 54 | 23.81 | 24.77 | 26.15 | 129.4 → 143.4 | 144.1 | 42.81 |
| Thumbnail scrolling | Off | 72 | 89.27 | 122.41 | 122.47 | 259.6 → 270.2 | 270.3 | 139.13 |
| Thumbnail scrolling | On | 72 | 89.30 | 114.75 | 131.23 | 251.2 → 261.7 | 262.0 | 131.42 |

The 25 ms test showed median first → last RSS of 130.5 → 452.6 MiB off and 130.7 → 425.7 MiB on. The page cache reached 27,975,680 bytes in the formats test. Each traced thumbnail run reached 64 entries (2,785,280 bytes) and evicted 36. These short runs cover initial memory growth and eviction. Long-duration stability is outside this baseline.

[compare.py](compare.py) prints the recorded values with no arguments. Pass a new CSV with the same filename to compare one workload. Missing required observations and errors fail the comparison. For latency, the review threshold is the largest **per-process p95** of the three reference runs plus one refresh (16.67 ms). A new result triggers review when at least two of its three process p95s reach that threshold. This rule allows one slow run and a frame of capture jitter. Use the same GPU, display configuration, workload and tracing setting. Keep RSS descriptive because the number of observations and the runtime are small.

## Earlier page-turn measurements

The release binary from the main checkout at `ed503c6` used RADV on a GNOME virtual monitor (1920 × 1200). The display was virtual, the GPU was physical. Each process had an AMD DRM client. Traced runs identified the device and rejected software rendering. [Raw samples](gpu.csv) include the first page and every book change.

### Reproduce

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

### Results

The difference in save latency was smaller than run-to-run variation on Wayland. The 1 ms polling interval is close to the median. These measurements cannot establish the cost of diagnostics through presentation. Other isolated GNOME tests overlapped some trials.

All 20 processes reached all 60 positions. All ten traced processes reported 60 matching frame callbacks each. The CSV combines the Wayland phase with a separate X11 rerun after an interrupted combined run. Every X11 launch emitted one GPUI platform dependency error at startup, including with tracing off. The sanitized message omitted the cause. The X11 run exited unsuccessfully as intended. Treat its values as provisional. GPUI also emitted two dependency warnings per launch.

Each cell shows the median and range across five runs. For latency, each run contributes the median or nearest-rank p95 of its 54 within-book turns. RSS includes the first and last positions of the full sequence.

| Backend | Trace | Save p50 µs | Save p95 µs | Frame p50 µs | Frame p95 µs | First RSS MiB | Last RSS MiB |
|---|---|---|---|---|---|---|---|
| Wayland | Off | 1032.5 (969.5–1065.5) | 1189 (1152–3280) | | | 183.8 (182.8–184.2) | 414.3 (412.2–418.6) |
| Wayland | On | 998 (982.5–1047) | 1203 (1099–2252) | 3567.5 (3390–3708.5) | 8435 (5055–10588) | 183.6 (183.4–184.0) | 394.1 (390.4–413.8) |
| Xwayland | Off | 994 (993–1006.5) | 2093 (1220–2153) | | | 182.7 (182.5–183.3) | 415.4 (411.8–416.8) |
| Xwayland | On | 996 (986–1041) | 2101 (2054–2174) | 8782.5 (8363–9373.5) | 16186 (15938–16578) | 183.1 (182.5–183.3) | 414.5 (386.6–440.7) |

## Wayland reading and switching

Run each workload separately with the same PDFium setup as above:

```sh
GPU_WORKLOAD=reading bash docs/validation/observability/gpu.sh target/release/panelope wayland > /tmp/reading.csv
GPU_WORKLOAD=switching bash docs/validation/observability/gpu.sh target/release/panelope wayland > /tmp/switching.csv
```

Each workload starts a fresh process with tracing off, then another with tracing on. Reading uses 60 ten-page CBZs. Switching uses 60 single-page CBZs so every Space changes books. Each page is a synthetic solid-color 1200 × 1800 JPEG. After each save the driver waits 100 ms before sampling RSS and advancing. The first page has no input timing. Require all saved positions, an AMD DRM client, and the complete ordered sequence of traced frame callbacks.

One pair per workload on RADV RX 6600 XT, using the existing release executable (SHA-256 `4e69d1a403a64a3116bddc86c494a21149263010156d00c08233e5b09d8ede27`, build revision unverified). Values are median / inclusive p95 in milliseconds. [Reading samples](reading.csv) and [switching samples](switching.csv) passed all checks.

| Workload | Save off | Save on | Frame on |
| --- | ---: | ---: | ---: |
| Reading | 1.099 / 4.446 | 1.109 / 4.573 | 4.360 / 34.427 |
| Switching | 3.440 / 4.656 | 3.526 / 4.842 | 33.687 / 60.379 |

Reading RSS medians rose from 398.8 to 452.7 MiB off and 398.1 to 430.4 MiB on (first vs last 60 pages). The final three 60-page blocks had identical medians within each process. This roughly one-minute run cannot establish long-term stability or a regression threshold.

An exploratory 25 ms switching run recorded only two frame callbacks (epochs 1 and 15) despite observing all 60 saves. The table excludes this incomplete run. See [switching under load](#switching-under-load) for the independent capture with a final settling interval.

## Xwayland startup error

In a separate debug run, a breakpoint on `<panelope::diagnostics::DependencyLogger as log::Log>::log` caught the error in `gpui_platform_linux::linux::x11::client::current_pointer_device_states` during `X11Connection::attach`. To reproduce, pass a wrapper that runs the release binary under GDB to `gpu.sh` with the `x11` argument. Exclude debugger runs from timing samples.

On the private Mutter display, `XIQueryDevice(XIAllDevices)` returned only the virtual core and XTEST pointers and their keyboards. Both pointers exposed one button class and two valuator classes, with no scroll class. The vendored X11 client only retains devices with a horizontal or vertical scroll axis. An empty map triggers “Found no xinput mouse pointers.” even when pointers exist. The client continues with an empty map. Space-driven page turns do not exercise wheel input.

The original Xwayland samples remain inconclusive. A repeat with a scroll-capable device is deferred. The display thresholds apply to Wayland only.
