"""Run only inside a dedicated X server. Writes CSV to stdout."""

import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import zipfile

from PIL import Image

BOOKS = 5
PAGES = 100
BUDGET = 256 * 1024**2

if os.environ.get("PANELOPE_TEST_DISPLAY") != os.environ["DISPLAY"]:
    sys.exit("Set PANELOPE_TEST_DISPLAY to the dedicated X display")


def events(process, directory):
    stream = None
    pending = ""
    deadline = time.monotonic() + 15
    while process.poll() is None and time.monotonic() < deadline:
        if stream is None:
            path = next(directory.glob("*.jsonl"), None)
            if path:
                stream = path.open()
        if stream:
            pending += stream.readline()
            if pending.endswith("\n"):
                yield json.loads(pending)
                pending = ""
                deadline = time.monotonic() + 15
                continue
        time.sleep(0.005)
    raise RuntimeError(f"trace stopped, exit={process.poll()}")


def resident_vram(pid):
    clients = {}
    for fd in Path(f"/proc/{pid}/fdinfo").iterdir():
        try:
            fields = dict(
                line.split(":", 1)
                for line in fd.read_text().splitlines()
                if ":" in line
            )
        except FileNotFoundError:
            continue
        if "drm-resident-vram" in fields:
            key = fields["drm-pdev"], fields["drm-client-id"]
            value, unit = fields["drm-resident-vram"].split()
            if unit != "KiB":
                raise ValueError(unit)
            clients[key] = int(value)
    if not clients:
        raise RuntimeError("no DRM VRAM statistics")
    return sum(clients.values())


def measure(process, directory, run):
    trace = events(process, directory)
    for book in range(1, BOOKS + 1):
        peak = clears = evictions = 0
        decoded = set()
        for page in range(1, PAGES + 1):
            if book != 1 or page != 1:
                subprocess.run(["xdotool", "key", "space"], check=True)
            for event in trace:
                kind = event["event"]
                if kind == "gpu":
                    print(event["device"], event["software"], file=sys.stderr)
                    if event["software"]:
                        raise RuntimeError(event)
                if event["level"] == "ERROR" or kind in (
                    "decode_error",
                    "prefetch_failed",
                    "texture_release_failed",
                    "cache_rejected",
                ):
                    raise RuntimeError(event)
                if event.get("cache") == "page":
                    peak = max(peak, event["cache_bytes"])
                    if peak > BUDGET:
                        raise RuntimeError(event)
                    if kind == "cache_cleared" and event["cache_bytes"] == 0:
                        clears += 1
                    if kind == "cache_evicted":
                        evictions += 1
                if kind == "decode" and event["book_epoch"] == book:
                    decoded.add(event["page"])
                if kind == "frame":
                    if (event["book_epoch"], event["first"]) != (book, page):
                        raise RuntimeError(event)
                    break
            if page == 1:
                window = subprocess.check_output(
                    [
                        "xdotool",
                        "search",
                        "--all",
                        "--pid",
                        str(process.pid),
                        "--name",
                        "^Panelope",
                    ],
                    text=True,
                ).splitlines()[0]
                subprocess.run(["xdotool", "windowfocus", window], check=True)
            if page in (1, PAGES):
                time.sleep(0.2)
                status = Path(f"/proc/{process.pid}/status").read_text().splitlines()
                rss = next(
                    line.split()[1] for line in status if line.startswith("VmRSS:")
                )
                print(
                    run,
                    book,
                    page,
                    rss,
                    resident_vram(process.pid),
                    peak,
                    clears,
                    evictions,
                    len(decoded),
                    sep=",",
                    flush=True,
                )
        if not evictions or clears != 1 or decoded != set(range(1, PAGES + 1)):
            raise RuntimeError(f"incomplete book {book}")


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    for book in range(BOOKS):
        with zipfile.ZipFile(root / f"{book}.cbz", "w") as archive:
            for page in range(PAGES):
                data = io.BytesIO()
                Image.new("RGB", (1200, 1800), (book * 40, page * 2, 100)).save(
                    data, "JPEG"
                )
                archive.writestr(f"{page:03}.jpg", data.getvalue())
    print("run,book,page,rss_kib,vram_kib,peak_cache_bytes,clears,evictions,decoded")
    for run in range(1, 6):
        home = root / f"run{run}"
        home.mkdir()
        env = dict(
            os.environ,
            HOME=str(home),
            PANELOPE_TRACE="1",
            PANELOPE_LOG_LEVEL="debug",
            PANELOPE_LOG_DIR=str(home),
            PANELOPE_LOG_COMPRESS="false",
            PANELOPE_PREFETCH="1",
        )
        for key in (
            "XDG_CONFIG_HOME",
            "XDG_DATA_HOME",
            "XDG_CACHE_HOME",
            "XDG_STATE_HOME",
            "WAYLAND_DISPLAY",
        ):
            env.pop(key, None)
        with subprocess.Popen(
            [sys.argv[1], root / "0.cbz"], env=env, stdout=sys.stderr
        ) as app:
            try:
                measure(app, home, run)
            finally:
                app.terminate()
