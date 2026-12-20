#!/usr/bin/env python3
"""Run the reader on a disposable X11 server with a tiny EWMH test WM."""
import argparse
import os
from pathlib import Path
import subprocess
import time
from PIL import Image
from Xlib import X, Xatom, XK, display
from Xlib.ext import xtest

parser = argparse.ArgumentParser()
parser.add_argument("--display", default=":107")
parser.add_argument("--binary", type=Path, required=True)
parser.add_argument("--pdf", type=Path, required=True)
parser.add_argument("--out", type=Path, required=True)
args = parser.parse_args()
assert args.display.startswith(":") and args.display[1:].isdigit() and int(args.display[1:]) >= 100
args.out.mkdir(parents=True, exist_ok=True)

d = display.Display(args.display)
root = d.screen().root
root.change_attributes(event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
state_atom = d.intern_atom("_NET_WM_STATE")
fullscreen = d.intern_atom("_NET_WM_STATE_FULLSCREEN")
focused = d.intern_atom("_NET_WM_STATE_FOCUSED")
root.change_property(d.intern_atom("_NET_SUPPORTED"), Xatom.ATOM, 32, [state_atom, fullscreen, focused])
d.sync()
restore = {}

def geometry(w):
    g = w.get_geometry()
    return (g.x, g.y, g.width, g.height)

def events():
    while d.pending_events():
        e = d.next_event()
        if e.type == X.MapRequest:
            e.window.map()
            e.window.change_property(state_atom, Xatom.ATOM, 32, [focused])
            e.window.set_input_focus(X.RevertToParent, X.CurrentTime)
        elif e.type == X.ConfigureRequest:
            values = {name: getattr(e, name) for bit, name in [
                (X.CWX, "x"), (X.CWY, "y"), (X.CWWidth, "width"),
                (X.CWHeight, "height"), (X.CWBorderWidth, "border_width"),
                (X.CWStackMode, "stack_mode")] if e.value_mask & bit}
            e.window.configure(**values)
        elif e.type == X.ClientMessage and e.client_type == state_atom:
            action, first, second, *_ = e.data[1]
            if fullscreen not in (first, second):
                continue
            w = e.window
            enable = action == 1 or (action == 2 and w.id not in restore)
            if enable and w.id not in restore:
                restore[w.id] = geometry(w)
                w.change_property(state_atom, Xatom.ATOM, 32, [focused, fullscreen])
                w.configure(x=0, y=0, width=d.screen().width_in_pixels,
                            height=d.screen().height_in_pixels)
            elif not enable and w.id in restore:
                x, y, width, height = restore.pop(w.id)
                w.change_property(state_atom, Xatom.ATOM, 32, [focused])
                w.configure(x=x, y=y, width=width, height=height)
            print(f"EWMH request action={action}, fullscreen={enable}", flush=True)
    d.flush()

def wait(predicate, label, timeout=15):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        events()
        result = predicate()
        if result:
            return result
        time.sleep(.05)
    raise RuntimeError(f"Timed out: {label}")

def settle(seconds=.6):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        events()
        time.sleep(.05)

def find_window():
    for w in root.query_tree().children:
        if w.get_wm_name() == "Panelope GPUI PoC" and w.get_attributes().map_state == X.IsViewable:
            return w

def key(w, symbol):
    w.set_input_focus(X.RevertToParent, X.CurrentTime)
    code = d.keysym_to_keycode(XK.string_to_keysym(symbol))
    xtest.fake_input(d, X.KeyPress, code)
    xtest.fake_input(d, X.KeyRelease, code)
    d.sync()

def capture(w, name):
    settle(1.0)
    _, _, width, height = geometry(w)
    raw = w.get_image(0, 0, width, height, X.ZPixmap, 0xffffffff)
    img = Image.frombytes("RGB", (width, height), raw.data, "raw", "BGRX")
    # Sample the page center column: light PDF background over dark reader.
    pixels = img.load()
    white = [y for y in range(height) if min(pixels[int(width*.67), y]) >= 150]
    assert len(white) > height*.4, (name, len(white), height)
    print(f"{name}: geometry={geometry(w)}, light_page_rows={len(white)}", flush=True)
    img.thumbnail((1280, 900))
    img.save(args.out / f"{name}.png")

for scale in (1, 2):
    env = os.environ.copy()
    env["DISPLAY"] = args.display
    env.pop("WAYLAND_DISPLAY", None)
    env.pop("WAYLAND_SOCKET", None)
    env["VK_ICD_FILENAMES"] = "/usr/share/vulkan/icd.d/lvp_icd.json"
    env["PANELOPE_TRACE"] = "1"
    env["GPUI_X11_SCALE_FACTOR"] = str(scale)
    env["RUST_LOG"] = "gpui_platform_linux=info"
    log = args.out / f"scale{scale}.log"
    with log.open("w") as stream:
        proc = subprocess.Popen([str(args.binary.resolve()), str(args.pdf.resolve())],
                                env=env, stdout=stream, stderr=stream)
        try:
            w = wait(find_window, "window")
            wait(lambda: "Displayed pages: [1]" in log.read_text(), "first page")
            initial = geometry(w)
            assert initial[2:] == (1120*scale, 820*scale), initial
            capture(w, f"scale{scale}-initial")
            key(w, "F11")
            full = (0, 0, d.screen().width_in_pixels, d.screen().height_in_pixels)
            wait(lambda: geometry(w) == full, "F11 fullscreen")
            capture(w, f"scale{scale}-fullscreen")
            key(w, "Escape")
            wait(lambda: geometry(w) == initial, "Esc restore")
            capture(w, f"scale{scale}-restored")
            resized = (initial[0], initial[1], 900*scale, 640*scale)
            w.configure(width=resized[2], height=resized[3])
            d.sync()
            wait(lambda: geometry(w) == resized, "resize")
            capture(w, f"scale{scale}-resize")
            print(f"scale {scale}: passed", flush=True)
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait()
            settle(.3)
