# Measures the release build and writes JSON to artifacts\bench.
#
#   .\scripts\benchmark.ps1                    startup, sidebar animation and idle
#   .\scripts\benchmark.ps1 -Tabs 15           15 tabs of the local test page
#   .\scripts\benchmark.ps1 -Tabs 5 -Pages https://example.com,https://www.rust-lang.org
#
# Each run uses a new throwaway profile. Leave the window visible while it runs.
#   .\scripts\benchmark.ps1 -Solid            the first, without glass
#   .\scripts\benchmark.ps1 -Sleek            the sidebar coming out over a page, and a hidden one at rest
param([int]$Tabs = 0, [string[]]$Pages = @(), [int]$Runs = 1, [switch]$Solid, [switch]$Sleek)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$exe = Join-Path $root 'target\release\auren.exe'
if (-not (Test-Path $exe)) { throw 'Run scripts\build.ps1 first.' }
Add-Type 'using System; using System.Runtime.InteropServices; public static class Top { [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int cx, int cy, uint flags); }'
$out = Join-Path $root 'artifacts\bench'
New-Item -ItemType Directory -Force $out | Out-Null
if (-not $Pages) {
    $Pages = @(([Uri](Join-Path $root "crates\auren-platform\fixtures\$(if ($Sleek) { 'shown' } else { 'one' }).html")).AbsoluteUri)
}
foreach ($run in 1..$Runs) {
    $name = if ($Tabs) { "tabs-$Tabs-$run" } elseif ($Sleek) { "sleek-$run" } else { "shell-$(if ($Solid) { 'solid-' })$run" }
    $data = Join-Path $env:TEMP "auren-bench-$PID-$run"
    New-Item -ItemType Directory -Force $data | Out-Null
    $env:AUREN_DATA = $data
    $env:AUREN_BENCH = Join-Path $out "$name.json"
    $env:AUREN_BENCH_TABS = if ($Tabs) { "$Tabs $($Pages -join ' ')" } else { $null }
    $env:AUREN_BENCH_SLEEK = if ($Sleek) { $Pages[0] } else { $null }
    $env:AUREN_BENCH_SOLID = if ($Solid) { '1' } else { $null }
    $app = Start-Process $exe -PassThru
    # Windows slows down a window that others cover, so this one stays above them.
    foreach ($try in 1..50) { $app.Refresh(); if ($app.MainWindowHandle -ne 0) { break }; Start-Sleep -Milliseconds 100 }
    [void][Top]::SetWindowPos($app.MainWindowHandle, [IntPtr]-1, 0, 0, 0, 0, 0x13)
    # The graphics processor's share, for Auren's own process and for Windows' compositor, which draws the glass.
    $gpu = @{ auren = @(); compositor = @() }
    $at = @()
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $dwm = (Get-Process dwm -ErrorAction SilentlyContinue | Select-Object -First 1).Id
    while (-not $app.HasExited) {
        if ($Tabs) { Start-Sleep 1; continue }
        $read = (Get-Counter '\GPU Engine(*engtype_3D)\Utilization Percentage' -ErrorAction SilentlyContinue).CounterSamples
        $share = { param($id) ($read | Where-Object InstanceName -like "pid_$($id)_*" | Measure-Object CookedValue -Sum).Sum }
        $at += $clock.Elapsed.TotalSeconds
        $gpu.auren += [double](& $share $app.Id)
        $gpu.compositor += [double](& $share $dwm)
    }
    Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
    "== $name"
    Get-Content $env:AUREN_BENCH
    if ($Sleek) {
        # As long after the start as `measure_sleek` rests and then moves the sidebar.
        foreach ($who in 'auren', 'compositor') {
            $mean = { param($from, $to) (0..($at.Count - 1) | Where-Object { $at[$_] -gt $from -and $at[$_] -lt $to } | ForEach-Object { $gpu[$who][$_] } | Measure-Object -Average).Average }
            '{0}: graphics processor {1:n2}% with the sidebar hidden, {2:n2}% while it comes and goes' -f $who, (& $mean 27 53), (& $mean 58 92)
        }
    }
    elseif (-not $Tabs -and $gpu.auren.Count -gt 40) {
        # The last 25 readings are the rest at the end; the 20 before the pause are the sidebar moving.
        foreach ($who in 'auren', 'compositor') {
            $all = $gpu[$who]
            $busy = ($all[-62..-43] | Measure-Object -Average).Average
            $idle = ($all[-26..-2] | Measure-Object -Average).Average
            '{0}: graphics processor {1:n2}% while the sidebar moves, {2:n2}% at rest' -f $who, $busy, $idle
        }
    }
}
$env:AUREN_DATA = $env:AUREN_BENCH = $env:AUREN_BENCH_TABS = $env:AUREN_BENCH_SOLID = $env:AUREN_BENCH_SLEEK = $null
