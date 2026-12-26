# Working on Auren

Read `docs/DEVELOPMENT-STATE.md` first: what works, what has not been checked, what is next.
`docs/ARCHITECTURE.md` explains where things go. `.skills/auren/SKILL.md` covers driving and measuring
the real app.

- `scripts/verify.ps1` must pass before a commit. Work on `main`; do not push or publish.
- Only `auren-platform` may contain unsafe code. The other crates forbid it.
- The interface talks to web content only through the `Engine` trait. No WebView2 type leaves
  `auren-platform`, so the engine stays replaceable.
- Every action is a `Command`. Buttons, menus, shortcuts and tests all go through `Shell::run`.
- `auren-core` knows nothing about drawing or the engine, and is tested alone.
- Headless tests do not cover composition, focus or input inside pages. Drive the real app for those.
- Use a scratch profile (`AUREN_DATA`) for every experiment. Never touch another browser's profile.
- Never commit `target/`, `artifacts/`, profiles or binaries. Keep `Cargo.lock` and the pinned Rune
  revision.
- Write down only numbers that were measured, with how.
