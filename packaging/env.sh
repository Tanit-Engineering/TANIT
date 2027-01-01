# shellcheck shell=bash
# Shared setup for the packaging scripts. Source it: `. "$(dirname "$0")/../env.sh"`.
# Adapted from PhotoCraft's packaging (storytold/photocraft, Apache-2.0; see ATTRIBUTION.md).
#
# Exports:
#   ROOT                    workspace root
#   VERSION                 [workspace.package] version from Cargo.toml (override: TANIT_VERSION)
#
#   DIST                    output directory for release artifacts (default: $ROOT/dist/release)
#   TANIT_BUILD_DATE   UTC build date, YYYY-MM-DD
#   CARGO_TARGET_DIR        cargo's target dir (default: $ROOT/target)

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export ROOT

# The version lives in one place: `[workspace.package] version` in the root Cargo.toml.
workspace_version() {
  local v iter code code_cap
  v=$(awk '
    /^\[/ { in_pkg = ($0 == "[workspace.package]") ; next }
    in_pkg && $1 == "version" { gsub(/[" ]/, "", $3); print $3; exit }
  ' "$ROOT/Cargo.toml")
  if [[ "$v" =~ ^([0-9]+\.[0-9]+)\.0-([a-zA-Z]+)$ ]]; then
    iter="${BASH_REMATCH[1]}"
    code="${BASH_REMATCH[2]}"
    code_cap="$(tr '[:lower:]' '[:upper:]' <<<"${code:0:1}")${code:1}"
    echo "v${code_cap}${iter}"
  elif [[ "$v" =~ ^([0-9]+(\.[0-9]+)*)-([a-zA-Z]+)$ ]]; then
    iter="${BASH_REMATCH[1]}"
    code="${BASH_REMATCH[3]}"
    code_cap="$(tr '[:lower:]' '[:upper:]' <<<"${code:0:1}")${code:1}"
    echo "v${code_cap}${iter}"
  elif [[ "$v" =~ ^v ]]; then
    echo "$v"
  else
    echo "v${v:-1.5.0-alpha}"
  fi
}

VERSION="${TANIT_VERSION:-$(workspace_version)}"
if [ -z "$VERSION" ]; then
  echo "error: could not read [workspace.package] version from $ROOT/Cargo.toml" >&2
  exit 1
fi
export VERSION

DIST="${DIST:-$ROOT/dist/release}"
mkdir -p "$DIST"
DIST="$(cd "$DIST" && pwd)"
export DIST

export TANIT_BUILD_DATE="${TANIT_BUILD_DATE:-$(date -u +%Y-%m-%d)}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
# The reverse-DNS id: Flatpak app id, desktop, metainfo and MIME file names, icon name and the
# window's Wayland app_id / X11 class. Earlier releases used tn.tanitengineering.tanit (0.8 until
# the move to Tangency Labs); the Flatpak repository rebases it to this one (packaging/flatpak-site.sh, docs/compatibility.md).
APP_ID=tn.tanitengineering.tanit
export APP_ID

# Emit a GitHub Actions warning (plain stderr outside Actions).
warn() {
  if [ -n "${GITHUB_ACTIONS:-}" ]; then echo "::warning::$*"; else echo "warning: $*" >&2; fi
}

# Copy the licence, notice and readme files into a package directory. The programs also carry
# them (Help > About > Licences, `tanit-cli licences`).
copy_docs() {
  local dest="$1" f
  for f in README.md LICENSE-MIT LICENSE-APACHE NOTICE THIRD-PARTY-LICENSES.txt; do
    if [ -f "$ROOT/$f" ]; then cp "$ROOT/$f" "$dest/"; fi
  done
}

# Copy canonical package exports; $1 is retained for callers' CLI argument compatibility.
make_icons() {
  local out="$2" s
  for s in 16 24 32 48 64 128 256 512; do
    mkdir -p "$out/hicolor/${s}x${s}/apps"
    cp "$ROOT/assets/icons/app/linux/exports/hicolor/${s}x${s}/apps/$APP_ID.png" "$out/hicolor/${s}x${s}/apps/$APP_ID.png" || return
    # The file types' document icons, named in the shared-mime-info file (Part, Assembly, Drawing,
    # Drawing Template). Their names start with the app id, so the Flatpak exports them too.
    mkdir -p "$out/hicolor/${s}x${s}/mimetypes"
    cp "$ROOT/assets/icons/documents/linux/exports/hicolor/${s}x${s}/mimetypes/"*.png "$out/hicolor/${s}x${s}/mimetypes/" || return
  done
  cp "$ROOT/assets/icons/app/windows/exports/tanit.ico" "$out/tanit.ico"
}
