# Auren 1.0.0: release report

28 December 2026. Finished on this PC; nothing was pushed, tagged or published.

**The verdict.** The product is ready as 1.0.0 by the brief's own measure: no critical fault is known, a profile of 0.2 comes across and
back, everything the brief calls essential was tried with the packaged program, and what others wrote is credited. It is unsigned, unaudited and does
not update itself. **The repository is not ready to be pushed** until its owner has decided the points at the end.

| | |
| --- | --- |
| Start it | `.\artifacts\package\Auren\auren.exe` |
| Try it without touching your profile | `$env:AUREN_DATA = "$env:TEMP\auren-try"; .\artifacts\package\Auren\auren.exe` |
| Package | `artifacts\package\Auren-1.0.0-windows-x64-portable.zip`, 15.6 MB, 25 files, with `.sha256` beside it |
| SHA-256 | `f03f1d54ac886f39b10bf16cd5bb5ecdbbf81e57cfae8a756c891ecbd691939a` |
| Built from | `669c536`. Commits after it change documents that are not in the package |
| Base | `d49fb31`, the last commit of 0.2 |

## What changed

101 commits up to the packaged one: 39 feat, 27 fix, 11 docs, 11 test, 5 refactor, 3 chore, 2 build, 2 perf, 1 ci. 132 files, 9,085 lines added and 1,571 removed, licence texts and
drawings included. [CHANGELOG.md](../../CHANGELOG.md) says what a person notices. By phase:

- **Closing and muting (22).** Targets of 28 points in a fixed column; what is under the pointer stays safe while tabs are closed in a row; a folded
  sidebar has the buttons beside the icon; closed tabs come back in their group.
- **Drag and drop (23).** Tabs, groups, pinned tabs and links go to a line, a group, a workspace, a side of the page, a bookmark or a workset. Nothing
  moves before the drop; Esc gives up; one Undo takes it back; the keyboard can do the same.
- **Shield (24).** Frames, workers and beacons are judged by where they are; the first page waits for the rules; reasons are shown;
  a broken site is fixed in one click; coverage is measured from the far end.
- **Core and state (25).** Only the rows in view are built; pages reopen where they were left; a file that was not read is never written over; a
  leak of closed pages is mended.
- **Look (26).** New mark and surfaces, settings found by search, one panel for a site, tidying of tabs with a preview.
- **Repository (27).** Notices of 139 packages, a package that checks itself, README, contributing, security and issue pages, a workflow.
- **Release (28).** A read-only review found seven faults; all were mended before the package was built.

**Size of the commits.** The largest handwritten one is `38f44da`, 387 lines added and 127 removed: carrying tabs to a line instead of shuffling the list, where
half of it would not have worked. `1d76bf3` is larger (300 and 291) but only moves the test driver to a file of its own. 15 commits changed more than
200 lines in all, without lock file, drawings and licences: `1d76bf3 38f44da 22c0bd2 58a9459 a5ac2c4 e32b175 d79b1b0 fc15888 ff0af34 ce71dd0 582fc33
023fbef e8bd9da 76ec04c e1c7e6a`. `e8bd9da`, `ce71dd0`, `fc15888`, `e32b175`, `023fbef` and `e1c7e6a` give no reason for it in their text, as they should have. `680aebf` adds
two standard licence texts. `2e92cfe` was committed with a failing test, which the next commit mended; it was not rewritten.

## What was proved, and how

### Live, with the packaged 1.0.0 itself, on throwaway profiles
| | Result |
| --- | --- |
| Opens, navigates, saves, restores, exits | Yes. Exit code 0 each time, no process of the engine left |
| A profile of 0.2, opened by 0.2, 1.0, 1.0 stopped hard, 1.0, 0.2 and 1.0 in turn | The same after each: tabs, pin, group, split, zoom, way back, closed tab, settings, note, bookmarks, workset |
| Closing two tabs at the same spot; muting | Right in Wide, Compact, Sleek and Immersive |
| Dragging a tab | The line shows; Esc changes nothing; a drop moves it; Undo puts it back |
| Undo after closing three tabs and then one more | The three came back, the other stayed closed |
| Undo of an opened workset | Asks if something was typed, and Cancel keeps the text; does not ask otherwise |
| A private tab | 0 files of the profile held its marker; an ordinary tab's was in 4 |
| Shield, against a server on this PC | 111 probes, 95 stopped, 95 counted; everything let through on a site left alone |
| Speed | [PERFORMANCE.md](../PERFORMANCE.md). The window comes about 20 ms later than in 0.2 |

### Live, with an earlier build of these days
- Glass over a detailed page: `docs/images/sleek.png`, taken from the release build.
- Text over a pure white page, measured in pictures of the window: 7.8 to 1 in the dark theme, 9.9 to 1 in the light one, at least 4.6 to 1 for a tab that is not
  loaded; 11.1 to 1 with transparency off (dark).
- Links and files dropped on pages; the site panel; tidying; search in settings.
- YouTube, briefly and logged out: two sponsored cards in a search gone, one film played half a minute.

No personal account was used and no other browser was started.

### By fixtures and files
- The package: 24 checksums right, a changed file found by the README's own command, version 1.0.0 in the file, all nine sizes of the icon, DLLs of Windows
  only, no folder names of this PC.
- `verify.ps1`: formatting, lints and 301 tests passed, 0 failed, 4 ignored (three measure, one needs block lists that are not kept here). It and `package.ps1` also passed from an export
  of the tracked files at `aaccbf8`, and `brand/build.py` drew every file of the brand again, byte for byte.
- A page built like YouTube: cards and separate requests go, the video plays, seeks and shows captions.
- 902 versions of files in the whole history were searched for keys and passwords: none.

### Only in tests without a window
Carrying with a finger, unloading when memory is short, contrast themes and Windows' text size, the note that stays when settings are taken in, the
refusal of network shares, a private tab beside its ordinary twin.

### Failed or given up
- Web sockets and shared workers are not blocked: WebView2 never asks about them. Advertisements inside YouTube's videos are not either: that takes
  changing the player's data by script, which Shield does not do.
- The first frame did not get faster.
- A debug build stops in an assertion of Rune when a menu opens while an accessibility program reads the window. The release build does not.

### Not verified
- A start on a PC that never had the Visual C++ runtime, and on Windows 10. The import table says it needs nothing of it.
- `install.ps1` for 1.0. It is unchanged since 0.2 and writes to the account's registry, so it was not run.
- The workflow on GitHub. A checker of its syntax found nothing; it has never run.
- Everything under "Not checked" in [DEVELOPMENT-STATE.md](../DEVELOPMENT-STATE.md): touch, pen, IME, screen readers inside pages, camera and microphone, several displays,
  printing on paper, hours of use.

## Shield by placement

| Request | On the page | In a frame of another site |
| --- | --- | --- |
| Scripts, styles, pictures, fonts, media, frames, `fetch`, beacons, event streams | Stopped | Stopped |
| Dedicated workers and what they ask for | Stopped | Stopped |
| Service workers | Stopped, except now and then the first request after a start | The same way, not tried |
| What is in the cache | Stopped | Not tried |
| Shared workers, web sockets | **Not stopped** | **Not stopped** |
| YouTube: cards in search | Hidden, seen on the site | |
| YouTube: cards in the feed, beside and above a video | Rules work on a copy of the page, not seen on the site | |
| YouTube: advertisements inside the video | **Not stopped, no claim made** | **Not stopped** |

## Known limits
- Closing a single tab, unloading one by hand and quitting do not ask about typed text. Text in frames of other sites is not seen.
- The place in a page is kept when Auren quits, not after a crash.
- A page that drags its own link onto itself is told the drag ended without a drop.
- No extensions, password manager or sync. No updater: a new copy is fetched by hand.

## For the owner to decide
1. **A licence for Auren's own code.** Without one nobody else may use or change it, and a public repository would say so by its silence.
2. **An account name in commits already on GitHub.** `22b11c8` to `d3b28e9` hold a compiled Python file with a folder path in it. It is no secret. Removing it
   means rewriting published history, which was not done.
3. **Private vulnerability reports.** SECURITY.md points to them; they have to be turned on in the repository's settings.
4. **Do not publish the 0.2 package.** Its `auren.exe` names the same account 1,863 times.
5. **Signing.** Until then Windows warns before the first start.

## The next step
Choose the licence, then read the last commits and push `main`. The first run of the workflow will tell whether it builds elsewhere.
