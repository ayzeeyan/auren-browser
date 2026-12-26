# Builds Auren. Release by default; -Dev for a debug build.
param([switch]$Dev)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$options = if ($Dev) { @() } else { @('--release') }
cargo build --locked -p auren-app @options
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$exe = Get-Item "target\$(if ($Dev) { 'debug' } else { 'release' })\auren.exe"
'{0}  {1:N1} MB' -f $exe.FullName, ($exe.Length / 1MB)
