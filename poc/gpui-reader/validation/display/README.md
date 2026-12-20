# Fullscreen and HiDPI validation

English | [日本語](README.ja.md)

We tested whether GPUI 0.3.0 window operations and rendering scale changes work on Ubuntu while maintaining PDF display. The tests used GPUI's `Window::toggle_fullscreen()`, `Window::viewport_size()`, and `Window::scale_factor()` with the existing PDF resolution update process. The reader itself required no additional changes.

## X11

We used isolated Xvfb at 2560×1800 px, llvmpipe, and a minimal EWMH window manager that responds to fullscreen requests. The test opened the existing mixed.pdf, sent F11 and Esc using XTest, and observed physical window dimensions, PDF display, and resizing. The test was repeated with the integrated build containing thumbnails and drag and drop.

| Scale | Initial window | F11 fullscreen | Esc restore | Resized |
| --- | --- | --- | --- | --- |
| 100% | 1120×820 | 2560×1800 | 1120×820 | 900×640 |
| 200% | 2240×1640 | 2560×1800 | 2240×1640 | 1800×1280 |

After each operation, the viewer retained the first page and fit it in the available display area, including the sidebar. The PDF render edge length changed 1024→2560→1024 px at 100% and from 2048 px initially to 1536 px after resizing at 200%. Edge lengths are resolution buckets in 512 px increments, so fullscreen and the initial window can use the same bucket.

![Fullscreen at 200%](scale2-fullscreen.png)

[100% initial](scale1-initial.png) · [100% fullscreen](scale1-fullscreen.png) · [100% restored](scale1-restored.png) · [100% resized](scale1-resize.png)

[200% initial](scale2-initial.png) · [200% restored](scale2-restored.png) · [200% resized](scale2-resize.png)

Saved images are captures of the actual windows scaled down to a maximum of 1280×900. Physical dimensions are recorded in [x11-result.log](x11-result.log), and PDF render requests and frames are recorded in [scale1.log](scale1.log) and [scale2.log](scale2.log).

## Wayland

We launched GNOME Shell (Mutter) headless on physical hardware with a dedicated Wayland socket, dedicated D-Bus session, and temporary configuration directory. The virtual monitor was 2560×1800 px, with an AMD Radeon RX 6600 XT rendering device. The test sent F11 and Esc to the existing PoC binary from an isolated remote input session. Scale changes were applied through Mutter's DisplayConfig API.

| Scale | preferred_scale | Fullscreen logical size | Esc restored logical size | PDF edge length in normal view |
| --- | --- | --- | --- | --- |
| 100% | 120 | 2560×1800 | 1080×780 | 1024 px |
| 125% | 150 | 2048×1440 | 1080×780 | 1536 px |
| 200% | 240 | 1280×900 | 1080×780 | 2048 px |

At all three scales, the Wayland protocol confirmed that the compositor configured the corresponding dimensions in response to the client's `xdg_toplevel.set_fullscreen` and `unset_fullscreen` requests. PDF resolution requests and frame completion logs were also confirmed after scale changes. Scale is communicated in units of 1/120.

See [wayland-result.log](wayland-result.log) and [wayland-events.log](wayland-events.log) for evidence. The GNOME screenshot D-Bus API refused access, so no visual Wayland screenshots were obtained. Wayland validation relied on protocol and rendering logs. X11 validation also included the rendered screen.

## Reproduction

Use the existing release binary and PDF test data. The X11 script requires Python 3, python-xlib, Pillow, and Xvfb with XTest support. Use an unused display number dedicated to the test.

```bash
Xvfb :107 -screen 0 2560x1800x24 -nolisten tcp -ac &
xvfb_pid=$!
trap 'kill "$xvfb_pid" 2>/dev/null || true' EXIT
sleep 1
python3 poc/gpui-reader/validation/display/check_x11.py \
  --display :107 \
  --binary poc/gpui-reader/target/release/panelope-poc \
  --pdf poc/gpui-reader/validation/pdf/mixed.pdf \
  --out /tmp/panelope-display-x11
```

The Wayland validation requires GNOME Shell headless mode, GNOME Mutter RemoteDesktop and DisplayConfig D-Bus APIs, Python 3 PyGObject, and dbus-run-session. Use the script that starts a dedicated environment. It does not send input to the existing desktop.

```bash
poc/gpui-reader/validation/display/check_wayland.sh \
  poc/gpui-reader/target/release/panelope-poc \
  poc/gpui-reader/validation/pdf/mixed.pdf \
  /tmp/panelope-display-wayland
```

## Decision

GPUI's existing APIs support switching between windowed and fullscreen modes and rerendering PDFs based on the scale. This was confirmed on both X11 and GNOME Wayland. No result prevented adopting the technology.

Scale changes during moves between physical monitors, multiple monitors, hiding controls in fullscreen, layouts with differing image aspect ratios, and other Wayland compositors remain topics for production validation. This Wayland test covered only virtual-monitor scale changes and real compositor behavior.
