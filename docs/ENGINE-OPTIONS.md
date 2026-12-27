# Engine decision

What should render web pages, given Auren's aims: real websites, little memory, a Rune interface that
can draw over pages, and an engine that can be replaced later.

**Decision: stay on WebView2, behind the `Engine` trait. Do not start a Servo backend until Servo can
sandbox its pages on Windows.** Reviewed 27 December 2026.

**Measured** means on this project's machine; see PERFORMANCE.md. **Read** means read on the date above
in the project's own source or site. The rest is a judgement and says so.

| | WebView2 | Servo 0.9.0 | Blitz | Own engine |
|---|---|---|---|---|
| Real websites | Yes, it is Chromium. Measured: Rust, DuckDuckGo, Wikipedia and others | Some. 68% of Web Platform Tests by score, 94% of subtests (read) | No JavaScript (documented) | No, for years (judgement) |
| Sandbox on Windows | Yes, with site isolation | **None** (read, below) | None; runs no scripts | All to be built |
| Security updates | Microsoft, through Windows | Auren ships each one | Few needed | All ours |
| Auren's download | 30 MB measured, runtime not included | Larger; the engine is linked in (judgement) | Small (judgement) | – |
| Build | Adds seconds; 108 packages in all | 1,160 packages in its lock file (read), and SpiderMonkey | Moderate (judgement) | – |
| Under Rune's drawing | Works: a DirectComposition visual | Not yet, without copying pixels (below) | Same wgpu as Rune (untested) | Free choice |
| Licence | Runtime proprietary; loader BSD-style | MPL-2.0 | MIT or Apache-2.0 | Ours |
| Who decides | Microsoft | An open project under Linux Foundation Europe | An open project | Us |

## What limits Auren today

- Windows only, and Microsoft sets the pace and the terms.
- The runtime's processes are nearly all of Auren's memory. Auren can pause and close pages; it cannot
  make one smaller.
- The runtime makes requests of its own (SECURITY.md).
- Extensions work only in part (below).

## Why not Servo now

1. **No sandbox.** In `components/constellation/sandboxing.rs`, the Windows build of
   `content_process_sandbox_profile` logs "Sandboxed multiprocess is not supported on this platform" and
   exits. A page that breaks the engine would have everything the user has. For a browser that opens any
   site, that alone decides it.
2. **Compatibility.** The project's own scores on 27 December 2026 were 44,294 of 65,223 tests, and
   2,115,058 of 2,254,766 subtests. It moves fast, but people notice the sites that fail. Protected video
   and WebRTC calls would be the first to be missed (judgement).
3. **Upkeep.** A release came about monthly this year (0.1.0 in April, 0.9.0 on 10 December), with a
   long-term line at 0.1.x. Each engine fix would be a new Auren to build, test and send out, and Auren
   has no updater.
4. **Contributions.** Servo's README states a strict "No AI" policy. Auren's code is written with AI, so
   Auren could use Servo but could not send such fixes back.

## If it is tried: an optional Servo backend

A crate `auren-servo` beside `auren-platform`, behind a Cargo feature that is off by default. It
implements `Engine`; nothing in `auren-core` or `auren-ui` changes.

| `Engine` | Servo |
|---|---|
| `navigate`, `back`, `reload`, `close` | One `WebView` for each tab, made when first shown |
| `attach`, `poll` | Its event-loop waker calls Rune's; delegates queue `EngineEvent`s |
| `place` | Resize its rendering context; forward input less Auren's covered areas |
| `pause`, `set_visible` | Hide and throttle the view; real suspension needs checking |
| `navigate(private)` | Refuse, until storage is shown to be apart |
| `forget_visits`, `clear_site_data`, `list_grants` | Partly Auren's own work |

**Getting pixels under Rune.** `RenderingContext` (read) offers `read_to_image`, which copies a frame to
the CPU, and OpenGL surfaces through surfman. Rune draws with Direct3D. In order of preference:

1. A child window or visual that Servo presents to, placed under Rune's canvas as WebView2's is. Least new
   code, and no copy. Needs surfman's ANGLE surface to present to a composition swap chain (untested).
2. A shared Direct3D texture from ANGLE, imported by Rune. Rune has no public way in for one today.
3. `read_to_image`. Works anywhere, costs a full copy for each frame, and is fit only for a first picture.

**What it needs.** The Visual Studio C++ tools with ATL and Servo's own bootstrap (read). Servo's book
gives no figure for disk or memory. Allow tens of gigabytes and a long first build (judgement); this
machine has 16 GB of memory and 485 GB free. Nothing was built for this review.

**Effort** (judgement, for one person who knows both): two weeks to a page that shows and scrolls,
two to three months to match what Auren does now, not counting a sandbox.

**Safeguards.** Never the default; a plain label on every page; only sites on a list the user keeps; a
separate profile; no saved cookies from the other engine; no private tabs until proven.

**When to look again.** When Servo runs content processes sandboxed on Windows. Until then a trial is for
learning only.

**How it would be judged.** `scripts/compare.ps1` and `benchmark.ps1` with the same pages, the same
machine, on battery saver off: memory at 1, 5 and 15 tabs, first frame, tab switch, processor at rest and
while scrolling. Then the sites in PERFORMANCE.md by hand: loads, looks right, signs in, plays video.
Servo has to be lighter **and** safe, not one of them.

## The boundary as it is

No type or name of WebView2 appears in `auren-core` or `auren-ui`; both were searched. What a second
engine would strain:

- `Engine` also carries work that is the computer's and not a web engine's: `memory`, `processes`,
  `reveal` and `read_picture`. With two engines these belong in a trait of their own. With one, the split
  would only move code.
- `NativeView` is Rune's, and assumes the page is a native layer. Route 1 above keeps that true.
- Several signals come from Chromium habits (`Capturing`, `Paused { edited }`). An engine that cannot tell
  should say the cautious thing, so that its pages are never unloaded with work in them.

## Others

- **Blitz** suits documents and app interfaces. Without JavaScript it is not a web browser's engine.
- **An own engine** is a project larger than the browser around it.
- **CEF** (Chromium, bundled) would give the same rendering for a download of well over 100 MB
  (judgement) and every Chromium security release to ship.

## Extensions

WebView2 can load extensions, with limits that Microsoft documents:

- The host must turn them on for the whole runtime (`AreBrowserExtensionsEnabled`, off by default).
- Only from an unpacked folder on the PC. There is no store and no automatic update.
- Icons, badges and pop-ups have nowhere to appear: the extension runs, but its button does not exist.

Auren leaves them off. A content blocker without its button, installed from a folder and never updated,
is a poor and possibly unsafe version of what people expect. Tracking prevention covers part of the need.
No extension was downloaded or tried, so **Auren does not support Chrome extensions.** To support them
well it would need its own pop-up host, a permissions review before installing, and a source of updates.

## Redistribution

Auren links Microsoft's WebView2 loader, whose BSD-style licence allows it with its notice, which the
package includes. The runtime itself is not bundled. If Auren must run where it is missing, Microsoft
offers an installer for it; its terms would need reading first.

## Sources

Servo: `servo/servo` main at 9e51c14 (README, `sandboxing.rs`, `rendering_context.rs`, `Cargo.lock`),
crates.io, `wpt.servo.org/scores-last-run.json`. WebView2: `ICoreWebView2Profile7` and
`ICoreWebView2EnvironmentOptions6` on Microsoft Learn, and the `Extensions.md` specification in
MicrosoftEdge/WebView2Feedback.
