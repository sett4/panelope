# Page cache across book changes

Panelope at `a2d3f6a` ran on a Radeon RX 6600 XT with RADV and a dedicated 1600 × 1100 Xwayland display. Each of five fresh processes opened five CBZ books in sequence. Each book contained 100 solid-color JPEGs at 1200 × 1800 pixels. The reader used its default window size and prefetched pages. Debug tracing was enabled.

## Results

All 2,500 pages produced frame events. Each of the 25 books cleared the page cache once, decoded 100 pages and evicted five. The peak was 265,768,960 bytes in every book. At 2,797,568 bytes per decoded page, 95 pages fit in 256 MiB and 96 do not.

| Sample | RSS median and range in MiB | Resident VRAM median and range in MiB |
| --- | --- | --- |
| Last page, 25 samples | 649.39 (646.79 to 652.44) | 152.41 (152.32 to 152.41) |
| First page after switching, 20 samples | 227.27 (219.86 to 269.75) | 56.41 (56.35 to 56.41) |

Memory fell after every switch. Within a process, the fifth book ended a median 2.59 MiB above the first in RSS, with differences ranging from −0.07 to +2.77 MiB. The samples show no consistent increase at every switch. These short runs cannot rule out slower growth during hours of reading or predict memory use with complex images.

A separate preliminary run overlapped the start of the measurement. The counters cover only the measured process. GPUI logged two dependency warnings per launch without details. No decode or texture release failure appeared in the checked events.

## Measurement

[The script](switch.py) waits for the expected book epoch and page in each `frame` event before sending Space. Space at the last page opens the next book. The script checks all 100 decoded page numbers, a single page-cache clear per book, eviction activity and the 256 MiB limit.

[The CSV](gpu.csv) records two samples per book. RSS and resident VRAM come from the reader process 200 ms after the first and last frame events. RSS comes from `VmRSS` in `/proc/PID/status`. VRAM sums `drm-resident-vram` in `/proc/PID/fdinfo` once per PCI device and DRM client. These samples can miss transient peaks. The page cache counts decoded image bytes and has a separate limit. Cache peaks and counters include events through the sampled frame, before the 200 ms wait.

## Reproduction

Use Linux with a Wayland session, Xwayland, xauth, mcookie, xdotool, Python 3, Pillow and a DRM driver that reports resident VRAM in KiB. Run the following in a subshell at the repository root. Choose an unused X display number. The script sends keys to the focused window on that display, so keep it separate from your desktop.

```sh
(
	set -eu
	cargo build --locked --release
	export DISPLAY=:138
	export PANELOPE_TEST_DISPLAY="$DISPLAY"
	export XAUTHORITY="$(mktemp)"
	xauth add "$DISPLAY" . "$(mcookie)"
	Xwayland "$DISPLAY" -auth "$XAUTHORITY" -nolisten tcp -geometry 1600x1100 &
	server=$!
	trap 'kill "$server" || true; rm -f "$XAUTHORITY"' EXIT
	sleep 1
	kill -0 "$server"
	python3 docs/validation/cache/switch.py target/release/panelope > switch.csv
)
```
