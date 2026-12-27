# Development state

**A usable development browser.** Everyday browsing works on real sites. Not audited, not signed, no
updates of its own.

## Now: phases 4A to 9B
Order: 4A glass, 4B type and layout, 4C motion, 5A tab restore, 5B downloads and permissions, 5C groups,
6A–C resources and benchmarks, 7A–B security and access, 8A features, 8B engine study, 9A–B release and review.
**Current: 9A.** Done: 4A to 8B. The window is real Windows Acrylic with live pages in it;
five materials, Reduce transparency, Inter, address and pinned tiles in the sidebar, or a top bar.
- A transparent window needs `composition_topmost(true)`, or pages load without appearing.
- Debug builds need the 8 MB stack set in `crates/auren-app/build.rs`.
- Windows draws Acrylic only while the window has the focus, and not in Battery Saver, high contrast or
  with transparency turned off. It then shows a flat neutral colour.
- Panels over pages are opaque. Rune's `backdrop_blur` sees only Rune's own drawing, and at 94% cover
  the page's text showed through (seen in the app).
- Rune springs sizes set with `animated_height`; absolute places and plain heights jump (measured in a test).
- A tab keeps 25 addresses each way, its scroll position, zoom and mute through unloading and restarts. Scroll is
  noted when a page pauses, so the page open at exit starts at its top. Going back past an unload loads the address
  again; forms are never re-sent. Clearing history clears these too. Seen in the app: unload, back, forward, restart.
- Closing with downloads running asks first; Windows shutting down is never held up. Pause, resume, speed and time left
  were seen in the app; the folder setting only in tests. File links leave the page as it was.
- `auren://permissions` lists what the engine remembers; Block, then Ask again, were seen in the app. The runtime does
  not remember answers given to `file:` pages. One site's data can be cleared from the palette.
- `drive.ps1` has `press:NAME` for the engine's own prompts, which posted clicks do not reach.
- Tab groups: neighbouring tabs with a name and colour that fold, move whole and are saved. The active tab of a folded
  group stays in sight. `Workspace::tab_place` and `group_place` say where a dragged line lands. Seen in the app,
  dragging included.
- The palette also finds closed tabs, bookmarks and history, and loose spellings (`dwnl`). `finder::rank` orders them.
- A workspace can have its own material. F6 changes pane, Ctrl Alt Up and Down change workspace.
- When memory runs short, hidden tabs unload sooner, the longest unused first (`core::rest`). Tabs in a call, sharing the
  screen, or marked "Keep loaded" are left alone. Tested without a window only; memory was never really short.
- With Reduce transparency on, the window opens opaque and starts about 140 ms sooner. Turning it off needs a restart.
- `compare.ps1` weighs any installed browser from outside. Results and their limits are in PERFORMANCE.md.
- Private tabs (Ctrl Shift N), tracking prevention, and clearing that also reaches the runtime's own files. See
  SECURITY.md. `drive.ps1` has `crash`, which ends the engine's main process.
- Windows' text size scales the whole interface, contrast themes replace its colours, and Windows' transparency switch
  makes it opaque. Tested without a window only: seeing them means changing Windows' settings.
- One test runs 1,500 random commands, events and resizes; no order of them may break an invariant.
- 8A: bookmark folders, import and export of the usual HTML file, a zoom for each site, paste and go, closing duplicate
  tabs, a folded sidebar that hides until the pointer reaches the edge, and a new tab with favourites and an optional
  picture. `drive.ps1` takes `-Library` and has `hover:X,Y`.
- Left out of 8A on purpose: shortcuts you can change, a workspace overview, tab previews and extensions. The palette
  reaches every command, previews would mean keeping pictures of pages, and ENGINE-OPTIONS.md covers extensions.
- 8B: ENGINE-OPTIONS.md is the decision. Servo has no sandbox on Windows yet.
- `reference.png` stays out of Git.

## Works, seen in the real app
- Navigation, redirects, search, back, forward, forms, scrolling, zoom, find in page, new-window links.
- Menus, address card, palette and find bar over live pages; two live sites in split view.
- Site icons, tab sound and mute, full-screen content, focus mode, minimize and restore.
- Downloads with progress, cancelling (nothing is left behind), stopping a slow load, clearing cookies, the print dialog.
- Workspaces, bookmarks, history, both themes with sites following, saved sessions, closing and reopening tabs.
- Background tabs pause; the Resources page lists every process.
- Unknown sites, an expired certificate and a `mailto:` link are refused. Location is asked for, not granted.
- The portable package, run from another folder. No engine processes were left after any run.

## Tested only without a window
Unloading rules (audio, typed text, pinned), renaming bookmarks, clearing ranges of history. Importing
and exporting bookmarks, folders, paste and go, closing duplicates. There are 120 tests.

## Not checked
- Touchpad scrolling and pinch, pen and touch, IME input, screen readers inside pages.
- Printing on paper, a download that fails midway, camera and microphone.
- Dragging the window's edge while a page is showing, by eye.
- More than one display, or displays with different scales.
- Memory over hours of use; heavy sites.

## Known limits
- The check for typed text cannot see into frames from other sites.
- The list of downloads lasts until Auren closes, on purpose: it is one less record kept on disk. Closing ends running downloads, after asking.
- A focus ring can stay on a toolbar button after the page has taken the keyboard.
- The driver's Esc does not reach the print dialog; Cancel does. Try Esc by hand.
- Printing uses the engine's own dialog, as do permission prompts and page context menus.
- A page's white icon can be hard to see in the light theme until the page is shown again.
- Windows only.

## Next
1. Work through "Not checked" by hand.
2. Try Servo behind `Engine` on a branch (ENGINE-OPTIONS.md).
3. Signing and an update path, before anyone else uses it.
