# Writes the licence of everything that is linked into auren.exe to one file. Fails if one cannot be found.
param([Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$kept = Join-Path $root 'licenses'
# Packages that come without the text of their licence.
$absent = @{
    'flatbuffers'         = 'Apache-2.0.txt'
    'seahash'             = 'seahash.txt'
    'selectors'           = 'MPL-2.0.txt'
    'webview2-com'        = 'webview2-rs.txt'
    'webview2-com-macros' = 'webview2-rs.txt'
    'webview2-com-sys'    = 'webview2-rs.txt'
}
$notice = '^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE|THIRD_PARTY_NOTICES)|-LICENSE\.txt$'

$list = [Text.StringBuilder]::new()
$order = [Collections.Generic.List[string]]::new()   # each text once, in the order first met
$users = @{}
function Add-Notice([string]$Path, [string]$For) {
    $text = [IO.File]::ReadAllText($Path).Replace("`r`n", "`n").Trim() -replace '(?m)[ \t]+$'
    if (-not $users.ContainsKey($text)) { $users[$text] = [Collections.Generic.List[string]]::new(); $order.Add($text) }
    if (-not $users[$text].Contains($For)) { $users[$text].Add($For) }
}

$metadata = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'cargo metadata failed.' }
$used = @{}
$metadata.resolve.nodes | ForEach-Object { $used[$_.id] = $true }
$missing = @()
foreach ($package in $metadata.packages | Where-Object { $used[$_.id] -and $_.source } | Sort-Object name, version) {
    $name = "$($package.name) $($package.version)"
    $from = if ($package.repository) { $package.repository } else { $package.source -replace '^git\+|[?#].*$' }
    [void]$list.AppendLine("$name  $($package.license)  $from")
    # The Mozilla Public License asks that people are told where the source is.
    if ($package.license -like '*MPL*') { [void]$list.AppendLine("    unchanged source: https://crates.io/crates/$($package.name)/$($package.version)") }
    $here = Split-Path $package.manifest_path
    $files = @(Get-ChildItem $here -File | Where-Object Name -match $notice)
    if ($package.source -like 'git+*') {
        # A crate of a larger repository: what it carries itself, fonts included, and what stands at the top.
        $assets = Join-Path $here 'assets'
        if (Test-Path $assets) { $files += Get-ChildItem $assets -File | Where-Object Name -match $notice }
        $top = Split-Path (Split-Path $here)
        $files += Get-ChildItem $top -File | Where-Object Name -match $notice
    }
    if (-not $files -and $absent[$package.name]) { $files = @(Get-Item (Join-Path $kept $absent[$package.name])) }
    if (-not $files) { $missing += $name }
    foreach ($file in $files) { Add-Notice $file.FullName $name }
}
if ($missing) { throw "No licence text for: $($missing -join ', '). Add it to licenses and to notices.ps1." }

Add-Notice (Join-Path $kept 'WebView2-SDK.txt') 'Microsoft WebView2 SDK (loader)'
Add-Notice (Join-Path $kept 'Inter-OFL.txt') 'Inter (font of the interface and of the wordmark)'
# The list that psl was made from has a licence of its own.
[void]$list.AppendLine('Public Suffix List, inside psl  MPL-2.0  https://publicsuffix.org/list/public_suffix_list.dat')
Add-Notice (Join-Path $kept 'MPL-2.0.txt') 'Public Suffix List'
$library = Join-Path (rustc --print sysroot) 'share\doc\rust'
$rust = "Rust standard library ($((rustc --version) -replace '^rustc (\S+).*', '$1'))"
foreach ($licence in 'MIT', 'Apache-2.0') { Add-Notice (Join-Path $library "licenses\$licence.txt") $rust }
[void]$list.AppendLine("$rust  MIT OR Apache-2.0  https://github.com/rust-lang/rust")

$text = [Text.StringBuilder]::new("What is linked into auren.exe, with its licence. The texts follow, each once.`n`n")
[void]$text.Append($list.ToString().Replace("`r`n", "`n"))
foreach ($entry in $order) { [void]$text.Append("`n$('=' * 80)`n$($users[$entry] -join ', ')`n$('-' * 80)`n`n$entry`n") }
[IO.File]::WriteAllText([IO.Path]::GetFullPath((Join-Path $root $Out)), $text.ToString())
"$($metadata.packages.Where({ $used[$_.id] -and $_.source }).Count) packages, $($order.Count) texts: $Out"
