# Builds the Umber Windows installer: dist\Umber-Setup-<version>.exe
#
#   powershell -ExecutionPolicy Bypass -File installer\build.ps1
#   powershell -ExecutionPolicy Bypass -File installer\build.ps1 -SkipBuild   # reuse target\release\umber.exe
#
# Needs Rust and Inno Setup 6 (winget install JRSoftware.InnoSetup).

param([switch]$SkipBuild)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$images = Join-Path $root 'target\installer'

$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
Write-Host "Umber $version"

if (-not $SkipBuild) {
    Push-Location $root
    try {
        cargo build -p umber --release
        if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
    } finally { Pop-Location }
}
$exe = Join-Path $root 'target\release\umber.exe'
if (-not (Test-Path $exe)) { throw "$exe not found; build it first" }

# Wizard images (BMP, generated so no binaries are kept in the repo): a
# portrait crop of the splash image for the side panel, and the app icon.
Add-Type -AssemblyName System.Drawing
New-Item -ItemType Directory -Force $images | Out-Null

function Save-Bmp([int]$w, [int]$h, [string]$path, [scriptblock]$draw) {
    $bmp = New-Object System.Drawing.Bitmap $w, $h, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = 'HighQualityBicubic'; $g.PixelOffsetMode = 'HighQuality'; $g.SmoothingMode = 'HighQuality'
    & $draw $g $w $h
    $g.Dispose()
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Bmp); $bmp.Dispose()
}

$splash = [System.Drawing.Image]::FromFile((Join-Path $root 'design\brand\splash-source.jpg'))
$icon = [System.Drawing.Image]::FromFile((Join-Path $root 'apps\umber\assets\icon.png'))
try {
    $side = @(); $small = @()
    foreach ($scale in 100, 150, 200) {
        $w = [int](164 * $scale / 100); $h = [int](314 * $scale / 100)
        # Crop a portrait strip centred on the moon (which sits at ~50% x, ~57% y).
        $cropH = $splash.Height; $cropW = [int]($cropH * 164 / 314)
        $srcRect = New-Object System.Drawing.Rectangle ([int]($splash.Width / 2 - $cropW / 2)), 0, $cropW, $cropH
        $p = Join-Path $images "wizard-$scale.bmp"
        Save-Bmp $w $h $p { param($g, $w, $h) $g.DrawImage($splash, (New-Object System.Drawing.Rectangle 0, 0, $w, $h), $srcRect, 'Pixel') }
        $side += $p

        $s = [int](55 * $scale / 100)
        $p = Join-Path $images "wizard-small-$scale.bmp"
        Save-Bmp $s $s $p { param($g, $w, $h) $g.Clear([System.Drawing.Color]::White); $g.DrawImage($icon, 0, 0, $w, $h) }
        $small += $p
    }
} finally { $splash.Dispose(); $icon.Dispose() }

$iscc = @(
    (Get-Command iscc -ErrorAction SilentlyContinue).Source,
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 not found. Install it with: winget install JRSoftware.InnoSetup' }

& $iscc /Q "/DAppVersion=$version" "/DSourceDir=$(Split-Path $exe)" "/DWizardImages=$($side -join ',')" "/DWizardSmallImages=$($small -join ',')" (Join-Path $PSScriptRoot 'umber.iss')
if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed' }
$out = Join-Path $root "dist\Umber-Setup-$version.exe"
Write-Host "Built $out ($([math]::Round((Get-Item $out).Length / 1MB, 1)) MB)"
