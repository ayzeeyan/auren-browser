# Performance

Measured on 27 December 2026, release build, on an ASUS Vivobook S 14 (Core Ultra 7 255H, 16 GB, Intel graphics, 1920×1200 at 150%, 60 Hz),
Windows 11, WebView2 159.0.4402.78. Other programs were open but nothing heavy was running. Tables are from
commit `5bd56cd`; the final build is compared below.

"Private" is private committed memory, summed over every process of the browser and its engine. Working
sets are given only for Auren's own process, because adding them up counts shared memory many times.

## How to repeat it

    .\scripts\benchmark.ps1 -Runs 3          the interface alone; add -Solid for no glass
    .\scripts\benchmark.ps1 -Tabs 15         tabs loaded, paused, unloaded, closed, opened again
    .\scripts\compare.ps1 -Browser auren,edge,chrome -Tabs 1,15

The first is Auren measuring itself; the last weighs any browser from outside. All use temporary profiles.

## Interface alone, no web page

| | With glass (4 runs) | Reduce transparency (1 run) |
|---|---|---|
| First frame, ms after process start | 198, 200, 215; 598 on the first run after building | 62 |
| Private memory after launch / at rest, MB | 101 / 109 | 109 / 110 |
| Working set at rest, MB | 107–113 | 114 |
| Processor at rest over 30 s, % of one core | 0.00–0.05 | 0.00 |
| Frames drawn in those 30 s | 0 or 1 (the clock) | 0 |
| Graphics processor at rest: Auren / Windows' compositor | 0.0% / 2.7% | 0.0% / 0.8% |
| Graphics processor while the sidebar moves: Auren / compositor | 6.0% / 9.1% | 7.8% / 0.7% |

- **Glass costs about 140 ms at start.** A window Windows can see through must wait for the graphics
  processor. An opaque one draws its first frame on the main processor. So with Reduce transparency on,
  Auren now opens an opaque window. There are no other quality levels: this
  is the only visual effect whose cost was measured, and Auren's own drawing is cheap without it.
- The extra 400 ms once after each build passes before Auren's own code runs. It is probably Windows
  checking a new file.

## Response, from key press (30 presses each)

| ms | Frame submitted: median / 95% | On the display, glass: median / 95% | On the display, opaque: median / 95% |
|---|---|---|---|
| Switch tab | 13 / 19 | 57 / 64 | 42 / 61 |
| Switch workspace | 16 / 21 | 58 / 63 | 40 / 45 |
| Open the address card | 9 / 11 | 39 / 60 | 20 / 28 |

These are to the *first* frame of the change, with internal pages. "On the display" is the time DXGI
reports. Auren's own work is the submitted column; the rest is waiting for Windows' compositor and the
60 Hz screen. The time until a web page's own picture appears was not measured.

## Sidebar animation (20 folds a run, about 890 frames)

| ms | Median | 95% | 99% | Worst |
|---|---|---|---|---|
| Between frames shown on the display | 16.7 | 16.7–17.0 | 17.5–33.2 | 167 |
| Between frames submitted | 16.6 | 17.6–17.9 | 22–34 | 188 |
| Processor time per frame | 2.1–2.4 | 4.0–4.3 | 6.7–7.4 | 14.4 |

Ranges are over four runs with glass. Three runs had no gap longer than two refreshes. One had a single
167 ms stall, and so did the opaque run (131 ms). The cause was not found; processor time per frame
stayed under 15 ms, so it was not Auren's drawing. The spring is at rest after 0.72 s.

## Web tabs in Auren (one run each)

A small local page, each tab shown once so that it loads. Private MB:

| Tabs | Processes | Loaded | Paused | One loaded, rest unloaded | All closed | After 30 more opened and closed |
|---|---|---|---|---|---|---|
| 0 | 1 | 102 | – | – | – | – |
| 1 | 6 | 288 | 288 | – | 111 | 111 |
| 5 | 10 | 410 | 416 | 327 | 110 | 111 |
| 15 | 20 | 727 | 730 | 439 | 110 | 111 |
| 30 | 35 | 1,195 | 1,198 | 588 | 111 | 111 |
| 50 | 55 | 1,841 | 1,839 | 807 | 112 | 113 |

- The first page costs about 180 MB: that is the engine starting. Each further small page costs about 31 MB.
- **Pausing saves processor time, not memory.** Unloading saves memory.
- **Nothing grew.** Closing every page also ends the engine, and Auren returns to about 111 MB.
- After unloading, the engine's graphics process keeps its buffers: 240 MB after 15 tabs, and still 236 MB
  two minutes later. Loading and unloading the same 15 again left it at 107 MB, so it is a pool and not a
  leak. Two things were tried and made no difference, so neither was kept: telling the engine that memory is
  short, and detaching each hidden page's picture from the window.

Measured from outside, with `compare.ps1`:

| Session as restored at start | Processes | Private, MB | Minimized, MB |
|---|---|---|---|
| New tab only | 1 | 108 | 106 |
| 1 tab | 7 | 289 | 287 |
| 2 tabs in split view | 8 | 312 | 310 |
| 3 workspaces of 5 tabs | 7 | 291 | 290 |
| 15 tabs | 7 | 289 | 287 |
| 50 tabs | 7 | 293 | 291 |

A restored session loads only the tab in front, so its size hardly matters.

Five public sites (rust-lang.org, Wikipedia, DuckDuckGo, docs.rs, example.com), measured earlier the same
day before the redesign: 644 MB loaded, 460 MB with four unloaded.

## Beside other browsers (one run each)

The browsers already installed, each with an empty temporary profile and the same local page:

| Private MB | 1 tab | 15 tabs | 15 tabs, minimized |
|---|---|---|---|
| Auren, tabs restored but not loaded | 289 | 289 | 287 |
| Auren, every tab loaded and shown once | 288 | 727 | – |
| Chrome | 332 | 568 | 566 |
| Edge | 406 | 663 | 656 |
| Firefox | 950 | 1,068 | 968 |
| Zen | 1,390 | 2,592 | 2,471 |

Read this with care. **It does not show that Auren is lighter.**

- With all 15 tabs loaded, Auren used *more* than Chrome and Edge. The comparison is not exact: its tabs had
  each been shown, theirs were opened behind the first. Auren's advantage is only that it does not
  load restored tabs until they are wanted. The others can also restore that way; that was not tested.
- Auren, Chrome and Edge run the same kind of engine. Auren has no sync, extensions, translation or
  built-in blocking, and a browser that does less should use less.
- Firefox and Zen share another engine, and were still busy setting up their new profiles when weighed (30–60%
  of a core). Their settled figures would probably be lower, so do not rank them by this.
- One small page and one run each say nothing about heavy sites or a used profile.

## The final build beside the first

Same PC and script. "First" is `f217177`, before the redesign; "final" is `55126ae`, three runs of the interface
alone, and one run each without glass and with 5 and 15 tabs.

| | First | Final |
|---|---|---|
| First frame, ms after process start | 51, 56 (no glass) | 172, 172 with glass; 63 without |
| The first run after a build, ms | 466 | 590 |
| Private memory at rest, no page, MB | not noted (working set 109) | 110 (working set 112) |
| Processor at rest, % of one core | 0.00–0.05 | 0.00–0.10 |
| 5 tabs: loaded / one loaded, rest unloaded, MB | 414 / 332 | 410 / 331 |
| 15 tabs: loaded / one loaded, rest unloaded, MB | 725 / 439 | 721 / 438 |
| Sidebar, processor time per frame: median / 95%, ms | 2.1 / 3.2 | 2.2–2.4 / 3.9–4.3 |
| Sidebar, between frames shown: median / 99% / worst, ms | not measured | 16.7 / 16.9–33.2 / 34 |
| Switch tab, to the display: median / 95%, ms | not measured | 57–58 / 64–65 |
| `auren.exe` / portable zip, MB | 30.1 / 13.2 | 31.6 / 13.8 |

Glass costs time at start and a little processor time per frame. Everything added since cost no memory that
shows here. **The memory of loaded pages did not improve**; what improved is that fewer pages are loaded: a
restored session loads one, and hidden tabs unload sooner when the PC runs short.

## How long movements take

From a test without a window, stepping at 60 Hz until nothing moves at all. Springs have a long tail that cannot
be seen, so the end comes well after a movement looks finished.

| Movement | Fully at rest |
|---|---|
| Selection travelling between tabs | 430–450 ms |
| New tab / closed tab | 420 / 400 ms |
| Press on a button, letting go not included | 180 ms |
| Sidebar folding | 95% there after 250 ms; at rest after 720 ms (real window) |

Menus, the palette, the address card and changing workspace could not be timed this way: the test saw
no movement after the first frame.

## Size

Before the redesign `auren.exe` was 30.1 MB and the portable zip 13.2 MB. The WebView2 runtime is part of
Windows and not included. An incremental release build takes about 75 s; a full one took 170 s.

The release profile optimises for size, with thin link-time optimisation and one unit per crate. Optimising for speed
instead was not tried: Auren's own work is 2 ms of a 16.7 ms frame, so there is little to win.

## Not measured

Power, time from selecting a tab to its page's first picture, heavy sites such as video, the graphics
processor's memory apart from what its process commits, and memory over hours of use.
