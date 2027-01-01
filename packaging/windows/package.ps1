<#
.SYNOPSIS
  Build and package TANIT for Windows.

.DESCRIPTION
  Produces, in $env:DIST (default: dist/release):
    tanit-<version>-windows-<arch>.msi            installer (WiX v5): all users, or just for me
    tanit-<version>-windows-<arch>-portable.zip   tanit.exe + tanit-cli.exe + licences
    tanit-cli-<version>-windows-<arch>.zip        the real CLI alone
    tanit-<version>-windows-policy-templates.zip  tanit.admx + en-US/tanit.adml

  The binaries link the C runtime statically (+crt-static).

.EXAMPLE
  pwsh packaging/windows/package.ps1 -Arch x64
  pwsh packaging/windows/package.ps1 -Arch arm64
  pwsh packaging/windows/package.ps1 -Arch x86
#>
param(
  [ValidateSet('x64', 'x86', 'arm64')] [string] $Arch = 'x64',
  [switch] $SkipBuild,
  [ValidateSet('all', 'stage', 'package')] [string] $Phase = 'all',
  [switch] $PortableOnly
)
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path

function Invoke-Native([string] $What, [scriptblock] $Block) {
  Write-Output "==> $What"
  & $Block
  if ($LASTEXITCODE -ne 0) { throw "$What failed with exit code $LASTEXITCODE" }
}

$Version = $env:TANIT_VERSION
if (-not $Version) {
  $inPkg = $false
  foreach ($line in Get-Content (Join-Path $Root 'Cargo.toml')) {
    if ($line -match '^\s*\[') { $inPkg = ($line.Trim() -eq '[workspace.package]'); continue }
    if ($inPkg -and $line -match '^\s*version\s*=\s*"([^"]+)"') { $Version = $Matches[1]; break }
  }
}
if (-not $Version) { throw 'could not read [workspace.package] version from Cargo.toml' }
$MsiVersion = ($Version -split '-')[0]
$SortableVersion = (($MsiVersion -split '\.') | ForEach-Object { $_.PadLeft(5, '0') }) -join '.'

$Target = switch ($Arch) { 'x64' { 'x86_64-pc-windows-msvc' } 'x86' { 'i686-pc-windows-msvc' } 'arm64' { 'aarch64-pc-windows-msvc' } }
$Dist = if ($env:DIST) { $env:DIST } else { Join-Path $Root 'dist\release' }
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $Root 'target' }
New-Item -ItemType Directory -Force -Path $Dist | Out-Null

Write-Output "TANIT $Version for Windows $Arch ($Target)"

if (-not $SkipBuild -and $Phase -ne 'package') {
  $flagVar = 'CARGO_TARGET_' + ($Target.ToUpper() -replace '-', '_') + '_RUSTFLAGS'
  [Environment]::SetEnvironmentVariable($flagVar, '-C target-feature=+crt-static')
  Invoke-Native "cargo build app, CLI and launcher ($Target)" { cargo build --release --locked -p tanit -p tanit-cli --bins --target $Target }
}
$Bin = Join-Path $TargetDir "$Target\release"
$Stage = Join-Path $TargetDir "windows-package\$Arch"

if ($Phase -ne 'package') {
  Remove-Item -Recurse -Force $Stage -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force -Path $Stage | Out-Null
  Copy-Item (Join-Path $Bin 'tanit.exe') $Stage
  Copy-Item (Join-Path $Bin 'tanit-cli-bundle.exe') (Join-Path $Stage 'tanit-cli.exe')
  Copy-Item (Join-Path $Bin 'tanit-cli.exe') (Join-Path $Stage 'tanit-cli-full.exe')
  foreach ($f in 'LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'THIRD-PARTY-LICENSES.txt') { Copy-Item (Join-Path $Root $f) $Stage }
  New-Item -ItemType Directory -Force -Path (Join-Path $Stage 'icons') | Out-Null
  foreach ($kind in 'part', 'assembly', 'drawing', 'drawing-template') {
    Copy-Item (Join-Path $Root "assets/icons/documents/windows/exports/$kind.ico") (Join-Path $Stage 'icons')
  }
}
$CheckDir = $Stage

function Get-PeHeader([string] $Path) {
  $bytes = [System.IO.File]::ReadAllBytes($Path)
  $pe = [BitConverter]::ToInt32($bytes, 0x3C)
  return @{ Machine = [BitConverter]::ToUInt16($bytes, $pe + 4); Subsystem = [BitConverter]::ToUInt16($bytes, $pe + 0x5C) }
}
$Machine = switch ($Arch) { 'x64' { 0x8664 } 'x86' { 0x14C } 'arm64' { 0xAA64 } }
foreach ($check in @(@('tanit.exe', 2), @('tanit-cli.exe', 3), @('tanit-cli-full.exe', 3))) {
  $h = Get-PeHeader (Join-Path $CheckDir $check[0])
  if ($h.Machine -ne $Machine) { throw "$($check[0]) is for machine 0x$('{0:X}' -f $h.Machine), expected 0x$('{0:X}' -f $Machine) ($Arch)" }
  if ($h.Subsystem -ne $check[1]) { throw "$($check[0]) has PE subsystem $($h.Subsystem), expected $($check[1])" }
  Write-Output "ok $($check[0]): $Arch, PE subsystem $($h.Subsystem)"
}
& (Join-Path $PSScriptRoot 'check-icon.ps1') -Path (Join-Path $CheckDir 'tanit.exe')

function Get-DllImports([string] $Path) {
  $objdump = Get-Command llvm-objdump -ErrorAction SilentlyContinue
  if ($objdump) {
    $lines = & $objdump.Source -p $Path
    $cut = @($lines | Select-String 'Delay Import Table' | Select-Object -First 1)
    if ($cut.Count -gt 0) { $lines = $lines[0..($cut[0].LineNumber - 2)] }
    return $lines | Select-String '^\s*DLL Name:\s*(\S+)' | ForEach-Object { $_.Matches[0].Groups[1].Value }
  }
  $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
  $vs = if (Test-Path $vswhere) { & $vswhere -latest -products * -property installationPath }
  $dumpbin = if ($vs) { Get-ChildItem (Join-Path $vs 'VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe') -ErrorAction SilentlyContinue | Select-Object -Last 1 }
  if (-not $dumpbin) { return @('kernel32.dll') }
  $lines = & $dumpbin.FullName /nologo /dependents $Path
  $cut = @($lines | Select-String -SimpleMatch 'delay load dependencies' | Select-Object -First 1)
  if ($cut.Count -gt 0) { $lines = $lines[0..($cut[0].LineNumber - 2)] }
  return $lines | Select-String '^\s+(\S+\.dll)\s*$' | ForEach-Object { $_.Matches[0].Groups[1].Value }
}
foreach ($exe in 'tanit.exe', 'tanit-cli.exe', 'tanit-cli-full.exe') {
  $imports = @(Get-DllImports (Join-Path $CheckDir $exe))
  if ($imports -contains 'opengl32.dll') {
    throw "$exe imports opengl32.dll at load time, so it will not start on Windows Server Core (0xC0000135)."
  }
  Write-Output "ok ${exe}: no load-time opengl32.dll import"
}
& (Join-Path $PSScriptRoot 'check-shortcuts.ps1') -Path (Join-Path $Root 'assets/platforms/windows/tanit.wxs')
if ($Phase -eq 'stage') {
  Write-Output "staged for signing: $Stage"
  exit 0
}

$IconsEnv = if ($env:TANIT_ICONS) { $env:TANIT_ICONS } else { $env:TANIT_ICONS }
$Icon = if ($IconsEnv) { Join-Path $IconsEnv 'tanit.ico' } else { Join-Path $Root 'assets/icons/app/windows/exports/tanit.ico' }
if (-not (Test-Path $Icon)) { throw "Missing package icon: $Icon" }

$Outputs = @()

# ---- MSI ---------------------------------------------------------------------------------------
$Msi = Join-Path $Dist "tanit-$Version-windows-$Arch.msi"
if (-not $PortableOnly) {
  Invoke-Native 'wix build' {
    wix build (Join-Path $Root 'assets/platforms/windows/tanit.wxs') -arch $Arch `
      -ext WixToolset.UI.wixext -ext WixToolset.Util.wixext `
      -culture en-US -loc (Join-Path $Root 'assets/platforms/windows/tanit.en-us.wxl') `
      -d "Version=$MsiVersion" -d "DisplayVersion=$Version" -d "SortableVersion=$SortableVersion" -d "BinDir=$Stage" -d "IconPath=$Icon" `
      -o $Msi
  }
  Invoke-Native 'MSI shortcut icon validation (ICE50)' {
    wix msi validate $Msi -ice ICE50 -intermediateFolder (Join-Path $Stage 'msi-validation')
  }
  Remove-Item -Force -ErrorAction SilentlyContinue ([IO.Path]::ChangeExtension($Msi, '.wixpdb'))
  Copy-Item $Msi (Join-Path $Dist "tanit-windows-$Arch.msi") -ErrorAction SilentlyContinue
  $Outputs += $Msi
}

# ---- Portable ZIP ------------------------------------------------------------------------------
$Portable = Join-Path $TargetDir "windows-package\tanit-$Version-windows-$Arch-portable"
Remove-Item -Recurse -Force $Portable -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $Portable | Out-Null
Copy-Item (Join-Path $Stage 'tanit.exe'), (Join-Path $Stage 'tanit-cli.exe') $Portable
foreach ($f in 'README.md', 'LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'THIRD-PARTY-LICENSES.txt') { Copy-Item (Join-Path $Root $f) $Portable }
$Zip = Join-Path $Dist "tanit-$Version-windows-$Arch-portable.zip"
Remove-Item -Force $Zip -ErrorAction SilentlyContinue
Compress-Archive -Path $Portable -DestinationPath $Zip
Copy-Item $Zip (Join-Path $Dist "tanit-windows-$Arch-portable.zip") -ErrorAction SilentlyContinue
$Outputs += $Zip

# ---- Real CLI ZIP -------------------------------------------------------------------------------
$CliName = "tanit-cli-$Version-windows-$Arch"
$CliDir = Join-Path $TargetDir "windows-package\$CliName"
Remove-Item -Recurse -Force $CliDir -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $CliDir | Out-Null
Copy-Item (Join-Path $Stage 'tanit-cli-full.exe') (Join-Path $CliDir 'tanit-cli.exe')
foreach ($f in 'LICENSE-MIT', 'LICENSE-APACHE', 'NOTICE', 'THIRD-PARTY-LICENSES.txt') { Copy-Item (Join-Path $Root $f) $CliDir }
$CliZip = Join-Path $Dist "$CliName.zip"
Remove-Item -Force $CliZip -ErrorAction SilentlyContinue
Compress-Archive -Path $CliDir -DestinationPath $CliZip
$Outputs += $CliZip

# ---- Debug Symbols ZIP --------------------------------------------------------------------------
if (-not $PortableOnly) {
  $Pdb = Join-Path $Bin 'tanit.pdb'
  if (Test-Path $Pdb) {
    $PdbZip = Join-Path $Dist "tanit-$Version-windows-$Arch.pdb.zip"
    Remove-Item -Force $PdbZip -ErrorAction SilentlyContinue
    Compress-Archive -Path $Pdb -DestinationPath $PdbZip
    $Outputs += $PdbZip
  }
}

# ---- Policy Templates (x64) ---------------------------------------------------------------------
if ($Arch -eq 'x64' -and -not $PortableOnly) {
  $Policies = Join-Path $Root 'packaging\windows\policies'
  $Templates = Join-Path $Dist "tanit-$Version-windows-policy-templates.zip"
  Remove-Item -Force $Templates -ErrorAction SilentlyContinue
  $Names = 'tanit.admx', 'en-US/tanit.adml'
  Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
  $zip = [IO.Compression.ZipFile]::Open($Templates, 'Create')
  try {
    foreach ($name in $Names) { $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, (Join-Path $Policies $name), $name) }
  } finally { $zip.Dispose() }
  $Outputs += $Templates
}

$HostArch = "$([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture)".ToLowerInvariant()
if (-not $HostArch) { $HostArch = "$env:PROCESSOR_ARCHITECTURE".ToLowerInvariant() -replace '^amd64$', 'x64' }
$CanRun = switch ($HostArch) {
  'arm64' { $true }
  'x64' { $Arch -ne 'arm64' }
  'x86' { $Arch -eq 'x86' }
  default { $false }
}

if ($CanRun) {
  Invoke-Native 'tanit-cli --version' { & (Join-Path $Stage 'tanit-cli.exe') --version }
  Invoke-Native 'tanit-cli --version (the real CLI)' { & (Join-Path $Stage 'tanit-cli-full.exe') --version }
}

Get-Item $Outputs | Format-Table Name, Length
