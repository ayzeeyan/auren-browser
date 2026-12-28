# Makes a portable folder and zip of the release build, with the licences of everything linked in and checksums.
# Stops if the versions do not agree, a licence is missing or the executable names somebody's home folder.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$version = ($metadata.packages | Where-Object name -eq 'auren-app').version
if (-not (Select-String -Path CHANGELOG.md -Pattern "^## $([regex]::Escape($version))( |$)" -Quiet)) { throw "CHANGELOG.md has nothing about $version." }
& "$PSScriptRoot\build.ps1"
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$exe = Join-Path $metadata.target_directory 'release\auren.exe'
$says = (Get-Item $exe).VersionInfo.ProductVersion
if ($says -ne $version) { throw "auren.exe says it is $says, Cargo.toml says $version." }
$letters = [Text.Encoding]::GetEncoding(28591).GetString([IO.File]::ReadAllBytes($exe))
if ($letters -match '(?i)[a-z]:[\\/]+users[\\/]') { throw 'auren.exe holds paths of a home folder. Build it with build.ps1.' }

$out = Join-Path $root 'artifacts\package'
$folder = Join-Path $out 'Auren'
if (Test-Path $folder) { Remove-Item -Recurse -Force $folder }
New-Item -ItemType Directory -Force $folder, "$folder\brand" | Out-Null
Copy-Item $exe $folder
Copy-Item 'brand\*.svg', 'brand\png' "$folder\brand" -Recurse
Copy-Item 'scripts\install.ps1' $folder
Copy-Item 'docs\SHIELD.md' "$folder\SHIELD.txt"
Copy-Item 'CHANGELOG.md' "$folder\CHANGELOG.txt"
Copy-Item 'LICENSE' "$folder\LICENSE.txt"
& "$PSScriptRoot\notices.ps1" -Out 'artifacts\package\Auren\THIRD-PARTY-LICENSES.txt'

# Not there in a copy of the source without its history.
$commit = if (Test-Path .git) { "$(git rev-parse --short HEAD)$(if (git status --porcelain) { ' with changes' })" } else { 'from an export' }
$about = [IO.File]::ReadAllText("$PSScriptRoot\package-readme.txt").Replace('{version}', $version).Replace('{commit}', $commit)
[IO.File]::WriteAllText("$folder\README.txt", $about)

# Straight from .NET: the modules with Get-FileHash and Compress-Archive are not found from every shell.
function Get-Sum([string]$Path) {
    $sha = [Security.Cryptography.SHA256]::Create()
    -join ($sha.ComputeHash([IO.File]::ReadAllBytes($Path)) | ForEach-Object { $_.ToString('x2') })
}
$sums = Get-ChildItem $folder -File -Recurse | Sort-Object FullName | ForEach-Object {
    "$(Get-Sum $_.FullName)  $($_.FullName.Substring($folder.Length + 1).Replace('\', '/'))"
}
[IO.File]::WriteAllText("$folder\SHA256SUMS.txt", ($sums -join "`n") + "`n")
$name = "Auren-$version-windows-x64-portable.zip"
$zip = Join-Path $out $name
if (Test-Path $zip) { Remove-Item $zip }
Add-Type -AssemblyName System.IO.Compression.FileSystem
# File by file: Windows PowerShell's own way writes backslashes into the names, which some programs do not unpack.
Add-Type -AssemblyName System.IO.Compression
$archive = [IO.Compression.ZipFile]::Open($zip, 'Create')
try {
    foreach ($file in Get-ChildItem $folder -File -Recurse | Sort-Object FullName) {
        $entry = $file.FullName.Substring($out.Length + 1).Replace('\', '/')
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $entry, 'Optimal')
    }
}
finally { $archive.Dispose() }
[IO.File]::WriteAllText("$zip.sha256", "$(Get-Sum $zip)  $name`n")
Get-ChildItem $folder, $zip | ForEach-Object { '{0}  {1:N1} MB' -f $_.FullName, ($_.Length / 1MB) }
