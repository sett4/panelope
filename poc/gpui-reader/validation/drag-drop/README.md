# External file drag and drop validation

English | [日本語](README.ja.md)

## Objective

Confirm that the Ubuntu comic reader can receive file paths from another application and display pages through the existing book-opening process.

## Results

We performed actual mouse drags from an independent GTK4 sender application to the GPUI 0.3.0 viewer in isolated Xvfb :103 (1800×1000, software Vulkan). The data was the standard `text/uri-list` format (file URI).

| Dropped item | Result |
| --- | --- |
| CBZ file path containing spaces | Displayed first page and reflected tree selection |
| PDF file path containing spaces | Rendered first page using PDFium and reflected tree selection |
| Image folder | Displayed first page as an image book and reflected tree selection |

Actual screenshots of [CBZ](drop-1.png) / [PDF](drop-2.png) / [Image folder](drop-3.png). Logs are saved for [GPUI](x11.log) and the [GTK sender](source.log).

![Result of dropping an external PDF](drop-2.png)

## Implementation

GPUI provides `ExternalPaths` as the value of external file drops, with `paths()` returning a slice of `PathBuf`. Register `on_drop` on the root div that constructs Reader, reusing the normal file-opening process. If multiple files are dropped, the policy is to open the first.

```rust
.on_drop(cx.listener(|reader, paths: &gpui::ExternalPaths, window, cx| {
    if let Some(path) = paths.paths().first() {
        reader.open(path.clone(), window, cx);
    }
}))
```

In GPUI's Linux implementation, X11 XDND and Wayland `wl_data_device` each receive URIs and convert them into a common `FileDropEvent`. The primary sources for the tested version are Cargo's `gpui-0.3.0/src/window.rs` and `gpui_platform_linux-0.3.0/src/linux/{x11,wayland}/client.rs`.

## Reproduction

Build the GPUI PoC in release mode under Ubuntu and ensure it can load PDFium. Prepare a CBZ, PDF, and image folder with four image pages, together with a root folder containing them.

The test requires GTK4 Python GI bindings, Xvfb, XTest, xwininfo, and ffmpeg. Run it in an Xvfb server isolated from existing applications.

```bash
# Terminal 1
Xvfb :103 -screen 0 1800x1000x24 -nolisten tcp -ac

# Terminal 2 (repository root)
export DISPLAY=:103
export PDFIUM_LIB_PATH="$PWD/poc/gpui-reader/vendor/pdfium/lib/libpdfium.so"
/usr/bin/python3 poc/gpui-reader/validation/drag-drop/check_x11.py \
  "$PWD/poc/gpui-reader/target/release/panelope-poc" /tmp/panelope-drop-result \
  /path/to/library "/path/to/library/Volume 2.cbz" \
  "/path/to/library/Volume 10.pdf" /path/to/library/Images
```

The script places the GTK sender window and viewer side by side and performs actual drags using XTest. It checks each drop event and the resulting new first-page render in the logs, and takes screenshots.

## Additional validation with Nautilus (Ubuntu's default file manager)

We launched Nautilus itself in an isolated GNOME headless Wayland session and a separate Xvfb :108 session. D-Bus, HOME, and XDG settings used separate temporary directories, and no input was sent to the real user's desktop.

| Sender and window backend | CBZ | PDF | Image folder |
| --- | --- | --- | --- |
| Nautilus / GNOME Wayland / stock GPUI 0.3.0 | Pass | Pass | Pass |
| Nautilus / X11 / stock GPUI 0.3.0 | Not received | Not tested | Not tested |
| Nautilus / X11 / URI-list-only diagnostic build | Pass | Pass | Pass |

On Wayland, actual drags from a virtual mouse caused Nautilus itself to call `wl_data_device.start_drag`. The receiver selected `text/uri-list`, and `wl_data_device.drop`, external path receipt, and first-page rendering were logged for all three items. The protocol excerpts for both sides were saved in the [receiver log](nautilus-wayland-receiver.log) and [sender log](nautilus-wayland-sender.log). Wayland screen capture was denied in the isolated session, so the test used protocol and page-rendering logs as evidence.

On X11, we selected a file and moved the copy cursor to the viewer, as shown in the [Nautilus screenshot during dragging](nautilus-before-actual-drop.png). With stock dependencies, the callback was never invoked ([unpatched log](nautilus-unpatched.log)). The same happened in the initial prototype that passed only GTK4's typed FileList.

The `xdnd_is_atom_supported` function in GPUI's X11 backend accepts TEXT, STRING, UTF8_STRING, TEXT_PLAIN, and other formats and selects the first matching one. The following SelectionNotify handler parses the selected data as URI lines. In a separate crate copy for diagnosis, we restricted the accepted format to `text/uri-list`. The [diagnostic log](nautilus-patched.log) confirmed that URI-list (246, the identifier in that session) was the second of the two atoms offered by Nautilus, the URI was returned, and all three drops and page displays succeeded.

![PDF opened from Nautilus using the X11 diagnostic build](nautilus-pdf-patched.png)

[CBZ result](nautilus-cbz-patched.png) / [Image folder result](nautilus-folder-patched.png)

The diagnostic source changes are recorded in a [patch including additional logging](x11-uri-diagnostic.patch) and a [URI-list-only patch](x11-uri-only.patch). Neither was applied to the distributed PoC dependencies. For formal X11 support, GPUI should consider prioritizing URI-list and falling back to formerly valid formats as needed.

### Reproducing additional tests

Prepare `Library/01 Manga/Images/`, `Volume 2.cbz`, and `Volume 10.pdf` in the same test layout. The scripts use fixed coordinates, so use the same Nautilus list view and screen size. Wayland requires GNOME Shell headless and the Mutter RemoteDesktop API. X11 requires Xvfb, Nautilus, XTest, and ffmpeg.

```bash
export PDFIUM_LIB_PATH="$PWD/poc/gpui-reader/vendor/pdfium/lib/libpdfium.so"
bash poc/gpui-reader/validation/drag-drop/run_nautilus_wayland.sh \
  "$PWD/poc/gpui-reader/target/release/panelope-poc" /path/to/Library /tmp/nautilus-wayland
bash poc/gpui-reader/validation/drag-drop/run_nautilus_x11.sh \
  "$PWD/poc/gpui-reader/target/release/panelope-poc" /path/to/Library /tmp/nautilus-x11
```

The latter X11 test reproduces the failure with stock dependencies. To reproduce success, provide a binary built with a separate copy of `gpui_platform_linux` containing the diagnostic patch, specified in Cargo's `[patch.crates-io]`.

## Current limitations

External drops were confirmed on Ubuntu GNOME Wayland. X11 interoperability with real Nautilus requires a fix. Comprehensive validation of multiple items, network URIs, drag cancellation, and invalid files remains pending.
