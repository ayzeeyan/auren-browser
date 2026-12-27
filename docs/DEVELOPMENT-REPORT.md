# Development report, 27 December 2026

Auren is a working development browser: a native Rust window drawn with Rune, with live web pages from the WebView2
Runtime that Windows already has. Phases 4A to 9B are done; what came after is in NEXT-REPORT.md. It is not audited, not signed, cannot update itself, and should
not be anyone's only browser yet.

## Design

The window is Windows' own Acrylic. Windows blurs what lies behind the window, Auren lays a tint over it, and pages sit in it as
live composed pictures with rounded corners. There is no refraction. The floating sidebar added in phase 11 blurs the live page
behind it, through Windows' compositor; menus and cards over pages are opaque, because Rune can blur only its own drawing. Windows shows the glass only while the window has the focus.

- **Sidebar**, after the reference image: address on top, pinned tabs as tiles, the workspace, then tabs. Groups lie on panes
  tinted with their colour; a folded one shows whose pages are in it. The selected tab is a slab of lighter glass that
  travels to the next.
- **Type** is Inter in a small set of sizes and weights. Colour is kept for workspaces, groups and the one accent.
- **Five tints** (Obsidian, Graphite, Midnight, Espresso, Mist), light and dark, and a workspace can have its own.
- It differs from the reference on purpose: Windows' buttons on the right, more room between rows, and Auren's own mark.

The last review compared the real window with the reference and changed: groups, from a thin line to panes; site icons, now
kept, so a restored session is not a column of globes; the workspace menu, which opened over its own row; icons that
vanished on light backgrounds; rings in the light new tab; and the plain marks in history and bookmarks.

## Browsing

Tabs that keep their history, scroll, zoom and mute through unloading and restarts; groups; workspaces; split view; private
tabs; a palette that finds everything; downloads that pause and resume; site permissions and per-site clearing; bookmark
folders with import and export; zoom per site; a new tab with favourites; a sidebar that folds or hides.

## Memory

A restored session loads only the tab in front. Hidden tabs pause, then unload, sooner when the PC runs short, the longest
unused first. Tabs that play, call, share the screen, hold typed text or are pinned are left alone. No working set is trimmed
for show. Loaded pages cost what they cost in any Chromium browser.

## Measurements

First frame in 172 ms with glass, 63 ms without. 110 MB with no page, 289 MB with one small page, 721 MB with 15 loaded,
289 MB with 15 restored. At most 0.1% of one core at rest. A tab switch reaches the display in 57 ms, median. The sidebar
moves at 60 frames a second, and 99% of its frames are at most one refresh late. PERFORMANCE.md has the tables, the method, and
other browsers beside it. **They do not show that Auren is lighter than Chrome or Edge.**

## Tests

| | Result |
|---|---|
| 123 automated tests, formatting, lints | PASS |
| Packaged copy run from another folder, 17 sessions: exit code 0, no engine process left | PASS |
| Executable's icon, name and version; empty profile; own data folder; missing runtime | PASS |
| Wikipedia, MDN, Hacker News, rust-lang.org, doc.rust-lang.org, W3C, servo.org load | PASS. Not a survey |
| Downloads: chosen folder, progress, pause, asking before closing | PASS |
| Permissions: location asked, blocked, asked again | PASS |
| Contrast themes, text size, native file dialogs, running short of memory | PARTIAL: tests without a window only |
| Camera and microphone, printing on paper, a failed download resumed | UNVERIFIED |
| Touchpad gestures, touch, pen, IME, screen readers, several displays, dragging an edge by eye | UNVERIFIED |
| Hours of use, heavy sites, power, Windows 10 | UNVERIFIED |
| Extensions, passwords, sync | NOT APPLICABLE: not offered |

SECURITY.md has the security review.

## Engine

WebView2 stays. It sits behind the `Engine` trait and no type of it leaves `auren-platform`. Servo is the only realistic
independent choice, and has no sandbox on Windows yet, so it is not safe for the open web. ENGINE-OPTIONS.md has the evidence
and what would change the decision.

## Limits

- The engine is Microsoft's, with its SmartScreen traffic and its own look for prompts, print and page menus.
- No extensions, password manager, sync, updates or signature. Windows only.
- Going back past an unload loads the page again; what was typed there is gone. Forms are never sent again.
- One 167 ms pause was seen in an earlier sidebar run and never explained. The final runs had none.

## What to do next

1. An hour by hand with touchpad, a second display, a call and a printer.
2. Signing and an update path, before anyone else uses it.
3. Power and long sessions, measured.
4. Look at Servo again when its Windows sandbox lands.

Screenshots are in `artifacts\design-review` (not in Git), all of the real window. Two, downloads and site permissions,
are from the release build just before the final one.
