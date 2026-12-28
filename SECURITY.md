# Reporting a security problem

Please do not describe a security problem in a public issue.

If this repository offers **Security → Report a vulnerability**, use that: only the owner sees it. If it does not, open an
issue that says only that you have found something and would like a private way to tell it, with no details.

Helpful to know: the version (About Auren), the Windows build, the WebView2 Runtime version (also under About), what you did,
and what a stranger could do with it. Leave out your own `session.json`, `library.json`, cookies and addresses.

## What to expect

- Auren is made in spare time. There is no promised time for an answer and no reward.
- Only the newest version is looked after.
- Problems in how pages are drawn, in the sandbox or in TLS belong to the WebView2 Runtime. Microsoft takes those reports.

Auren is not signed, does not update itself, and nobody outside has audited it. What its author checked, and what
was not checked, is in [docs/SECURITY.md](docs/SECURITY.md).
