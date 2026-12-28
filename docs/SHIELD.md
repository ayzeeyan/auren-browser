# Auren Shield

Shield keeps pages from loading advertisements and trackers, and hides what is left of them. It is written in
Rust, works on this PC alone, and uses only interfaces WebView2 offers for it. There is no proxy, no certificate
and no decryption.

It does not block everything, and does not make anybody anonymous. What gets through is listed below.

## Parts

| Where | What |
| --- | --- |
| `auren-shield` `rules.rs` | Whether one rule can be carried out; compiling |
| `filter.rs` | What the rules say about a request or a page. Never changes once made |
| `lists.rs` | The lists Auren knows of, and what makes one believable |
| `service.rs` | Settings, lists, fetching, putting new rules in place of old ones |
| `auren-platform` `guard.rs` | Carries the answers out in a page |
| `auren-platform` `fetch.rs` | Fetches a list over checked HTTPS, without cookies |
| `auren-ui` `shield.rs` | The panel, the picker's card and the settings page |

Matching is done by Brave's [`adblock`](https://github.com/brave/adblock-rust) crate, 0.14.0, MPL-2.0, unchanged.
Everything around it is Auren's.

There are three sets of rules: advertising, tracking and the person's own. Changing one compiles only that one, on
a thread of its own, and a finished filter replaces the old one in a single step. Pages keep the old one until
then. A request is answered from memory; nothing reads the disk or waits for the network meanwhile.

## What can be blocked

Checked with `node scripts/shield-coverage.mjs` on 28 December 2026 (debug build, WebView2 159). It runs Auren with a
throwaway profile against a server of its own on this PC and goes by what that server is asked for, with Shield off, on,
and on a site that is left alone. Of 111 probes, 95 were stopped, and 95 were counted. `scripts/shield-fixture.mjs` is
the same idea for looking at by hand.

| Request | On the page | In a frame of another site |
| --- | --- | --- |
| Style sheets, `@import`, scripts, modules, preload, prefetch | Blocked | Blocked |
| Pictures, `srcset`, backgrounds, posters, fonts, media | Blocked | Blocked |
| `fetch`, `keepalive`, `XMLHttpRequest`, `EventSource`, `sendBeacon` | Blocked | Blocked |
| Frames, `object`, `embed`, and scripts in `srcdoc` | Blocked | Blocked |
| A harmless address that redirects to a blocked one | Blocked | Blocked |
| Dedicated workers, also inside workers and from a `blob:` | Blocked | Blocked |
| Service workers, also what they pass on for the page | Blocked, except now and then the first request after one starts | The same way, but not tried |
| What is already in the cache | Blocked | Not tried |
| **Shared workers** | **Not blocked** | **Not blocked** |
| **Web sockets** | **Not blocked** | **Not blocked** |
| The page itself | Never blocked | |

WebView2 asks about most requests of the page through `WebResourceRequested`. It does not do so for frames of other
sites, which run in processes of their own, nor for service workers, and its answer does not hold back a beacon. For
those, Shield asks the engine through its own protocol (`Target.setAutoAttach`, `Fetch.enable`), inside the process
and with no port open.

Two things are out of reach. WebView2 asks about web sockets nowhere. Shared workers have a value of their own in
`COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS`, but no event ever came for one, with any filter tried, and the
protocol does not name them to a page.

Rules go by who asks: the page, the frame or the worker. Leaving a site alone goes by the page that is shown, so its
frames are let through on its own pages and nowhere else.

## Rules

| Rule | |
| --- | --- |
| `||host^`, `|start`, `end|`, `*`, `^`, plain text, `/expression/` | Carried out |
| `$script`, `image`, `stylesheet`, `font`, `media`, `subdocument`, `xmlhttprequest`, `ping`, `other`, and `~` before them | Carried out |
| `$third-party`, `$~third-party`, `$domain=`, `$important` | Carried out |
| `@@` exceptions | Carried out. An exception in any list counts for all, unless the rule is `$important` |
| `##selector`, `site##selector`, `#@#` | Carried out on the page itself, not inside its frames |
| `$generichide` | Carried out |
| `$websocket` | Read, and without effect |
| `##+js(…)` and everything else that runs a script | Refused. Lists get to run nothing |
| `:has-text()`, `:upward()`, `:xpath()`, `:style()`, `:remove()` and the like | Refused |
| `$csp`, `$removeparam`, `$replace`, `$permissions`, `$header` | Refused |
| `$redirect` | The request is blocked. Nothing is put in its place |

So Shield uses most of EasyList and EasyPrivacy, not all, and is not a stand-in for uBlock Origin. The settings page
says for each list how many rules it has and how many are not carried out.

## Lists

Auren brings two short lists of its own (`basic-ads.txt`, `basic-trackers.txt`), so something is blocked from the
start. EasyList, EasyPrivacy and Fanboy's Annoyances belong to [the EasyList authors](https://easylist.to/), under
GPLv3 or CC BY-SA 3.0. No copy is in this repository or in the package. Each is fetched from easylist.to when the
person turns it on.

After that, Auren looks for a new version every four days while a page is being opened, unless told not to. The
request carries the version that is here and nothing about the person. An answer has to be text, no larger than
24 MB, look like a list, and hold about as many rules as before. Otherwise the version in use stays, and the
settings page says why.

## Hiding

Rules that hide become one style sheet, given to the page through `document.adoptedStyleSheets`. The names of
classes and ids a page uses are read by a script of Auren's in a world of its own, which the page's scripts cannot
see into; it reads names, never text or what is in fields. Frames and pictures that were blocked are hidden too, so
that they leave no gap. Sheets have a limit of 8,000 selectors a page, and a page is listened to at most 400 times.

A page can find out that something is hidden by measuring it. Shield does nothing against that.

"Hide something on this page" lets the person point at a part. Auren gets back a selector and how many parts it
fits, checks that it is a selector and nothing else, shows the page without it, and keeps the rule only when told to.

## Levels

- **Off**: the engine is not even asked to report requests.
- **Standard**: what the lists name.
- **Custom**: advertisements, trackers and hiding, each by itself.

Apart from these there is **Aggressive**, off unless turned on: every frame and beacon that goes to another site is
blocked, whether or not a list names it. It breaks embedded videos and maps, payments and signing in, and says so. Until
0.3 it was a level called Strict; whoever chose that has Standard and Aggressive now.

A site can be left alone for good, or until Auren closes. In a private tab it is always the latter.

## What is kept

In `Shield\\` in the profile: the settings, own rules, sites left alone, the lists fetched, and two totals. Hosts that
were blocked are shown for the page that is open and are never written down. Private tabs do not add to the totals.
A block counts as a tracker only if a list of trackers named it.
