# Auren 0.2 "Fluid"

Phases 16A to 21B, 27 December 2026. Auren is still in development: unsigned, unaudited, Windows only.

## In short

Auren has a mark of its own, controls that do not collide, a native content blocker, profiles, shortcuts and gestures
that can be changed, and it follows page loads far more reliably. **Speed and memory did not improve**, apart from saving;
they stayed the same with all of this added. Shield blocks a lot, not everything: web sockets get through.

| Commit | What |
|---|---|
| `22b11c8` | Mark, glass, materials, home, tab controls, shortcuts, gestures, Immersive mode (16A–17C) |
| `d3b28e9` | Auren Shield (18A–18C) |
| `f4fe206` | Profiles, copies of earlier days, files to take along, power (19C, 20A) |
| `f841d35` | Sums, own search engines, several tabs at once, visits by origin (17C, 19A, 20B) |
| `ca07336` | Saving off the interface's thread (19A) |
| `0bb84ea` | Immersive from the window's rim, recordings, package (21A, 21B) |

The commit after these holds this report.

## The mark

Six directions were drawn as vectors and compared at 256 to 16 pixels, on dark and light: horizon, aperture, ribbon, an A cut
out of a disc, layered light, sculpted. **The A cut out of a disc** was chosen: it is the only one that is both a letter and a
sun, and it still reads at 16 pixels, where the ribbon and layers blur. Small sizes have a simpler drawing of their own. Sources are
in `brand/`. All nine sizes in the finished `auren.exe` are byte for byte those of `auren.ico`.

## Look

- Five materials, light and dark, with four qualities of glass. Adaptive steps down while Windows saves power.
- Windows' compositor does the blur. Auren never reads a page's pixels. There is no refraction.
- Beside the reference: the order of the sidebar, floating glass panel, tiles and groups match. The reference shows a dark photograph
  running under a clear panel; over a white page real glass turns grey, so Auren's is more tinted, for legible text.
  Pinned beside the page, the sidebar shows the desktop's glass, not the page.

## Interactions

- Tabs: close, mute and name each have a place of their own. In the narrow sidebar a card beside the icon holds them. Ctrl or Shift and
  a click choose several tabs to close, group, move or keep.
- Every shortcut can be changed on one page, which says when two clash. Four mouse gestures with the right button, off at first.
- Immersive mode: only the page, until the pointer reaches the left or top edge.
- Sums, units and own search engines in the address field.

## Auren Shield

Brave's `adblock` crate (MPL-2.0, unchanged) does the matching; the rest is Auren's. Requests are answered through WebView2's own
interfaces, with the engine's protocol, inside the process, for frames of other sites and beacons. No proxy, no certificate, no
decryption. Supported syntax, limits and licences are in [SHIELD.md](../SHIELD.md).

Seen with a test page that asks four sites on this PC, judged by what its server was asked for:

- 18 requests blocked, 3 of them trackers; the parts named by rules were hidden, the story stayed.
- Switched off for the site and reloaded, the advertisements came back; switched on, they went again.
- In a private tab the same 18 were blocked and the saved totals stayed 0.
- Style sheets, scripts, pictures, fonts, media, fetch, frames, beacons and a worker's requests are blocked. **Web sockets are not.**

EasyList (85,951 rules, 316 not carried out) and EasyPrivacy (57,249 and 56) were fetched and compiled in the app. Neither is in the
repository or the package.

## Core

- Each event is tied to the page and visit it came from. This fixed jumps within a page that loaded for ever, Stop before the engine was
  up, a page closed while being made, downloads that changed the address shown, and pages hidden because they broke off midway.
- Saving waits 0.07 ms on the interface's thread instead of 1.87 (median; large profile).

| | Before | 0.2 |
|---|---|---|
| First frame | 189–243 ms | 170–204 ms, once 294 |
| No page, at rest | 107–108 MB, no frames | 108–111 MB, no frames |
| 1 / 15 tabs loaded | 282 / 727 MB | 296 / 730 MB |
| 15 tabs, 14 unloaded | 433 MB | 445 MB |

How, and more: [PERFORMANCE.md](../PERFORMANCE.md). Battery life was not measured.

## Checked

217 automated tests, formatting and lints pass; two more tests only measure. In the real app, release build:

- Slow, cut, half and hanging pages, redirects without end, 403, 404, a download, a self-signed certificate: each ends in the right
  address and message. There is no way past a bad certificate.
- The engine's main process ended, and pages' processes ended: the page says so and loads again on request.
- Two profiles open at once: no shared cookie, and each visit only in its own folder.
- A closed private tab: its site's name in none of the profile's files.
- The package, unzipped elsewhere, with a new profile: starts, opens a page, keeps a changed setting, ends with code 0 and leaves no
  engine process. Version 0.2.0 and the icon are in the file.

## Not checked

- Power: what happens at the moment Windows starts or stops saving power.
- Shield's shared and service workers; "Hide something" kept over a restart, in the app; real sites timed with and without Shield.
- The list from the last report, still for a person: touchpad, pen, IME, two displays, calls, Narrator, sleep, a day of use.

## Known faults

- Web sockets pass Shield. A page can find out that something was hidden.
- Every tab's row is laid out, seen or not: 6.5 ms a frame with 500 tabs.
- One needless frame now and then after the sidebar has moved (PERFORMANCE.md).
- Three crates (flatbuffers, seahash, selectors) come without a licence file; the package names their licences only.

## Where things are

- `target\release\auren.exe`; `artifacts\package\Auren-0.2-Fluid-portable.zip`
- `artifacts\fluid-review\`: 20 pictures and five recordings (`film-*.mp4`). They show the real app with a prepared test profile, whose
  list dates and counts were put there. The advertisements are the test page's.

## Next

1. The list for a person, above.
2. Signing and a way to update, before anyone else uses it.
3. Lay out only the rows in sight.
4. Shield's workers, and real pages timed.
