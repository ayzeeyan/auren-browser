# Measures the release build and writes JSON to artifacts\bench.
#
#   .\scripts\benchmark.ps1                    startup, sidebar animation and idle
#   .\scripts\benchmark.ps1 -Tabs 15           15 tabs of the local test page
#   .\scripts\benchmark.ps1 -Tabs 5 -Pages https://example.com,https://www.rust-lang.org
#
# Each run uses a new throwaway profile. Leave the window visible while it runs.
param([int]$Tabs = 0, [string[]]$Pages = @(), [int]$Runs = 1)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$exe = Join-Path $root 'target\release\auren.exe'
if (-not (Test-Path $exe)) { throw 'Run scripts\build.ps1 first.' }
$out = Join-Path $root 'artifacts\bench'
New-Item -ItemType Directory -Force $out | Out-Null
if (-not $Pages) {
    $Pages = @(([Uri](Join-Path $root 'crates\auren-platform\fixtures\one.html')).AbsoluteUri)
}
foreach ($run in 1..$Runs) {
    $name = if ($Tabs) { "tabs-$Tabs-$run" } else { "shell-$run" }
    $data = Join-Path $env:TEMP "auren-bench-$PID-$run"
    New-Item -ItemType Directory -Force $data | Out-Null
    $env:AUREN_DATA = $data
    $env:AUREN_BENCH = Join-Path $out "$name.json"
    $env:AUREN_BENCH_TABS = if ($Tabs) { "$Tabs $($Pages -join ' ')" } else { $null }
    Start-Process $exe -Wait
    Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
    "== $name"
    Get-Content $env:AUREN_BENCH
}
$env:AUREN_DATA = $env:AUREN_BENCH = $env:AUREN_BENCH_TABS = $null
