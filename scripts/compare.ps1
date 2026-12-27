# Weighs a whole browser from outside: every process it starts, with the same page in every tab.
#
#   .\scripts\compare.ps1 -Browser auren,edge,chrome,firefox,zen -Tabs 1,15
#   .\scripts\compare.ps1 -Browser auren -Session some-session.json
#
#   .\scripts\compare.ps1 -Browser auren,edge,zen -Tabs 1,15 -Warm -Visit -Runs 3
#
# -Warm starts each browser once on its empty profile first, so that setting it up is not weighed.
# -Visit goes to every tab, with the same delay, so that every browser has loaded and shown them all.
# Only browsers already installed are used, each with an empty temporary profile that is deleted
# afterwards. Personal profiles are never opened. A browser that is already running is skipped.
# Auren opens its tabs as a restored session, which loads only the one in front unless -Visit is given.
param(
    [string[]]$Browser = @('auren'),
    [int[]]$Tabs = @(1),
    [string]$Session,
    [int]$Settle = 30,  # seconds before weighing
    [int]$Runs = 1,
    [switch]$Warm,
    [switch]$Visit
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$page = ([Uri](Join-Path $root 'crates\auren-platform\fixtures\one.html')).AbsoluteUri
$paths = @{
    auren = Join-Path $root 'target\release\auren.exe'
    edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
    chrome = "$env:ProgramFiles\Google\Chrome\Application\chrome.exe"
    firefox = "$env:ProgramFiles\Mozilla Firefox\firefox.exe"
    zen = "$env:ProgramFiles\Zen Browser\zen.exe"
}
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Win {
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool AttachThreadInput(uint from, uint to, bool on);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, IntPtr extra);

    /// Ctrl and Page Down, the next tab in every browser here, and only if the window is the one in use.
    public static bool NextTab(IntPtr window) {
        if (GetForegroundWindow() != window) {
            uint process, mine = GetCurrentThreadId(), theirs = GetWindowThreadProcessId(GetForegroundWindow(), out process);
            AttachThreadInput(mine, theirs, true); SetForegroundWindow(window); AttachThreadInput(mine, theirs, false);
            System.Threading.Thread.Sleep(300);
            if (GetForegroundWindow() != window) { return false; }
        }
        keybd_event(0x11, 0, 0, IntPtr.Zero); keybd_event(0x22, 0, 1, IntPtr.Zero);
        keybd_event(0x22, 0, 3, IntPtr.Zero); keybd_event(0x11, 0, 2, IntPtr.Zero);
        return true;
    }
}
'@
# Everything the browser started: by parent, and by the temporary profile named on the command line.
function Tree([int]$first, [string]$data) {
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CommandLine
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    [void]$ids.Add($first)
    do {
        $before = $ids.Count
        foreach ($p in $all) {
            if ($p.ProcessId -ne $PID -and ($ids.Contains([int]$p.ParentProcessId) -or "$($p.CommandLine)".Contains($data))) {
                [void]$ids.Add([int]$p.ProcessId)
            }
        }
    } while ($ids.Count -ne $before)
    Get-Process -Id @($ids) -ErrorAction SilentlyContinue
}
function Weigh([int]$first, [string]$data) {
    $start = Tree $first $data
    $cpu = @{}; foreach ($p in $start) { $cpu[$p.Id] = $p.TotalProcessorTime.TotalSeconds }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep 15
    $end = @(Tree $first $data)
    $used = 0; foreach ($p in $end) { if ($cpu.ContainsKey($p.Id)) { $used += $p.TotalProcessorTime.TotalSeconds - $cpu[$p.Id] } }
    [pscustomobject]@{
        Processes = $end.Count
        PrivateMB = [math]::Round(($end | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB)
        CpuPercent = [math]::Round(100 * $used / $clock.Elapsed.TotalSeconds, 2)
    }
}
foreach ($run in 1..$Runs) { foreach ($name in $Browser) {
    $exe = $paths[$name]
    if (-not $exe -or -not (Test-Path $exe)) { "${name}: not installed"; continue }
    $process = [IO.Path]::GetFileNameWithoutExtension($exe)
    if (Get-Process $process -ErrorAction SilentlyContinue) { "${name}: already running, left alone"; continue }
    foreach ($count in $(if ($Session) { 0 } else { $Tabs })) {
        $data = Join-Path $env:TEMP "auren-compare-$PID-$name-$count"
        New-Item -ItemType Directory -Force $data | Out-Null
        $urls = @($page) * $count
        switch ($name) {
            'auren' {
                if ($Session) { Copy-Item $Session "$data\session.json" }
                else {
                    $list = @($urls | ForEach-Object { @{ url = $_ } })
                    $json = @{ version = 1; active = 0; workspaces = @(@{ name = 'Personal'; active = 0; tabs = $list }) } | ConvertTo-Json -Depth 5
                    [IO.File]::WriteAllText("$data\session.json", $json)
                }
                $arguments = $null
            }
            { $_ -in 'edge', 'chrome' } {
                $arguments = @("--user-data-dir=`"$data`"", '--no-first-run', '--no-default-browser-check') + $urls
            }
            default {
                [IO.File]::WriteAllText("$data\user.js", @'
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("startup.homepage_welcome_url", "");
user_pref("zen.welcome-screen.seen", true);
'@)
                $arguments = @('-no-remote', '-profile', "`"$data`"") + $urls
            }
        }
        $env:AUREN_DATA = $data
        if ($Warm) {
            $first = if ($arguments) { Start-Process $exe $arguments -PassThru } else { Start-Process $exe -PassThru }
            Start-Sleep 30
            Tree $first.Id $data | Where-Object MainWindowHandle -ne 0 | ForEach-Object { [void]$_.CloseMainWindow() }
            Start-Sleep 8
            Tree $first.Id $data | Stop-Process -Force -ErrorAction SilentlyContinue
            Start-Sleep 2
        }
        $app = if ($arguments) { Start-Process $exe $arguments -PassThru } else { Start-Process $exe -PassThru }
        $env:AUREN_DATA = $null
        try {
            if ($Visit) {
                Start-Sleep 12
                $window = (Tree $app.Id $data | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1).MainWindowHandle
                $visited = 0
                foreach ($step in 1..$count) {
                    if ($window -and [Win]::NextTab($window)) { $visited++ }
                    Start-Sleep -Milliseconds 1000
                }
                if ($visited -lt $count) { Write-Warning "${name}: only $visited of $count tabs were visited" }
            }
            Start-Sleep $Settle
            foreach ($state in 'open', 'minimized') {
                if ($state -eq 'minimized') {
                    Tree $app.Id $data | Where-Object MainWindowHandle -ne 0 | ForEach-Object { [void][Win]::ShowWindow($_.MainWindowHandle, 6) }
                    Start-Sleep 15
                }
                $w = Weigh $app.Id $data
                '{0,-8} {1,3} tabs {2,-10} {3,3} processes {4,5} MB private {5,6} % of one core' -f $name, $count, $state, $w.Processes, $w.PrivateMB, $w.CpuPercent
            }
        }
        finally {
            $mine = @(Tree $app.Id $data)
            $mine | Where-Object MainWindowHandle -ne 0 | ForEach-Object { [void]$_.CloseMainWindow() }
            Start-Sleep 5
            # Only what this script started.
            Tree $app.Id $data | Stop-Process -Force -ErrorAction SilentlyContinue
            Start-Sleep 2
            Remove-Item -Recurse -Force $data -ErrorAction SilentlyContinue
        }
    }
} }
