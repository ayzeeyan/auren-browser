"""Draws auren.ico from the Auren mark (the same curve as glyph::mark). Needs Pillow.

    python crates/auren-app/icon/make.py
"""
import struct
from io import BytesIO
from pathlib import Path

from PIL import Image, ImageDraw

SCALE = 8
ARCH = [((3.5, 20.0), (6.4, 9.6), (8.8, 4.0), (12.0, 4.0)), ((12.0, 4.0), (15.2, 4.0), (17.6, 9.6), (20.5, 20.0))]


def bezier(p, t):
    u = 1 - t
    return tuple(u**3 * a + 3 * u * u * t * b + 3 * u * t * t * c + t**3 * d for a, b, c, d in zip(*p))


def draw(size):
    big = size * SCALE
    image = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    pen = ImageDraw.Draw(image)
    pen.rounded_rectangle((0, 0, big - 1, big - 1), radius=big * 0.225, fill=(27, 29, 34, 255))
    # The mark fills more of a small icon, and its line is heavier, so it stays legible.
    inset = 0.12 if size <= 24 else 0.19
    line = (0.125 if size <= 24 else 0.095) * big * (1 - 2 * inset)
    at = lambda x, y: (big * (inset + x / 24 * (1 - 2 * inset)), big * (inset + y / 24 * (1 - 2 * inset)))
    for curve in ARCH:
        for i in range(401):
            x, y = at(*bezier(curve, i / 400))
            pen.ellipse((x - line / 2, y - line / 2, x + line / 2, y + line / 2), fill=(240, 240, 243, 255))
    x, y = at(12.0, 16.4)
    r = big * (1 - 2 * inset) * 3.3 / 24
    pen.ellipse((x - r, y - r, x + r, y + r), fill=(233, 190, 118, 255))
    return image.resize((size, size), Image.LANCZOS)


def entry(size):
    # Windows loads plain bitmaps fastest; only the largest, which is rarely wanted, is compressed.
    file = BytesIO()
    draw(size).save(file, "ICO", sizes=[(size, size)], bitmap_format="png" if size == 256 else "bmp")
    raw = file.getvalue()
    return raw[6:18], raw[struct.unpack_from("<I", raw, 18)[0]:]


entries = [entry(size) for size in (16, 20, 24, 32, 40, 48, 64, 128, 256)]
head, body = struct.pack("<3H", 0, 1, len(entries)), b""
for fields, picture in entries:
    head += fields + struct.pack("<I", 6 + 16 * len(entries) + len(body))
    body += picture
Path(__file__).with_name("auren.ico").write_bytes(head + body)
