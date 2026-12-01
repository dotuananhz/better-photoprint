# Packs Better PhotoPrint as an MSIX for the Microsoft Store.
#
#   cargo build --release -p better-photoprint   # with BPP_STORE=1 (hides the in-app update check)
#   ./installer/msix/build-msix.ps1 -Version 0.2.0
#   ./installer/msix/build-msix.ps1 -Version 0.0.0 -ExeDir target\debug   # quick check
#
# The package is not signed: Partner Center signs it when it is submitted to the Store.
# Needs the Windows SDK (makeappx.exe, makepri.exe), which GitHub's windows-latest runner has.
# Writes dist\BetterPhotoPrint-<version>-Store.msix and prints its path.
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$ExeDir = "target\release"
)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')

function Find-SdkTool([string]$name) {
    $cmd = Get-Command $name -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $bin = Join-Path "${env:ProgramFiles(x86)}" 'Windows Kits\10\bin'
    $hit = Get-ChildItem $bin -Directory -Filter '10.*' -ErrorAction SilentlyContinue |
        Sort-Object { [version]$_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName "x64\$name" } |
        Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $hit) { throw "$name not found. Install the Windows 10/11 SDK." }
    return $hit
}
$makeappx = Find-SdkTool 'makeappx.exe'
$makepri = Find-SdkTool 'makepri.exe'

# The Store wants a four-part version whose last part is 0: v0.2.0 -> 0.2.0.0.
$Version = $Version.TrimStart('v')
$parts = @($Version.Split('-')[0].Split('.') | ForEach-Object { [int]$_ })
while ($parts.Count -lt 3) { $parts += 0 }
$msixVersion = "{0}.{1}.{2}.0" -f $parts[0], $parts[1], $parts[2]

# Stage the package contents.
$stage = Join-Path $root 'target\msix-stage'
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Path $stage | Out-Null
$exe = Join-Path $root "$ExeDir\better-photoprint.exe"
if (-not (Test-Path $exe)) { throw "App not built: $exe" }
Copy-Item $exe (Join-Path $stage 'Better PhotoPrint.exe')
Copy-Item (Join-Path $root 'LICENSE.md') $stage
(Get-Content (Join-Path $PSScriptRoot 'AppxManifest.xml') -Raw).Replace('$VERSION$', $msixVersion) |
    Set-Content (Join-Path $stage 'AppxManifest.xml') -Encoding utf8

# Logos, rendered from the app's own logo code.
Push-Location $root
try {
    cargo run -q -p bpp-ui --example export_msix_assets -- (Join-Path $stage 'Assets')
    if ($LASTEXITCODE -ne 0) { throw "export_msix_assets failed with exit code $LASTEXITCODE" }
} finally { Pop-Location }

# Index the scale/targetsize logo variants into resources.pri.
$priConfig = Join-Path $root 'target\msix-priconfig.xml'
& $makepri createconfig /cf $priConfig /dq vi-VN /pv 10.0.0 /o | Out-Host
if ($LASTEXITCODE -ne 0) { throw "makepri createconfig failed with exit code $LASTEXITCODE" }
# The default config splits scale variants into resources.scale-*.pri for resource packs,
# which only a bundle has: drop <packaging> so one resources.pri holds every variant.
$cfg = [xml](Get-Content $priConfig -Raw)
$pkg = $cfg.resources.SelectSingleNode('packaging')
if ($pkg) { [void]$cfg.resources.RemoveChild($pkg) }
$cfg.Save($priConfig)
& $makepri new /pr $stage /cf $priConfig /mn (Join-Path $stage 'AppxManifest.xml') /of (Join-Path $stage 'resources.pri') /o | Out-Host
if ($LASTEXITCODE -ne 0) { throw "makepri new failed with exit code $LASTEXITCODE" }

$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Path $dist -Force | Out-Null
$msix = Join-Path $dist "BetterPhotoPrint-$Version-Store.msix"
& $makeappx pack /d $stage /p $msix /o | Out-Host
if ($LASTEXITCODE -ne 0) { throw "makeappx failed with exit code $LASTEXITCODE" }
(Resolve-Path $msix).Path
