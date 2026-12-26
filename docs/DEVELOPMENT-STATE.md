# Development state

**Phase:** 2B, real web content. Works; feature work remains.

## Done
- Native Rune shell: tabs, pinned tabs, workspaces, split view, address bar, palette, settings, history, bookmarks, themes, saved sessions.
- Web pages through the installed WebView2 runtime, behind the `Engine` trait in `auren-ui`. `auren-platform` is the only crate with unsafe code.
- Pages are composed beneath Rune's canvas, so menus and the address card draw over a live page.

## Decisions worth knowing
- Rune's `layer-effects` feature is required. Without it the hole for a page is painted solid black.
- Rune parks the window of an under-canvas slot in a hidden message-only window. Pages must be parented to the real top-level window (`main_window` in `webview2.rs`).
- Composed pages get no mouse input from Windows; `input.rs` forwards it.

## Checked by driving the debug build
Local page, link, back, form typing, wheel scrolling, address bar to https://example.com, menu layering, clean exit with no WebView2 processes left. 53 automated tests pass.

## Not checked
Shortcuts pressed inside a page, two live pages in split view, public search, stop, zoom, redirects, touchpad scrolling, the failed-address page by eye.

## Remaining
1. Favicons, sound indicator and mute, downloads, page fullscreen, find, print.
2. Suspending background tabs; memory measurements with 1 to 50 loaded tabs, counting WebView2's processes.
3. A valid animation measurement: the benchmark's toggles land instantly, so its frame numbers mean nothing yet.
4. README, CLAUDE.md, ARCHITECTURE, ENGINE-OPTIONS, PERFORMANCE and OVERNIGHT-REPORT, scripts, `.skills`, review screenshots, final visual pass.

## Commands
- Run: `cargo run --release -p auren-app` (executable: `target/release/auren.exe`)
- Test: `cargo test --workspace`; lint: `cargo clippy --workspace --all-targets`
- `AUREN_DATA` selects another data directory; the default is `%LOCALAPPDATA%\Auren Dev`.
