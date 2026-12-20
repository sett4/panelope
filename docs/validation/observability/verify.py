#!/usr/bin/env python3
"""Exercise the root Panelope package without accessing the user's library."""

import argparse
import gzip
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import time
import zlib


def png_chunk(kind, data):
    return (
        struct.pack(">I", len(data))
        + kind
        + data
        + struct.pack(">I", zlib.crc32(kind + data))
    )


def fixture(book):
    book.mkdir()
    for index in range(5):
        data = b"\x89PNG\r\n\x1a\n"
        data += png_chunk(b"IHDR", struct.pack(">2I5B", 32, 48, 8, 2, 0, 0, 0))
        data += png_chunk(
            b"IDAT", zlib.compress((b"\x00" + bytes([index * 40, 100, 220]) * 32) * 48)
        )
        data += png_chunk(b"IEND", b"")
        (book / f"Private Page {index + 1}.png").write_bytes(data)


def read_events(directory):
    events = []
    for path in sorted(directory.glob("panelope-*.jsonl*")):
        if path.name.endswith(".tmp"):
            continue
        with gzip.open(path, "rt") if path.suffix == ".gz" else path.open() as stream:
            events.extend(json.loads(line) for line in stream)
    return events


def run_case(binary, root, book, enabled):
    config = root / "config/panelope/settings.json"
    config.parent.mkdir(parents=True)
    persisted = {
        "enabled": True,
        "max_file_bytes": 1800,
        "max_files": 20,
        "compress_rotated": True,
    }
    config.write_text(json.dumps({"restore_library": False, "diagnostics": persisted}))
    env = {key: value for key, value in os.environ.items()
           if not key.startswith("PANELOPE_") and key not in
           ("DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET")}
    env.update(
        GPUI_HEADLESS="1",
        XDG_CONFIG_HOME=str(root / "config"),
        XDG_DATA_HOME=str(root / "data"),
        XDG_STATE_HOME=str(root / "state"),
        PANELOPE_LOG_MAX_FILES="4",
    )
    if not enabled:
        env["PANELOPE_TRACE"] = "0"
    log_directory = root / "state/panelope/logs"
    stderr = root / "stderr.log"
    with stderr.open("w") as output:
        process = subprocess.Popen([binary, book], env=env, stdout=output, stderr=output)
        try:
            deadline = time.monotonic() + 10
            while time.monotonic() < deadline and process.poll() is None:
                time.sleep(0.1)
                try:
                    if enabled and any(event["event"] == "ready"
                                       for event in read_events(log_directory)):
                        break
                except (OSError, ValueError):
                    # The application can rotate a file between listing and opening it.
                    continue
                if not enabled and "book_open_failed" in stderr.read_text():
                    break
        finally:
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait()

    stderr_text = stderr.read_text()
    assert "Private Comic Title" not in stderr_text
    assert "Private Page" not in stderr_text
    assert json.loads(config.read_text())["diagnostics"] == persisted
    if not enabled:
        assert "book_open_failed" in stderr_text
        assert not list(log_directory.glob("*.jsonl*"))
        return

    files = list(log_directory.glob("panelope-*.jsonl*"))
    assert 0 < len(files) <= 4
    assert any(path.suffix == ".gz" for path in files)
    events = read_events(log_directory)
    assert any(event["event"] == "ready" for event in events)
    serialized = json.dumps(events)
    assert "Private Comic Title" not in serialized
    assert "Private Page" not in serialized
    result = subprocess.run(
        [binary, "--summarize-logs"], env=env, check=True, capture_output=True, text=True
    )
    report = json.loads(result.stdout)
    assert report["events"] == len(events)
    assert report["incomplete"]  # The test terminates the application after the first frame.


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--binary", type=Path, default=Path("target/debug/panelope"))
    args = parser.parse_args()
    binary = args.binary.resolve()
    with tempfile.TemporaryDirectory(prefix="panelope-diagnostics-") as temporary:
        root = Path(temporary)
        book = root / "Private Comic Title"
        fixture(book)
        run_case(binary, root / "enabled", book, True)
        run_case(binary, root / "disabled", root / "Private Comic Title missing", False)
    print("Diagnostics smoke test passed")


if __name__ == "__main__":
    main()
