# Security and privacy

A defensive review of Auren's own code, 27 December 2026, gone through again for 1.0 a day later. It is not an outside audit. Auren draws web
pages with the WebView2 runtime that comes with Windows, and relies on it for the sandbox, site
isolation, TLS, certificate checks, cookies and SmartScreen. Auren changes none of those.

PASS means tested or seen; how is given. UNVERIFIED means the code says so and nobody has watched it.

## What was found and fixed

| Problem | Fix | Check |
|---|---|---|
| The runtime keeps its own list of visits on disk. "Clear history" emptied Auren's list and left that one. | Clearing everything, the last hour or one visit now reaches both. | Watched the `History` file: the address was there before, gone after |
| "Clear cookies and site data" with no web page open waited for the next page. Closing Auren first left the cookies on disk. | A hidden page is made just to do it, then closed. | Watched the files with no page open: gone within 5 s |
| If the runtime's main process ended, every page kept a dead view and Reload did nothing. | Auren notices, says so on each page, and starts it again on request. | Ended the process with the driver's `crash` step; both tabs loaded again |
| `https://evil\@bank/` and `https://bank@evil/` could make Auren show the wrong site's name until the page arrived. | Addresses are read as browsers read them, and a name before the host is not shown. | Unit test |

## Checked

| | Result | How |
|---|---|---|
| Pages get no bridge to Auren: web messages and host objects are off, and nothing is registered | PASS | Code; no other way in exists |
| Pages can go only to `http`, `https` and files. `javascript:`, `data:` and other schemes are refused | PASS | Unit tests; `mailto:` seen refused |
| No page can start another program, frames included | PASS | `mailto:` seen refused; the event for frames is always cancelled |
| A web page cannot open a file from this PC in a new tab | PASS | Interface test |
| Pop-ups nobody clicked for are dropped, and new windows get no handle on their opener | PASS | Code, and earlier live run |
| Bad certificates: the page is not opened, and there is no way past | PASS | expired.badssl.com, live |
| Runtime started with no switches that weaken it | PASS | Code: no extra arguments are passed |
| Camera, microphone, location and the rest ask first, using the runtime's own prompt | PASS for location | Live. Camera and microphone UNVERIFIED |
| Downloads are never opened by Auren; "Show in folder" passes one quoted path to Explorer | PASS | Code and live |
| Auren's data is in its own folder and other browsers' profiles are never touched | PASS | Code: two paths, both under `AUREN_DATA` or `Auren Dev` |
| Session and library files are replaced whole; damaged ones are set aside | PASS | Unit tests |
| Nothing but file errors is logged, and never an address or title | PASS | Every `eprintln!` was read |
| The clipboard is written only by the two ways of copying an address; sites must ask to read it | PASS / UNVERIFIED | Code / not tried live |
| Passwords and form contents are never saved | PASS | Both runtime settings are off |
| Opening files through a page's own file chooser | UNVERIFIED | The runtime's dialog |

## The features of phases 10 to 12

| | Result | How |
|---|---|---|
| The padlock shows only once the page has come over an encrypted connection; until then a plain sign | PASS | Unit and interface tests; live with a slow server, a redirect and a refused connection |
| A peek leaves nothing in the session, history or closed tabs, and one from a private tab is private | PASS | Tests; opened and closed live |
| A peek shows whose page it is, asks for permissions like any page, and opens only when asked | PASS / UNVERIFIED | Tests and live / a permission prompt inside a peek was not tried |
| Worksets hold addresses and names only: no private tabs, peeks, trails, or names and passwords in addresses | PASS | Unit tests that read what is saved |
| A damaged workset costs only itself, and cannot smuggle in a scheme | PASS | Unit tests |
| Quick switch lists private tabs only from a private one | PASS | Interface test |
| "Copy clean link" removes only a fixed list of trackers, says which, and leaves signed addresses alone | PASS | Unit tests |
| A form is sent once: back, unloading and loading again only ask for the page | PASS | Live, reading a local server's log |
| Sites kept awake are written down only when chosen, never from a private tab | PASS | Code and test |
| The blur behind the sidebar is Windows' own; Auren never reads a page's pixels | PASS | Code |

## The features of 0.2

| | Result | How |
|---|---|---|
| Shield runs no script from a list, and offers no way past it | PASS | Rules with scripts are refused; unit tests |
| Shield does not touch encryption: no proxy, no certificate. It answers what WebView2 asks | PASS | Code |
| Lists come over checked HTTPS, without cookies, have a largest size, and a bad answer leaves the old one in use | PASS | Unit tests; fetched live |
| The part picker gives back a selector and a count, never text or what is in fields | PASS | Code and test |
| Shield's script runs in a world the page's scripts cannot see into | PASS | Code. A page can still measure that something is hidden |
| The engine's protocol is used inside the process only, with no port open | PASS | Code: no debugging switch is passed |
| A private tab adds nothing to Shield's totals | PASS | Live: 18 requests blocked, totals still 0 |
| Nothing of a closed private tab is in the profile, the runtime's files included | PASS | Live: 0 files held the name of the site; the same with an ordinary tab: 4 |
| Profiles share no cookies, history, settings or Shield | PASS | Live, two open at once, with a server that sets a cookie: the second sent none, and each visit was found only in its own profile's folder |
| Sums in the address field are read by a small reader of their own. Nothing typed is run | PASS | Unit tests |
| Own search engines are web addresses, and what is looked for cannot change the site asked | PASS | Unit tests |
| Files to take along hold no history, cookies, private tabs or paths of this PC; one taken in is read as untrusted. The settings file does hold your notes and own search engines | PASS | Unit tests |
| A certificate nobody vouches for: not opened, and no way past | PASS | Live, with a server of our own |
| Mouse gestures listen in Auren's own window only | PASS | Code: no hook |

## The features of 1.0

| | Result | How |
|---|---|---|
| Of what is dragged in from outside, only a web address is taken, and only over Auren's own controls. No file is opened or run that way | PASS | Code and tests; links dragged live |
| What is dropped on a page goes to that page alone, as in any browser | PASS | Live, with a part of a page, a link and a file from another program |
| A link from a private page opens as a private tab, and private tabs cannot be kept as bookmarks or in worksets by carrying them | PASS | Interface tests |
| Shield asks the engine from inside the process about frames of other sites and service workers, with no port open | PASS | Code: no debugging switch is passed; coverage in SHIELD.md |
| "Fix this site" and the panel for a site write nothing down in a private tab | PASS | Interface tests |
| Nothing of a private tab is in the profile, looked for again with the packaged 1.0 | PASS | Live: 0 files held its marker, 4 held an ordinary tab's |
| A profile of 0.2 opens in 1.0 with nothing lost, after a hard stop too, and again in 0.2 afterwards | PASS | Live, with the two packaged programs on a copy |
| Another program can hand Auren web addresses and pages on this PC's drives, and no network share: opening one would send the account's name to its server | PASS | Unit tests. `file:////server/page` got through until 1.0 |
| The package needs only DLLs of Windows, holds no folder names of the PC it was built on, and lists a checksum for every file | PASS | Read from the executable and the zip; packaging stops otherwise. Never started on a PC without the Visual C++ runtime |

A second reader, an AI model with no part in writing the code, went through it for 1.0 without changing anything. It found seven
faults, all mended: four could lose something of the person's (undo brought back the wrong tabs or dropped a page with typed text, a private tab made
its ordinary twin count as a copy, settings from a file replaced the note), and three were small ones in the engine's part and in links from other
programs. It found no way in from a web page and no private tab leaking. That is not an audit either.

## Private tabs

Ctrl Shift N opens one. Its page uses the runtime's InPrivate profile. On a runtime too old to have one,
the page fails; it never falls back to an ordinary page. Tabs opened from a private tab are private.

- Not in history, the saved session or the closed tabs: PASS, by tests and by reading the saved files.
- Cookies apart: checked again on the final build with a local server that logs them. The private tab sent none.
- Cookies and storage apart from ordinary tabs, shared between private ones, and gone once the last
  private page closes: PASS, live, with a page that shows its own cookie and storage.
- Nothing of it found in the profile folder while it was open or after, while an ordinary tab's marker
  was found by the same search: PASS. The search reads bytes, so it would miss anything compressed or
  encrypted.
- Bookmarks and downloaded files stay. The network and the sites still see the visitor.
- An open private page is never unloaded to save memory, because its cookies could go with it.

## Privacy

- The icons of sites are kept in `icons.bin`, only of sites that a saved tab or a bookmark names already, and never from
  private tabs: PASS, by test. The file is read as untrusted: PASS, unit test.
- Auren has no telemetry, account, sync or updater. The one thing it asks for by itself is Shield's lists, from
  easylist.to, only those the person turned on. The request carries the version that is here and nothing else.
- Copies of earlier days (`snapshots`) hold open tabs and settings, never private tabs. Clearing history removes them.
- **The runtime makes some.** SmartScreen, which is on, checks addresses and downloads with Microsoft.
  It was left on because it protects people from known bad sites. The runtime's other traffic is
  Microsoft's to describe and was not captured here.
- Crash reports of the runtime are kept on this PC instead of being sent. UNVERIFIED: set through the
  documented option, not observed.
- Tracking prevention is the runtime's own: Basic, Balanced (the default) or Strict, in Settings. It
  was set through the documented option; what each level blocks was not measured.
- Typed addresses without a scheme open with `https`, except those on this PC and the local network.

## Known gaps

- Profiles keep things apart, not secret: whoever uses the Windows account can open them all.
- Shield cannot block web sockets or shared workers. See SHIELD.md.
- Closing, unloading and quitting ask if something was typed, but the check only reads form fields and editable text of the page
  itself. It cannot see into frames of other sites, into editors that draw their own text (canvas), or what a page keeps in its scripts.
  A page's own "leave this page?" question is not shown when Auren closes it. What was typed is never written down.
- It is a guess on the careful side: a form that a site filled in, on a page that was used, can bring up the question too.
- Auren is not signed. Windows cannot tell people who made it.
- The profile is as private as the Windows account. Bookmarks and history are plain files in it.
- Removing one visit also removes the runtime's record of others within two minutes of it. Auren never
  shows that list, so nothing visible is lost.
- Visits older than Auren's own list goes back stay in the runtime's list until history is cleared.
- The runtime updates with Windows' own mechanism. If that is off, Auren's engine grows old too.
