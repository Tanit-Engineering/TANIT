# Package official simulation mesher and solver binaries into gitignored `bin\`
# and generate `THIRD_PARTY_NOTICES.txt`.
#
# Run locally or in CI release packaging — never commit GPL/LGPL binaries or
# sources into the TANIT Git repository.
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$BinDir = Join-Path $Root "bin"
$LicDir = Join-Path $Root "licenses"
$Notices = Join-Path $Root "THIRD_PARTY_NOTICES.txt"

New-Item -ItemType Directory -Force -Path $BinDir | Out-Null
New-Item -ItemType Directory -Force -Path $LicDir | Out-Null

function Copy-IfFound {
    param([string]$Label, [string[]]$Names)
    foreach ($name in $Names) {
        $cmd = Get-Command $name -ErrorAction SilentlyContinue
        if ($cmd) {
            $dst = Join-Path $BinDir (Split-Path -Leaf $cmd.Source)
            Copy-Item -Force -Path $cmd.Source -Destination $dst
            Write-Host "[OK] Bundled ${Label}: $($cmd.Source) -> bin\$(Split-Path -Leaf $cmd.Source)"
            return
        }
    }
    Write-Host "[SKIP] $Label not found on PATH (place official binary in $BinDir)."
}

Copy-IfFound -Label "Gmsh" -Names @("gmsh.exe", "gmsh")
Copy-IfFound -Label "Netgen" -Names @("netgen.exe", "netgen")
Copy-IfFound -Label "CalculiX" -Names @("ccx.exe", "ccx")
Copy-IfFound -Label "Mystran" -Names @("mystran.exe", "mystran")
Copy-IfFound -Label "Z88" -Names @("z88r.exe", "z88.exe")
Copy-IfFound -Label "Elmer" -Names @("ElmerSolver.exe", "ElmerSolver")

@"
TANIT — Optional Bundled Mesher & Solver Third-Party Notices
============================================================

The binaries placed in bin\ by scripts\bundle_sim_engines.ps1 are external
executables run in isolated subprocesses and are NOT compiled into TANIT:

- Gmsh        — GNU General Public License v2+ (https://gmsh.info/)
- Netgen      — GNU Lesser General Public License v2.1 (https://ngsolve.org/)
- CalculiX    — GNU General Public License v2 (http://www.calculix.de/)
- Elmer FEM   — GNU General Public License v2 (https://www.elmerfem.org/)
- Mystran     — Open source (https://www.mystran.com/)
- Z88         — GNU General Public License v2+ (https://en.z88.de/)
"@ | Set-Content -Path $Notices -Encoding UTF8

Write-Host "[OK] Wrote $Notices"
