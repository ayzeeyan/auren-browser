# Development state

**1.0.0, finished here and not published.** Everyday browsing works on real sites. Not audited, not signed, no
updates of its own. What was done and what was proved: [history/AUREN-1.0-REPORT.md](history/AUREN-1.0-REPORT.md). The last preparation before publishing:
[RELEASE-PREPARATION-REPORT.md](RELEASE-PREPARATION-REPORT.md).

## Now
Phases 22 to 28 of the brief for 1.0 are done. The brief stays out of Git, with `reference.png`. They began at `d49fb31`, the
last commit of 0.2. The reports in `history` tell of what came before.

| Phase | State |
| --- | --- |
| 22 Closing, muting and choosing tabs | Done. Seen in the real window and filmed. |
| 23 Drag and drop throughout | Done, up to `bc973a9`. Seen in the real window; by finger only in tests. |
| 24 Shield 1.0 | Done, up to `d78caea`. Coverage and video tests on local servers; YouTube seen briefly, its in-video advertisements are not blocked. |
| 25 Core and state | Done, up to `b5a9e3d`. A profile made by the 0.2 package opened with nothing lost, also after a hard stop. |
| 26 Brand, look and two additions | Done, up to `68d89c1`. New mark, colours, sidebar and new tab; settings by search, tidying tabs, one panel for a site. Seen in the real window. |
| 27 Repository | Done, up to `aaccbf8`. Audit of files and history, notices, packaging with checksums, README and the other pages, CI (never run on GitHub). Checked and packaged from an export of the tracked files. |
| 28 Release | Done. Seven faults found by a read-only review were mended first. The package was rebuilt from `aa203bf` and tried by itself. |

    .\scripts\verify.ps1            formatting, lints, 306 tests
    .\scripts\run.ps1 -Scratch      debug build, throwaway profile
    .\scripts\build.ps1             release build; then .\target\release\auren.exe
    .\scripts\package.ps1           artifacts\package\Auren-1.0.0-windows-x64-portable.zip

### Next, in this order
1. The owner decides what is listed below. Nothing is pushed before that.
2. After a push, look at the first run of `.github/workflows/check.yml`. It has never run.
3. Start the package on a PC that never had the Visual C++ runtime, and run `install.ps1` there. Both are untried for 1.0.
4. Work through "Not checked" by hand, a call with camera and microphone first.
5. Signing and an update path, before anyone relies on it.
6. Try Servo behind `Engine` on a branch (ENGINE-OPTIONS.md).

### For the owner to decide
- A licence for Auren's own code, and whether to open private vulnerability reports.
- Commits `22b11c8` to `d3b28e9`, already on `origin`, hold a compiled Python file with the name of the Windows account in a path.
  No secret was found in any commit. History was not rewritten.
- The 0.2 package names the same account 1863 times inside `auren.exe`. It should not be published.

## Things to know
- Closing with the pointer goes through `closing::close`: it keeps room where a group ends, and passes the folded sidebar's
  wing (`wing.rs`) to the tab that comes next. `Contact` lingers 180 ms, because Rune forgets the pointer when the window
  loses the focus to a page; `input::remind` tells it again. A press on another tab's button gives the caret back.
- Text on the glass over a pure white page, measured in pictures of the window: 7.8 to 1 in the dark theme, 9.9 to 1 in the light
  one, and 4.6 to 1 at least for the grey name of a tab that is not loaded. A unit test in `theme.rs` computes it for every material.
- Rune's `sticky_nodes must stay sorted` ended debug builds when a menu opened while a program read the window for accessibility.
  `Cargo.toml` turns the assertions of `rune-runtime-a11y` off. Take that out when Rune is updated, and see if it is still needed.
- A command that closes a page may run a moment later than it was given (`care.rs`). Tests with an engine set `Log::edited`.
- `drive.ps1` prints what the app said when it ended by itself, and keeps it as `NAME-errors.txt`.
- A handler that waits for a page's answer must hold what it needs weakly: a page that closes never answers, and the runtime
  keeps the handler.
- `drive.ps1`: `roll:NOTCHES` turns the real wheel under the real pointer, which is the only one Auren's own lists hear.
- A closed tab remembers its group (`Closed::group`), also in `session.json`.
- Shield: SHIELD.md. `scripts/shield-coverage.mjs` and `shield-video.mjs` run Auren and fail when something gets through or
  breaks; go through both after touching `guard.rs`. `shield-fixture.mjs` is a page to look at by hand.
- Workers in frames of other sites wait for a debugger as soon as Shield attaches to those frames, so they have to be
  attached to and let go as well, or they never run.
- A question goes through `Shell::ask`, which takes the keyboard from the page.
- Visits: `Origin` in `webview2.rs` ties each event to a page and its life. `scripts/visit-fixture.mjs` breaks pages in every way
  known so far. Go through it after touching navigation.
- Rune ends the process without dropping `Shell`, so whatever has to be saved goes through `Shell::keep`.
- The top 6 points of the window are Windows' for resizing. `EngineEvent::Rim` tells when the pointer is there.
- Profiles are processes; `AUREN_PROFILE` names one by id. `in-use` in its folder is the claim.
- `drive.ps1`: `film` and `cut` record the window (needs ffmpeg), `crashpage` ends page processes, `-Look TEXT` names the files of the
  profile that hold a text, `-Exe` drives a packaged copy.
- A transparent window needs `composition_topmost(true)`, or pages load without appearing.
- Debug builds need the 8 MB stack set in `crates/auren-app/build.rs`.
- Windows draws Acrylic only while the window has the focus, and not in Battery Saver, high contrast or
  with transparency turned off. It then shows a flat neutral colour.
- The floating sidebar blurs the live page behind it: `auren-platform/src/glass.rs` keeps pages in a composition tree of
  Auren's own, with a pane that Windows blurs and tones, and Rune draws a tint and the controls above. It is committed
  after each drawn frame, and the pane is held a frame back while it opens, or it runs ahead of the panel. The pane is
  cut by a `RectangleClip`; with a geometry its corners were square while it moved. Seen over white, dark and
  colourful pages, in both themes and in split view. Without glass, and over Auren's own pages, the panel is opaque.
  Menus and cards over pages are opaque too.
- The list's rows are not evenly spaced: a group ends with some room. `sidebar::tops` knows where each row is.
- Rune springs sizes set with `animated_height`. Plain heights jump. The place of a keyed element glides in a frame that
  animates, absolute ones too; what must stand still needs a key for its place.
- A tab keeps 25 addresses each way, its scroll position, zoom and mute through unloading and restarts. Scroll is
  noted when a page pauses and when Auren quits, not after a crash. Going back past an unload loads the address
  again; forms are never re-sent. Clearing history clears these too. Seen in the app: unload, back, forward, restart.
- Closing with downloads running asks first; Windows shutting down is never held up. Pause, resume, speed and time left
  were seen in the app, and so was the folder setting. File links leave the page as it was.
- `auren://permissions` lists what the engine remembers; Block, then Ask again, were seen in the app. The runtime does
  not remember answers given to `file:` pages. One site's data can be cleared from the panel at the
  address or the palette. A page that asked for notifications was refused without a prompt.
- `drive.ps1` has `press:NAME` for the engine's own prompts, which posted clicks do not reach.
- Tab groups: neighbouring tabs with a name and colour that fold, move whole and are saved. The active tab of a folded
  group stays in sight. Seen in the app.
- Carrying things (`carry.rs` in core and ui): see ARCHITECTURE.md. Links from pages and other programs go through
  `drops.rs`, which finds Rune's drop target by `OleDropTargetInterface`, a window property OLE does not document. Without it
  pages and Auren take no drops, and nothing else changes. `drags.rs` runs drags that carry a link on a thread of its own, or
  Auren would not draw meanwhile. The page such a link comes from hears `dragend` with `none`, even if it took the link itself.
- `drive.ps1`: `hold`, `carry` and `letgo` drag with the real button, and `giveup` presses the real Esc.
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
- Left out of 8A on purpose: a workspace overview, tab previews and extensions. The palette
  reaches every command, previews would mean keeping pictures of pages, and ENGINE-OPTIONS.md covers extensions.
- 8B: ENGINE-OPTIONS.md is the decision. Servo has no sandbox on Windows yet.
- Groups lie on a tinted pane and a folded one shows its pages' icons. Icons of saved tabs and bookmarks are kept in
  `icons.bin`; one too pale or dark for the theme gives way to a sign. `www.` is ignored when looking one up.
- The executable has an icon and version, written by `build.rs` without a resource compiler. Without the WebView2 Runtime
  Auren opens and says what to install (seen, by pointing the loader at an empty folder).
- The address: a globe and grey text until the engine says the page has come (`Tab::trust`), then a padlock for `https` and
  a plain sign for the rest. Stopping brings back the address and title of the page still shown. Seen in the app with a
  slow local server, a redirect and a refused connection.
- Sleek mode: `core::reveal` decides when the sidebar is out, from signals read on every poll, and has one timer. The
  page is told about the pointer only outside `Placed.watched`; presses there are still the page's. Seen in the app
  with a page that counts: no resize, no blur of a focused field, first click works, Esc gives the page the keyboard.
- `drive.ps1`: a posted `hover` does not last, since Windows says at once that the pointer has left. `point:X,Y` moves
  the real one and puts it back. `front` makes Auren the window in use, which the edge asks for. In Sleek and Immersive a posted
  click counts as a visit, and the panel leaves after it unless the real pointer rests there: `front ctrl:B point:X,Y click:X,Y`.
- `Undo::Closed` and `Undo::Tidied` name tabs by the ids they had; `Browser::undo_close` brings back those and no others.
- Peek, Quick switch, Worksets and sites kept awake: see ARCHITECTURE.md. `Browser::peek` is in no workspace, so nothing saves it.
- A download the server breaks off: the engine announces it again and never says it gave up. Ten seconds without a byte counts
  as failed (`GIVES_UP` in `webview2.rs`).
- `a11y_audit` runs over every page, menu, panel and question in a test. A new button needs 24 points and a name that holds its visible text.
- Timings need the window in sight: Windows slows a covered one, and `compare.ps1 -Visit` needs an unlocked desktop.

- Opening a split leaves both panes empty for about 0.7 s, measured on film, also with both pages loaded. Not looked into yet.
- `scripts/release-video` films the trailer and puts it together. Run `drive.ps1` in Windows PowerShell; PowerShell 7 does not compile it.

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
and exporting bookmarks, folders, paste and go, carrying tabs with a finger.

## Not checked
- Touchpad scrolling and pinch, pen and touch, IME input, screen readers inside pages.
- Printing on paper, camera and microphone.
- Dragging the window's edge while a page is showing, by eye.
- More than one display, or displays with different scales.
- Memory over hours of use; heavy sites.

## Known limits
- The check for typed text cannot see into frames from other sites. See SECURITY.md.
- The list of downloads lasts until Auren closes, on purpose: it is one less record kept on disk. Closing ends running downloads, after asking.
- A focus ring can stay on a toolbar button after the page has taken the keyboard.
- The driver's Esc does not reach the print dialog; Cancel does. Try Esc by hand.
- Printing uses the engine's own dialog, as do permission prompts and page context menus.
- The runtime's permission prompt keeps its own square look.
- Windows only.