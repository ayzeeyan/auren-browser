"""Puts the trailer together: clips filmed by record.ps1, the brand's own drawings and Inter. Frames go straight to ffmpeg.

    python scripts/release-video/render.py [--still SECONDS ...]

Needs Pillow, pycairo, numpy and ffmpeg. --still writes single frames to look at, and no film.
"""
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "brand"))
sys.dont_write_bytecode = True
from render import render as drawn  # noqa: E402

import sound  # noqa: E402

OUT = ROOT / "artifacts" / "release-video"
W, H, FPS = 1920, 1080, 30
IVORY, ORANGE = (244, 236, 222), (240, 145, 90)
# Where the browser stands, and how round its corners are.
BOX, ROUND = (160, 48, 1600, 900), 16
LINE = 1012

# Name, when it starts and ends, where in the clip it begins, its words, and what the camera looks at:
# (seconds into the scene, left, top, width) of the clip, 16:9, eased from one to the next.
WHOLE = (0, 0, 1920)
SCENES = [
    ("sleek", 3.0, 7.0, 1.1, "More room to browse.", [(0, *WHOLE)]),
    ("order", 7.0, 12.7, 2.0, "Everything in its place.", [(0, *WHOLE), (0.8, 0, 130, 1240), (2.3, 0, 130, 1240), (3.2, *WHOLE)]),
    ("shield", 12.7, 16.0, 1.1, "Protection built in.", [(0, *WHOLE), (1.0, *WHOLE), (2.0, 0, 40, 1300)]),
    ("peek", 16.0, 20.1, 1.5, "Move through the web.", [(0, *WHOLE)]),
]
# Waiting is cut, not hurried: while both pages of a split are drawn anew, and while a peeked page loads. The film
# dissolves over it: seconds into the clip where it leaves, and where it goes on.
SKIP = {"order": (6.60, 7.75), "peek": (2.75, 3.45)}
FADE = 0.4
END = 25.0


def ease(t):
    t = min(max(t, 0.0), 1.0)
    return t * t * t * (t * (6 * t - 15) + 10)


def out(t):
    return 1 - (1 - min(max(t, 0.0), 1.0)) ** 4


def words(text, size, weight, ink=IVORY):
    font = ImageFont.truetype(str(ROOT / "crates/auren-ui/fonts/Inter.ttf"), size * 2)
    font.set_variation_by_axes([32, weight])
    left, top, right, bottom = font.getbbox(text, anchor="ls")
    picture = Image.new("RGBA", (right - left + 16, size * 3), ink + (0,))
    ImageDraw.Draw(picture).text((8 - left, size * 2), text, font=font, fill=ink + (255,), anchor="ls")
    return picture.resize((picture.width // 2, picture.height // 2), Image.LANCZOS)


def glow(size, colour, strength):
    """A soft round light that ends at nothing."""
    y, x = np.mgrid[-1:1:size * 1j, -1:1:size * 1j]
    alpha = np.clip(1 - np.hypot(x, y), 0, 1) ** 2.2 * strength * 255
    picture = np.zeros((size, size, 4), np.uint8)
    picture[..., :3] = colour
    picture[..., 3] = alpha + np.random.default_rng(1).random((size, size)) * (alpha > 0)
    return Image.fromarray(picture)


def ground():
    y, x = np.mgrid[0:1:H * 1j, 0:1:W * 1j]
    light = np.clip(1 - np.hypot((x - 0.5) * 1.1, (y - 0.42) * 1.0), 0, 1)[..., None]
    base = np.array([13, 14, 16]) + light * np.array([16, 16, 18])
    # A grain finer than one step of colour, or the slow gradient would show bands.
    grain = np.random.default_rng(2).random((H, W, 1)) - 0.5
    return Image.fromarray(np.clip(base + grain * 1.6 + 0.5, 0, 255).astype(np.uint8))


def lay(frame, picture, x, y, alpha=1.0):
    if alpha <= 0.003:
        return
    if alpha < 0.997:
        picture = picture.copy()
        picture.putalpha(picture.getchannel("A").point(lambda v: round(v * alpha)))
    frame.paste(picture, (round(x), round(y)), picture)


class Clip:
    """Frames of a clip in order, read as they are wanted."""

    def __init__(self, name, start):
        command = ["ffmpeg", "-v", "error", "-ss", f"{start:.3f}", "-i", str(OUT / "clips" / f"{name}.mp4"),
                   "-vf", f"fps={FPS}", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
        self.pipe = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        self.at, self.picture = -1, None

    def frame(self, n):
        while self.at < n:
            data = self.pipe.stdout.read(W * H * 3)
            self.at += 1
            if len(data) == W * H * 3:
                self.picture = Image.frombuffer("RGB", (W, H), data)
        return self.picture

    def close(self):
        self.pipe.kill()
        self.pipe.wait()


class Film:
    def __init__(self):
        self.ground = ground()
        self.mark, self.small = drawn(ROOT / "brand/auren-mark.svg", 270), drawn(ROOT / "brand/auren-mark.svg", 230)
        self.wordmark = drawn(ROOT / "brand/auren-wordmark-light.svg", 170)
        self.sun = glow(1100, ORANGE, 0.24)
        self.meet, self.version = words("Meet Auren.", 76, 600), words("1.0", 44, 500, (190, 184, 174))
        self.rust, self.windows = words("Built in Rust.", 64, 600), words("Made for Windows.", 64, 600)
        self.lines = {scene[0]: words(scene[4], 44, 550) for scene in SCENES}
        x, y, w, h = BOX
        big = Image.new("L", (w * 2, h * 2), 0)
        ImageDraw.Draw(big).rounded_rectangle((0, 0, w * 2 - 1, h * 2 - 1), ROUND * 2, 255)
        self.mask = big.resize((w, h), Image.LANCZOS)
        shadow = Image.new("L", (W, H), 0)
        ImageDraw.Draw(shadow).rounded_rectangle((x + 10, y + 26, x + w - 10, y + h + 16), 30, 190)
        self.shadow = shadow.filter(ImageFilter.GaussianBlur(28))
        edge = Image.new("L", (w * 2, h * 2), 0)
        ImageDraw.Draw(edge).rounded_rectangle((1, 1, w * 2 - 2, h * 2 - 2), ROUND * 2, None, 46, 2)
        self.edge = edge.resize((w, h), Image.LANCZOS)
        self.clips = {}

    def shot(self, scene, t):
        """What the camera sees of a clip, t seconds into its scene."""
        name, _, _, begin, _, path = scene

        def read(key, start, n):
            if key not in self.clips:
                self.clips[key] = Clip(name, start)
            return self.clips[key].frame(max(n, 0))

        at = begin + t
        if name in SKIP and at >= SKIP[name][0] - FADE:
            leave, on = SKIP[name]
            blend = ease((at - leave + FADE) / FADE)
            later = read(name + "2", on, round((at - leave + FADE) * FPS))
            picture = later if blend >= 1 else Image.blend(read(name, begin, round(t * FPS)), later, blend)
        else:
            picture = read(name, begin, round(t * FPS))
        x, y, w = path[-1][1:]
        for (t0, *a), (t1, *b) in zip(path, path[1:]):
            if t < t1:
                k = ease((t - t0) / (t1 - t0))
                x, y, w = (p + (q - p) * k for p, q in zip(a, b))
                break
        return picture.resize(BOX[2:], Image.LANCZOS, (x, y, x + w, y + w * 9 / 16))

    def browser(self, frame, t):
        x, y, w, h = BOX
        first, last = SCENES[0][1], SCENES[-1][2]
        show = ease((t - first) / 0.7) * (1 - ease((t - last) / 0.6))
        if show <= 0:
            return frame
        picture = None
        for scene in SCENES:
            start = scene[1] - (FADE if scene is not SCENES[0] else 0)
            stop = scene[2] if scene is not SCENES[-1] else last + 0.6
            if start <= t < stop:
                here = self.shot(scene, t - start)
                picture = here if picture is None else Image.blend(picture, here, ease((t - start) / FADE))
        full = Image.composite(Image.new("RGB", (W, H), (4, 4, 5)), frame, self.shadow)
        picture = Image.composite(Image.new("RGB", (w, h), (255, 246, 230)), picture, self.edge)
        full.paste(picture, (x, y), self.mask)
        if show < 1:
            # It comes a little nearer as it appears, and goes the same way.
            size = 0.95 + 0.05 * show
            dx, dy = W * (1 / size - 1) / 2, H * (1 / size - 1) / 2
            far = full.transform((W, H), Image.AFFINE, (1 / size, 0, -dx, 0, 1 / size, -dy), Image.BICUBIC, fillcolor=(13, 14, 16))
            full = Image.blend(frame, far, show)
        return full

    def emblem(self, frame, t, picture, y, size=1.0):
        """The mark, uncovered from below as a sun comes up."""
        w, h = picture.size
        edge = np.clip((ease(t / 1.1) * (h + 120) - (h - np.arange(h))) / 120, 0, 1)
        alpha = np.asarray(picture.getchannel("A")) * edge[:, None]
        shown = picture.copy()
        shown.putalpha(Image.fromarray(alpha.astype(np.uint8)))
        lay(frame, shown, (W - w) / 2, y + 26 * (1 - out(t / 1.3)))

    def draw(self, t):
        frame = self.ground.copy()
        if t < 3.7:
            gone = 1 - ease((t - 2.7) / 0.4)
            lay(frame, self.sun, (W - 1100) / 2, -80 + 60 * (1 - out(t / 2)), ease(t / 1.6) * gone)
            if gone > 0.003:
                whole = frame.copy()
                self.emblem(whole, t - 0.2, self.mark, 300)
                k = out((t - 1.1) / 0.8)
                lay(whole, self.meet, (W - self.meet.width) / 2, 622 + 22 * (1 - k), ease((t - 1.1) / 0.6))
                frame = Image.blend(frame, whole, gone)
        frame = self.browser(frame, t)
        for name, start, stop, _, _, _ in SCENES:
            if start <= t < stop + 0.1:
                line = self.lines[name]
                k = out((t - start - 0.25) / 0.7)
                shown = ease((t - start - 0.25) / 0.45) * (1 - ease((t - stop + 0.3) / 0.3))
                lay(frame, line, (W - line.width) / 2, LINE - 44 + 18 * (1 - k), shown)
        last = SCENES[-1][2]
        if t > last + 0.3:
            s = t - last - 0.4
            gone = 1 - ease((t - 22.7) / 0.35)
            whole = frame.copy()
            lay(whole, self.sun, (W - 1100) / 2, -110, ease(s / 1.0))
            self.emblem(whole, s, self.small, 268)
            k = out((s - 0.55) / 0.8)
            lay(whole, self.wordmark, (W - self.wordmark.width) / 2, 540 + 20 * (1 - k), ease((s - 0.55) / 0.5))
            lay(whole, self.version, (W - self.version.width) / 2, 735, ease((s - 0.8) / 0.5))
            frame = Image.blend(frame, whole, gone)
        if t > 23.0:
            for n, line in enumerate((self.rust, self.windows)):
                s = t - 23.05 - n * 0.3
                lay(frame, line, (W - line.width) / 2, 420 + n * 98 + 18 * (1 - out(s / 0.7)), ease(s / 0.45))
            if t > END - 0.4:
                frame = Image.blend(frame, Image.new("RGB", (W, H)), ease((t - END + 0.4) / 0.37))
        return frame


def poster(film):
    """The Sleek window over its name, for a page that shows the film before it is played."""
    film.clips.clear()
    frame = film.browser(film.ground.copy(), 5.6)
    lay(frame, film.lines["sleek"], (W - film.lines["sleek"].width) / 2, LINE - 44)
    for name, size in (("Poster", (W, H)), ("Thumbnail", (1280, 720))):
        frame.resize(size, Image.LANCZOS).save(OUT / f"Auren-1.0-{name}.png", optimize=True)


def main():
    film = Film()
    if "--still" in sys.argv:
        for t in map(float, sys.argv[sys.argv.index("--still") + 1:]):
            film.clips.clear()
            film.draw(t).save(OUT / f"still-{t:05.2f}.png")
        return
    begun = time.perf_counter()
    colour = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"]
    command = ["ffmpeg", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-", "-an"]
    for name, size, crf in (("Trailer", f"{W}:{H}", 17), ("Preview", "960:540", 23)):
        command += ["-map", "0:v", "-vf", f"scale={size}:flags=lanczos:out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-preset", "medium",
                    "-crf", str(crf), "-profile:v", "high", "-r", str(FPS), *colour, "-movflags", "+faststart", str(OUT / f"Auren-1.0-{name}.mp4")]
    encoder = subprocess.Popen(command, stdin=subprocess.PIPE)
    for n in range(round(END * FPS)):
        encoder.stdin.write(film.draw(n / FPS).tobytes())
    encoder.stdin.close()
    if encoder.wait():
        sys.exit("ffmpeg failed.")
    for clip in film.clips.values():
        clip.close()
    print(f"{round(END * FPS)} frames in {time.perf_counter() - begun:.1f} s")
    sound.add()
    poster(film)


main()
