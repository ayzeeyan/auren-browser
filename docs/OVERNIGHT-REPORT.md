# Overnight report, 27 December 2026

Auren opens and works with real websites inside its own native interface. It is a development browser:
not audited, not signed, and not ready to replace your everyday one.

## Built in this stretch
- **Web content**: WebView2 pages composed beneath the Rune interface, so menus and the address card
  draw over them without screenshots or flicker workarounds.
- **Browsing**: site icons, find, zoom, print, downloads, tab sound and mute, full-screen content,
  bookmark renaming, removing single visits or the last hour, clearing site data.
- **Memory**: background tabs pause and later unload, with three modes, and pages in use are protected.
- **Extras**: a Resources page, focus mode, a settings filter.
- **Project**: scripts to build, run, verify, measure, drive and package; documentation; a skill for
  future sessions.

## Problems found and fixed
- Searching in a page took the keyboard away after two letters. Pages now get it only by a press or
  from Auren.
- A site that was never reached showed a padlock and a wrong reason.
- A website could have asked for a new tab on a local file, and frames could have started other
  programs. Both are refused.
- The earlier animation benchmark measured nothing, because its toggles did not animate. It does now.
- The build scripts passed broken arguments to Cargo.

## Evidence
- `scripts/verify.ps1`: formatting and lints clean, 68 tests pass.
- Live runs with screenshots, in `artifacts/review` (not in Git).
- Figures in PERFORMANCE.md. In short: 56 ms to the first frame, 109 MB for the interface alone, 284 MB
  with one small page, 1.8 GB with 50 loaded.

## Decisions worth questioning
- **WebView2** gives real compatibility today, and dependence on Microsoft. ENGINE-OPTIONS.md has the case
  for trying Servo next.
- **Memory.** Auren's own part is small; Chromium's is not. Loading 50 tabs costs what it would in any
  Chromium browser. The saving comes from unloading, not from pausing.

What is unchecked or missing is in DEVELOPMENT-STATE.md.
