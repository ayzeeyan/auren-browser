# Architecture

| Crate | Holds |
|---|---|
| `auren-core` | Tabs, workspaces, split view, history, bookmarks, preferences, the saved session. No drawing, no engine. |
| `auren-ui` | The interface, drawn with Rune, and the `Engine` trait. `Shell` is the whole state. |
| `auren-platform` | WebView2 behind `Engine`, mouse routing, site icons, process figures. The only unsafe code. |
| `auren-app` | The executable: opens the profile, saves it, starts the window, runs the benchmark. `build.rs` adds the icon and version. |

## How a change happens

Every action is a `Command`. `Shell::run` closes any overlay, asks for confirmation if the command
destroys something, applies it, brings the engine in line (`sync_pages`) and schedules a save. The
engine answers through `EngineEvent`s, which `poll` collects when the engine wakes the interface.
Nothing polls on a timer except the clock on a visible new tab, the visible Resources page, and one
wake-up for the next tab due to rest.

## Pages under the interface

A WebView2 page normally is a child window, which covers anything drawn by the app. Auren uses
composition hosting instead: each page is a DirectComposition visual placed beneath Rune's canvas,
which has a hole where the page shows through. Menus, the address card and the find bar therefore
draw over a live page, with shadows, and no screenshots are involved.

This has three consequences:

- Rune's `layer-effects` feature is needed. Without it the hole is painted black.
- Rune first parks the slot's window out of sight, so pages are parented to the real top-level window.
- Windows sends a composed page no mouse input. `input.rs` subclasses the window and forwards what
  falls on a page, except where something of Auren's covers it.

The keyboard goes to whichever window has the focus. A page may take it only when it is pressed or
when Auren hands it over (`typing` in `webview2.rs`); otherwise a script, or the engine's own find,
could pull it away in the middle of a word. Browser shortcuts pressed inside a page come back as
`EngineEvent::Shortcut`.

## The life of a page

| State | When | What it keeps |
|---|---|---|
| Not loaded | A restored tab nobody has opened, or an unloaded one | Address, title |
| On screen | Selected, or in the split | Everything |
| Running out of sight | Another tab is selected | Everything |
| Paused | Out of sight for 10 min (Balanced) or 30 s (Save memory) | The page, but its scripts stop |
| Unloaded | Paused, and out of sight for 2 h or 15 min | Address, title; loads again when selected |

A page that plays sound is left running, and so is every page while a download runs. The runtime can
refuse to pause a page; Auren then waits as long again. Pinned tabs and pages where something was
typed are never unloaded. That last check is a script that only reads form fields. It cannot see into
frames from other sites or into editors that draw their own text.

## Security

- Pages get no bridge: web messages and host objects are off, and developer tools are off in release.
- Pages may navigate to `http`, `https` and, from a local page, `file`. Links to other programs are
  refused, in frames too. A website cannot open a tab on a local file.
- Pop-ups nobody clicked for are dropped.
- Certificate errors stop the page; there is no way past them yet. The runtime's sandbox, site
  isolation and SmartScreen are untouched.
- Camera, microphone, location and similar are asked for by the runtime's own prompt. Auren never answers it.
- Password saving and autofill are off. Downloads are saved and shown, never opened.
- `session.json`, `library.json` and `icons.bin` are read as untrusted: unknown addresses are dropped and sizes are bounded.

Not done: an independent audit, fuzzing, signing, updates for Auren itself. The runtime updates
through Windows.

## Changing the Rune revision

Rune and `procwatch` share one pinned revision. After changing it, check by eye that menus draw over a
live page, that split pages sit where they should, and that closing leaves no `msedgewebview2.exe`.
