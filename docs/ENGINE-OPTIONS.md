# Engine options

What should render web pages, given Auren's aims: real websites, little memory, a Rune interface that
can draw over pages, and an engine that can be replaced later. Decided for **WebView2**, behind the
`Engine` trait.

**Measured** means on this project's machine; see PERFORMANCE.md. Everything else is from the
projects' own documentation or is a judgement, and is marked so.

| | WebView2 | Servo | Blitz | Own engine |
|---|---|---|---|---|
| Real websites | Yes. Chromium. Measured: Rust, DuckDuckGo, Wikipedia and others load. | Partly. Many sites work, many do not (judgement) | No. HTML and CSS without JavaScript (documented) | No, for years (judgement) |
| Auren's download | 30 MB measured, runtime not included | Larger; the engine is linked in (estimate) | Small (estimate) | – |
| Runtime on the PC | Part of Windows 11 | None needed | None needed | None needed |
| Build | Bindings only; adds seconds | Large: SpiderMonkey and hundreds of crates (documented) | Moderate | – |
| Drawing under Rune | Works: DirectComposition visual | Possible: renders to a surface; would need a texture shared with Rune's wgpu (untested) | Same wgpu world as Rune (untested) | Free choice |
| Process isolation | Sandbox and site isolation | Limited on Windows (judgement) | None; runs no scripts | All to be built |
| Security updates | Microsoft, through Windows | Auren would have to ship each one | Few needed | All ours |
| Licence | Runtime proprietary; SDK loader BSD-style | MPL-2.0 | MIT or Apache-2.0 | Ours |
| Independence | Low: Microsoft decides | High | High | Full |

## Why WebView2 now

It is the only one of these that opens the sites people use, and it costs Auren neither disk space
nor a security team. The price is dependence on Microsoft, its processes' memory, and Windows only.

## Why not the others yet

- **Servo** reached crates.io in April 2026 and is at 0.9.0 (10 December 2026). It is the natural
  successor: Rust, embeddable, openly governed. It was not built here, so there is no measurement of
  its memory or start-up. The next step is a separate branch implementing `Engine` over it, trying the
  sites in PERFORMANCE.md, and measuring.
- **Blitz** suits documents and app interfaces. Without JavaScript it is not a web browser's engine.
- **An own engine** is a project of its own, larger than the browser around it.
- **CEF** (Chromium, bundled) would give the same rendering with a download of well over 100 MB
  (estimate) and every Chromium security release to ship.

## Redistribution

Auren links Microsoft's WebView2 loader, whose BSD-style licence allows it with its notice, which the
package includes. The runtime itself is not bundled. If Auren must run where it is missing, Microsoft
offers an installer for it; its terms would need reading first.
