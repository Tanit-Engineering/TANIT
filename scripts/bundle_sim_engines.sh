#!/usr/bin/env bash
# Package official simulation mesher and solver binaries into gitignored `bin/`
# and their license notices into `licenses/` + `THIRD_PARTY_NOTICES.txt`.
#
# Run this locally or in CI release packaging — never commit GPL/LGPL binaries
# or sources into the TANIT Git repository.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="$ROOT/bin"
LIC_DIR="$ROOT/licenses"
NOTICES="$ROOT/THIRD_PARTY_NOTICES.txt"

mkdir -p "$BIN_DIR" "$LIC_DIR"

copy_if_found() {
  local label="$1"
  shift
  for cmd in "$@"; do
    if command -v "$cmd" >/dev/null 2>&1; then
      local src
      src="$(command -v "$cmd")"
      cp -f "$src" "$BIN_DIR/$(basename "$src")"
      echo "[OK] Bundled $label: $src -> bin/$(basename "$src")"
      return 0
    fi
  done
  echo "[SKIP] $label not found on PATH (place official binary in $BIN_DIR/)."
}

copy_if_found "Gmsh" gmsh
copy_if_found "Netgen" netgen
copy_if_found "CalculiX" ccx calculix
copy_if_found "Mystran" mystran
copy_if_found "Z88" z88r z88
copy_if_found "Elmer" ElmerSolver elmer

cat > "$NOTICES" <<'EOF'
TANIT — Optional Bundled Mesher & Solver Third-Party Notices
============================================================

The binaries placed in `bin/` by `scripts/bundle_sim_engines.sh` are external
executables run in isolated subprocesses and are NOT compiled into TANIT:

- Gmsh        — GNU General Public License v2+ (https://gmsh.info/)
- Netgen      — GNU Lesser General Public License v2.1 (https://ngsolve.org/)
- CalculiX    — GNU General Public License v2 (http://www.calculix.de/)
- Elmer FEM   — GNU General Public License v2 (https://www.elmerfem.org/)
- Mystran     — GNU Lesser General Public License / open source (https://www.mystran.com/)
- Z88         — GNU General Public License v2+ (https://en.z88.de/)

When distributing a package containing any of these executables, place the
corresponding upstream LICENSE text in `licenses/` alongside `bin/`.
EOF

echo "[OK] Wrote $NOTICES"
