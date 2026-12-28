<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/auren-wordmark-light.svg">
  <img src="brand/auren-wordmark-dark.svg" alt="Auren" height="72">
</picture>

A web browser for Windows with its tabs in a sidebar and a content blocker of its own. The interface is drawn natively, in
Rust, with [Rune](https://github.com/anomalyco/rune). Web pages are drawn by the Microsoft Edge WebView2 Runtime, which is part of
Windows 11.

![Auren in Sleek mode: the sidebar floats over the page, which shows blurred through it](docs/images/sleek.png)

*Auren itself, showing a page of its own test server. The blur is live and done by Windows; Auren never reads a page's pixels.*

**Before you rely on it:** Auren is not signed, nobody outside has audited it, and it does not update itself. It has no
extensions and saves no passwords. What was checked and what was not is in [docs/SECURITY.md](docs/SECURITY.md).

## What it does

- **A sidebar** with pinned tabs, groups and workspaces, all there again at the next start. It stands beside the page, folds to
  icons, or in Sleek mode leaves the page the whole window and floats out over it.
- **Split view**, and **Peek**: `Shift` and a click shows a link over the page it is on.
- **Auren Shield** keeps many advertisements and trackers from loading, with a switch for each site.
- **One panel for a site**, at the address: zoom, sound, permissions, keeping it awake, Shield.
- **Worksets** keep tabs under a name to open later. **Tidy tabs** shows duplicates, tabs of one site and pages that could sleep,
  and does only what you tick.
- **Private tabs**, and **profiles** with tabs, sign-ins and settings of their own.
- Sums, units and your own search engines in the address field; find, zoom, print, downloads, bookmarks with import and export.
- Tabs you leave alone pause and later unload. The Resources page shows what each process uses.

![The sidebar beside the page, with pinned tabs and a group](docs/images/wide.png)

## Get it running

You need Windows 11 on a 64-bit Intel or AMD processor. Windows 10 with the WebView2 Runtime may work; it has not been tried.

There is no published download yet. To build it you also need [Rust through rustup](https://rustup.rs), which fetches the right version
by itself, and the MSVC build tools with a Windows SDK. The first build takes a few minutes.

```powershell
.\scripts\run.ps1 -Scratch     # try it: a debug build with a throwaway profile
.\scripts\build.ps1            # release build: target\release\auren.exe
.\scripts\verify.ps1           # formatting, lints and tests
.\scripts\package.ps1          # a portable folder and zip, with checksums, in artifacts\package
.\scripts\install.ps1 -From target\release   # install for your account; -Uninstall removes it, your data stays
```

The portable folder needs no installation: unzip it anywhere and start `auren.exe`. Its `README.txt` says how to check the files, move
to a newer copy and go back to an older one. If PowerShell refuses to run scripts, put
`powershell -ExecutionPolicy Bypass -File` before the script's name; that holds for that one run.

## Keys

| | |
|---|---|
| `Ctrl L` address, search, open tabs and history | `Ctrl K` every command |
| `Ctrl T` new, `Ctrl W` close, `Ctrl Shift T` bring back | `Ctrl Tab` last used tab, `Ctrl Shift A` quick switch |
| `Ctrl B` show or fold the sidebar | `Ctrl Shift E` Sleek mode, `Ctrl Shift X` only the page |
| `Ctrl Shift S` split view, `F6` the other side | `Ctrl Shift G` group, `Ctrl Shift W` workset |
| `Ctrl Shift N` private tab | `Ctrl Shift U` Shield for this site |

**Settings → Shortcuts and gestures** lists all of them and lets you change them.

## Moving things

Drag a tab, a pinned tab, a group or a link. A line shows where it would go: between tabs, into a group, among the pinned ones, onto
another workspace, or to a side of the page for split view. Nothing moves before you let go. `Esc` gives up, and Undo puts everything
back. From the keyboard, `Alt Shift` with the arrows moves the tab or group that has the focus.

## Your data, and what leaves the PC

Everything is in `%LOCALAPPDATA%\Auren Dev`: settings and open tabs, history, bookmarks, cookies, Shield's rules, and other profiles.
`AUREN_DATA` names another folder. Auren has no account, no telemetry and no sync. By itself it fetches only the block lists you
turn on, from easylist.to.

The WebView2 Runtime is Microsoft's. It checks addresses and downloads with SmartScreen and follows Windows' diagnostic
data setting. More in [docs/SECURITY.md](docs/SECURITY.md).

## What Shield cannot do

It does not block advertisements **inside** YouTube videos, web sockets or shared workers, and it does not make you anonymous.
Only short lists of Auren's own come with it; EasyList, EasyPrivacy and Fanboy's Annoyances are fetched if you turn them on.
How it works and what was measured is in [docs/SHIELD.md](docs/SHIELD.md).

## When something is wrong

- **Windows warns before the first start.** The program is not signed, so Windows cannot say who made it.
- **Auren opens, but no web page does.** The WebView2 Runtime is missing or damaged. Microsoft offers it for download.
- **A site looks broken.** `Ctrl Shift U`, then "Fix this site" pauses Shield there and loads the page again.
- **The glass is hard to read, or the PC is slow.** Settings → Reduce transparency.
- **To see whether your profile is the cause,** start with an empty one: set `AUREN_DATA` to a new folder first.
- **A file of the profile was damaged.** Auren sets it aside as `.unreadable` and starts without it. The Worksets page (palette, "Worksets")
  has what was open on earlier days.

## More

[Changes](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Reporting a security problem](SECURITY.md) ·
[Architecture](docs/ARCHITECTURE.md) · [Performance](docs/PERFORMANCE.md) · [Why WebView2](docs/ENGINE-OPTIONS.md)

## Licence

No licence has been chosen for Auren's own code yet, so for now the usual copyright rules apply. What others wrote, and Auren uses, keeps
its licence: `scripts\notices.ps1` collects them all, and every package carries them.
