# Compiles the Windows installer with Inno Setup 6.
#
#   ./installer/build-installer.ps1 -Version 0.2.0
#   ./installer/build-installer.ps1 -Version 0.0.0 -ExeDir ..\target\debug   # quick check
#
# Finds ISCC.exe on PATH or in the usual install folders; on a CI runner without
# Inno Setup it installs it with Chocolatey. Prints the path of the setup file.
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$ExeDir = "..\target\release"
)
$ErrorActionPreference = 'Stop'

function Find-Iscc {
    $cmd = Get-Command iscc -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    foreach ($dir in @("${env:ProgramFiles(x86)}", "$env:ProgramFiles", "$env:LOCALAPPDATA\Programs")) {
        $p = Join-Path $dir 'Inno Setup 6\ISCC.exe'
        if (Test-Path $p) { return $p }
    }
    return $null
}

$iscc = Find-Iscc
if (-not $iscc -and $env:CI) {
    choco install innosetup -y --no-progress | Out-Host
    $iscc = Find-Iscc
}
if (-not $iscc) { throw 'Inno Setup 6 (ISCC.exe) not found. Install it from https://jrsoftware.org/isinfo.php' }

$Version = $Version.TrimStart('v')
$script = Join-Path $PSScriptRoot 'better-photoprint.iss'
& $iscc "/DAppVersion=$Version" "/DExeDir=$ExeDir" $script | Out-Host
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }

$setup = Join-Path $PSScriptRoot "..\dist\BetterPhotoPrint-Setup-$Version.exe"
if (-not (Test-Path $setup)) { throw "Setup file not found: $setup" }
(Resolve-Path $setup).Path
