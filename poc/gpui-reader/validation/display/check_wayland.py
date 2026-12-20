#!/usr/bin/env python3
"""Drive a private GNOME headless session and assert the client protocol trace."""
import argparse
import os
from pathlib import Path
import subprocess
import time
from gi.repository import Gio, GLib

parser = argparse.ArgumentParser()
parser.add_argument("--binary", type=Path, required=True)
parser.add_argument("--pdf", type=Path, required=True)
parser.add_argument("--out", type=Path, required=True)
args = parser.parse_args()
args.out.mkdir(parents=True, exist_ok=True)

assert os.environ["WAYLAND_DISPLAY"] == "panelope-display-test"
assert "DISPLAY" not in os.environ
assert Path(os.environ["XDG_RUNTIME_DIR"]).name == "runtime"
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

def call(dest, path, iface, method, signature=None, *values):
    return bus.call_sync(
        dest, path, iface, method,
        GLib.Variant(signature, values) if signature else None,
        None, Gio.DBusCallFlags.NONE, 5000, None,
    ).unpack()

remote = "org.gnome.Mutter.RemoteDesktop"
session = call(remote, "/org/gnome/Mutter/RemoteDesktop", remote, "CreateSession")[0]
call(remote, session, remote + ".Session", "Start")

def key(code):
    for pressed in (True, False):
        call(remote, session, remote + ".Session", "NotifyKeyboardKeycode", "(ub)", code, pressed)

def wait_for(trace, previous, string, timeout=12):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if string in trace.read_text()[previous:]:
            return
        time.sleep(.1)
    raise RuntimeError(f"Missing client event: {string}")

def set_scale(scale):
    config = "org.gnome.Mutter.DisplayConfig"
    path = "/org/gnome/Mutter/DisplayConfig"
    serial, monitors, _, _ = call(config, path, config, "GetCurrentState")
    monitor, modes, _ = monitors[0]
    name = monitor[0]
    mode = modes[0][0]
    call(config, path, config, "ApplyMonitorsConfig",
         "(uua(iiduba(ssa{sv}))a{sv})", serial, 1,
         [(0, 0, scale, 0, True, [(name, mode, {})])], {})

env = os.environ.copy()
env.update(WAYLAND_DEBUG="1", PANELOPE_TRACE="1",
           VK_ICD_FILENAMES="/usr/share/vulkan/icd.d/lvp_icd.json")
trace = args.out / "wayland-protocol.log"
with trace.open("w") as log:
    app = subprocess.Popen([str(args.binary.resolve()), str(args.pdf.resolve())],
                           env=env, stdout=log, stderr=log)
    try:
        wait_for(trace, 0, "Displayed pages: [1]")
        # GNOME may initially show its app overview. Escape it before F11.
        key(1)
        wait_for(trace, 0, "wl_keyboard#")
        time.sleep(1)
        for scale in (1.0, 1.25, 2.0):
            if scale != 1.0:
                previous = len(trace.read_text())
                set_scale(scale)
                wait_for(trace, previous, f"preferred_scale({int(scale*120)})")
                time.sleep(1)
            previous = len(trace.read_text())
            key(87)  # Linux evdev F11
            wait_for(trace, previous, ".set_fullscreen(nil)")
            wait_for(trace, previous, ".configure(")
            time.sleep(1)
            previous = len(trace.read_text())
            key(1)  # Linux evdev Esc
            wait_for(trace, previous, ".unset_fullscreen()")
            wait_for(trace, previous, ".configure(")
            time.sleep(1)
            print(f"Wayland scale={scale}: F11 and Esc acknowledged", flush=True)
    finally:
        app.terminate()
        app.wait(timeout=5)
        call(remote, session, remote + ".Session", "Stop")
