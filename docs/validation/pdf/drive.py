#!/usr/bin/python3
"""Drive a private Xwayland with XTest and retain screenshots and traces."""

import ctypes as ct
import os
import json
import select
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

from PIL import ImageGrab

data = Path(sys.argv[1]).resolve()
proof = Path(sys.argv[2]).resolve()
if proof.is_relative_to(Path.cwd()):
    sys.exit("Save proof outside the repository")
proof.mkdir(exist_ok=False)
binary = Path("target/release/panelope").resolve()
x = ct.CDLL("libX11.so.6")
test = ct.CDLL("libXtst.so.6")
x.XOpenDisplay.restype = ct.c_void_p


def stop(proc):
    if proc.poll() is None:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()


with tempfile.TemporaryDirectory() as tmp, (proof / "run.log").open("w") as log:
    root = Path(tmp)
    for name in ("broken.pdf", "mixed.pdf"):
        shutil.copy(data / name, root / name)
    read, write = os.pipe()
    server = subprocess.Popen(
        [
            "Xwayland",
            "-displayfd",
            str(write),
            "-geometry",
            "1200x900",
            "-nolisten",
            "tcp",
        ],
        pass_fds=(write,),
        stdout=log,
        stderr=log,
    )
    os.close(write)
    try:
        with os.fdopen(read) as pipe:
            if not select.select([pipe], [], [], 10)[0]:
                raise RuntimeError("Xwayland startup timeout")
            display = ":" + str(int(pipe.readline()))
        env = dict(
            os.environ,
            DISPLAY=display,
            HOME=tmp,
            PANELOPE_TRACE="1",
            PANELOPE_LOG_DIR=str(proof),
            PANELOPE_LOG_COMPRESS="false",
            PANELOPE_LOG_LEVEL="debug",
        )
        for key in (
            "WAYLAND_DISPLAY",
            "XDG_CONFIG_HOME",
            "XDG_CACHE_HOME",
            "XDG_STATE_HOME",
            "XDG_DATA_HOME",
        ):
            env.pop(key, None)
        d = ct.c_void_p(x.XOpenDisplay(display.encode()))
        if not d.value:
            raise RuntimeError("No nested display")
        app = subprocess.Popen(
            [binary, root / "broken.pdf"], env=env, stdout=log, stderr=log
        )
        try:

            def capture(name):
                time.sleep(2)
                if app.poll() is not None:
                    raise RuntimeError("Panelope exited")
                ImageGrab.grab(xdisplay=display).save(proof / (name + ".png"))

            def doctor():
                if (
                    app.poll() is not None
                    or Path(f"/proc/{app.pid}/exe").resolve() != binary
                ):
                    raise RuntimeError("Unexpected process")
                tree = subprocess.check_output(
                    ["xwininfo", "-root", "-tree"], env=env, text=True
                )
                if "Panelope" not in tree and "panelope" not in tree:
                    raise RuntimeError(tree)
                return tree

            def action(message):
                print(time.time(), message, file=log, flush=True)

            action(f"{binary} PID {app.pid} display {display} broken.pdf")
            capture("error")
            (proof / "doctor.txt").write_text(doctor())
            action("Click mixed.pdf at 170,232")
            test.XTestFakeMotionEvent(d, 0, 170, 232, 0)
            for state in (1, 0):
                test.XTestFakeButtonEvent(d, 1, state, 0)
            x.XSync(d, 0)
            capture("opened")
            action("Space")
            for state in (1, 0):
                test.XTestFakeKeyEvent(d, x.XKeysymToKeycode(d, 32), state, 0)
            x.XSync(d, 0)
            capture("next")
            doctor()
            trace = next(proof.glob("*.jsonl"))
            events = [json.loads(line) for line in trace.read_text().splitlines()]
            expected = iter(["book_open_failed", 1, 2])
            step = next(expected)
            for e in events:
                if (
                    e["event"] == "book_open_failed"
                    and step == "book_open_failed"
                    or e["event"] == "frame"
                    and e.get("first") == step
                ):
                    step = next(expected, None)
                    if step is None:
                        break
            if step is not None:
                raise RuntimeError(f"Missing event {step}, inspect {proof}")
            action("Trace passed. Inspect screenshots for visual confirmation.")
        finally:
            stop(app)
    finally:
        stop(server)
