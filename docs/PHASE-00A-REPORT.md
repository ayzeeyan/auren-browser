# Phase 0A: foundation

A native window with a sidebar, toolbar and stage, drawn with Rune, with no web content.

- Rune builds and runs on this machine from a pinned revision; its first build fetched about 850 MB of
  git history.
- First frame 59.6 ms after process start in release. At rest: 106.9 MB working set (49.4 MB
  private), no processor time and no frames over 30 s. Measured before web content existed.
- The benchmark's animation figures from this phase are void: its toggles landed without animating.
  PERFORMANCE.md has the later, valid ones.

Commit `5a003bb`. What followed is in DEVELOPMENT-STATE.md.
