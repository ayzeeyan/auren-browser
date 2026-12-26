# Everything a commit should pass: formatting, lints and tests.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
cargo fmt --all --check
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo clippy --locked --workspace --all-targets -- -D warnings
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo test --locked --workspace
exit $LASTEXITCODE
