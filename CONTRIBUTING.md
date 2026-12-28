# Contributing

Reports of what goes wrong are welcome as they are. Before you write more than a small change, please open an issue first.

Auren is under the [Mozilla Public License 2.0](LICENSE). What you contribute comes under the same licence, and has to be yours to give.

## Setting up

Windows 11, [Rust through rustup](https://rustup.rs) (it fetches the version in `rust-toolchain.toml` by itself), the MSVC build
tools with a Windows SDK, and the WebView2 Runtime, which Windows 11 has. The first build fetches Rune and takes a few minutes.

```powershell
.\scripts\run.ps1 -Scratch   # a debug build with a throwaway profile
.\scripts\verify.ps1         # formatting, lints and tests; the same as in CI
```

## Where things are

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) says where things go and why, [docs/DEVELOPMENT-STATE.md](docs/DEVELOPMENT-STATE.md)
what works and what nobody has checked. The rules in short:

- Only `auren-platform` may hold unsafe code, and no WebView2 type leaves it.
- Every action is a `Command` that goes through `Shell::run`: buttons, menus, shortcuts and tests alike.
- `auren-core` knows nothing of drawing or the engine.
- Write down only numbers that were measured, and how.

## A change

- Small, with one purpose, and a subject like `fix(tabs): keep the close target stable after a background close`.
- With a test that fails without it, where one can. Tests without a window cannot see composition, focus or typing in pages.
  For those, drive the real app with `scripts\drive.ps1` and look at the pictures. `.skills/auren/SKILL.md` explains how.
- Always with a throwaway profile: `AUREN_DATA` names its folder.
- `verify.ps1` passes.

New dependencies need a reason and a licence text; `scripts\notices.ps1` stops if it cannot find one. Lists for the content
blocker that others wrote are not kept here: they have licences of their own and are fetched by the person who wants them.
