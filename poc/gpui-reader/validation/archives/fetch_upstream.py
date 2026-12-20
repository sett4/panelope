"""Download pinned libarchive RAR regression fixtures for the optional test."""
import binascii
import hashlib
import pathlib
import sys
import urllib.request

BASE = "https://raw.githubusercontent.com/libarchive/libarchive/v3.8.9/libarchive/test/"
SAMPLES = {
    "test_read_format_rar_compress_normal.rar": "1c36a76e84bf08d1fdf7597b43737fa174a0813bf2715bf181fd3afb6f6f1f11",
    "test_read_format_rar5_solid.rar": "1ced0e33ea4dc6847c05e63878f020d7c6c5cc82812b441865f16797fc7c8eaa",
}
out = pathlib.Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
for name, expected in SAMPLES.items():
    with urllib.request.urlopen(BASE + name + ".uu", timeout=30) as response:
        content = response.read()
    if hashlib.sha256(content).hexdigest() != expected:
        raise ValueError(f"fixture checksum differs: {name}")
    lines = content.splitlines()
    start = next(i for i, line in enumerate(lines) if line.startswith(b"begin "))
    end = lines.index(b"end", start)
    data = b"".join(binascii.a2b_uu(line) for line in lines[start + 1:end])
    (out / name).write_bytes(data)
    print(name, len(data))
