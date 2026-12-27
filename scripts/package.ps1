# Makes a portable folder and zip of the release build, with the licences of everything linked in.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
& "$PSScriptRoot\build.ps1"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$out = Join-Path $root 'artifacts\package'
$folder = Join-Path $out 'Auren'
if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
New-Item -ItemType Directory -Force $folder | Out-Null
Copy-Item 'target\release\auren.exe' $folder

$text = [Text.StringBuilder]::new()
$metadata = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
$used = @{}
$metadata.resolve.nodes | ForEach-Object { $used[$_.id] = $true }
$bare = @()
foreach ($package in $metadata.packages | Where-Object { $used[$_.id] -and $_.source } | Sort-Object name) {
    [void]$text.AppendLine(('=' * 80)).AppendLine("$($package.name) $($package.version)  $($package.license)")
    if ($package.repository) { [void]$text.AppendLine($package.repository) }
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

[IO.File]::WriteAllText("$folder\README.txt", @'
Auren, a browser in development. Run auren.exe; nothing is installed.

It needs Windows 11, or Windows 10 with the Microsoft Edge WebView2 Runtime.
Your data is kept in %LOCALAPPDATA%\Auren Dev. Delete that folder to remove it.
This build is not signed, so Windows may ask before starting it.
'@)
$zip = Join-Path $out 'Auren-portable.zip'
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive $folder $zip
Get-ChildItem $folder, $zip | ForEach-Object { '{0}  {1:N1} MB' -f $_.FullName, ($_.Length / 1MB) }
