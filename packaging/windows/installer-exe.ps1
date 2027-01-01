<#
.SYNOPSIS
  Make tanit-<version>-windows-<arch>-setup.exe (Inno Setup) from the staged binaries.
.DESCRIPTION
  Run after package.ps1 (which leaves the staged, checked binaries in target\windows-package\<arch>).
  Needs Inno Setup 6.3+ (choco install innosetup). TANIT_VERSION and TANIT_NUMERIC_VERSION must be set.
.EXAMPLE
  pwsh packaging/windows/installer-exe.ps1 -Arch x64
#>
param([Parameter(Mandatory)][ValidateSet('x64', 'x86', 'arm64')] [string] $Arch)
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
foreach ($v in 'TANIT_VERSION', 'TANIT_NUMERIC_VERSION') { if (-not (Get-Item "env:$v" -ErrorAction SilentlyContinue)) { throw "$v is not set" } }
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root 'target' }
$Stage = Join-Path $TargetDir "windows-package\$Arch"
$Dist = if ($env:DIST) { $env:DIST } else { Join-Path $Root 'dist\release' }
New-Item -ItemType Directory -Force -Path $Dist | Out-Null
if (-not (Test-Path (Join-Path $Stage 'tanit.exe'))) { throw "no staged build in $Stage; run package.ps1 -Arch $Arch first" }

$iscc = Get-Command ISCC.exe -ErrorAction SilentlyContinue
if (-not $iscc) {
  $c = @("${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", "$env:ProgramFiles\Inno Setup 6\ISCC.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
  if (-not $c) { throw 'Inno Setup (ISCC.exe) not found' }
  $iscc = Get-Item $c
}
$name = "tanit-$($env:TANIT_VERSION)-windows-$Arch-setup"
$env:TANIT_STAGE = $Stage
$env:TANIT_OUT_DIR = $Dist
$env:TANIT_OUT_NAME = $name
$archDefine = "/DARCH_$($Arch.ToUpper())"
& $iscc.FullName "/Qp" $archDefine (Join-Path $PSScriptRoot 'tanit.iss')
if ($LASTEXITCODE -ne 0) { throw "ISCC failed with exit code $LASTEXITCODE" }
$out = Join-Path $Dist "$name.exe"
if (-not (Test-Path $out) -or (Get-Item $out).Length -eq 0) { throw "$out was not written" }
Get-Item $out | Format-Table Name, Length
