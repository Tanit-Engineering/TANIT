<#
.SYNOPSIS
  Make tanit-<version>-windows-<arch>.msix from the staged binaries (x64 and arm64 only).
.DESCRIPTION
  Run after package.ps1. Needs the Windows SDK's makeappx.exe (present on GitHub's Windows runners).
  TANIT_VERSION and TANIT_MSIX_VERSION (four numeric parts, the last 0) must be set.

  Signing: Windows installs only signed MSIX packages. With MSIX_PFX_BASE64 and MSIX_PFX_PASSWORD
  set, the package is signed with that certificate, whose subject must equal MSIX_PUBLISHER
  (default 'CN=TANIT Engineering'). Without them the package is built UNSIGNED: it validates but
  cannot be installed until it is signed (or installed with a sideloading test certificate).
.EXAMPLE
  pwsh packaging/windows/msix.ps1 -Arch x64
#>
param([Parameter(Mandatory)][ValidateSet('x64', 'arm64')] [string] $Arch)
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
foreach ($v in 'TANIT_VERSION', 'TANIT_MSIX_VERSION') { if (-not (Get-Item "env:$v" -ErrorAction SilentlyContinue)) { throw "$v is not set" } }
if ($env:TANIT_MSIX_VERSION -notmatch '^\d+\.\d+\.\d+\.0$') { throw "TANIT_MSIX_VERSION must be a.b.c.0, got $($env:TANIT_MSIX_VERSION)" }
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root 'target' }
$Stage = Join-Path $TargetDir "windows-package\$Arch"
$Dist = if ($env:DIST) { $env:DIST } else { Join-Path $Root 'dist\release' }
$Publisher = if ($env:MSIX_PUBLISHER) { $env:MSIX_PUBLISHER } else { 'CN=TANIT Engineering' }
New-Item -ItemType Directory -Force -Path $Dist | Out-Null
if (-not (Test-Path (Join-Path $Stage 'tanit.exe'))) { throw "no staged build in $Stage; run package.ps1 -Arch $Arch first" }

$kit = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" -ErrorAction SilentlyContinue | Sort-Object FullName | Select-Object -Last 1
if (-not $kit) { throw 'makeappx.exe (Windows SDK) not found' }
$signtool = Join-Path $kit.Directory.FullName 'signtool.exe'

# ---- layout ------------------------------------------------------------------------------------
$Layout = Join-Path $TargetDir "msix-layout\$Arch"
Remove-Item -Recurse -Force $Layout -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path (Join-Path $Layout 'Assets') | Out-Null
Copy-Item (Join-Path $Stage 'tanit.exe'), (Join-Path $Stage 'tanit-cli.exe') $Layout
foreach ($f in 'LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'THIRD-PARTY-LICENSES.txt') { Copy-Item (Join-Path $Stage $f) $Layout }

# Tile and store logos, scaled from the 512 px application icon.
Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Image]::FromFile((Join-Path $Root 'assets/icons/app/linux/exports/hicolor/512x512/apps/tn.tanitengineering.tanit.png'))
function Save-Logo([string] $Name, [int] $W, [int] $H) {
  $bmp = New-Object System.Drawing.Bitmap $W, $H
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g.Clear([System.Drawing.Color]::Transparent)
  $s = [Math]::Min($W, $H)
  $g.DrawImage($src, [int](($W - $s) / 2), [int](($H - $s) / 2), $s, $s)
  $g.Dispose()
  $bmp.Save((Join-Path $Layout "Assets\$Name"), [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
}
Save-Logo 'StoreLogo.png' 50 50
Save-Logo 'Square44x44Logo.png' 44 44
Save-Logo 'Square150x150Logo.png' 150 150
Save-Logo 'Wide310x150Logo.png' 310 150
$src.Dispose()

$manifest = @"
<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
         xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10"
         xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
         IgnorableNamespaces="uap rescap">
  <Identity Name="TanitEngineering.TANIT" Publisher="$Publisher" Version="$($env:TANIT_MSIX_VERSION)" ProcessorArchitecture="$Arch" />
  <Properties>
    <DisplayName>TANIT</DisplayName>
    <PublisherDisplayName>TANIT Engineering</PublisherDisplayName>
    <Logo>Assets\StoreLogo.png</Logo>
    <Description>TANIT: the unified engineering suite (CAD, SIM, PCB, CAM, DATA, VC).</Description>
  </Properties>
  <Dependencies>
    <TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.17763.0" MaxVersionTested="10.0.26100.0" />
  </Dependencies>
  <Resources><Resource Language="en-us" /></Resources>
  <Applications>
    <Application Id="TANIT" Executable="tanit.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="TANIT" Description="TANIT engineering suite"
        BackgroundColor="transparent" Square150x150Logo="Assets\Square150x150Logo.png" Square44x44Logo="Assets\Square44x44Logo.png">
        <uap:DefaultTile Wide310x150Logo="Assets\Wide310x150Logo.png" />
      </uap:VisualElements>
    </Application>
  </Applications>
  <Capabilities>
    <rescap:Capability Name="runFullTrust" />
  </Capabilities>
</Package>
"@
Set-Content -Path (Join-Path $Layout 'AppxManifest.xml') -Value $manifest -Encoding utf8
[xml] $null = Get-Content (Join-Path $Layout 'AppxManifest.xml') -Raw   # well-formed?

# ---- pack (and sign) ---------------------------------------------------------------------------
$out = Join-Path $Dist "tanit-$($env:TANIT_VERSION)-windows-$Arch.msix"
Remove-Item -Force $out -ErrorAction SilentlyContinue
& $kit.FullName pack /o /h SHA256 /d $Layout /p $out
if ($LASTEXITCODE -ne 0) { throw "makeappx failed with exit code $LASTEXITCODE" }
if ($env:MSIX_PFX_BASE64 -and $env:MSIX_PFX_PASSWORD) {
  $pfx = Join-Path $TargetDir 'msix-signing.pfx'
  [IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:MSIX_PFX_BASE64))
  try {
    & $signtool sign /fd SHA256 /f $pfx /p $env:MSIX_PFX_PASSWORD $out
    if ($LASTEXITCODE -ne 0) { throw "signtool failed with exit code $LASTEXITCODE" }
  } finally { Remove-Item -Force $pfx -ErrorAction SilentlyContinue }
  Write-Output "signed $out"
} else {
  Write-Output "::warning::$out is UNSIGNED: Windows will not install it until it is signed (set MSIX_PFX_BASE64 / MSIX_PFX_PASSWORD)."
}
Get-Item $out | Format-Table Name, Length
