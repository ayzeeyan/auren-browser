# Auren

A small desktop web browser for Windows, written in Rust. The interface is drawn natively with
[Rune](https://github.com/anomalyco/rune); web pages are rendered by the Microsoft Edge WebView2
runtime that Windows already has.

Auren is in development. It has not been audited, and it is not ready to be your only browser.

## Run it

You need Rust (see `rust-version` in `Cargo.toml`), the MSVC build tools and the WebView2 runtime,
which is part of Windows 11.

```powershell
.\scripts\run.ps1            # debug build
.\scripts\run.ps1 -Scratch   # the same, with a throwaway profile
.\scripts\build.ps1          # release build: target\release\auren.exe
.\scripts\verify.ps1         # formatting, lints and tests
.\scripts\package.ps1        # a portable folder and zip in artifacts\package
```

## What it does

- Tabs in a sidebar, pinned tabs, workspaces and split view, all restored at the next start.
- One field for addresses, search, open tabs, bookmarks and history (`Ctrl L`), and a command
  palette (`Ctrl K`).
- Find in page, zoom, print, downloads, full-screen video, tab sound and mute, focus mode.
- Background tabs pause and later unload. The Resources page shows what each process uses.

The About page (in the palette) lists every shortcut.

## Your data

Settings, history, bookmarks and open tabs are in `%LOCALAPPDATA%\Auren Dev\session.json`, cookies
and caches in the `WebView2` folder beside it. Auren sends nothing anywhere itself. The WebView2
runtime is Microsoft's: it checks addresses and downloads with SmartScreen, and follows Windows'
diagnostic data setting.

Auren saves no passwords and never opens a downloaded file.

More in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/ENGINE-OPTIONS.md](docs/ENGINE-OPTIONS.md)
and [docs/PERFORMANCE.md](docs/PERFORMANCE.md).
