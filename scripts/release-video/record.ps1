# Films the clips of the trailer: the real release build, throwaway profiles and pages served on this PC (site.mjs).
# It moves the real pointer for about two minutes, so leave the mouse alone. Needs Node, ffmpeg and a screen of 1920 x 1080 or more
# at 150%, since the places pressed are pixels.
#
#   .\scripts\build.ps1 ; .\scripts\release-video\record.ps1 [-Only order]
param([string]$Only)
$ErrorActionPreference = 'Stop'
$root = Split-Path (Split-Path $PSScriptRoot)
$drive = Join-Path $root 'scripts\drive.ps1'
$made = Join-Path $root 'artifacts\drive'
$clips = Join-Path $root 'artifacts\release-video\clips'
New-Item -ItemType Directory -Force $clips | Out-Null
$ready = 'place:1920,1080 front'
$takes = @(
    @('sleek', 'sleek', "$ready point:1180,700 rest:1500 film rest:900 glide:0,600,800 rest:1300 glide:1180,700,900 rest:1500 cut"),
    # The page that goes beside the other is opened first, so that the film shows moving and not loading.
    @('order', 'wide', "$ready ctrl:7 rest:1200 ctrl:4 point:700,760 rest:1500 film rest:500 glide:150,526,500 hold:150,526,150,530 glide:150,478,700 rest:250 letgo rest:500 glide:150,581,350 hold:150,581,160,581 glide:1700,600,900 rest:350 letgo rest:2000 cut"),
    @('shield', 'paper', "$ready point:1150,870 rest:1500 film rest:700 glide:320,92,800 press rest:3000 cut"),
    @('peek', 'paper', "$ready point:1150,870 rest:1500 film rest:500 glide:1158,480,600 shiftclick:1158,480 rest:2400 esc rest:500 shift:A rest:1800 esc rest:600 cut")
)
$site = Start-Process node "`"$PSScriptRoot\site.mjs`" 80" -PassThru -WindowStyle Hidden
try {
    Start-Sleep 1
    # Visits every page once for its icon.
    & $drive -Name rv-icons -Release -Pause 1 -Session "$PSScriptRoot\sessions\wide.json" -Steps ((1..7 | ForEach-Object { "ctrl:$_" }) -join ' ')
    foreach ($take in $takes | Where-Object { -not $Only -or $_[0] -eq $Only }) {
        & $drive -Name "rv-$($take[0])" -Release -Session "$PSScriptRoot\sessions\$($take[1]).json" -Icons "$made\rv-icons-icons.bin" -Steps $take[2]
        Move-Item "$made\rv-$($take[0]).mp4" "$clips\$($take[0]).mp4" -Force
    }
}
finally { Stop-Process -Id $site.Id -ErrorAction SilentlyContinue }
