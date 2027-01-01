#!/usr/bin/env bash
# Make the .pkg installer and the .app.tar.gz from the TANIT.app that package.sh just assembled:
#
#   $DIST/tanit-<version>-macos-<arch>.pkg
#   $DIST/tanit-<version>-macos-<arch>.app.tar.gz
#
# Usage: packaging/macos/extra-formats.sh --arch universal|aarch64|x86_64
# Run after `packaging/macos/package.sh --arch <arch>` (same arch, same CARGO_TARGET_DIR).
# The app is signed however package.sh signed it (ad hoc unless --sign was used). The .pkg is
# unsigned unless MACOS_INSTALLER_IDENTITY ("Developer ID Installer: ...") is set.
set -euo pipefail
# shellcheck source=../env.sh
. "$(dirname "${BASH_SOURCE[0]}")/../env.sh"

ARCH=universal
while [ $# -gt 0 ]; do
  case "$1" in
    --arch) ARCH="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
APP="$CARGO_TARGET_DIR/macos-package/TANIT.app"
[ -d "$APP" ] || { echo "error: $APP not found; run package.sh --arch $ARCH first" >&2; exit 1; }
BUNDLE_ID=tn.tanitengineering.tanit
SHORT_VERSION="${TANIT_NUMERIC_VERSION:-${VERSION%%-*}}"
WORK="$CARGO_TARGET_DIR/macos-extra-$ARCH"
rm -rf "$WORK"
mkdir -p "$WORK/root"

# ---- .app.tar.gz: the bundle itself, symlinks and extended attributes intact -----------------
TARBALL="$DIST/tanit-$VERSION-macos-$ARCH.app.tar.gz"
COPYFILE_DISABLE=1 tar -C "$(dirname "$APP")" -czf "$TARBALL" "$(basename "$APP")"
listing="$(tar -tzf "$TARBALL")"
grep -q '^TANIT.app/Contents/MacOS/TANIT$' <<<"$listing" || { echo "error: $TARBALL lacks the app binary" >&2; exit 1; }
echo "wrote $TARBALL"

# ---- .pkg: installs TANIT.app into /Applications, not relocatable -----------------------------
ditto "$APP" "$WORK/root/TANIT.app"
pkgbuild --analyze --root "$WORK/root" "$WORK/components.plist" >/dev/null
/usr/libexec/PlistBuddy -c 'Set :0:BundleIsRelocatable false' "$WORK/components.plist"
/usr/libexec/PlistBuddy -c 'Set :0:BundleOverwriteAction upgrade' "$WORK/components.plist"
pkgbuild --root "$WORK/root" --component-plist "$WORK/components.plist" \
  --identifier "$BUNDLE_ID.pkg" --version "$SHORT_VERSION" --install-location /Applications \
  "$WORK/component.pkg"
PKG="$DIST/tanit-$VERSION-macos-$ARCH.pkg"
sign_args=()
if [ -n "${MACOS_INSTALLER_IDENTITY:-}" ]; then sign_args=(--sign "$MACOS_INSTALLER_IDENTITY" --timestamp); fi
productbuild --package "$WORK/component.pkg" --identifier "$BUNDLE_ID.installer" --version "$SHORT_VERSION" \
  "${sign_args[@]}" "$PKG"
pkgutil --check-signature "$PKG" || warn "$PKG is not signed with a Developer ID Installer certificate"
# Look inside as an installer would: the payload must hold the app.
payload="$(pkgutil --payload-files "$PKG")"
grep -q 'TANIT.app/Contents/MacOS/TANIT' <<<"$payload" || { echo "error: $PKG payload lacks the app" >&2; exit 1; }
echo "wrote $PKG"
