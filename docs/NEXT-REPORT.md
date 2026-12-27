# Report on phases 10 to 15, 27 December 2026

The brief asked for a page with nothing around it, a sidebar of real glass that comes when called, four new features,
and proof. All of it is in the release build except what is listed under "Incomplete".

## Try it

    .\target\release\auren.exe                       your ordinary Auren profile
    $env:AUREN_DATA = "$env:TEMP\auren-try"; .\target\release\auren.exe     a throwaway one
    .\artifacts\package\Auren\auren.exe               the portable copy; the zip is beside it

Press Ctrl Shift E for Sleek mode. Rest the pointer at the left edge, or press Ctrl B.

| Keys | Do |
|---|---|
| Ctrl Shift E | Sleek mode on or off |
| Ctrl B | Bring the sidebar out, or send it away |
| Shift and a click on a link | Peek at it. Also "Peek link" in the page's menu |
| Esc / Ctrl Shift O | Leave the peek / keep it as a tab |
| Ctrl Shift A | Quick switch, last used first. Again goes further back; Ctrl Enter opens beside |
| Ctrl Shift W | Worksets |

## Done

| | What | How it was checked |
|---|---|---|
| 10 | Sleek mode: the page has the whole width and never moves; the sidebar floats over it, waits, and can be pinned | Tests; live, windowed and maximized, over white and dark pages, in split view |
| 11 | Glass that blurs the live page, the reference's layout, a menu for the site, a quieter new tab with your own picture | Live, compared with the reference |
| 12 | Peek, Quick switch, Worksets, clean links, sites kept awake, and the reason each page is loaded or not | Tests; live |
| 13 | A padlock only once the page has come; downloads that broke off are reported once, as failed | Tests; live with a local server |
| 13 | Every surface passes Rune's accessibility audit | A test, which found small buttons, missing names and a mute palette; all fixed |
| 14 | Measurements of Sleek mode, memory at 1, 15 and 50 tabs, and a fairer comparison | PERFORMANCE.md |

## What the glass is

Windows' compositor takes what lies behind the panel, the live page included, blurs it and tones it. That is a
real blur, made on the graphics processor without Auren reading a pixel. Rune draws the tint, the edge and the controls on top.
There is no refraction. Menus, cards and the panel over Auren's own pages are opaque, because Rune can blur only its own
drawing. With Reduce transparency or a contrast theme the
panel is opaque too. What Windows does with the blur in Battery Saver was not seen.

## Measured

- The sidebar's first frame is on the display 31–34 ms after the key (median), and the rest follow at 60 a second. In
  about 6,900 frames one came a refresh late.
- Hidden, it draws nothing and uses at most 0.05% of a core.
- Memory did not change: 107 MB with no page, 282 MB with one, 1,842 MB with 50 loaded, 360–805 MB with 49 of them unloaded.
- The first frame after starting came at 189–243 ms, later than the 172 ms measured before.

| Private MB, three runs, every tab visited | 1 tab | 15 tabs |
|---|---|---|
| Auren | 287–288 | 752–754 |
| Edge | 275–289 | 628–634 |
| Zen | 979–1,033 | 2,382–2,384 |

**Auren is not lighter than Edge once the same pages are loaded.** It is lighter after a restart, because it loads only the
tab in front (285–288 MB with 15 tabs).

## Tests

162 automated tests, formatting and lints pass (`scripts\verify.ps1`). SECURITY.md lists what was checked for the new features.

Pictures and a short recording are in `artifacts\design-review-next` (not in Git), all of the real window.
The portable copy was run from another folder thirteen times: exit code 0 and no engine process left each time.

## Incomplete

- **Shortcuts cannot be changed.** Quick switch and the rest have fixed keys.
- Peek opens web links, and files only from a page that is itself a file. A page's scripts cannot open one.
- The time from choosing an unloaded tab to its page's own first picture was not measured.
- Sleek mode was not tried with right-to-left Windows, other scales than 150%, high contrast, or after sleep.
- Nothing is signed, published or audited by anyone else.

## To check by hand

These need a person or hardware, and are **not** claimed to work.

1. Touchpad: two-finger scroll, pinch, and swiping back, with the sidebar hidden and out.
2. IME: type Japanese or Chinese in a page, the address and Quick switch.
3. Two displays, one at another scale: drag the window across, then use the left edge where the displays meet.
4. A video call: camera and microphone prompts with the sidebar hidden, sharing the screen, then ten minutes on another tab.
5. Narrator: walk the sidebar, the palette and a peek.
6. Sleep and wake with the sidebar hidden, then out.
7. An ordinary day of use, looking at Resources at its end.
