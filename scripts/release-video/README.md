# The trailer

25 seconds, 1920 × 1080, 30 frames a second, with a quiet soundtrack. The window in it is always the real release build, at its real speed. Waiting
is cut with a dissolve in two places: while a split is drawn anew, and while a peeked page loads.

```powershell
.\scripts\build.ps1
.\scripts\release-video\record.ps1          # films four clips; keep off the mouse for about two minutes
python scripts\release-video\render.py      # makes the film, a small one for a page, a poster and a thumbnail
python scripts\release-video\sound.py       # only the sound again, under the same picture
```

Everything lands in `artifacts\release-video`, which Git ignores. You need Node, ffmpeg, and Python with Pillow, pycairo and numpy.

- `site.mjs` serves the pages on this PC, under names ending in `.localhost`. The newspaper asks for nine scripts from real
  advertising and measuring hosts, so that what Shield counts is what it stopped. Auren blocks them before they are asked for.
- `sessions` holds the tabs each clip starts from. Every clip has a throwaway profile.
- `sound.py` writes the sound from sines and noise, with no recording or sample, so it is Auren's own. Its small notes fall on what
  happens in the film; Auren itself makes no such sounds.
- `render.py --still 5.6 11.2` writes single frames, to look at a change before rendering all of it. The times, words and camera
  are in `SCENES`.
