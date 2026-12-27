"""Builds every brand asset from the SVG marks in this folder. Needs Pillow, pycairo and fontTools.

    python brand/build.py            the wordmark, PNG files in brand/png and the icon of auren.exe
    python brand/build.py sheet      also artifacts/fluid-review/02-final-logo.png

The wordmark is drawn from Inter's outlines (see licenses/Inter-OFL.txt), with an A of its own that has
the mark's curved crossbar.
"""
import struct
import sys
from io import BytesIO
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from PIL import Image, ImageDraw

from render import render, size_of

HERE = Path(__file__).parent
ROOT = HERE.parent
INTER = ROOT / "crates" / "auren-ui" / "fonts" / "Inter.ttf"
SMALL = 24
MARK, TINY = HERE / "auren-mark.svg", HERE / "auren-mark-small.svg"


def mark(size):
    return render(TINY if size <= SMALL else MARK, size)


def wordmark():
    """The name in outlines, 200 units high, once dark and once white."""
    font = instantiateVariableFont(TTFont(INTER), {"wght": 600, "opsz": 32})
    glyphs, cmap = font.getGlyphSet(), font.getBestCmap()
    cap = font["OS/2"].sCapHeight
    k = 140 / cap
    base, x = 170, 10
    # Outer legs of the cap height; the crossbar bends as the horizon in the mark does.
    paths = ["M%d 170 L62 30 H90 L142 170 H116 L105 139 C95 134.500 86 132.500 76 132.500 C66 132.500 57 134.500 47 139 L36 170 Z "
             "M54.500 118 C61 115.500 68 114.300 76 114.300 C84 114.300 91 115.500 97.500 118 L76 56 Z" % x]
    x = 146
    for letter in "uren":
        name = cmap[ord(letter)]
        pen = SVGPathPen(glyphs, ntos=lambda v: ("%.2f" % v).rstrip("0").rstrip("."))
        glyphs[name].draw(TransformPen(pen, (k, 0, 0, -k, x, base)))
        paths.append(quads(pen.getCommands()))
        x += glyphs[name].width * k - 2
    for name, ink in (("dark", "#17181B"), ("light", "#F4F4F6")):
        body = "\n".join('<path fill="%s"%s d="%s"/>' % (ink, ' fill-rule="evenodd"' if i == 0 else "", d) for i, d in enumerate(paths))
        svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d 200" role="img" aria-label="Auren">\n%s\n</svg>\n' % (round(x + 4), body)
        (HERE / ("auren-wordmark-%s.svg" % name)).write_text(svg, newline="\n")


def quads(d):
    """TrueType's quadratic curves as cubic ones, which are all render.py draws."""
    import re
    out, x, y = [], 0.0, 0.0
    for op, args in re.findall(r"([MLHVQZ])([^MLHVQZ]*)", d):
        n = [float(v) for v in re.findall(r"-?\d*\.?\d+", args)]
        if op in "ML":
            for i in range(0, len(n), 2):
                x, y = n[i:i + 2]
                out.append("%s%.2f %.2f" % (op if i == 0 else "L", x, y))
        elif op == "H":
            x = n[-1]
            out.append("H%.2f" % x)
        elif op == "V":
            y = n[-1]
            out.append("V%.2f" % y)
        elif op == "Q":
            for i in range(0, len(n), 4):
                cx, cy, nx, ny = n[i:i + 4]
                out.append("C%.2f %.2f %.2f %.2f %.2f %.2f" % (x + (cx - x) * 2 / 3, y + (cy - y) * 2 / 3, nx + (cx - nx) * 2 / 3, ny + (cy - ny) * 2 / 3, nx, ny))
                x, y = nx, ny
        else:
            out.append("Z")
    return " ".join(out)


def entry(size):
    # Windows loads plain bitmaps fastest; only the largest, which is rarely wanted, is compressed.
    file = BytesIO()
    mark(size).save(file, "ICO", sizes=[(size, size)], bitmap_format="png" if size == 256 else "bmp")
    raw = file.getvalue()
    return raw[6:18], raw[struct.unpack_from("<I", raw, 18)[0]:]


def icon(out):
    entries = [entry(size) for size in (16, 20, 24, 32, 40, 48, 64, 128, 256)]
    head, body = struct.pack("<3H", 0, 1, len(entries)), b""
    for fields, picture in entries:
        head += fields + struct.pack("<I", 6 + 16 * len(entries) + len(body))
        body += picture
    out.write_bytes(head + body)


def sheet(out):
    image = Image.new("RGB", (1520, 900), (22, 23, 26))
    pen = ImageDraw.Draw(image)
    pen.rectangle((760, 0, 1520, 900), fill=(244, 243, 240))
    for side, name, single in ((0, "light", "white"), (760, "dark", "black")):
        big = render(MARK, 320)
        image.paste(big, (side + 60, 60), big)
        word = render(HERE / ("auren-wordmark-%s.svg" % name), 150)
        both = render(MARK, 120)
        image.paste(both, (side + 60, 450), both)
        image.paste(word, (side + 200, 436), word)
        plain = render(HERE / ("auren-mark-%s.svg" % single), 160)
        image.paste(plain, (side + 460, 140), plain)
        x = side + 60
        for size in (128, 64, 48, 32, 24, 20, 16):
            small = mark(size)
            image.paste(small, (x, 660 + (128 - size) // 2), small)
            x += size + 30
        x = side + 60
        for size in (24, 20, 16):
            # Enlarged, to judge what each pixel does.
            zoomed = mark(size).resize((size * 4, size * 4), Image.NEAREST)
            image.paste(zoomed, (x, 795), zoomed)
            x += size * 4 + 20
    out.parent.mkdir(parents=True, exist_ok=True)
    image.save(out)


if __name__ == "__main__":
    wordmark()
    png = HERE / "png"
    png.mkdir(exist_ok=True)
    for size in (16, 20, 24, 32, 48, 64, 128, 256, 512):
        mark(size).save(png / ("auren-%d.png" % size))
    for ink in ("black", "white"):
        render(HERE / ("auren-mark-%s.svg" % ink), 256).save(png / ("auren-%s-256.png" % ink))
    for ink in ("dark", "light"):
        render(HERE / ("auren-wordmark-%s.svg" % ink), 128).save(png / ("auren-wordmark-%s.png" % ink))
    icon(ROOT / "crates" / "auren-app" / "icon" / "auren.ico")
    if "sheet" in sys.argv:
        sheet(ROOT / "artifacts" / "fluid-review" / "02-final-logo.png")
