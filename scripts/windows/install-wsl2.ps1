# LiWD - install WSL 2 for the user (Phase 2, product requirement)
#
# Direct use (PowerShell as administrator, on Windows 11):
#   .\install-wsl2.ps1
# Use from the app: the Rust backend calls this script elevated once, when
# the user taps "Install WSL 2". It relaunches itself with UAC if needed,
# installs with `wsl --install --no-distribution` (no Store distribution:
# the LiWD distribution comes from our rootfs via `wsl --import`), writes
# the pending marker, and - only with -RebootWhenDone - restarts the machine.
#
# Marker: %LOCALAPPDATA%\LiWD\wsl-install-pending.json
# When the app reopens after the reboot, the backend reads the marker, runs
# detection (wsl_detect.rs), and continues installation where it left off.
#
# Parameters:
#   -RebootWhenDone  Restart Windows when finished (the app passes this flag
#                    after the user confirms the reboot in the UI).

param(
    [switch]$RebootWhenDone
)

$ErrorActionPreference = 'Stop'
$MarkerDir  = Join-Path $env:LOCALAPPDATA 'LiWD'
$MarkerFile = Join-Path $MarkerDir 'wsl-install-pending.json'

function Test-Admin {
    $principal = New-Object Security.Principal.WindowsPrincipal(
        [Security.Principal.WindowsIdentity]::GetCurrent())
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Save-Marker([string]$Step) {
    New-Item -ItemType Directory -Force -Path $MarkerDir | Out-Null
    @{
        step      = $Step
        updatedAt = (Get-Date -Format o)
        product   = 'LiWD'
    } | ConvertTo-Json | Set-Content -Encoding UTF8 -Path $MarkerFile
}

# --- no administrator privileges: relaunch elevated (UAC) --------------------
if (-not (Test-Admin)) {
    $argList = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"")
    if ($RebootWhenDone) { $argList += '-RebootWhenDone' }
    Write-Host 'Requesting elevation (UAC) to install WSL 2...'
    $proc = Start-Process powershell.exe -Verb RunAs -ArgumentList ($argList -join ' ') -Wait -PassThru
    exit $proc.ExitCode
}

# --- is WSL 2 already working? then install nothing --------------------------
# (ErrorActionPreference goes back to Continue only here: with 'Stop', the
#  wsl.exe error text on stderr would end the script before we can look at
#  the exit code.)
$prevEAP = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
$status = & wsl.exe --status 2>&1 | Out-String
$ErrorActionPreference = $prevEAP
if ($LASTEXITCODE -eq 0 -and $status -match '(Default Version|Vers.o padr.o):\s*2') {
    Write-Host 'WSL 2 is already installed and set as the default. Nothing to do.'
    exit 0
}

Write-Host 'Installing WSL 2 (no distribution)...'
Save-Marker 'installing-wsl'
& wsl.exe --install --no-distribution
$code = $LASTEXITCODE

if ($code -ne 0) {
    Write-Warning "wsl --install finished with code $code."
    Write-Host 'If the error is 0x80370102, virtualization is disabled in the BIOS'
    Write-Host '(Intel VT-x / AMD-V), or the VM does not expose nested virtualization.'
    Write-Host 'Enable it and try again - no command can work around that.'
    exit $code
}

Save-Marker 'reboot-pending'
Write-Host ''
Write-Host 'WSL 2 installed. Windows still needs to restart to finish.'
Write-Host "Marker written to $MarkerFile - LiWD continues on its own when reopened."

if ($RebootWhenDone) {
    Write-Host 'Restarting in 10 seconds (close whatever you need to)...'
    Start-Sleep -Seconds 10
    Restart-Computer -Force
} else {
    Write-Host 'Restart from the Start menu and open LiWD again.'
}
