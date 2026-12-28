# Changes

What a person using Auren notices. The reasons are in the commits.

## 1.0.0 (not published yet)

Tabs
- Close and sound have places of their own, 28 points wide, that do not move while tabs are closed in a row. A closed tab
  comes back in its group, and the group with it.
- Tabs, pinned tabs, groups and links can be carried: to a line in the list, into a group, to another workspace, beside the
  page as a split, onto a bookmark or a workset. Nothing moves until it is let go, `Esc` gives up, and one Undo takes it back.
  `Alt Shift` with the arrows does the same from the keyboard.
- Tidy tabs shows duplicates, tabs of one site and pages that could sleep, and does only what is ticked.
- Closing many tabs, or taking back a workset just opened, asks first if something was typed into them. Undo brings back the very
  tabs that were closed, whatever was closed or opened since.
- A list of 500 tabs builds only the rows in view.
- Closing one tab, unloading it, closing a peek or quitting asks first too, if something was typed into the page. What was searched
  for does not count.
- A peek is solid while its page loads, and no longer shows the page below through it.

Auren Shield
- Judges frames, workers and beacons by where they are, waits with the first page until its rules are ready, and says why
  something was blocked.
- Hides the advertisements YouTube puts beside its videos. Those inside a video are not blocked. See docs/SHIELD.md.
- "Fix this site" pauses it and loads the page again. Frames of other sites can be blocked altogether.

Pages and state
- One panel at the address holds zoom, sound, permissions, keeping awake and Shield for a site.
- A page opens again where it was left. A file that could not be read is never written over. Settings taken in from a file leave
  the note on your new tab alone.
- Links and files dropped on a page reach the page.

Look
- A new mark, graphite surfaces, one accent, and a sidebar that lines up. Settings can be searched by other words.
- Menus tell a screen reader which line is active.

The program
- Starts on a PC without the Visual C++ runtime. The executable no longer holds folder names of the PC it was built on.
- Auren is under the Mozilla Public License 2.0.
- The package has checksums and the licences that were missing. `install.ps1 -WhatIf` shows what installing would change.

Coming from 0.2: tabs, bookmarks, history, settings and sign-ins are kept as they are.

## 0.2.0 (27 December 2026)

- A mark of its own, five tints of glass, Immersive mode, shortcuts and mouse gestures that can be changed.
- Auren Shield, with EasyList and EasyPrivacy if they are turned on.
- Profiles, copies of earlier days, settings and tabs as files to take along.
- Sums and units in the address field, own search engines, several tabs at once.

Before that: tabs in a sidebar, groups, workspaces, split view, private tabs, peek, worksets, quick switch, the command palette
and pages that pause and unload. See docs/history.
