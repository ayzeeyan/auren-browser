---
name: auren
description: Build, drive, screenshot and measure the real Auren browser. Use when a change touches web pages, focus, input, composition or performance, which headless tests cannot show.
---

# Driving Auren

Build first; the driver runs what is there.

```powershell
cargo build -p auren-app
.\scripts\drive.ps1 -Name find -Urls https://example.com -Steps 'size:1500,900 ctrl:F type:example enter esc'
```

It starts Auren with a throwaway profile, performs each step, saves a screenshot after each to
`artifacts\drive\<name>-<n>.png`, closes the window, and reports the exit code and any engine process
left behind. The window is on top for a moment during each screenshot. The script's header lists the
steps. Coordinates are client pixels, so at 150% scale they are 1.5 times the points in the code.

Look at the screenshots. A step that did nothing does not fail.

`-Release` or `-Exe` picks another build, `-Session`, `-Library` and `-Icons` give it a prepared profile, `-Pause` sets the
seconds between steps. A page still blank may only be slow: wait longer before calling it a bug. The window can be made
smaller than a person could make it; 1102,731 is the real minimum at 150%. With a download running, Auren asks before closing
and the driver then ends it.

# Without a window

`cargo run -p auren-app --features tooling -- --snap out.png --scene settings` draws a scene from
`scenes.rs`. Pages from the web do not appear in it.

# Measuring

`scripts\benchmark.ps1`, on a release build, with nothing else busy. Count every process: the engine's
are several times larger than Auren's own. Do not add up working sets, which count shared memory
repeatedly.

# Traps

- Rune's hole for a page is black without the `layer-effects` feature.
- `App::on_frame_encoded` times submission, not when a frame reached the screen.
- A state change made with `AppHandle::update` lands without animating. Send a key instead.
- `MoveFocus` and the engine's find both raise `GotFocus`; see `typing` in `webview2.rs`.
