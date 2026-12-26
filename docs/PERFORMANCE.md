# Performance

Measured on 27 December 2026, around commit `f217177`, with `scripts/benchmark.ps1` on a release build, on an ASUS Vivobook S 14
(Core Ultra 7 255H, 16 GB, Intel graphics, 1920×1200 at 150%, 60 Hz), Windows 11, WebView2
159.0.4402.78. Other programs were open but nothing heavy was running.

"Private" is private committed memory, summed over every process of Auren's and the engine's. Working
sets are given only for Auren's own process, because adding them up counts shared memory many times.

## Interface alone, no web page (three runs)

| | Runs | Median |
|---|---|---|
| First frame shown, ms after process start | 51.0, 56.2, 466.3 | 56.2 |
| Working set at rest, MB | 108.6, 109.1, 108.8 | 108.8 |
| of which private, MB | 49.6, 50.1, 49.8 | 49.8 |
| Processor at rest over 30 s, % of one core | 0.05, 0.05, 0.00 | 0.05 |
| Frames drawn in those 30 s | 1, 1, 0 | 1, the clock |

The 466 ms run was the first after building; 408 ms of it passed before Auren's own code began. That
is probably Windows checking a new file. The same can be expected once after each new build.

A debug build takes about 385 ms to its first frame.

## Sidebar animation (three runs, 20 folds each, 2,569 frames)

| | Median | 95% | 99% | Worst |
|---|---|---|---|---|
| Between frames, ms | 16.7 | 17.6 | 33.9 | 35.3 |
| Processor time per frame, ms | 2.1 | 3.2 | 4.8 | 16.4 |

(Median is the middle run's; the others are the worst of the three.) A 60 Hz frame is 16.7 ms, so
between 1% and 5% of frames came one refresh late and none two. These are times of submission. When
each frame reached the glass was not measured. The spring is fully at rest after 0.71 s.

## Web tabs (one run each)

Small local page, each tab shown once so that it loads:

| Tabs | Processes | Private, MB | Processor, % of one core | Paused: processor | One loaded, rest unloaded, MB |
|---|---|---|---|---|---|
| 0 | 1 | 105 | – | – | – |
| 1 | 6 | 284 | 0.2 | 0.3 | 283 |
| 5 | 10 | 414 | 0.2 | 0.5 | 332 |
| 15 | 20 | 725 | 3.6 | 0.3 | 439 |
| 30 | 35 | 1,200 | 5.8 | 1.1 | 591 |
| 50 | 55 | 1,817 | 6.4 | 0.8 | 789 |

Five public sites (rust-lang.org, Wikipedia, DuckDuckGo, docs.rs, example.com): 644 MB in 10
processes loaded, 620 MB paused, 460 MB with four unloaded.

What this shows:

- The first web page costs about 180 MB, whatever it is: that is the engine starting. Each further small
  page costs about 31 MB. Real sites cost more.
- **Pausing saves processor time, not memory.** Unloading saves memory.
- After unloading, the engine's graphics process keeps its buffers: 241 MB after 15 tabs. It is a pool and
  not a leak. A second round of loading and unloading the same 15 left it at 108 MB.
- Auren's own process stayed at 105–112 MB with 15 tabs.

## Size

`auren.exe` is 30.1 MB; the portable zip is 13.2 MB. The WebView2 runtime is part of Windows and not
included. An incremental release build takes about 75 s, a full one took 170 s.

## Not measured

Graphics processor load, power, time from selecting a tab to its first picture, heavy sites such as
video, and memory over hours of use.
