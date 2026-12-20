# GPUI UI prototype

English | [日本語](README.ja.md)

An interactive prototype of the wireframes from the [UI design guide](../../../../docs/design/ui-design.md). It uses GPUI 0.3.0, GPUI Kit 1.0.0, and the file tree, page rendering, and thumbnail processing from the existing PoC.

## Launch

Run from the repository root.

```bash
PANELOPE_UI_PROTOTYPE=1 mise exec -- cargo run --release --locked \
  --manifest-path poc/gpui-reader/Cargo.toml -- \
  'poc/gpui-reader/validation/ui-prototype/demo/Sample 01.cbz'
```

The `demo/` directory contains two CBZ books with original geometric pages for interaction testing. The argument can be replaced with a local comic file. Launch the original technical validation UI without setting the environment variable.

## Controls

- Use the left-side icons to switch between the bookshelf, pages, history, and bookmarks. Click the same icon again to close the panel.
- Drag the right edge of a panel to resize it.
- Use the top icons to choose files or folders, bookmark a book, switch between single-page and spread views, change reading direction, and toggle fullscreen. The icons show tooltips.
- Navigate pages with the bottom arrows, slider, and keyboard. The slider direction follows the reading direction.
- Use the bottom zoom and fit buttons. Enter fullscreen with F11 and return with Esc. In fullscreen, moving the pointer to the top or bottom edge shows the control bars, and the page fits the space excluding the bars.

The prototype retains history, bookmarks, and panel width while running. Only the dark theme is available. The initial minimum window size is 560 × 380 logical px. Persistence, a light theme, and final dimensions and colors are topics for the production implementation.

## On-screen validation

GPUI was actually launched in an isolated X11 environment, and screens were captured after mouse and keyboard interaction using XTest. Logs also confirmed that the prototype rendered its first page on the physical Ubuntu desktop with an AMD Radeon RX 6600 XT.

| Operation | Screenshot |
| --- | --- |
| Bookshelf and spread | [spread.png](spread.png) |
| Collapse the panel | [collapsed.png](collapsed.png) |
| Resize and reopen the panel | [resized.png](resized.png), [restored.png](restored.png) |
| Page thumbnails | [pages.png](pages.png) |
| History | [history.png](history.png) |
| Next book and bookmarks | [second-book.png](second-book.png), [bookmarks.png](bookmarks.png) |
| Page jump with slider | [seek.png](seek.png) |
| Fullscreen and control bars | [fullscreen.png](fullscreen.png), [fullscreen-controls.png](fullscreen-controls.png) |

The page fit calculation uses the rendering rectangle allocated by GPUI. The X11 test checked the bottom edge of the page both in normal view and in fullscreen with the control bars visible. In fullscreen, spread width also shrank to fit the area excluding bar height.

See [x11.log](x11.log) for validation logs. Reproduction requires Xvfb, Python 3, python-xlib, Pillow, and the llvmpipe Vulkan ICD. Use a dedicated, unused display number.

```bash
Xvfb :108 -screen 0 1440x1000x24 -nolisten tcp -ac &
xvfb_pid=$!
trap 'kill "$xvfb_pid" 2>/dev/null || true' EXIT
sleep 1
python3 poc/gpui-reader/validation/ui-prototype/check_x11.py \
  --display :108 \
  --binary poc/gpui-reader/target/release/panelope-poc \
  --book 'poc/gpui-reader/validation/ui-prototype/demo/Sample 01.cbz' \
  --out /tmp/panelope-ui-prototype-x11
```
