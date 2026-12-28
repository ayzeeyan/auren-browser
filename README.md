<div align="center">

<img src="brand/auren-mark.svg" alt="" width="96">

# Auren

**A quieter browser for Windows.**

Auren keeps tabs in a sidebar that steps aside, blocks many advertisements and trackers by itself, and is drawn natively in Rust.

![Auren in Sleek mode: the sidebar floats over a page and shows it blurred through its glass](docs/images/sleek.png)

</div>

Web pages are drawn by the Microsoft Edge WebView2 Runtime, which is part of Windows 11. Everything around them is Auren's own,
made with [Rune](https://github.com/anomalyco/rune).

> **Before you rely on it:** Auren is not signed, nobody outside has audited it, and it does not update itself. There is no
> published download yet. [What was checked, and what was not](docs/SECURITY.md).

## What it does

**Sleek and Immersive.** In Sleek mode the page has the whole window, and the sidebar floats out when the pointer reaches the
edge. Immersive mode hides the bar at the top as well.

**Workspaces.** Each has its own tabs, pinned tabs and groups, all there again at the next start. Worksets keep tabs under a name
for later. Profiles keep sign-ins and settings apart, and private tabs leave no history.

**Drag and drop.** Drag a tab, a group or a link. A line shows where it will go, nothing moves before you let go, and Undo puts it
back. `Alt Shift` with the arrows does the same from the keyboard.

**Split view.** Two pages side by side: drop a tab on one side of the page, or press `Ctrl Shift S`.

**Peek.** `Shift` and a click opens a link over the page it is on. `Esc` closes it; one button makes it a tab.

**Auren Shield.** Keeps many advertisements and trackers from loading, shows what it stopped, and has a switch for each site.

**Quiet about memory, careful with your work.** Tabs you leave alone pause and later unload. Auren asks before closing a page
where it sees text you have typed.

![Split view: two pages side by side, with groups and pinned tabs in the sidebar](docs/images/split.png)

*Both pictures are Auren's release build with demonstration pages from [this repository](scripts/release-video/site.mjs).*

## What you need

- Windows 11 on a 64-bit Intel or AMD processor. Windows 10 has not been tried.
- The WebView2 Runtime, which Windows 11 has.

## Build it

You also need [Rust through rustup](https://rustup.rs), which fetches the right version by itself, and the MSVC build tools with a
Windows SDK. The first build takes a few minutes.

```powershell
.\scripts\run.ps1 -Scratch     # try it: a debug build with a throwaway profile
.\scripts\build.ps1            # release build: target\release\auren.exe
.\scripts\verify.ps1           # formatting, lints and tests
.\scripts\package.ps1          # a portable folder and zip, with checksums, in artifacts\package
.\scripts\install.ps1 -From target\release -WhatIf   # lists what installing would do; without -WhatIf it does it
```

If PowerShell refuses to run scripts, put `powershell -ExecutionPolicy Bypass -File` before the script's name. The portable folder
needs no installation: unzip it anywhere and start `auren.exe`.

## Keys

| | |
|---|---|
| `Ctrl L` address and search | `Ctrl K` commands, tabs, workspaces |
| `Ctrl T` new, `Ctrl W` close, `Ctrl Shift T` bring back | `Ctrl Tab` last used tab, `Ctrl Shift A` quick switch |
| `Ctrl Shift E` Sleek, `Ctrl Shift X` Immersive | `Ctrl B` show or fold the sidebar |
| `Ctrl Shift S` split view, `F6` the other side | `Ctrl Alt Up` and `Down` change workspace |
| `Ctrl Shift G` group, `Ctrl Shift W` workset | `Ctrl M` mute |
| `Ctrl Shift N` private tab | `Ctrl Shift U` Shield for this site |

**Settings → Shortcuts and gestures** lists all of them and lets you change them.

## Your data

Everything stays in `%LOCALAPPDATA%\Auren Dev`; `AUREN_DATA` names another folder. Auren has no account, no telemetry and no sync,
and saves no passwords. By itself it fetches only the block lists you turn on, from easylist.to.

The WebView2 Runtime is Microsoft's. It checks addresses and downloads with SmartScreen and follows Windows' diagnostic data
setting. More in [docs/SECURITY.md](docs/SECURITY.md).

## Known limits

- Shield does not block advertisements inside YouTube videos, web sockets or shared workers, and does not make you anonymous.
  Only short lists of Auren's own come with it; EasyList and others are fetched if you turn them on. [How it works](docs/SHIELD.md).
- There are no extensions.
- The check for typed text cannot see into frames from other sites or editors that draw their own text.
- Windows warns before the first start, because the program is not signed.
- Touch, pens, screen readers inside pages, camera and microphone, and several displays have not been tried enough to promise
  anything. [The whole list](docs/DEVELOPMENT-STATE.md#not-checked).

If a site looks broken, press `Ctrl Shift U` and choose "Fix this site". If no page opens at all, the WebView2 Runtime is missing
or damaged; Microsoft offers it for download.

## Taking part

Reports of what goes wrong are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) before writing code, and
[SECURITY.md](SECURITY.md) before reporting a security problem: not in a public issue.

[Changes](CHANGELOG.md) · [Architecture](docs/ARCHITECTURE.md) · [Performance](docs/PERFORMANCE.md) · [Why WebView2](docs/ENGINE-OPTIONS.md)

## Licence

Auren is under the [Mozilla Public License 2.0](LICENSE): use it, change it and build on it, and publish your changes to its files if
you pass them on. The licence gives no rights to the name or logo as trademarks. What others wrote keeps its own licence; every
package carries those texts, collected by `scripts\notices.ps1`.
