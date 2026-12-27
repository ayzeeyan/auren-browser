# Makes a portable folder and zip of the release build, with the licences of everything linked in.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
& "$PSScriptRoot\build.ps1"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$out = Join-Path $root 'artifacts\package'
$folder = Join-Path $out 'Auren'
if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
New-Item -ItemType Directory -Force $folder, "$folder\brand" | Out-Null
Copy-Item 'target\release\auren.exe' $folder
Copy-Item 'brand\*.svg', 'brand\png' "$folder\brand" -Recurse
Copy-Item 'scripts\install.ps1' $folder
Copy-Item 'docs\SHIELD.md' "$folder\SHIELD.txt"

$text = [Text.StringBuilder]::new()
$metadata = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
$used = @{}
$metadata.resolve.nodes | ForEach-Object { $used[$_.id] = $true }
$bare = @()
foreach ($package in $metadata.packages | Where-Object { $used[$_.id] -and $_.source } | Sort-Object name) {
    [void]$text.AppendLine(('=' * 80)).AppendLine("$($package.name) $($package.version)  $($package.license)")
    if ($package.repository) { [void]$text.AppendLine($package.repository) }
    # The Mozilla Public License asks that people are told where the source is.
    if ($package.license -like '*MPL*') { [void]$text.AppendLine("Unchanged source: https://crates.io/crates/$($package.name)/$($package.version)") }
    $here = Split-Path $package.manifest_path
    $files = @(Get-ChildItem $here -File | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE)' })
    # A crate inside a larger repository often keeps its licence at the top.
    for ($up = Split-Path $here; -not $files -and $up -like '*\git\checkouts\*\*'; $up = Split-Path $up) {
        $files = @(Get-ChildItem $up -File | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE)' })
    }
    if (-not $files -and $package.name -like 'webview2-com*') { $files = @(Get-Item "$root\licenses\webview2-rs.txt") }
    if (-not $files) { $bare += $package.name }
    foreach ($file in $files) { [void]$text.AppendLine().AppendLine([IO.File]::ReadAllText($file.FullName)) }
}
[void]$text.AppendLine(('=' * 80)).AppendLine('Microsoft WebView2 SDK (loader)').AppendLine()
[void]$text.AppendLine([IO.File]::ReadAllText("$root\licenses\WebView2-SDK.txt"))
[void]$text.AppendLine(('=' * 80) + "`nInter (font)")
[void]$text.AppendLine([IO.File]::ReadAllText("$root\licenses\Inter-OFL.txt"))
[IO.File]::WriteAllText("$folder\THIRD-PARTY-LICENSES.txt", $text.ToString())
if ($bare) { Write-Warning "No licence file in: $($bare -join ', '). Their licence names are listed." }

$version = ($metadata.packages | Where-Object name -eq 'auren-app').version
$commit = git rev-parse --short HEAD
[IO.File]::WriteAllText("$folder\README.txt", @"
Auren $version ($commit), a browser in development.

START
  Unzip the folder anywhere and run auren.exe. Nothing is installed that way.
  To install it for your account, with an entry in Start and in Windows' list of browsers:
    powershell -ExecutionPolicy Bypass -File install.ps1
  It never makes itself the default browser; that is yours to choose in Windows' settings.
  This build is not signed, so Windows may ask before starting it.

NEEDS
  Windows 11 on a 64-bit Intel or AMD processor, with the Microsoft Edge WebView2 Runtime. It
  comes with Windows 11. Without it Auren opens, but cannot show web pages.
  Windows 10 with the runtime may work; it has not been tried.

YOUR DATA
  Kept in %LOCALAPPDATA%\Auren Dev, apart from other browsers. Delete that folder to remove it.
  To keep it elsewhere, set the environment variable AUREN_DATA to a folder before starting.

AUREN SHIELD
  Keeps many advertisements and trackers from loading, not all. Two short lists of Auren's own
  come with it. EasyList, EasyPrivacy and Fanboy's Annoyances are fetched from easylist.to only
  when you turn them on, under Settings, Auren Shield.
  SHIELD.txt says what it can and cannot block.

KNOWN LIMITS
  No extensions, no password manager and no updates of its own: get a new copy by hand.
  Touch, pen, screen readers, several displays and calls with a camera have not been tested.
  Do not make this your only browser yet.

LICENCES
  See THIRD-PARTY-LICENSES.txt, which also says where the source of the MPL crates is. The WebView2 Runtime is Microsoft's and is not included.
"@)
$zip = Join-Path $out "Auren-$(($version -split '\.')[0..1] -join '.')-Fluid-portable.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive $folder $zip
Get-ChildItem $folder, $zip | ForEach-Object { '{0}  {1:N1} MB' -f $_.FullName, ($_.Length / 1MB) }