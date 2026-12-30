"""Summarize the checked-in Wayland captures or compare new CSVs of the same name."""

import csv
from math import ceil
from pathlib import Path
from statistics import median
import sys


BASE = Path(__file__).parent
WORKLOADS = ("burst", "paced", "formats", "zoom", "thumbnails")
REFRESH_US = 1_000_000 / 60


def read(path):
    with path.open(newline="") as source:
        return list(csv.DictReader(source))


def validate(name, reference, candidate):
    identity = (
        "backend",
        "run",
        "trace",
        "book",
        "page",
        "step",
        "scale",
        "first_page",
        "last_page",
    )
    if len(candidate) != len(reference):
        sys.exit(f"{name}: expected {len(reference)} rows, got {len(candidate)}")
    for line, (old, new) in enumerate(zip(reference, candidate, strict=True), 2):
        if any(new.get(k) != old.get(k) for k in identity) or new["run_errors"] != "0":
            sys.exit(f"{name}:{line}: wrong sequence or diagnostic error")
        initial = old.get("input_us") == "0"
        optional = name == "burst" and new["book"] != "059.cbz" and not initial
        if initial and (new["input_us"] != "0" or new["capture_us"] or new["save_us"]):
            sys.exit(f"{name}:{line}: invalid initial position")
        if not initial and not optional and not new["capture_us"]:
            sys.exit(f"{name}:{line}: missing monitor sample")
        if new["capture_us"] and int(new["capture_us"]) <= 0:
            sys.exit(f"{name}:{line}: invalid capture latency")
        if (
            name == "zoom"
            and abs(int(new["width_px"]) - round(465 * float(new["scale"]))) > 3
        ):
            sys.exit(f"{name}:{line}: unexpected page width")
        if "book" in new:
            if not initial and int(new["save_us"] or 0) <= 0:
                sys.exit(f"{name}:{line}: missing save")
            if new["trace"] == "1" and not optional and not new["frame_us"]:
                sys.exit(f"{name}:{line}: missing callback")


def latencies(name, rows):
    if name == "formats":
        rows = [r for r in rows if r["page"] != "1"]
    return [int(r["capture_us"]) for r in rows if r["capture_us"]]


def p95(values):
    return sorted(values)[ceil(len(values) * 0.95) - 1]


def run_p95s(name, rows):
    result = []
    for run in ("1", "2", "3"):
        result.append(p95(latencies(name, [r for r in rows if r["run"] == run])))
    return result


def compare(path):
    name = path.stem
    if path.name not in {f"{workload}.csv" for workload in WORKLOADS}:
        sys.exit(f"Use the original workload filename for {path}")
    baseline = read(BASE / path.name)
    current = read(path)
    validate(name, baseline, current)
    flagged = False
    for trace in ("0", "1"):
        before = [r for r in baseline if r["trace"] == trace]
        after = [r for r in current if r["trace"] == trace]
        peak = max(int(r["rss_kib"]) for r in after) / 1024
        print(f"{name} trace={trace} RSS peak={peak:.1f} MiB", end="  ")
        values = latencies(name, after)
        if name == "burst":
            last = [
                int(r["capture_us"]) / 1000 for r in after if r["book"] == "059.cbz"
            ]
            print(
                f"{len(values)} of {len(after) - len(last)} switches captured, last book ms={last}"
            )
            continue
        limit = max(run_p95s(name, before)) + REFRESH_US
        run_p95 = median(run_p95s(name, after))
        review = run_p95 >= limit
        flagged |= review
        status = " REVIEW" if review else ""
        print(
            f"n={len(values)} p50/p95/max ms={median(values) / 1000:.3f}/"
            f"{p95(values) / 1000:.3f}/{max(values) / 1000:.3f}  "
            f"median run p95={run_p95 / 1000:.3f} ms, review at {limit / 1000:.3f} ms{status}"
        )
    return flagged


paths = [Path(arg) for arg in sys.argv[1:]] or [
    BASE / f"{name}.csv" for name in WORKLOADS
]
results = [compare(path) for path in paths]
if any(results):
    sys.exit("Review the flagged latency changes on the reference hardware.")
