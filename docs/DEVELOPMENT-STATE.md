# Development state

**A usable development browser.** Everyday browsing works on real sites. Not audited, not signed, no
updates of its own.

## Works, seen in the real app
- Navigation, redirects, search, back, forward, forms, scrolling, zoom, find in page, new-window links.
- Menus, address card, palette and find bar over live pages; two live sites in split view.
- Site icons, tab sound indicator, downloads (a small local file), full-screen content, focus mode, minimize and restore.
- Workspaces, bookmarks, history, both themes with sites following, saved sessions, closing and reopening tabs.
- Background tabs pause; the Resources page lists every process.
- Unknown sites, an expired certificate and a `mailto:` link are refused. Location is asked for, not granted.
- The portable package, run from another folder. No engine processes were left after any run.

## Tested only without a window
Muting, cancelling a download, unloading rules (audio, typed text, pinned), renaming bookmarks,
clearing ranges of history, filtering settings. There are 68 tests.

## Not checked
- Touchpad scrolling and pinch, pen and touch, IME input, screen readers inside pages.
- Real downloads that are large or fail, printing, clearing site data, camera and microphone.
- Stop during a slow load. Dragging the window's edge while a page is showing, by eye.
- More than one display, or displays with different scales.
- Memory over hours of use; heavy sites.

## Known limits
- Unloading a tab loses its scroll position and back history.
- The check for typed text cannot see into frames from other sites.
- The list of downloads lasts until Auren closes.
- Printing uses the engine's own dialog, as do permission prompts and page context menus.
- A page's white icon can be hard to see in the light theme until the page is shown again.
- Windows only.

## Next
1. Work through "Not checked" by hand.
2. Per-site permissions page; keep scroll position across unloading.
3. Try Servo behind `Engine` on a branch (ENGINE-OPTIONS.md).
4. Signing and an update path, before anyone else uses it.
