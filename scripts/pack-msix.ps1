# Packs the built LiWD.exe into an unsigned .msix for Partner Center.
# The Store signs the package it publishes; do not sign it here.
# Run on Windows, from the LiWD project root, after a release build:
#   powershell -ExecutionPolicy Bypass -File scripts\pack-msix.ps1
# Requires the Windows SDK (makeappx.exe). Nothing is uploaded by this script.
param(
  [string]$Exe = "src-tauri\target\release\LiWD.exe",
  [string]$Manifest = "src-tauri\windows\AppxManifest.xml",
  [string]$Icons = "src-tauri\icons",
  [string]$Out = "dist-msix"
)
$ErrorActionPreference = "Stop"

if (-not (Test-Path $Exe)) { throw "Release exe not found: $Exe (build first)" }
if (-not (Test-Path $Manifest)) { throw "Manifest not found: $Manifest" }
if ((Get-Content $Manifest -Raw) -match "PLACEHOLDER") {
  throw "Manifest still has PLACEHOLDER identity values. Fill them from Partner Center first."
}

$makeappx = Get-Command makeappx.exe -ErrorAction SilentlyContinue
if (-not $makeappx) {
  $sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Directory -ErrorAction SilentlyContinue |
    Where-Object { $_.Name -match '^10\.' } |
    Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1
  if ($sdk) { $makeappx = Join-Path $sdk.FullName "x64\makeappx.exe" }
}
if (-not $makeappx -or -not (Test-Path $makeappx)) {
  throw "makeappx.exe not found. Install the Windows SDK."
}

$staging = Join-Path $Out "staging"
if (Test-Path $staging) { Remove-Item $staging -Recurse -Force }
New-Item -ItemType Directory -Force -Path "$staging\Assets" | Out-Null
Copy-Item $Exe "$staging\LiWD.exe"
Copy-Item $Manifest "$staging\AppxManifest.xml"
New-Item -ItemType Directory -Force -Path "$staging\scripts\windows" | Out-Null
Copy-Item "scripts\windows\install-wsl2.ps1" "$staging\scripts\windows\install-wsl2.ps1"
foreach ($icon in "StoreLogo.png","Square150x150Logo.png","Square44x44Logo.png") {
  $src = Join-Path $Icons $icon
  if (-not (Test-Path $src)) { throw "Icon not found: $src" }
  Copy-Item $src "$staging\Assets\$icon"
}

$msix = Join-Path $Out "LiWD_0.3.0.0_x64.msix"
& $makeappx pack /d $staging /p $msix /o
if ($LASTEXITCODE -ne 0) { throw "makeappx failed with exit code $LASTEXITCODE" }
Write-Host "Done: $msix (unsigned, ready to upload to Partner Center)"
