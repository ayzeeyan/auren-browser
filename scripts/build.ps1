# Builds Auren. Release by default; -Dev for a debug build.
param([switch]$Dev)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$options = @()
if (-not $Dev) {
    # What a panic prints names source files. In a build for others those must not tell who made it, and where.
    $cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $flags = "$cargo=cargo", "$root=auren" | ForEach-Object { "'''--remap-path-prefix=$_'''" }
    $options = '--release', '--config', "target.x86_64-pc-windows-msvc.rustflags=[$($flags -join ',')]"
}
cargo build --locked -p auren-app @options
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$target = (cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json).target_directory
$exe = Get-Item (Join-Path $target "$(if ($Dev) { 'debug' } else { 'release' })\auren.exe")
'{0}  {1:N1} MB' -f $exe.FullName, ($exe.Length / 1MB)
