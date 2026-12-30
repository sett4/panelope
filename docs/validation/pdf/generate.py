#!/usr/bin/python3
"""Generate external PDF fixtures from verified Pepper&Carrot JPEGs."""

import argparse
import hashlib
import io
import math
import shutil
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path

import cairo
import gi
from PIL import Image, ImageDraw, ImageFont

gi.require_version("Pango", "1.0")
gi.require_version("PangoCairo", "1.0")
from gi.repository import Pango, PangoCairo  # noqa: E402

repo = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(repo / "poc/gpui-reader"))
from make_pdf_fixture import serialize_pdf, stream  # noqa: E402

hashes = [
    "312c6bd60e46abaa1dc38f31937b8cde206d9131de8cf6c44ba9ab8881f0cc35",
    "3ab34faf06e5d709f6abb9b5aa18c1e07220c7e68da49797314cd988f7b64fb8",
    "c5aa9cedb4edcabcf256a136a2df8de07e2d72817fd87638e13d52577be4dc4a",
]


def source(folder, n):
    path = folder / f"{n}.jpg"
    if not path.exists():
        url = f"https://www.peppercarrot.com/0_sources/ep01_Potion-of-Flight/hi-res/ja_Pepper-and-Carrot_by-David-Revoy_E01P{n:02}.jpg"
        with urllib.request.urlopen(url, timeout=45) as response:
            data = response.read()
    else:
        data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != hashes[n - 1]:
        raise ValueError(f"Unexpected source: {path}")
    if not path.exists():
        path.write_bytes(data)
    return Image.open(io.BytesIO(data)).convert("RGB")


def book(path, imgs):
    objects = [b"", b""]
    pages = []
    for img, quality, rotation in imgs:
        buf = io.BytesIO()
        img.save(buf, "JPEG", quality=quality)
        x, y = img.size
        width = 400 * x / 1200 if path.name == "mixed.pdf" else 400
        height = width * y / x
        objects.append(
            stream(
                buf.getvalue(),
                f"/Type /XObject /Subtype /Image /Width {x} /Height {y} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode".encode(),
            )
        )
        i = len(objects)
        objects.append(stream(f"q {width} 0 0 {height} 0 0 cm /Im0 Do Q".encode()))
        pages.append(f"{i + 2} 0 R")
        objects.append(
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Rotate {rotation} /Resources << /XObject << /Im0 {i} 0 R >> >> /Contents {i + 1} 0 R >>".encode()
        )
    serialize_pdf(path, objects, pages)


def long_pages(images):
    for n in range(1, 203):
        im = images[(n - 1) % 3]
        w, h = im.size
        margin = (n * 37) % 160
        width = [1200, 1600, 2000, 2400][n % 4]
        img = im.crop((margin, margin, w - margin, h - margin)).resize(
            (width, round(width * h / w))
        )
        draw = ImageDraw.Draw(img)
        draw.rectangle((0, 0, 150, 65), fill="black")
        draw.text(
            (8, 4), str(n), font=ImageFont.truetype("DejaVuSans.ttf", 46), fill="white"
        )
        yield img, 80 + n % 16, 0


def typography(root):
    surface = c = None

    def start(name):
        nonlocal surface, c
        surface = cairo.PDFSurface(str(root / name) + ".pdf", 500, 700)
        c = cairo.Context(surface)

    def label(x, y, s, size, vertical=False):
        c.save()
        c.translate(x, y)
        if vertical:
            c.rotate(math.pi / 2)
        layout = PangoCairo.create_layout(c)
        if vertical:
            layout.get_context().set_base_gravity(Pango.Gravity.EAST)
        f = Pango.FontDescription("Noto Serif CJK JP")
        f.set_absolute_size(size * Pango.SCALE)
        layout.set_font_description(f)
        layout.set_text(s, -1)
        PangoCairo.show_layout(c, layout)
        c.restore()

    start("japanese")
    for vertical in [True, False]:
        for i, (word, ruby, ending) in enumerate(
            [
                ("銀河", "ぎんが", "を渡る列車が見えた。"),
                ("星空", "ほしぞら", "の下で本を開く。"),
                ("図書館", "としょかん", "には猫が二匹いる。"),
                ("明日", "あした", "もまた、ここで会おう。"),
            ]
        ):
            if vertical:
                x = 375 - i * 90
                label(x, 80, word + ending, 32, True)
                label(
                    x + 33, 80 + (32 * len(word) - 14 * len(ruby)) / 2, ruby, 14, True
                )
            else:
                y = 100 + i * 130
                label(40, y, word + ending, 30)
                label(40 + (30 * len(word) - 13 * len(ruby)) / 2, y - 15, ruby, 13)
        c.show_page()
    surface.finish()
    start("graphics")
    g = cairo.LinearGradient(40, 0, 460, 0)
    g.add_color_stop_rgb(0, 0.05, 0.2, 0.5)
    g.add_color_stop_rgb(1, 1, 0.8, 0.4)
    c.set_source(g)
    c.rectangle(40, 40, 420, 280)
    c.fill()
    for x, rgb in [(180, (1, 0, 0)), (310, (0, 1, 1))]:
        c.set_source_rgba(*rgb, 0.55)
        c.arc(x, 230, 102, 0, math.tau)
        c.fill()
    c.set_source_rgb(0, 0, 0)
    for i, width in enumerate([0.1, 0.25, 0.5, 1, 2]):
        y = 380 + 60 * i
        label(40, y, str(width) + " pt", 16)
        c.set_line_width(width)
        for j in range(6):
            c.move_to(130, y + j * 5)
            c.line_to(455, y + 12 + j * 5)
        c.stroke()
    surface.finish()


def generate(out, images):
    for dpi in [96, 300]:
        pages = []
        for im in images:
            img = im.copy()
            img.thumbnail((round(2481 * dpi / 300), round(3503 * dpi / 300)))
            pages.append((img, 90, 0))
        book(out / f"images-{dpi}.pdf", pages)
    a, b = [im.resize((1200, 1694)) for im in images[:2]]
    spread = Image.new("RGB", (2400, 1694))
    spread.paste(a)
    spread.paste(b, (1200, 0))
    mixed = out / "mixed.pdf"
    book(
        mixed,
        [
            (a, 88, 0),
            (spread, 88, 0),
            (b, 88, 0),
            (a.transpose(Image.Transpose.ROTATE_90), 88, 90),
        ],
    )
    book(out / "long-202.pdf", long_pages(images))
    typography(out)
    subprocess.run(
        [
            "qpdf",
            "--encrypt",
            "test-password",
            "owner-password",
            "256",
            "--",
            mixed,
            out / "locked.pdf",
        ],
        check=True,
    )
    (out / "broken.pdf").write_bytes(mixed.read_bytes()[:64])
    shutil.copy(Path(__file__).with_name("README.txt"), out)
    for name, count in [
        ("mixed", 4),
        ("long-202", 202),
        ("japanese", 2),
        ("graphics", 1),
        ("images-96", 3),
        ("images-300", 3),
        ("locked", 4),
    ]:
        path = out / f"{name}.pdf"
        args = ["--password=test-password"] if name == "locked" else []
        subprocess.run(
            ["qpdf", *args, "--check", path], check=True, stdout=subprocess.DEVNULL
        )
        if (
            int(subprocess.check_output(["qpdf", *args, "--show-npages", path]))
            != count
        ):
            raise ValueError(name)
    for name in ["broken", "locked"]:
        if (
            subprocess.run(
                ["pdfinfo", out / f"{name}.pdf"], stderr=subprocess.PIPE
            ).returncode
            == 0
        ):
            raise ValueError(name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("cache", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    for directory in (args.cache, args.output):
        if directory.resolve().is_relative_to(repo):
            parser.error("Use directories outside the checkout")
    if args.output.exists():
        parser.error("Output already exists")
    args.cache.mkdir(parents=True, exist_ok=True)
    images = [source(args.cache, i) for i in range(1, 4)]
    with tempfile.TemporaryDirectory(dir=args.output.parent) as tmp:
        generate(Path(tmp), images)
        Path(tmp).rename(args.output)
