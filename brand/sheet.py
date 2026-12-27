"""The six concepts side by side at every size, on dark and on light. Writes a PNG.

    python brand/sheet.py artifacts/fluid-review/01-brand-concepts.png [chosen]
"""
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

from render import render

HERE = Path(__file__).parent
SIZES = (256, 128, 64, 48, 32, 24, 20, 16)
FONT = HERE.parent / "crates" / "auren-ui" / "fonts" / "Inter.ttf"


def font(size, weight=500):
    face = ImageFont.truetype(str(FONT), size)
    face.set_variation_by_axes([14, weight])
    return face


def sheet(out, chosen=None):
    files = sorted((HERE / "concepts").glob("*.svg"))
    row, half = 300, 760
    image = Image.new("RGB", (half * 2, 90 + row * len(files)), (24, 25, 28))
    pen = ImageDraw.Draw(image)
    pen.rectangle((half, 0, half * 2, image.height), fill=(244, 243, 240))
    pen.text((28, 28), "Auren: six directions", font=font(26, 600), fill=(240, 240, 243))
    for n, file in enumerate(files):
        for side, ink in ((0, (240, 240, 243)), (half, (30, 31, 35))):
            x, y = side + 28, 90 + n * row
            for size in SIZES:
                mark = render(file, size)
                image.paste(mark, (x, y + (256 - size) // 2), mark)
                x += size + 18
            name = file.stem[2:].replace("-", " ").capitalize()
            pen.text((side + 28, y + 262), name + (" (chosen)" if chosen == file.stem else ""), font=font(16), fill=ink)
    Path(out).parent.mkdir(parents=True, exist_ok=True)
    image.save(out)


if __name__ == "__main__":
    sheet(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None)
