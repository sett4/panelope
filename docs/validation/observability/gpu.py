"""Run via gpu.sh, which creates a private Mutter keyboard and display."""

import csv
import json
import os
import re
import runpy
from pathlib import Path
import subprocess
import sys
import time
import zipfile

from gi.repository import Gio, GLib
from PIL import Image

root = Path.home()
if os.getenv("WAYLAND_DISPLAY") != "bench" or os.getenv("XDG_RUNTIME_DIR") != str(
    root / "runtime"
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
workload = os.environ.get("GPU_WORKLOAD", "standard")
monitor = None
controls = workload in ("zoom", "thumbnails")
if workload in ("burst", "paced", "formats") or controls:
    if sys.argv[2:] != ["wayland"]:
        sys.exit("Pass wayland for monitor capture")
    from monitor import Monitor, color, page_width, thumbnails

    monitor = Monitor(bus, call, remote, session)
elif workload in ("standard", "reading", "switching"):
    call(remote, session, remote + ".Session", "Start")
else:
    sys.exit(f"Unknown GPU_WORKLOAD: {workload}")


def notify(method, signature, *values):
    call(remote, session, remote + ".Session", method, signature, *values)


def key(code):
    for pressed in (True, False):
        notify("NotifyKeyboardKeycode", "(ub)", code, pressed)


def close_window(app):
    # Let the diagnostics guard finish outstanding writes on normal exit.
    notify("NotifyKeyboardKeycode", "(ub)", 56, True)  # Alt
    key(62)  # F4
    notify("NotifyKeyboardKeycode", "(ub)", 56, False)
    if app.wait(timeout=5):
        raise RuntimeError(f"Panelope exited with {app.returncode}")


if workload in ("standard", "formats"):
    names = ["0.cbz", "1.zip", "2.7z", "3.cb7", "4.pdf"]
    if workload == "formats":
        names.extend(["5.rar", "6.cbr"])
    books = [root / name for name in [*names, str(len(names))]]
    pages = 10
elif controls:
    books = [root / "controls.cbz"]
    pages = 84 if workload == "thumbnails" else 1
else:
    books = [root / f"{i:03}.cbz" for i in range(60)]
    pages = 10 if workload == "reading" else 1
total = len(books) * pages


def stored_rar(folder, path):
    generator = (
        Path(__file__).resolve().parents[3]
        / "poc/gpui-reader/validation/archives/make_fixture.py"
    )
    rar = runpy.run_path(str(generator))
    with path.open("wb") as archive:
        archive.write(b"Rar!\x1a\x07\x01\x00" + rar["rar_block"](b"\x01\x00\x00"))
        for file in sorted(folder.iterdir()):
            archive.write(rar["rar_entry"](file.name, file.read_bytes()))
        archive.write(rar["rar_block"](b"\x05\x00\x00"))


def fixtures():
    if workload not in ("standard", "formats"):
        for index, book in enumerate(books):
            with zipfile.ZipFile(book, "w") as archive:
                for page in range(pages):
                    rgb = (
                        color(index * pages + page)
                        if monitor
                        else (index * 4, page * 24, 90)
                    )
                    image = Image.new("RGB", (1200, 1800), rgb)
                    with archive.open(f"{page:03}.jpg", "w") as output:
                        image.save(output, "JPEG")
        return
    folder = books[-1]
    folder.mkdir()
    images = []
    for i in range(pages):
        image = Image.new(
            "RGB", (1200, 1800), color(i) if monitor else (40, i * 24, 90)
        )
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
    if workload == "formats":
        stored_rar(folder, books[5])
        books[6].write_bytes(books[5].read_bytes())


def page_turns(app, home):
    library = home / ".local/share/panelope/library.json"
    rows = []
    for i in range(total):
        book, page = divmod(i, pages)
        start = time.monotonic_ns()
        if i:
            key(57)
        while True:
            if app.poll() is not None or time.monotonic_ns() - start > 3e9:
                raise RuntimeError(
                    f"No save for {home.name} position {i}, exit={app.poll()}"
                )
            if library.exists():
                record = json.loads(library.read_text())["records"].get(
                    str(books[book])
                )
                if record and record["index"] == page:
                    break
            time.sleep(0.001)
        elapsed = (time.monotonic_ns() - start) // 1000
        time.sleep(0.025 if workload == "burst" else 0.10)
        rows.append((start, elapsed if i else "", rss(app)))
    return rows


def rss(app):
    return Path(f"/proc/{app.pid}/status").read_text().split("VmRSS:")[1].split()[0]


def zoom(app):
    monitor.probe = page_width
    # Increase twice from fit, decrease through fit to 80%, then return to fit.
    steps = [(13, 1.25), (13, 1.5625), (12, 1.25), (12, 1), (12, 0.8), (13, 1)]
    rows = []
    for code, scale in steps * 3:
        start = time.monotonic_ns()
        key(code)
        width, latency = monitor.wait_for(start, round(465 * scale), tolerance=3)
        time.sleep(0.1)
        rows.append([scale, width, latency, rss(app)])
    return rows


def scroll_thumbnails(app):
    monitor.probe = thumbnails
    # Enter the window, move to the Pages button, then focus the list.
    for x in (620, 445):
        notify("NotifyPointerMotionAbsolute", "(sdd)", monitor.stream, x, 330)
        time.sleep(0.1)
    start = time.monotonic_ns()
    for pressed in (True, False):
        notify("NotifyPointerButton", "(ib)", 272, pressed)
        time.sleep(0.08)
    notify("NotifyPointerMotionAbsolute", "(sdd)", monitor.stream, 526, 530)
    monitor.wait_for(start, 0)
    time.sleep(0.1)
    rows = []
    first = 0
    for direction in [1] * 12 + [-1] * 12:
        first += direction * 6
        start = time.monotonic_ns()
        notify("NotifyPointerAxis", "(ddu)", 0, direction * 150, 1)
        index, latency = monitor.wait_for(start, first)
        time.sleep(0.1)
        rows.append([index + 1, index + 8, latency, rss(app)])
    return rows


def check_summary(home, env):
    report = json.loads(
        subprocess.check_output([sys.argv[1], "--summarize-logs", home], env=env)
    )
    if report["incomplete"] or report["sessions"] != 1:
        raise RuntimeError({k: v for k, v in report.items() if isinstance(v, int)})
    cache = report["cache"]
    thumbs = cache["thumbnail"]
    if cache["page"]["peak_bytes"] > 256 * 1024**2 or thumbs["peak_entries"] > 64:
        raise RuntimeError(cache)
    if any(c["insertion_rejections"] for c in cache.values()):
        raise RuntimeError(cache)
    if workload == "thumbnails" and (
        thumbs["peak_entries"] != 64 or not thumbs["evictions"]
    ):
        raise RuntimeError("Thumbnail cache eviction was not exercised")
    print("Cache", cache, file=sys.stderr)


def environment(backend, home, trace):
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
    return env


def drive(app, home):
    time.sleep(1.3)
    if monitor:
        monitor.check()
        if not monitor.samples or monitor.samples[-1][1] != 0:
            raise RuntimeError("First page missing from monitor")
        monitor.samples.clear()
    if workload == "zoom":
        return zoom(app)
    if workload == "thumbnails":
        return scroll_thumbnails(app)
    return page_turns(app, home)


def run_app(home, env):
    if monitor:
        monitor.reset()
    stderr = home / "stderr.log"
    with (
        stderr.open("w") as log,
        subprocess.Popen(
            [sys.argv[1], books[0]], env=env, stdout=sys.stderr, stderr=log
        ) as app,
    ):
        try:
            rows = drive(app, home)
            observed = {}
            if monitor:
                time.sleep(0.4)
                monitor.check()
                if not controls:
                    observed = monitor.page_times(pages, total, workload == "burst")
            if not any(
                "drm-driver:\tamdgpu" in p.read_text()
                for p in Path(f"/proc/{app.pid}/fdinfo").iterdir()
                if p.exists()
            ):
                raise RuntimeError("missing amdgpu")
            if monitor:
                close_window(app)
            return rows, observed
        finally:
            if app.poll() is None:
                app.terminate()


def frame_times(events):
    frames = [e for e in events if e["event"] == "frame"]
    positions = [(e["book_epoch"], e["first"]) for e in frames]
    if controls:
        if not frames or any(pair != (1, 1) for pair in positions):
            raise RuntimeError("Unexpected page change in controls test")
        return {}
    expected = [(i // pages + 1, i % pages + 1) for i in range(total)]
    if workload == "burst":
        if (
            not positions
            or positions[0] != expected[0]
            or positions[-1] != expected[-1]
        ):
            raise RuntimeError(f"Missing first or last frame: {positions}")
        seen = set(positions)
        expected = [pair for pair in expected if pair in seen]
    if positions != expected:
        raise RuntimeError(f"Unexpected frame sequence: {positions}")
    return {pair: e["elapsed_us"] for pair, e in zip(positions, frames, strict=True)}


def diagnostics(home, env, trace):
    events = [
        json.loads(line)
        for path in sorted(home.glob("*.jsonl"))
        for line in path.read_text().splitlines()
    ]
    errors = [e for e in events if e["level"] == "ERROR"]
    if not trace:
        stderr = (home / "stderr.log").read_text()
        errors = [line for line in stderr.splitlines() if '"level":"ERROR"' in line]
    if errors:
        print("Diagnostic errors", errors, file=sys.stderr)
    if any(e.get("software") for e in events) or bool(events) != bool(trace):
        raise RuntimeError("unexpected diagnostic events")

    if not trace:
        return {}, len(errors)
    if monitor:
        check_summary(home, env)
    gpu = next(e for e in events if e["event"] == "gpu")
    print(gpu["device"], gpu["driver"], file=sys.stderr)
    return frame_times(events), len(errors)


def measure(backend, run, trace):
    home = root / f"{backend}-{run}-{trace}"
    home.mkdir()
    env = environment(backend, home, trace)
    rows, observed = run_app(home, env)
    times, errors = diagnostics(home, env, trace)
    if controls:
        for step, row in enumerate(rows, 1):
            writer.writerow([backend, run, trace, step, *row, errors])
        return errors
    for i, (start, elapsed, memory) in enumerate(rows):
        book, page = divmod(i, pages)
        row = [
            backend,
            run,
            trace,
            books[book].name,
            page + 1,
            elapsed,
            memory,
            times.get((book + 1, page + 1), ""),
            errors if trace or monitor else "",
        ]
        if monitor:
            captured = (observed[i] - start) // 1000 if i in observed else ""
            if captured != "" and captured <= 0:
                raise RuntimeError("Page seen before input")
            row.extend([(start - rows[0][0]) // 1000, captured])
        writer.writerow(row)
    return errors


writer = csv.writer(sys.stdout, lineterminator="\n")
columns = "backend run trace book page save_us rss_kib frame_us run_errors".split()
if workload == "thumbnails":
    columns = "backend run trace step first_page last_page capture_us rss_kib run_errors".split()
elif workload == "zoom":
    columns = (
        "backend run trace step scale width_px capture_us rss_kib run_errors".split()
    )
elif monitor:
    columns.extend(["input_us", "capture_us"])
writer.writerow(columns)


def run():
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
        runs = {"standard": 5, "reading": 1, "switching": 1}.get(workload, 3)
        for run in range(1, runs + 1):
            for trace in (1, 0) if monitor and run % 2 == 0 else (0, 1):
                error_count += measure(backend, run, trace)

    return error_count


try:
    error_count = run()
finally:
    if monitor:
        monitor.close()
if error_count:
    sys.exit(f"{error_count} diagnostic errors. Treat this run as inconclusive.")
