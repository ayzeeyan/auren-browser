# Installs Auren for this Windows account only: no administrator, no service, nothing outside your own settings.
#
#   install.ps1                 installs, or brings an installed copy up to date
#   install.ps1 -Uninstall      removes it again; your tabs, bookmarks and sign-ins stay
#   -WhatIf with either         says what would be done, and changes nothing
#
# Afterwards Auren is in Start and in Installed apps, and Windows offers it as a browser. Making it the default is
# your own choice in Windows' settings; no program can or should do that for you.
[CmdletBinding(SupportsShouldProcess)]
param(
    [string]$From,        # the folder with auren.exe; the one of this script if not given
    [switch]$Uninstall
)
$ErrorActionPreference = 'Stop'
$to = Join-Path $env:LOCALAPPDATA 'Programs\Auren'
$exe = Join-Path $to 'auren.exe'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Auren.lnk'
$classes = 'HKCU:\Software\Classes'
$client = 'HKCU:\Software\Clients\StartMenuInternet\Auren'
$registered = 'HKCU:\Software\RegisteredApplications'
$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Auren'
$path = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\App Paths\auren.exe'
$kinds = '.htm', '.html', '.xhtml', '.pdf', '.svg'

function Set-Key([string]$Key, [hashtable]$Values) {
    if (-not (Test-Path $Key)) { New-Item -Path $Key -Force | Out-Null }
    foreach ($name in $Values.Keys) {
        $kind = if ($Values[$name] -is [int]) { 'DWord' } else { 'String' }
        New-ItemProperty -Path $Key -Name $(if ($name) { $name } else { '(default)' }) -Value $Values[$name] -PropertyType $kind -Force | Out-Null
    }
}

function Send-Change {
    if ($WhatIfPreference) { return }
    Add-Type -Namespace Auren -Name Native -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int what, uint flags, IntPtr a, IntPtr b);'
    [Auren.Native]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
}

if ($Uninstall) {
    if (Get-Process auren -ErrorAction SilentlyContinue | Where-Object Path -eq $exe) { throw 'Close Auren first.' }
    foreach ($key in "$classes\AurenHTML", "$classes\AurenURL", $client, $entry, $path) {
        if (Test-Path $key) { Remove-Item $key -Recurse -Force }
    }
    Remove-ItemProperty $registered -Name Auren -ErrorAction SilentlyContinue
    foreach ($kind in $kinds) { Remove-ItemProperty "$classes\$kind\OpenWithProgids" -Name AurenHTML -ErrorAction SilentlyContinue }
    if (Test-Path $link) { Remove-Item $link }
    if (Test-Path $to) { Remove-Item $to -Recurse -Force }
    Send-Change
    if ($WhatIfPreference) { return 'Nothing was changed.' }
    "Auren is removed. Your data is still in $env:LOCALAPPDATA\Auren Dev."
    return
}

if (-not $From) { $From = $PSScriptRoot }
if (-not (Test-Path (Join-Path $From 'auren.exe'))) { throw "There is no auren.exe in $From." }
New-Item -ItemType Directory -Force $to | Out-Null
Get-ChildItem $to -Filter 'auren.old-*.exe' | Remove-Item -Force -ErrorAction SilentlyContinue
# A running copy cannot be overwritten, but it can be renamed. It goes on until it is closed.
if (Test-Path $exe) { Rename-Item $exe "auren.old-$([DateTime]::Now.Ticks).exe" }
Copy-Item (Join-Path $From 'auren.exe') $exe
foreach ($name in 'README.txt', 'LICENSE.txt', 'SHIELD.txt', 'THIRD-PARTY-LICENSES.txt') {
    if (Test-Path (Join-Path $From $name)) { Copy-Item (Join-Path $From $name) $to -Force }
}
Copy-Item $PSCommandPath (Join-Path $to 'install.ps1') -Force
Get-ChildItem $to -Filter 'auren.old-*.exe' | Remove-Item -Force -ErrorAction SilentlyContinue

$version = (Get-Item (Join-Path $From 'auren.exe')).VersionInfo.ProductVersion
$size = if (Test-Path $to) { [int]((Get-ChildItem $to -File | Measure-Object Length -Sum).Sum / 1KB) } else { 0 }
$icon = "$exe,0"
$open = "`"$exe`" `"%1`""
Set-Key "$classes\AurenHTML" @{ '' = 'Auren Document' }
Set-Key "$classes\AurenURL" @{ '' = 'Auren Link'; 'URL Protocol' = '' }
foreach ($class in 'AurenHTML', 'AurenURL') {
    Set-Key "$classes\$class\DefaultIcon" @{ '' = $icon }
    Set-Key "$classes\$class\shell\open\command" @{ '' = $open }
    Set-Key "$classes\$class\Application" @{ ApplicationName = 'Auren'; ApplicationIcon = $icon; ApplicationDescription = 'A web browser' }
}
Set-Key $client @{ '' = 'Auren' }
Set-Key "$client\DefaultIcon" @{ '' = $icon }
Set-Key "$client\shell\open\command" @{ '' = "`"$exe`"" }
Set-Key "$client\Capabilities" @{ ApplicationName = 'Auren'; ApplicationIcon = $icon; ApplicationDescription = 'A small web browser' }
Set-Key "$client\Capabilities\StartMenu" @{ StartMenuInternet = 'Auren' }
Set-Key "$client\Capabilities\URLAssociations" @{ http = 'AurenURL'; https = 'AurenURL' }
$files = @{}
foreach ($kind in $kinds) {
    $files[$kind] = 'AurenHTML'
    Set-Key "$classes\$kind\OpenWithProgids" @{ AurenHTML = '' }
}
Set-Key "$client\Capabilities\FileAssociations" $files
Set-Key $registered @{ Auren = 'Software\Clients\StartMenuInternet\Auren\Capabilities' }
Set-Key $path @{ '' = $exe; Path = $to }
Set-Key $entry @{
    DisplayName     = 'Auren'
    DisplayVersion  = $version
    DisplayIcon     = $icon
    Publisher       = 'Auren (not signed)'
    InstallLocation = $to
    EstimatedSize   = $size
    UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$to\install.ps1`" -Uninstall"
    NoModify        = 1
    NoRepair        = 1
}
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($link)
$shortcut.TargetPath = $exe
$shortcut.WorkingDirectory = $to
$shortcut.IconLocation = $icon
$shortcut.Description = 'Auren, a web browser'
if ($WhatIfPreference) { return "Nothing was changed. Auren $version would be installed in $to." }
$shortcut.Save()
Send-Change
"Auren $version is installed in $to."
'To make it your browser: Settings, Apps, Default apps, Auren, Set default.'
