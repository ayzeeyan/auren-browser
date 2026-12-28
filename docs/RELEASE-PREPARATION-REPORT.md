# Preparing 1.0.0 for release

29 December 2026, on one Windows 11 PC at 150%. Nothing was pushed, tagged or published.

## State
Ready for the owner's decisions below. No known fault loses data or stops everyday use. Auren stays unsigned and unaudited.

## Repository
- No tracked file holds an account name, a home path or a secret, as far as searches by pattern can tell. The links between the main
  pages were checked by script; none is dead.
- `brand/__pycache__/render.cpython-314.pyc` is not tracked and `__pycache__/` is ignored. It is still in commits `22b11c8` to `d3b28e9`,
  which are on `origin`, with a Windows account name in a path and no secret. Removing it means rewriting published history, which was
  not done.
- README rewritten with new pictures; the issue page points to the security policy. The CI workflow was read and left alone:
  read-only rights, pinned actions, nothing published. It has never run.

## Licences
139 packages, the WebView2 loader, Inter, the Public Suffix List and Rust's own libraries are in the package's
`THIRD-PARTY-LICENSES.txt`. No gap was found. No tool for known vulnerabilities (cargo-audit, cargo-deny) was run. The owner
chose MPL-2.0 for Auren's own code: [LICENSE](../LICENSE) is the unchanged text, and the package carries it.

## Mended
| Commit | What |
|---|---|
| `abf70ed`, `1fcdaf8` | Closing one tab, unloading, closing a peek and quitting ask first when text was typed into the page |
| `f532508` | Debug builds no longer end when a menu opens while a program reads the window. This turns off an assertion in Rune; it does not mend Rune. Release builds never had it |
| `37fde49` | A long address stays inside the window when a page fails |
| `3f9e12d` | A peek no longer shows the page below through it while it loads |
| `aa203bf` | The zip has forward slashes in its names; it had backslashes when made from Windows PowerShell |
| `24a585b` | `install.ps1 -WhatIf` lists what it would do |

The check for typed text reads whether something was typed, never what, and keeps nothing. It cannot see into frames of other sites
or editors that draw their own text.

## Checked
| What | How | Result |
|---|---|---|
| Formatting, lints, tests | `verify.ps1` | Pass: 306 passed, 0 failed, 4 ignored |
| Typed text, search fields, minimized window | Real window, debug build | Pass |
| Sleek, drag into a group, drag to a split, Shield, Peek, Quick switch | Real window, release build, filmed | Pass |
| Immersive, mute, workspace by the palette | Packaged copy | Pass |
| Package | Unzipped elsewhere; 25 of 25 checksums and the zip's own | Pass |
| Version, icon, libraries | Read from `auren.exe` | 1.0.0; icon there; only libraries of Windows are imported |
| New profile, settings and tabs after a restart | Packaged copy, two throwaway profiles | Pass; neither saw the other |
| Shutdown | Every run | Exit code 0, no engine process left |
| Installer | `-WhatIf` only, install and uninstall | Listed its steps, changed nothing |

Not checked: a real installation; a PC without developer tools; CI on GitHub; camera and microphone; touch, pen and touchpad;
several displays; screen readers inside pages; printing on paper.

Known and left: opening a split leaves both panes empty for about 0.7 s.

## Package
`artifacts\package\Auren-1.0.0-windows-x64-portable.zip`, 15.6 MB, built from `59de0d9`, with `.sha256` beside it. Commits after that
change only documents that are not in it. The program is the same as in the build from `aa203bf`, on which the checks above were
made; this one was unzipped, checked against its sums, started and closed.

    cef26b6b1053d7aae7a43b14c679c7fc4670b2340668e3094c2366d14d79ee93

## Trailer
In `artifacts\release-video`, made by [scripts/release-video](../scripts/release-video/README.md):

- `Auren-1.0-Trailer.mp4`: 25.0 s, 750 frames at 30 a second, 1920 × 1080, H.264 High, yuv420p, made for streaming, AAC
  stereo at 48 kHz, 6.0 MB
- `Auren-1.0-Preview.mp4` (960 × 540), `Auren-1.0-Poster.png` (1920 × 1080), `Auren-1.0-Thumbnail.png` (1280 × 720)

The sound is made from sines and noise by `sound.py`, with no recording, sample or song: -18 LUFS, peak -5.8 dBFS. It was
measured and seen as a spectrum; nobody has listened to it yet.

Rendering took 41 s, with the small version, and the sound a few seconds more. ffprobe and a full decode found no fault, and two frames of every second were looked at.
Only the end is black, for 0.13 s. The window is the release build at real speed; waiting is cut in two places. Shield's numbers are
what it counted. Its panel names real advertising hosts for about two seconds, which the owner may prefer not to publish.

## For the owner
1. Whether the account name in published history matters enough to rewrite it.
2. Whether the names of advertising hosts may stay in the trailer.
3. On GitHub: private vulnerability reports, rules for `main`, and the first run of the CI workflow after a push.
4. Signing, and a way to update, before anyone relies on it.
5. The 0.2 package holds the account name many times and should not be published.

## Commits
`f532508` to `59de0d9`, seventeen, and the one that brings this page up to date.
