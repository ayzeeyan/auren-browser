"""A small SVG renderer for Auren's own artwork: filled paths with solid or linear-gradient fills and
rotations, drawn by cairo at any size. The SVG files stay the only source of the shapes.
"""
import math
import re
import xml.etree.ElementTree as ET

import cairo
from PIL import Image

NS = "{http://www.w3.org/2000/svg}"


def colour(text):
    text = text.lstrip("#")
    return tuple(int(text[i:i + 2], 16) / 255 for i in (0, 2, 4))


def arc(ctx, x1, y1, r, large, sweep, x2, y2):
    """A circular arc in SVG's endpoint form."""
    dx, dy = (x1 - x2) / 2, (y1 - y2) / 2
    half = math.hypot(dx, dy)
    r = max(r, half)
    away = math.sqrt(max(r * r - half * half, 0)) / (half or 1)
    if large == sweep:
        away = -away
    cx, cy = (x1 + x2) / 2 + away * dy, (y1 + y2) / 2 - away * dx
    a1, a2 = math.atan2(y1 - cy, x1 - cx), math.atan2(y2 - cy, x2 - cx)
    (ctx.arc if sweep else ctx.arc_negative)(cx, cy, r, a1, a2)


def trace(ctx, d):
    tokens = re.findall(r"[MLHVCQAZ]|-?\d*\.?\d+", d)
    i, op, x, y = 0, None, 0, 0

    def take(n):
        nonlocal i
        got = [float(t) for t in tokens[i:i + n]]
        i += n
        return got

    while i < len(tokens):
        if tokens[i].isalpha():
            op = tokens[i]
            i += 1
        if op == "M":
            x, y = take(2)
            ctx.move_to(x, y)
            op = "L"
        elif op == "L":
            x, y = take(2)
            ctx.line_to(x, y)
        elif op == "H":
            x, = take(1)
            ctx.line_to(x, y)
        elif op == "V":
            y, = take(1)
            ctx.line_to(x, y)
        elif op == "C":
            a, b, c, e, x, y = take(6)
            ctx.curve_to(a, b, c, e, x, y)
        elif op == "A":
            r, _, _, large, sweep, nx, ny = take(7)
            arc(ctx, x, y, r, bool(large), bool(sweep), nx, ny)
            x, y = nx, ny
        elif op == "Z":
            ctx.close_path()


def paint(ctx, svg, ink=None):
    """Draws a file in its own coordinates. With `ink`, every shape takes that one colour."""
    root = ET.parse(svg).getroot()
    fills = {}
    for g in root.iter(NS + "linearGradient"):
        line = cairo.LinearGradient(*(float(g.get(k)) for k in ("x1", "y1", "x2", "y2")))
        for stop in g:
            line.add_color_stop_rgba(float(stop.get("offset")), *colour(stop.get("stop-color")), float(stop.get("stop-opacity", 1)))
        fills["url(#%s)" % g.get("id")] = line
    for path in root.iter(NS + "path"):
        ctx.save()
        turn = re.match(r"rotate\((\S+) (\S+) (\S+)\)", path.get("transform", ""))
        if turn:
            angle, cx, cy = map(float, turn.groups())
            ctx.translate(cx, cy)
            ctx.rotate(math.radians(angle))
            ctx.translate(-cx, -cy)
        ctx.set_fill_rule(cairo.FILL_RULE_EVEN_ODD if path.get("fill-rule") == "evenodd" else cairo.FILL_RULE_WINDING)
        trace(ctx, path.get("d"))
        fill = path.get("fill")
        if ink:
            ctx.set_source_rgba(*colour(ink), float(path.get("fill-opacity", 1)))
        elif fill in fills:
            ctx.set_source(fills[fill])
        else:
            ctx.set_source_rgba(*colour(fill), float(path.get("fill-opacity", 1)))
        ctx.fill()
        ctx.restore()


def size_of(svg):
    return [float(v) for v in ET.parse(svg).getroot().get("viewBox").split()][2:]


def render(svg, height, ink=None):
    """A straight-alpha picture, this many pixels high."""
    w, h = size_of(svg)
    width = max(1, round(height * w / h))
    # Drawn large and reduced, which keeps thin gaps even.
    over = 8 if height <= 64 else 4 if height <= 512 else 2
    surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, width * over, height * over)
    ctx = cairo.Context(surface)
    ctx.scale(width * over / w, height * over / h)
    paint(ctx, svg, ink)
    surface.flush()
    big = Image.frombuffer("RGBa", surface.get_width() and (width * over, height * over), bytes(surface.get_data()), "raw", "BGRa", surface.get_stride(), 1)
    return big.resize((width, height), Image.BOX).convert("RGBA")
