"""Run via gpu.sh, which creates a private Mutter keyboard and display."""

import csv
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import time
import zipfile

from gi.repository import Gio, GLib
from PIL import Image

root = Path.home()
if (
    os.environ["WAYLAND_DISPLAY"] != "bench"
    or Path(os.environ["XDG_RUNTIME_DIR"]) != root / "runtime"
):
    sys.exit("Use gpu.sh")
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)


def call(dest, path, iface, method, signature=None, *values):
    return bus.call_sync(
        dest,
        path,
        iface,
        method,
        GLib.Variant(signature, values) if signature else None,
        None,
        Gio.DBusCallFlags.NONE,
        5000,
        None,
    ).unpack()


remote = "org.gnome.Mutter.RemoteDesktop"
session = call(remote, "/org/gnome/Mutter/RemoteDesktop", remote, "CreateSession")[0]
call(remote, session, remote + ".Session", "Start")


def key(code):
    for pressed in (True, False):
        call(
            remote,
            session,
            remote + ".Session",
            "NotifyKeyboardKeycode",
            "(ub)",
            code,
            pressed,
        )


books = [root / name for name in ("0.cbz", "1.zip", "2.7z", "3.cb7", "4.pdf", "5")]
pages = 10
total = len(books) * pages


def fixtures():
    folder = books[-1]
    folder.mkdir()
    images = []
    for i in range(pages):
        image = Image.new("RGB", (1200, 1800), (40, i * 24, 90))
        images.append(image)
        image.save(folder / (f"{i:03}." + ("jpg", "png", "webp")[i % 3]))
    for path in books[:2]:
        with zipfile.ZipFile(path, "w") as archive:
            for file in sorted(folder.iterdir()):
                archive.write(file, file.name)
    for path in books[2:4]:
        subprocess.run(
            ["7z", "a", "-t7z", path, "."],
            cwd=folder,
            check=True,
            stdout=subprocess.DEVNULL,
        )
    images[0].save(books[4], save_all=True, append_images=images[1:])


def measure(backend, run, trace):
    rows = []
    home = root / f"{backend}-{run}-{trace}"
    home.mkdir()
    env = {k: v for k, v in os.environ.items() if not k.startswith("PANELOPE_")}
    env.update(
        HOME=str(home),
        PANELOPE_TRACE=str(trace),
        PANELOPE_LOG_DIR=str(home),
        PANELOPE_LOG_LEVEL="debug",
        PANELOPE_LOG_COMPRESS="false",
    )
    if backend == "x11":
        env.pop("WAYLAND_DISPLAY")
        env["XDG_SESSION_TYPE"] = "x11"
        env.pop("XMODIFIERS", None)
    library = home / ".local/share/panelope/library.json"
    with subprocess.Popen([sys.argv[1], books[0]], env=env, stdout=sys.stderr) as app:
        try:
            time.sleep(1.3)
            for i in range(total):
                book, page = divmod(i, pages)
                start = time.monotonic_ns()
                if i:
                    key(57)
                while True:
                    if app.poll() is not None or time.monotonic_ns() - start > 3e9:
                        raise RuntimeError(
                            (
                                backend,
                                run,
                                trace,
                                i,
                                app.poll(),
                                list(home.rglob("*.json")),
                            )
                        )
                    if library.exists():
                        record = json.loads(library.read_text())["records"].get(
                            str(books[book])
                        )
                        if record and record["index"] == page:
                            break
                    time.sleep(0.001)
                elapsed = (time.monotonic_ns() - start) // 1000
                time.sleep(0.10)
                proc = Path(f"/proc/{app.pid}")
                rss = (proc / "status").read_text().split("VmRSS:")[1].split()[0]
                if i == total - 1:
                    if not any(
                        "drm-driver:\tamdgpu" in p.read_text()
                        for p in (proc / "fdinfo").iterdir()
                        if p.exists()
                    ):
                        raise RuntimeError("missing amdgpu")
                rows.append(
                    [
                        backend,
                        run,
                        trace,
                        books[book].name,
                        page + 1,
                        elapsed if i else "",
                        rss,
                    ]
                )
        finally:
            app.terminate()
    events = [
        json.loads(line)
        for path in home.glob("*.jsonl")
        for line in path.read_text().splitlines()
    ]
    frames = [(e["book_epoch"], e["first"]) for e in events if e["event"] == "frame"]
    if trace and frames != [(i // pages + 1, i % pages + 1) for i in range(total)]:
        raise RuntimeError(frames)
    errors = [e for e in events if e["level"] == "ERROR"]
    if errors:
        print("Diagnostic errors", errors, file=sys.stderr)
    if any(e.get("software") for e in events) or bool(events) != bool(trace):
        raise RuntimeError("unexpected diagnostic events")

    if trace:
        gpu = next(e for e in events if e["event"] == "gpu")
        print(gpu["device"], gpu["driver"], file=sys.stderr)
        times = [e["elapsed_us"] for e in events if e["event"] == "frame"]
    else:
        times = [""] * total
    for row, elapsed in zip(rows, times, strict=True):
        writer.writerow([*row, elapsed, len(errors) if trace else ""])
    return len(errors)


writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(
    "backend run trace book page save_us rss_kib frame_us run_errors".split()
)
fixtures()
error_count = 0
key(1)
for backend in sys.argv[2:] or ("wayland", "x11"):
    if backend not in ("wayland", "x11"):
        sys.exit("Expected wayland or x11")
    if backend == "x11":
        display = re.search(
            r"Using public X11 display (:\d+)", (root / "shell.log").read_text()
        )
        if not display:
            sys.exit("Mutter did not announce its X11 display")
        (auth,) = (root / "runtime").glob(".mutter-Xwaylandauth.*")
        os.environ.update(DISPLAY=display[1], XAUTHORITY=str(auth))
    for run in range(1, 6):
        for trace in (0, 1):
            error_count += measure(backend, run, trace)

if error_count:
    sys.exit(f"{error_count} diagnostic errors. Treat this run as inconclusive.")
