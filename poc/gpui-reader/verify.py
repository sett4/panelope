#!/usr/bin/env python3
"""Repeat the GPUI reader's navigation exercise and collect frame/cache evidence."""
import argparse
import io
import json
import os
import re
import statistics
import subprocess
import time
import zipfile
from pathlib import Path

LIMIT = 256 * 1024 * 1024
HERE = Path(__file__).resolve().parent


def make_fixture(path):
    import numpy as np
    from PIL import Image, ImageDraw, ImageFont

    rng = np.random.default_rng(42)
    font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 150)
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_STORED) as archive:
        for index in range(1, 41):
            data = rng.integers(180, 256, size=(3600, 2400), dtype=np.uint8)
            image = Image.fromarray(data).convert("RGB")
            draw = ImageDraw.Draw(image)
            for top in (120, 1320, 2520):
                draw.rectangle((110, top, 2290, top + 950), outline=(30, 30, 30), width=16)
                draw.rectangle((130, top + 40, 1060, top + 880), fill=(130, 130, 130), outline=(80, 80, 80), width=8)
                draw.ellipse((1500, top + 130, 2150, top + 480), fill="white", outline="black", width=9)
                draw.text((1825, top + 295), str(index), font=font, anchor="mm", fill="black")
            output = io.BytesIO()
            image.save(output, format="JPEG", quality=82)
            archive.writestr(f"p{index}.jpg", output.getvalue())


def memory_sample(pid):
    try:
        status = Path(f"/proc/{pid}/status").read_text()
    except (FileNotFoundError, ProcessLookupError):
        return {}
    sample = {}
    for key in ("VmRSS", "VmHWM"):
        match = re.search(rf"^{key}:\s+(\d+) kB", status, re.M)
        if match:
            sample[key] = int(match[1]) * 1024
    clients = {}
    try:
        entries = list(Path(f"/proc/{pid}/fdinfo").iterdir())
    except (FileNotFoundError, PermissionError):
        return sample
    for entry in entries:
        try:
            content = entry.read_text()
        except (FileNotFoundError, PermissionError, ProcessLookupError):
            continue
        client = re.search(r"^drm-client-id:\s+(\d+)", content, re.M)
        if not client:
            continue
        counters = clients.setdefault(client[1], {})
        for key, value in re.findall(r"^(drm-(?:memory|resident)-[\w-]+):\s+(\d+) KiB", content, re.M):
            counters[key] = max(counters.get(key, 0), int(value) * 1024)
    for counters in clients.values():
        for key, value in counters.items():
            sample[key] = sample.get(key, 0) + value
    return sample


def fields(line):
    return dict(re.findall(r"(\w+)=([^\s]+)", line))


def summarize(log, trials):
    runs = []
    current = None
    phase = None
    requests = {}
    ready = {}
    gpu = None
    for line in log.splitlines():
        if line.startswith("gpu "):
            gpu = line
        if line.startswith(("exercise_error", "decode_error")):
            raise RuntimeError(line)
        data = fields(line)
        if line.startswith("trial begin="):
            current = {
                "trial": int(data["begin"]),
                "prefetch": data["prefetch"] == "true",
                "forward": [], "reverse": [], "burst": [],
                "peak_cache_bytes": 0, "peak_entries": 0, "evictions": 0,
                "decodes": 0, "discarded": 0,
            }
            runs.append(current)
            phase = None
        if current is None:
            continue
        if line.startswith("phase "):
            phase = line.split()[1]
        if line.startswith("request "):
            requests[data["id"]] = data
        if line.startswith("ready "):
            ready[data["id"]] = data
        if line.startswith(("decode ", "ready ", "request ")):
            current["peak_cache_bytes"] = max(current["peak_cache_bytes"], int(data.get("bytes", 0)))
            current["peak_entries"] = max(current["peak_entries"], int(data.get("entries", 0)))
            current["evictions"] = max(current["evictions"], int(data.get("evictions", 0)))
        if line.startswith("decode "):
            current["decodes"] += 1
        if line.startswith("discard "):
            current["discarded"] += 1
        if line.startswith("frame ") and phase in ("forward", "reverse", "burst"):
            req = requests[data["id"]]
            if req["first"] != data["first"]:
                raise RuntimeError("Mismatched frame")
            current[phase].append({
                "page": int(data["first"]),
                "hit": req["hit"] == "true",
                "ready_us": int(ready[data["id"]]["elapsed_us"]),
                "frame_us": int(data["elapsed_us"]),
            })
        if line.startswith("trial end="):
            current = None
    if "exercise_complete" not in log or len(runs) != trials:
        raise RuntimeError("Exercise did not finish all trials")
    if log.count("burst_complete first=25") != trials:
        raise RuntimeError("The burst did not reach page 25 on every trial")
    for run in runs:
        if [entry["page"] for entry in run["forward"]] != list(range(2, 22)):
            raise RuntimeError(f"Trial {run['trial']} missed a forward frame")
        if [entry["page"] for entry in run["reverse"]] != list(range(20, 12, -1)):
            raise RuntimeError(f"Trial {run['trial']} missed a reverse frame")
        if not run["burst"] or run["burst"][-1]["page"] != 25:
            raise RuntimeError("Missing final burst frame")
        if run["peak_cache_bytes"] > LIMIT:
            raise RuntimeError("Cache budget exceeded")
    groups = {}
    for enabled in (False, True):
        selected = [r for r in runs if r["prefetch"] == enabled]
        if not selected:
            continue
        forward = [f for run in selected for f in run["forward"]]
        per_trial = [statistics.median(f["frame_us"] for f in run["forward"]) / 1000 for run in selected]
        groups["on" if enabled else "off"] = {
            "trials": len(selected),
            "forward_frames": len(forward),
            "forward_hits": sum(f["hit"] for f in forward),
            "forward_ready_median_ms": statistics.median(f["ready_us"] for f in forward) / 1000,
            "forward_frame_median_of_trial_medians_ms": statistics.median(per_trial),
            "forward_frame_trial_medians_ms": per_trial,
            "peak_cache_bytes": max(run["peak_cache_bytes"] for run in selected),
        }
    return {"gpu": gpu, "groups": groups, "runs": runs}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output-dir", required=True, type=Path)
    parser.add_argument("--fixture", type=Path)
    parser.add_argument("--switch", type=Path)
    parser.add_argument("--trials", type=int, default=10)
    parser.add_argument("--binary", type=Path, default=HERE / "target/release/panelope-poc")
    args = parser.parse_args()
    if not 2 <= args.trials <= 20:
        parser.error("--trials must be between 2 and 20")
    output = args.output_dir.resolve()
    output.mkdir(parents=True, exist_ok=True)
    fixture = args.fixture or output / "fixture.cbz"
    if not fixture.exists():
        make_fixture(fixture)
    # Make both policies see a warm OS file cache. The app's cache is cleared each trial.
    with fixture.open("rb") as source:
        while source.read(1024 * 1024):
            pass
    env = dict(os.environ, PANELOPE_EXERCISE="1", PANELOPE_EXERCISE_TRIALS=str(args.trials))
    if args.switch:
        env["PANELOPE_EXERCISE_SWITCH"] = str(args.switch.resolve())
    peak = {}
    start = time.monotonic()
    with (output / "navigation.log").open("w") as logfile:
        process = subprocess.Popen([str(args.binary.resolve()), str(fixture.resolve())], env=env, stdout=logfile, stderr=logfile)
        try:
            while process.poll() is None:
                if time.monotonic() - start > 40 * args.trials:
                    raise RuntimeError("Navigation exercise timed out")
                for key, value in memory_sample(process.pid).items():
                    peak[key] = max(peak.get(key, 0), value)
                time.sleep(0.05)
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()
        if process.returncode:
            raise RuntimeError(f"Process exited with code {process.returncode}")
    log = (output / "navigation.log").read_text()
    if args.switch and "switch_complete first=1" not in log:
        raise RuntimeError("Book switch was not observed")
    result = summarize(log, args.trials)
    result["peak_process_and_drm_bytes"] = peak
    result["fixture_bytes"] = fixture.stat().st_size
    (output / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps({k: v for k, v in result.items() if k != "runs"}, indent=2))


if __name__ == "__main__":
    main()
