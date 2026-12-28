# Performance

Measured on 27 December 2026, release build, on an ASUS Vivobook S 14 (Core Ultra 7 255H, 16 GB, Intel graphics, 1920×1200 at 150%, 60 Hz),
Windows 11, WebView2 159.0.4402.78. Other programs were open but nothing heavy was running. The section on 0.2 is
from `ca07336`, and the one before it is newer. "Sleek mode" and what follows it are from `67eefb4`, and the tables after that from `5bd56cd`.

"Private" is private committed memory, summed over every process of the browser and its engine. Working
sets are given only for Auren's own process, because adding them up counts shared memory many times.

## How to repeat it

    .\scripts\benchmark.ps1 -Runs 3          the interface alone; add -Solid for no glass
    .\scripts\benchmark.ps1 -Sleek -Runs 3   the floating sidebar over a live page, palette, tabs, split view
    .\scripts\benchmark.ps1 -Tabs 15         tabs loaded, paused, unloaded, closed, opened again
    .\scripts\compare.ps1 -Browser auren,edge,zen -Tabs 1,15 -Warm -Visit -Runs 3

The first is Auren measuring itself; the last weighs any browser from outside. All use temporary profiles.

Keep the desktop unlocked and leave the window uncovered: Windows slows down a window nobody can see. One series
was thrown away for that, with every movement drawn as a single frame about 260 ms late. `benchmark.ps1` now
keeps its window on top.

## 1.0 as packaged

28 December 2026, the same computer, the build of `669c536`, next to the packaged 0.2 run the same way on the same evening. The interface
five times for 1.0 and three times for 0.2; each run its own figure.

| | 0.2 | 1.0 |
|---|---|---|
| First frame on the display, ms after process start | 227, 209, 202 | 322 (the first start of the series), 226, 185, 241, 227 |
| Of that, opening the graphics adapter, ms | 90, 114, 92 | 103, 110, 90, 119, 127 |
| Private memory at rest, no page, MB | 108–110 | 111–113 |
| Processor at rest, 30 s, % of one core / frames drawn | 0.00–0.05 / 0–1 | 0.00–0.10 / 0–2 |
| Sidebar, between frames shown: median / 95 % / 99 %, ms | 16.6–16.7 / 16.8–17.0 / 17.2–33.3 | 16.7 / 16.7–16.8 / 33.1–33.2 |
| Processor time a frame, median, ms | 3.8–3.9 | 3.1–3.4 |
| Switch tab, shown: median / 95 %, ms | 56–60 / 63–65 | 55–59 / 62–65 |

**The window comes a little later than in 0.2.** Timed from outside, as soon as Windows shows it, with the two programs started in turn 12 times each
on new profiles: median 201 ms (169–217) against 179 (150–235). Auren's own steps take as long as before; what differs is the time Windows
and the driver take to open the graphics adapter, which also varies most from start to start. The slow first start had lost 112 ms
before Auren's own code ran. Why the adapter takes longer was not found.

**A frame costs less, and memory at rest is 2–3 MB higher.** One frame in a hundred still comes one refresh late.

Once, on a build eight commits older that differs in nothing measured here: with a hidden sidebar over a page no frame was drawn in 30 s,
before the movements and after; the sidebar's first and last frame came 38 and 747 ms after the key; a switch between loaded pages was drawn by
the page after 27 ms (95 %: 43).

## On the way to 1.0

28 December 2026, the same computer. One run of each benchmark, so only large differences mean anything.

**The list.** Only the rows in view and near it are built now. Switching tabs, drawn without a window (ignored test
`what_a_frame_costs`, median / 95 % of 200):

| Tabs | Every row built | Rows in view |
|---|---|---|
| 5 | 0.77 / 2.36 ms | 0.78 / 2.43 ms |
| 50 | 1.38 / 2.58 ms | 1.37 / 2.76 ms |
| 500 | 8.25 / 11.35 ms | 1.58 / 2.91 ms |

At most 70 of 500 rows were built. A scroll bar pulled further than 592 points within one frame shows empty room for that frame.

**The late frame after a movement** was no dropped frame. Rune's frame log (`rune/frame-profile`) names what asks for each one:
in 20 movements there was one, 150.8 ms after the last, and the new tab page's clock had asked for it as the minute turned. A pointer
resting over the sidebar caused none. Five runs of six had one in 0.2, more than a clock explains; that was not seen again.
`benchmark.ps1` now counts such frames by themselves (`frames_apart_from_movements`; 0 in the run below).

| | |
|---|---|
| First frame on the display, ms after process start | 198 |
| Sidebar, between frames shown: median / 95 % / 99 %, ms | 16.7 / 17.0 / 33.2 |
| Switch tab, Auren's own frame shown: median / 95 %, ms | 57 / 66 |
| Switch between loaded pages, the page itself drawn: median / 95 %, ms | 24 / 40 |
| Private memory: 15 tabs loaded / one loaded, rest unloaded, MB | 749 / 452 |
| The same loaded and unloaded again / all closed / after 30 more opened and closed, MB | 318 / 114.1 / 114.1 |
| Sleek mode, sidebar hidden, 30 s before and 30 s after the movements: frames drawn | 0 / 0 |
| Closing Auren: with a page at rest / with one that never answers, ms (2 runs each, debug build) | 107, 193 / 379, 391 |

When a page was drawn is what the page says (`fixtures/shown.html`, its second animation frame after it came into view), by
the same clock. It does not include the way to the display, which Auren's own figure does.

**A leak, mended.** Shield's part of a page outlived the page: none of 4 was let go after unloading, closing or a crash of the
engine. All are now, also after Peek and a private tab. Counted with temporary counters in the real app.

## Version 0.2

With `benchmark.ps1`: the interface six times, in two series an hour apart, Sleek mode and each number of tabs once.

| | Before (`67eefb4`) | 0.2 |
|---|---|---|
| First frame, ms after process start | 189, 224, 243 | 170, 190, 193, 193, 204, 294 (the first after a build) |
| Private memory at rest, no page, MB | 107–108 | 108–111 |
| Processor at rest, 30 s | 0.00–0.05 % | 0.000 %, no frames |
| Sidebar, between frames shown: median / 95 % / 99 %, ms | 16.7 / 16.7 / 16.7 | 16.7 / 16.7–17.0 / 16.7–33.2 |
| Processor time a frame, median, ms | 2.1–2.4 | 2.5–3.4 in the first series, 2.0–2.2 in the second |
| Switch tab, shown: median / 95 %, ms | 56–57 / 62–64 | 56–61 / 62–66 |
| Sleek, reveal: first / last frame shown, median, ms | 31–34 / 760–762 | 39 / 762 |
| 1 tab: loaded / closed, MB | 282 / 110 | 296 / 111 |
| 15 tabs: loaded / one loaded, rest unloaded / all closed, MB | 727 / 433 / 111 | 730 / 445 / 112 |

**Nothing here got faster, and nothing clearly slower.** The differences are as large as those between the two series. A few
frames in a run come one refresh late. In five of the six runs one more frame is drawn 150–217 ms after a movement has ended, and
the benchmark counts the wait before it as its longest gap; the movement itself ends when it should.

What did get cheaper is saving. With 2,000 visits, 5,000 bookmarks and 100 tabs, the interface waited 1.87 ms (95 %: 2.28) for
each save; it now waits 0.07 ms (0.17), because encoding moved to the thread that writes. Measured by the ignored test
`what_a_save_costs`, in release.

Drawing the list without a window (ignored test `what_a_frame_costs`), median for a switch of tabs: 0.77 ms with 5 tabs, 1.22 with 50,
6.53 with 500. Every row was laid out then, seen or not.

### Shield

Release, real lists of 27 December 2026.

| | EasyList | EasyPrivacy |
|---|---|---|
| Text | 2.25 MB | 1.54 MB |
| Compiling, on a thread of its own, once for each version | 48.8 ms | 27.1 ms |
| Compiled | 4.08 MB | 2.69 MB |
| Loading the compiled one at the start | 1.9 ms | not measured |
| One request | 1.8 µs | 2.3 µs |

Since 28 December compiled lists are kept. With both lists of that day, rules were in place after 107.0 ms when they had to
be compiled (worst 117.3) and 8.2 ms when they were kept (worst 9.8), medians of 15 starts. A changed setting was in
place after less than 2 µs, an own rule after 0.22 ms (worst 0.68). Measured by the ignored test `what_a_start_costs`
in `auren-shield`, in release, without a window.

A page with 500 small pictures from a server on this PC, 18 loads each: 1.50 s without Shield and 1.55 s with both lists
(medians). Loads took from 0.66 to 4.5 s, so the difference proves little. Real pages were not timed.

## Sleek mode, over a live page

Three runs. Each has 40 movements of the sidebar over one page and 40 over two in split view, 30 openings of the
palette and 30 switches between two loaded pages. Ranges are over the runs. "Shown" is when DXGI says the frame
reached the display.

| ms | Median | 95% | Worst |
|---|---|---|---|
| Reveal: first frame shown after the key | 31–34 | 42–43 | 46 |
| Reveal: last frame shown | 760–762 | 777–778 | 793 |
| Between frames shown (about 3,460 frames) | 16.7 | 16.7 | 16.8 |
| The same in split view (about 3,440 frames) | 16.7 | 16.7 | 33.4, once |
| Processor time per frame | 1.7–1.9 | 4.0–4.3 | 14.0 |
| Palette: submitted / shown | 5–10 / 36–39 | 11–12 / 45–47 | 13 / 50 |
| Switch between loaded pages: submitted / shown | 23–26 / 58–61 | 29–36 / 63–66 | 37 / 66 |

The movement was started with Ctrl B. With the pointer the chosen wait comes before it. A tab counts as shown with the
first frame of Auren's that has the page's picture in place; when the page itself last painted was not measured.

| At rest, sidebar hidden, 30 s | Before the movements | After |
|---|---|---|
| Frames Auren drew | 1 | 0 |
| Processor, Auren / with the engine, % of one core | 0.00–0.05 / 0.05–0.57 | 0.05 / 0.26–0.52 |

**A hidden sidebar costs nothing**: no frame loop and no polling. The graphics processor was 0.0% busy with
Auren's work and 2.0–3.7% with the compositor's for the whole desktop. With the sidebar coming and going without pause
it was 3.6–3.9% and 4.7–6.9%. The blur is the compositor's, so its price is in the second figure of each pair.

## The interface and memory after phases 10 to 13

| | End of phase 9 (`55126ae`) | Now (3 runs) |
|---|---|---|
| First frame, ms after process start | 172, 172 | 189, 224, 243 |
| Private memory at rest, no page, MB | 110 | 107–108 |
| Sidebar pinned and folded, between frames shown: median / 99% / worst, ms | 16.7 / 16.9–33.2 / 34 | 16.7 / 16.7 / 16.8 |
| Switch tab, shown: median / 95%, ms | 57–58 / 64–65 | 56–57 / 62–64 |

**The first frame came later.** 104–131 ms of it went to opening the graphics adapter, which is Windows' and the driver's part
and varied between runs. Whether Auren's own changes added anything was not separated.

Memory, one run each, private MB over every process (processes in brackets):

| Tabs | Loaded | Paused | One loaded, rest unloaded | A minute later | Loaded and unloaded again | All closed |
|---|---|---|---|---|---|---|
| 1 | 282 (6) | 282 | – | – | – | 110 (1) |
| 15 | 727 (20) | 735 | 433 (6) | 431 | 311 | 111 (1) |
| 50 | 1,842 (55) | 1,846 | 805 (6) | 804 | 360 | 113 (1) |

- **Unchanged since phase 9**, within a few MB.
- The gap after unloading 50 tabs (805 MB against 282 MB with one) is the engine's graphics process: 574 MB, still 572 MB a
  minute later. After loading and unloading the same 50 again it held 123 MB. So it is a pool that is
  reused and given back, and not a leak. The engine's main process does keep about 45 MB more than with one tab.
- Closing every page ends the engine. Thirty more tabs opened and closed left Auren at 111–114 MB.
- A peek adds one engine process, which was gone within 2 s of closing it (counted once a second).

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

## Beside Edge and Zen, corrected (three runs)

Edge 159.0.4402.78 and Zen 1.28b, from outside with `-Warm -Visit -Settle 45`: each browser was started once on its empty
profile and closed, started again with the same local page in every tab, taken through every tab one second apart, and
weighed 45 s later. Private MB, lowest to highest run:

| | 1 tab | 15 tabs, all visited | Minimized | Processes with 15 |
|---|---|---|---|---|
| Auren (`99f330a`) | 287–288 | 752–754 | 752–754 | 21 |
| Edge | 275–289 | 628–634 | 613–634 | 22 |
| Zen | 979–1,033 | 2,382–2,384 | 2,373–2,376 | 18 |

- **With the same pages loaded, Auren uses about 120 MB more than Edge**, and about a third of what Zen uses.
- With one tab Auren and Edge are level.
- Auren's tabs come from a restored session, the others' from the command line. After visiting every tab all are loaded.

The same without visiting the tabs (Auren at `67eefb4`, which does not differ in this), so with whatever each browser
loads by itself: Auren 285–288, Edge 543–553, Zen 2,170–2,209 for 15 tabs. **Auren is low there only because it had
loaded one tab of the 15.** Edge and Zen can restore a session lazily too; that was not measured.

## Beside other browsers, the older comparison (one run each)

Zen and Firefox were still setting up their profiles here, so use the table above for Zen and Edge.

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

Power, time from selecting an unloaded tab to its page's first picture, heavy sites such as video, the graphics
processor's memory apart from what its process commits, and memory over hours of use.
