# Architecture

| Crate | Holds |
|---|---|
| `auren-core` | Tabs, workspaces, split view, peeks, worksets, history, bookmarks, preferences, the saved session, and when a hidden sidebar shows (`reveal.rs`). No drawing, no engine. |
| `auren-ui` | The interface, drawn with Rune, and the `Engine` trait. `Shell` is the whole state. |
| `auren-shield` | Reading and matching the rules of the content blocker, and its lists. No engine, no drawing. See SHIELD.md. |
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
composition hosting instead: each page is a visual in a Windows.UI.Composition tree of Auren's own
(`glass.rs`), beneath Rune's canvas, which has a hole where the page shows through. Menus, the address
card and the find bar therefore draw over a live page, with shadows, and no screenshots are involved.
If that tree cannot be made, pages go into Rune's own slots as before, without the blur below.

The same tree holds one pane above the pages: Windows' own backdrop, blurred and toned, cut to the
rounded shape of the floating sidebar. That is real blur of the live page, done by Windows' compositor.
Auren never sees the pixels. Rune draws the tint, the edge and the controls above it. The tree is
committed once after each frame Rune draws, so nothing runs while nothing moves. Rune can blur only
its own drawing, so over Auren's own pages the panel is opaque, as are menus and cards everywhere.

This has three consequences:

- Rune's `layer-effects` feature is needed. Without it the hole is painted black.
- Rune first parks the slot's window out of sight, so pages are parented to the real top-level window.
- Windows sends a composed page no mouse input. `input.rs` subclasses the window and forwards what
  falls on a page, except where something of Auren's covers it.

The keyboard goes to whichever window has the focus. A page may take it only when it is pressed or
when Auren hands it over (`typing` in `webview2.rs`); otherwise a script, or the engine's own find,
could pull it away in the middle of a word. Browser shortcuts pressed inside a page come back as
`EngineEvent::Shortcut`.

## The floating sidebar

In Sleek mode the page has the whole window and the sidebar is laid over it. `Reveal` in `auren-core`
decides whether it is out, from four facts read on each poll: the pointer is at the edge, over the panel,
something holds it open, something forbids it. It keeps one timer and is tested with a made-up clock.
Pages hear about the pointer first, so `Placed::watched` names the strip at the edge and the panel:
there the interface hears about it too. Presses in the strip still belong to the page.

## The list of tabs

`sight.rs` decides which rows are built: those in view, about a view's height on each side, and wherever they are the active tab,
the row with the keyboard, what is being carried and a group being renamed. Empty room stands for the rest, so the list
scrolls and is measured as if every row were there. Rune's own virtual lists are not used: one holds a removed row for
some frames, which delays closing, and the other places rows without gliding.

Icons stand in one column 28 points from the sidebar's left edge and buttons in one 28 points from its right, with text from
46 on; a test holds them there. Four pinned tabs or fewer share the whole line.

## Tidying, and the panel of a site

`tidy.rs` lists what could be closed (`Browser::duplicates`), grouped (`Browser::related`) or put to sleep, and holds what
is ticked. Only the button runs `TidyUp` with that plan. It closes first and groups after, and its Undo goes back in the other
order. Whatever keeps a page awake (`why_kept`) keeps it off the list, and a page that turns out to hold typed text stays.

`site_panel.rs` gathers what holds for the site in use. It has no state of its own: each switch runs the command that
the menus, the palette and Shield's panel run.

`seek.rs` has the words by which settings are found, for the page and the palette. A test fails if a setting has none.

## Carrying tabs, groups and links

What is on its way is one of `Cargo`, by stable ids. While it moves, `carry.rs` in `auren-ui` only keeps an `Aim`: where
it would go if it were let go now. Lines, the card and the shelf are drawn from that, so giving up needs nothing put
back; groups that opened and a workspace that was looked into close again. Letting go runs one `Command`, and
`Browser::put` moves everything or nothing. The keyboard and the menus run the same command. Before it, `arrangement`
notes where everything stood, which is what one Undo restores.

Links from pages and other programs reach the same places as an address that `Location::from_outside` has read: one
`http` or `https` address alone. Files, other schemes and text around an address are not taken. A link from a private page
opens as a private tab, and is not offered to bookmarks or worksets.

Windows allows one drop target for each window. `drops.rs` takes that place and passes each drag to the page
or to Rune, whichever lies under it.

## A peek

A peek is a tab that belongs to no workspace: `Browser::peek` holds it beside the tab it came from. The
sidebar, the session, history and the closed tabs go through workspaces, so none of them can see it, and
`Browser::tab` finds it, so everything an engine says about it works. Opening it as a tab moves it into
the workspace under the same id, so its page goes on as it was.

## Whose event it is

The runtime reports late: a page that was left can still say that it failed or finished. `Origin` in
`webview2.rs` marks every handler with the tab and the life of the view it was made for, and events of a life that is
over are dropped. A visit that was asked for and has not begun is noted, so what the page before it still says
does not count. The runtime reports no visit for a jump within a page (`#part`) and for a link that turns out to be a
file; both are settled by Auren, so that nothing is left loading.

## Profiles

A profile is a folder: session, library, icons, Shield and WebView2 data. The first is the folder Auren always
used; the others are under `Profiles`. Every open profile is a process of its own with an engine of its own, and
claims its folder, so two never write to one. They keep things apart; they are not a lock.

## Saving

The interface hands over a copy, and a thread of its own encodes and writes it. If several wait, only the newest
is written, and the library only if it changed. Files are replaced whole. The first start of a day keeps a copy of the
session in `snapshots`.

A file that is damaged or from a newer Auren is set aside as `.unreadable`. One that cannot be read, because another
program holds it, is waited for up to a second. After that the window saves nothing and says so, rather than write over
it. Shield does the same with its settings.

Before quitting, `leaving.rs` asks the running pages where they are scrolled to and waits 0.3 s at most.

## The life of a page

| State | When | What it keeps |
|---|---|---|
| Not loaded | A restored tab nobody has opened, or an unloaded one | Address, title |
| On screen | Selected, or in the split | Everything |
| Running out of sight | Another tab is selected | Everything |
| Paused | Out of sight for 10 min (Balanced) or 30 s (Save memory) | The page, but its scripts stop |
| Unloaded | Paused, and out of sight for 2 h or 15 min | Address, title; loads again when selected |

`why_kept` in `lib.rs` is the one list of reasons to leave a page running; the Resources page words them.
A page that plays sound is left running, and so is every page while a download runs. The runtime can
refuse to pause a page; Auren then waits as long again. Pinned tabs and pages where something was
typed are never unloaded, and a tab or a whole site can be kept awake by choice. That last check is a script that only reads form fields. It cannot see into
frames from other sites or into editors that draw their own text.
Closing, unloading by hand and quitting ask the same of the pages first (`care.rs`), because Undo cannot bring back typed text.
The command waits up to 0.3 s for the answers, and `closing::After` then does the sidebar's part. Search fields do not count.

## Security

- Pages get no bridge: web messages and host objects are off, and developer tools are off in release.
- Pages may navigate to `http`, `https` and, from a local page, `file`. Links to other programs are
  refused, in frames too. A website cannot open a tab on a local file.
- Pop-ups nobody clicked for are dropped.
- Shield uses the engine's own protocol from inside the process, for frames of other sites and beacons. No port is opened.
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
