# GPUI prefetch and image cache validation

English | [日本語](README.ja.md)

Tests on a physical GPU under Ubuntu investigated whether prefetching improves comic page turns and whether the page cache stays within its limit.

## Implementation

- The UI thread owns the decoded-image cache for each book.
- Decode pages needed for the latest requested frame first. Then prepare the next frame in the reading direction, the preceding frame in the reverse direction, and the frame two steps ahead in the reading direction, in that order.
- Decode one page at a time on the CPU. Discard results for the previous book after switching books and results that become obsolete after navigation.
- Manage a 256 MiB limit based on the total size of decoded BGRA pixels. Protect pages needed by the current frame and high-priority pages, and evict unnecessary pages using LRU. Request that GPUI release their GPU textures.

## Measurement conditions

| Item | Conditions |
| --- | --- |
| OS / rendering | Ubuntu, Wayland, Vulkan |
| GPU | AMD Radeon RX 6600 XT (RADV NAVI23), confirmed through GPUI device identification that software rendering was not in use |
| Build | Rust 1.100.0, GPUI 0.3.0, Cargo release |
| Input | 40 pages of synthetic comic images, each a 2400×3600 JPEG, CBZ approximately 88.69 MiB |
| Cache | 256 MiB for both modes, with the application image cache cleared whenever the book was reopened |
| OS file cache | Warmed by reading the same archive before measurement |
| Operation | Five alternating trials each with prefetching disabled and enabled. Each trial used 20 forward moves, 8 backward moves, and 12 rapid moves at 5 ms intervals |
| Normal page turns | Send the next request 180 ms after the frame completion notification |
| Threads | One decode worker, same binary for both modes |
| Memory collection | Sample /proc VmRSS and VmHWM and DRM client fdinfo every 50 ms |

The diagnostic mode invoked the same page navigation process as ReaderController inside a GPUI window. Time from the request until all page images were ready was measured separately from time until the GPUI frame completion callback. Physical pixel presentation time on the display was not measured.

## Measurement results

| Metric | Prefetch disabled | Prefetch enabled |
| --- | ---: | ---: |
| Successful forward frames | 100/100 | 100/100 |
| Forward decoded-cache hits | 0/100 | 100/100 |
| Median time until images ready | 51.4 ms | 0.023 ms |
| Median time until frame completion (median of trial medians) | 85.2 ms | 50.0 ms |
| Range of trial medians for frame completion time | 83.5–94.8 ms | 49.6–51.4 ms |
| Backward cache hits | 30/40 | 40/40 |
| Peak decoded cache size | 230.7 MiB | 230.7 MiB |

With prefetching enabled, forward frame completion time was about 41% shorter for this reading pattern and image size. Reducing image preparation time eliminated synchronous waits for decoding. Frame processing and callback latency remained after preparation. Individual GPU upload, rendering, and scheduling times were not measured.

All 10 trials included navigation at 5 ms intervals, and all displayed the correct final page, 25. When switching books, the reader discarded results from the previous book and displayed the first page of the new one. No decode errors were recorded.

## Memory

| Item | Maximum observed value (same process across all 10 trials) |
| --- | ---: |
| Decoded page cache | 230.7 MiB (7 pages) |
| Process RSS (sample maximum) | 757.4 MiB |
| Process RSS (OS peak) | 770.1 MiB |
| DRM resident VRAM | 201.6 MiB |

The 256 MiB cap applies only to decoded pixels held in the cache. It excludes decoder scratch buffers, GPUI internal memory, GPU atlases, and other allocations. RSS and VRAM are maximum observations for the entire process. They cannot be simply added or interpreted as memory differences between prefetch modes. Long-term memory trends and memory optimization by resolution remain future validation topics.

## Additional functional tests

- After implementing the cache, screenshots from an isolated Xvfb environment confirmed that the pixel colors on the left and right of folder and CBZ spreads matched the expected reading direction.
- Dragging after zoom moved the image viewport, and fitting restored the original view.
- Xvfb could not use DRI3, so GPUI selected llvmpipe. This auxiliary validation is separate from the physical GPU measurements above.

Detailed tests of the file picker and fullscreen, and long-term memory measurements on a physical GPU, remain outstanding.

## Reproduction

Build in release mode from the repository root and run the diagnostic script. Generating synthetic images requires Python Pillow and NumPy.

```bash
mise exec -- cargo build --locked --release --manifest-path poc/gpui-reader/Cargo.toml
python3 poc/gpui-reader/verify.py --output-dir /tmp/panelope-validation --trials 10
```

The measurement opens a real window and automates its operation. Add `--switch /path/to/book.cbz` to test switching to another book. In this environment, missing X11 development packages were bypassed with temporary links to existing runtime libraries.

- [Measurement data](result.json)
- [Run log](navigation.log)
- [Validation script](../verify.py)
