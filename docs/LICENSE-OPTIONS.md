# A licence for Auren's own code

Not decided. This is advice for the owner, not legal advice, and nothing here grants a licence.

| | MPL-2.0 | Apache-2.0 |
|---|---|---|
| Others may use, change and sell it | Yes | Yes |
| Changes to Auren's files have to be published by whoever ships them | Yes, those files only | No |
| May be combined with closed code | Yes | Yes |
| Patent grant from contributors | Yes | Yes |
| Fits what is linked in now | Yes. The filter engine (`adblock`, `selectors`, `cssparser`) is MPL-2.0 already | Yes. Those crates stay MPL-2.0 |
| The name and the logo | Not given away | Not given away |

**Recommendation: MPL-2.0,** if improvements to Auren itself should stay open while anyone may build on it. It is what Firefox and
the filter engine use. **Apache-2.0** is the better choice if the widest use matters more than getting changes back.

Either way: add `LICENSE` at the top with the unchanged text, set `license` in the workspace's `Cargo.toml`, change the
sections on licences in README.md and CONTRIBUTING.md, and say that the name, the logo and `brand/` are not part of it. What others
wrote keeps its own licence either way; `scripts/notices.ps1` collects those.
