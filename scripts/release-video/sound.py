"""Writes the trailer's sound from nothing but sines and noise, and lays it under the finished films. The picture is not touched.

    python scripts/release-video/sound.py

No recording, sample or song is used. Auren itself makes none of these sounds.
"""
import re
import subprocess
import wave
from pathlib import Path

import numpy as np

OUT = Path(__file__).resolve().parents[2] / "artifacts" / "release-video"
RATE, LONG, LOUD = 48000, 25.0, -18.0
CHANCE = np.random.default_rng(7)
# When each chord starts, its bass note and its other notes, as MIDI numbers. They change with the scenes of render.py.
CHORDS = [(0.0, 38, (57, 62, 66, 69)), (6.7, 35, (57, 62, 66, 69)), (12.4, 43, (59, 62, 66, 69)), (15.7, 45, (57, 61, 64, 71)),
          (20.3, 38, (57, 62, 66, 69, 76)), (LONG, 38, ())]
# Seen on the film: when, which note, how loud, and from which side. The sidebar, a tab let go into the group, the split, Shield's
# panel, a peek and Quick switch.
TAPS = [(4.7, 81, 0.5, -0.5), (8.4, 78, 0.6, -0.5), (11.0, 81, 0.75, 0.4), (13.85, 83, 0.7, -0.4), (16.37, 81, 0.65, 0.2),
        (18.37, 85, 0.6, 0.0)]
# The mark rising, its words, the mark again and the last two lines.
BELLS = [(0.75, 74, 0.8), (1.15, 81, 0.6), (20.75, 74, 0.8), (21.1, 81, 0.6), (23.1, 78, 0.45), (23.4, 74, 0.5)]
# Air behind the changes of scene: where it is strongest, and how loud.
AIRS = [(3.35, 1.0), (7.0, 0.6), (12.5, 0.6), (15.85, 0.6), (20.45, 1.0)]


def pitch(note):
    return 440 * 2 ** ((note - 69) / 12)


def put(track, at, sound, side=0.0):
    """Adds a sound at a time, nearer the left for -1 and the right for 1."""
    first = round(at * RATE)
    sound = sound[: max(0, track.shape[0] - first)]
    angle = (side + 1) * np.pi / 4
    track[first:first + len(sound)] += sound[:, None] * np.array([np.cos(angle), np.sin(angle)])


def span(seconds):
    return np.arange(round(seconds * RATE)) / RATE


def held(note, seconds, side):
    """A soft held note that swells in and out, a little out of tune with itself."""
    t = span(seconds)
    sound = sum(np.sin(2 * np.pi * pitch(note) * k * (1 + off) * t + CHANCE.random() * 6) / k ** 2.2 for k in (1, 2, 3) for off in (-0.0016, 0.0013))
    rise = np.minimum(1, np.minimum(t / 1.1, (seconds - t) / 1.3))
    return sound * np.sin(rise.clip(0) * np.pi / 2) ** 2 * (1 + 0.12 * np.sin(2 * np.pi * 0.19 * t + side * 2))


def struck(note, seconds, overtones):
    t = span(seconds)
    sound = sum(loud * np.sin(2 * np.pi * pitch(note) * ratio * t) * np.exp(-t * fall) for ratio, loud, fall in overtones)
    return sound * np.minimum(1, t / 0.004) * np.minimum(1, (seconds - t) / 0.05)


def air(seconds):
    n = round(seconds * RATE)
    spectrum = np.fft.rfft(CHANCE.standard_normal(n))
    f = np.fft.rfftfreq(n, 1 / RATE)
    spectrum *= np.exp(-(np.log2(np.maximum(f, 1) / 900) / 1.1) ** 2)
    sound = np.fft.irfft(spectrum, n)
    return sound / np.abs(sound).max() * np.sin(np.linspace(0, np.pi, n)) ** 3


def room(track):
    """The same sounds, as they come back from the walls of a large quiet room."""
    t = span(2.6)
    size = track.shape[0] + len(t)
    f = np.fft.rfftfreq(size, 1 / RATE)
    back = np.empty_like(track)
    for side in (0, 1):
        walls = CHANCE.standard_normal(len(t)) * np.exp(-t * 2.4) * np.minimum(1, t / 0.02)
        walls /= np.sqrt((walls ** 2).sum())
        whole = np.fft.rfft(track[:, side], size) * np.fft.rfft(walls, size) / (1 + (f / 3800) ** 2)
        back[:, side] = np.fft.irfft(whole, size)[: track.shape[0]]
    return back


def compose():
    track = np.zeros((round(LONG * RATE), 2))
    for (start, bass, notes), (stop, _, _) in zip(CHORDS, CHORDS[1:]):
        # Each chord lies a little over the next.
        seconds = min(stop - start + 0.9, LONG - start)
        put(track, start, held(bass, seconds, 0) * 0.035)
        for n, note in enumerate(notes):
            side = 0.7 * (2 * n / (len(notes) - 1) - 1)
            put(track, start, held(note, seconds, side) * 0.030, side)
    # Light steps through the chord while the browser is on screen.
    step, order = 0.35, (0, 2, 1, 3, 2, 1)
    for n in range(int((20.0 - 3.3) / step)):
        at = 3.3 + n * step
        notes = next(c for c, after in zip(CHORDS, CHORDS[1:]) if c[0] <= at < after[0])[2]
        loud = 0.055 * min(1, (at - 2.9) / 2, (20.6 - at) / 1.5) * (1.25 if n % 6 == 0 else 1)
        put(track, at, struck(notes[order[n % 6]] + 12, 1.4, ((1, 1, 4.5), (2, 0.25, 8), (3, 0.08, 12))) * loud, 0.45 * (-1) ** n)
    for at, note, loud, side in TAPS:
        put(track, at, struck(note, 1.2, ((1, 1, 6), (2.01, 0.35, 11), (4.1, 0.10, 24))) * 0.17 * loud, side)
    for at, note, loud in BELLS:
        put(track, at, struck(note, 3.5, ((1, 1, 1.5), (2, 0.4, 2.4), (2.76, 0.16, 4), (5.4, 0.05, 8))) * 0.20 * loud)
    for at, loud in AIRS:
        put(track, at - 0.8, air(1.5) * 0.035 * loud)
    track += room(track) * 0.55
    t = span(LONG)
    return track * np.minimum(1, np.minimum(t / 0.05, (LONG - t) / 1.3)).clip(0)[:, None] ** 1.5


def save(track, path):
    with wave.open(str(path), "wb") as file:
        file.setnchannels(2)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes((np.clip(track, -1, 1) * 32767).round().astype("<i2").tobytes())


def loudness(path):
    said = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", str(path), "-af", "ebur128", "-f", "null", "-"], capture_output=True, text=True, check=True).stderr
    return float(re.findall(r"I:\s+(-?[\d.]+) LUFS", said)[-1])


def add():
    path = OUT / "sound.wav"
    track = compose()
    track /= np.abs(track).max() * 2
    save(track, path)
    track *= 10 ** ((LOUD - loudness(path)) / 20)
    # Never closer to the top than 2 dB, or encoding could push it over.
    track *= min(1, 10 ** (-2 / 20) / np.abs(track).max())
    save(track, path)
    for name in ("Trailer", "Preview"):
        film, made = OUT / f"Auren-1.0-{name}.mp4", OUT / f"{name}-with-sound.mp4"
        subprocess.run(["ffmpeg", "-y", "-v", "error", "-i", str(film), "-i", str(path), "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac",
                        "-b:a", "192k", "-t", str(LONG), "-movflags", "+faststart", str(made)], check=True)
        made.replace(film)


if __name__ == "__main__":
    add()
