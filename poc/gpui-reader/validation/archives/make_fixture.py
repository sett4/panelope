"""Synthetic image books; requires 7z for compressed 7-Zip samples."""
import pathlib
import random
import struct
import subprocess
import sys
import zlib

def crc(data):
    return struct.pack("<I", zlib.crc32(data))

def vint(value):
    result = bytearray()
    while value >= 128:
        result.append((value & 127) | 128)
        value >>= 7
    result.append(value)
    return bytes(result)

def rar_block(header, data=b""):
    header = vint(len(header)) + header
    return crc(header) + header + data

def rar_entry(name, data):
    name = name.encode("utf8")
    header = b"".join([
        vint(2), vint(2), vint(len(data)), vint(4), vint(len(data)),
        vint(0o100644), crc(data), vint(0), vint(1), vint(len(name)), name
    ])
    return rar_block(header, data)

def png(page, correlated):
    rng = random.Random(0 if correlated else page)
    size = 256
    raw = b"".join(b"\0" + rng.randbytes(size * 3) for _ in range(size))
    if correlated:
        raw = raw[:1] + bytes([page]) + raw[2:]
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind+data))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))

def main():
    out = pathlib.Path(sys.argv[1]).resolve()
    out.mkdir(parents=True, exist_ok=True)
    pages = out / "pages"
    pages.mkdir(exist_ok=True)
    names = [f"p{n}.png" for n in [10, 1, 2, *range(3, 10), *range(11, 201)]]
    for n in names:
        (pages/n).write_bytes(png(int(n[1:-4]), "--correlated" in sys.argv[2:]))
    (pages/"notes.txt").write_text("ignored by reader")
    names.append("notes.txt")
    # A valid RAR5 container using storage method 0, as specified by RARLAB.
    with (out/"stored.cbr").open("wb") as f:
        f.write(b"Rar!\x1a\x07\x01\x00" + rar_block(b"\x01\x00\x00"))
        for n in names:
            f.write(rar_entry(n, (pages/n).read_bytes()))
        f.write(rar_block(b"\x05\x00\x00"))
    for mode, flag in [("solid", "on"), ("nonsolid", "off")]:
        target = out / f"{mode}.cb7"
        target.unlink(missing_ok=True)
        subprocess.run(["7z", "a", "-t7z", "-m0=lzma2", "-md=4m", "-mx=3",
                        f"-ms={flag}", str(target), *names], cwd=pages, check=True,
                       stdout=subprocess.DEVNULL)
    (out/"broken.cbr").write_bytes(b"Rar!\x1a\x07\x01\x00broken")
    print(f"created fixtures in {out}")

if __name__ == "__main__":
    main()
