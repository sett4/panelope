#!/usr/bin/env python3
"""Generate original vector/text, raster, rotated, and error-case PDF fixtures."""
import argparse
import io
import subprocess
import zipfile
import re
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont


def stream(data, attributes=b""):
    return b"<< /Length " + str(len(data)).encode() + b" " + attributes + b" >>\nstream\n" + data + b"\nendstream"


def write_pdf(path, page_count, raster_only=False):
    objects = [b"", b"", b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>"]
    image = Image.new("RGB", (1200, 1800), (201, 238, 205))
    draw = ImageDraw.Draw(image)
    font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 160)
    draw.rectangle((70, 70, 1130, 1730), outline=(40, 45, 55), width=12)
    draw.text((600, 750), "3", font=font, anchor="mm", fill=(40, 45, 55))
    draw.text((600, 1100), "RASTER PAGE", font=ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 60), anchor="mm", fill=(40, 45, 55))
    data = io.BytesIO()
    image.save(data, format="JPEG", quality=94)
    objects.append(stream(data.getvalue(), b"/Type /XObject /Subtype /Image /Width 1200 /Height 1800 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode"))
    pages = []
    palette = [(209, 224, 255), (245, 201, 170), (201, 238, 205), (245, 220, 150)]
    for number in range(1, page_count + 1):
        if raster_only or number % 4 == 3:
            contents = b"q 400 0 0 600 0 0 cm /Im0 Do Q"
        else:
            color = " ".join(f"{n/255:.6f}" for n in palette[(number - 1) % 4])
            contents = (
                f"q {color} rg 0 0 400 600 re f Q\n"
                "0.16 0.18 0.22 RG 2 w 24 24 352 552 re S\n"
                "0.16 0.18 0.22 rg BT /F1 74 Tf 155 285 Td "
                f"({number}) Tj ET\n"
                "BT /F1 16 Tf 105 225 Td (VECTOR / TEXT PAGE) Tj ET\n"
                "BT /F1 5 Tf 95 70 Td (Small text for zoom verification: ABC123xyz) Tj ET\n"
                "0.3 0.3 0.3 RG 0.25 w "
                + " ".join(f"{80 + n*2} 85 m {80+n*2} 115 l S" for n in range(120))
            ).encode()
        contents_id = len(objects) + 1
        objects.append(stream(contents))
        page_id = len(objects) + 1
        pages.append(f"{page_id} 0 R")
        rotation = "/Rotate 90 " if not raster_only and number == 4 else ""
        objects.append(
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 600] {rotation}"
            f"/Resources << /Font << /F1 3 0 R >> /XObject << /Im0 4 0 R >> >> /Contents {contents_id} 0 R >>".encode()
        )
    serialize_pdf(path, objects, pages)


def write_scanned_book(path, cbz):
    objects = [b"", b""]
    pages = []
    with zipfile.ZipFile(cbz) as archive:
        names = sorted(
            (name for name in archive.namelist() if name.lower().endswith((".jpg", ".jpeg"))),
            key=lambda name: [int(part) if part.isdigit() else part.lower() for part in re.split(r"(\d+)", name)],
        )
        for name in names:
            data = archive.read(name)
            with Image.open(io.BytesIO(data)) as image:
                if image.mode != "RGB":
                    raise ValueError("Scanned fixture requires RGB JPEG entries")
                width, height = image.size
            # A 400-point-wide PDF page contains the original JPEG bytes.
            pdf_height = 400 * height / width
            image_id = len(objects) + 1
            objects.append(stream(data, f"/Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode".encode()))
            contents_id = len(objects) + 1
            objects.append(stream(f"q 400 0 0 {pdf_height:.6f} 0 0 cm /Im0 Do Q".encode()))
            page_id = len(objects) + 1
            pages.append(f"{page_id} 0 R")
            objects.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 {pdf_height:.6f}] /Resources << /XObject << /Im0 {image_id} 0 R >> >> /Contents {contents_id} 0 R >>".encode())
    if not pages:
        raise ValueError("No JPEG pages in source CBZ")
    serialize_pdf(path, objects, pages)


def serialize_pdf(path, objects, pages):
    page_count = len(pages)
    objects[0] = b"<< /Type /Catalog /Pages 2 0 R >>"
    objects[1] = f"<< /Type /Pages /Count {page_count} /Kids [{' '.join(pages)}] >>".encode()
    output = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n")
    offsets = [0]
    for index, item in enumerate(objects, 1):
        offsets.append(len(output))
        output.extend(f"{index} 0 obj\n".encode() + item + b"\nendobj\n")
    startxref = len(output)
    output.extend(f"xref\n0 {len(offsets)}\n0000000000 65535 f \n".encode())
    output.extend("".join(f"{offset:010d} 00000 n \n" for offset in offsets[1:]).encode())
    output.extend(f"trailer\n<< /Size {len(offsets)} /Root 1 0 R >>\nstartxref\n{startxref}\n%%EOF\n".encode())
    path.write_bytes(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output_dir", type=Path)
    parser.add_argument("--scan-cbz", type=Path, help="wrap RGB JPEG entries in a scanned PDF without recompressing them")
    parser.add_argument("--password-fixture", action="store_true", help="generate encrypted fixture using qpdf")
    args = parser.parse_args()
    root = args.output_dir
    root.mkdir(parents=True, exist_ok=True)
    write_pdf(root / "mixed.pdf", 40)
    write_pdf(root / "scan.pdf", 1, raster_only=True)
    (root / "broken.pdf").write_bytes(b"%PDF-1.4\nnot a PDF document\n")
    if args.scan_cbz:
        write_scanned_book(root / "scan-book.pdf", args.scan_cbz)
    if args.password_fixture:
        subprocess.run(["qpdf", "--encrypt", "test-password", "owner-password", "256", "--", str(root / "scan.pdf"), str(root / "locked.pdf")], check=True)


if __name__ == "__main__":
    main()
