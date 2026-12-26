# Builds and starts Auren. -Scratch uses a throwaway profile instead of your own.
param([switch]$Release, [switch]$Scratch)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
if ($Scratch) {
    $env:AUREN_DATA = Join-Path $env:TEMP "auren-scratch-$PID"
    New-Item -ItemType Directory -Force $env:AUREN_DATA | Out-Null
    "Profile: $env:AUREN_DATA"
}
$options = if ($Release) { @('--release') } else { @() }
cargo run --locked -p auren-app @options
exit $LASTEXITCODE
