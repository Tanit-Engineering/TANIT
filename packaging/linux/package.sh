#!/usr/bin/env bash
# Build and package TANIT for Linux (<arch> is x86_64, aarch64, armv7, or riscv64):
#
#   $DIST/tanit-<version>-linux-<arch>.AppImage        any distro with glibc >= the build host's
#   $DIST/tanit-<version>-linux-<arch>.AppImage.zsync  delta updates (needs zsyncmake)
#   $DIST/tanit-<version>-linux-<arch>.deb             Debian, Ubuntu, Mint, Pop!_OS, ...
#   $DIST/tanit-<version>-linux-<arch>.rpm             Fedora, openSUSE, RHEL, ...
#   $DIST/tanit-<version>-linux-<arch>.pkg.tar.zst     Arch Linux
#   $DIST/tanit-<version>-linux-<arch>.flatpak         Flatpak bundle
#   $DIST/tanit-<version>-linux-<arch>.snap            Snap package
#   $DIST/tanit-<version>-linux-<arch>.tar.gz          plain FHS-style tree (bin/, share/)
#
# Usage: packaging/linux/package.sh [--skip-build] [--formats "appimage deb rpm tar flatpak snap pkg"]
#
# Adapted from PhotoCraft's packaging (storytold/photocraft, Apache-2.0; see ATTRIBUTION.md).
set -euo pipefail
# shellcheck source=../env.sh
. "$(dirname "${BASH_SOURCE[0]}")/../env.sh"
HERE="$ROOT/packaging/linux"

SKIP_BUILD=0
FORMATS="appimage deb rpm tar"
while [ $# -gt 0 ]; do
  case "$1" in
    --skip-build) SKIP_BUILD=1; shift ;;
    --formats) FORMATS="$2"; shift 2 ;;
    -h | --help) sed -n '2,16p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done

ARCH="${CROSS_ARCH:-$(uname -m)}"
case "$ARCH" in
  riscv64) ARCH=riscv64; DEB_ARCH=riscv64; DEFAULT_TARGET="riscv64gc-unknown-linux-gnu" ;;
  x86_64) ARCH=x86_64; DEB_ARCH=amd64; DEFAULT_TARGET="x86_64-unknown-linux-gnu" ;;
  aarch64 | arm64) ARCH=aarch64; DEB_ARCH=arm64; DEFAULT_TARGET="aarch64-unknown-linux-gnu" ;;
  armv7 | armhf | armv7l) ARCH=armv7; DEB_ARCH=armhf; DEFAULT_TARGET="armv7-unknown-linux-gnueabihf" ;;
  *) echo "unsupported architecture $ARCH" >&2; exit 2 ;;
esac
RUST_TARGET="${CROSS_TARGET:-$DEFAULT_TARGET}"
HOST_TARGET="$(rustc -vV | awk '/host:/ {print $2}')"
export TANIT_MAINTAINER="${TANIT_MAINTAINER:-TANIT contributors}"
BASENAME="tanit-$VERSION-linux-$ARCH"

echo "==> TANIT $VERSION for Linux $ARCH ($RUST_TARGET) ($FORMATS)"

case "$RUST_TARGET" in
  aarch64-unknown-linux-gnu) export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="${CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER:-aarch64-linux-gnu-gcc}" ;;
  armv7-unknown-linux-gnueabihf) export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER="${CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABIHF_LINKER:-arm-linux-gnueabihf-gcc}" ;;
  riscv64gc-unknown-linux-gnu) export CARGO_TARGET_RISCV64GC_UNKNOWN_LINUX_GNU_LINKER="${CARGO_TARGET_RISCV64GC_UNKNOWN_LINUX_GNU_LINKER:-riscv64-linux-gnu-gcc}" ;;
esac

export CARGO_PROFILE_RELEASE_DEBUG="${CARGO_PROFILE_RELEASE_DEBUG:-false}"
if [ "$SKIP_BUILD" = 0 ]; then
  if [ "$RUST_TARGET" != "$HOST_TARGET" ] || [ -n "${CROSS_TARGET:-}" ]; then
    (cd "$ROOT" && cargo build --release --locked -p tanit -p tanit-cli --target "$RUST_TARGET")
    BIN="$CARGO_TARGET_DIR/$RUST_TARGET/release"
  else
    (cd "$ROOT" && cargo build --release --locked -p tanit -p tanit-cli)
    BIN="$CARGO_TARGET_DIR/release"
  fi
else
  if [ "$RUST_TARGET" != "$HOST_TARGET" ] || [ -n "${CROSS_TARGET:-}" ]; then
    BIN="$CARGO_TARGET_DIR/$RUST_TARGET/release"
  else
    BIN="$CARGO_TARGET_DIR/release"
  fi
fi

if [ ! -f "$BIN/tanit" ]; then
  echo "error: compiled binary missing at $BIN/tanit" >&2
  exit 1
fi

# Verify compiled binary architecture matches target architecture
if command -v readelf >/dev/null 2>&1; then
  ELF_INFO="$(readelf -h "$BIN/tanit" 2>/dev/null || true)"
  case "$ARCH" in
    x86_64)
      if ! grep -q "Advanced Micro Devices X86-64" <<<"$ELF_INFO"; then
        echo "error: $BIN/tanit binary is not x86_64!" >&2; exit 1
      fi ;;
    aarch64)
      if ! grep -q "AArch64" <<<"$ELF_INFO"; then
        echo "error: $BIN/tanit binary is not AArch64!" >&2; exit 1
      fi ;;
    armv7)
      if ! grep -q "ARM" <<<"$ELF_INFO"; then
        echo "error: $BIN/tanit binary is not ARM!" >&2; exit 1
      fi ;;
  esac
fi

WORK="$CARGO_TARGET_DIR/linux-package-$ARCH"
STAGE="$WORK/root"
rm -rf "$WORK"

(cd "$ROOT" && cargo xtask symbols "$BIN/tanit" --out "$WORK/index/TANIT.sym.gz")

# ---- stage an FHS tree --------------------------------------------------------------------------
install -Dm755 "$BIN/tanit" "$STAGE/usr/bin/tanit"
install -Dm755 "$BIN/tanit-cli-bundle" "$STAGE/usr/bin/tanit-cli"
strip "$STAGE/usr/bin/tanit" "$STAGE/usr/bin/tanit-cli" 2>/dev/null || true
install -Dm644 "$WORK/index/TANIT.sym.gz" "$STAGE/usr/lib/tanit/TANIT.sym.gz"
install -Dm644 "$ROOT/assets/platforms/linux/$APP_ID.desktop" "$STAGE/usr/share/applications/$APP_ID.desktop"
install -Dm644 "$ROOT/assets/platforms/linux/$APP_ID.workshop-links.desktop" "$STAGE/usr/share/applications/$APP_ID.workshop-links.desktop"
install -Dm644 "$ROOT/assets/platforms/linux/$APP_ID.mime.xml" "$STAGE/usr/share/mime/packages/$APP_ID.xml"
mkdir -p "$STAGE/usr/share/metainfo"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@DATE@/$TANIT_BUILD_DATE/g" \
  "$ROOT/assets/platforms/linux/$APP_ID.metainfo.xml.in" >"$STAGE/usr/share/metainfo/$APP_ID.metainfo.xml"
make_icons "$BIN/tanit-cli" "$WORK/icons"
mkdir -p "$STAGE/usr/share/icons"
cp -R "$WORK/icons/hicolor" "$STAGE/usr/share/icons/"
mkdir -p "$STAGE/usr/share/doc/tanit"
copy_docs "$STAGE/usr/share/doc/tanit"

has() { case " $FORMATS " in *" $1 "*) return 0 ;; *) return 1 ;; esac; }

if has tar; then
  CLI_DIR="$WORK/cli/tanit-cli-$VERSION-linux-$ARCH"
  mkdir -p "$CLI_DIR"
  install -m 755 "$BIN/tanit-cli" "$CLI_DIR/tanit-cli"
  strip "$CLI_DIR/tanit-cli" 2>/dev/null || true
  copy_docs "$CLI_DIR"
  tar -C "$WORK/cli" -czf "$DIST/tanit-cli-$VERSION-linux-$ARCH.tar.gz" "tanit-cli-$VERSION-linux-$ARCH"
  echo "wrote $DIST/tanit-cli-$VERSION-linux-$ARCH.tar.gz"
fi

if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$STAGE/usr/share/applications/$APP_ID.desktop" "$STAGE/usr/share/applications/$APP_ID.workshop-links.desktop" || true
fi
if command -v appstreamcli >/dev/null 2>&1; then
  appstreamcli validate --no-net --explain "$STAGE/usr/share/metainfo/$APP_ID.metainfo.xml" || true
fi

# ---- .tar.gz ------------------------------------------------------------------------------------
TARBALL_PATH="$DIST/$BASENAME.tar.gz"
if has tar || has flatpak || has snap; then
  mkdir -p "$WORK/tar"
  cp -R "$STAGE/usr" "$WORK/tar/$BASENAME"
  tar -C "$WORK/tar" -czf "$WORK/tar/$BASENAME.tar.gz" "$BASENAME"
  if has tar; then
    cp "$WORK/tar/$BASENAME.tar.gz" "$DIST/$BASENAME.tar.gz"
    cp "$DIST/$BASENAME.tar.gz" "$DIST/tanit-linux-$ARCH.tar.gz" 2>/dev/null || true
    echo "wrote $DIST/$BASENAME.tar.gz"
  else
    TARBALL_PATH="$WORK/tar/$BASENAME.tar.gz"
    echo "built packaging input tarball at $TARBALL_PATH"
  fi
fi

# ---- .deb / .rpm / .pkg.tar.zst ----------------------------------------------------------------
if has deb || has rpm || has pkg || has archlinux; then
  if ! command -v nfpm >/dev/null 2>&1; then
    echo "==> nfpm not found in PATH, attempting to install..."
    (curl -sfL https://github.com/goreleaser/nfpm/releases/download/v2.49.2/nfpm_2.49.2_amd64.deb -o /tmp/nfpm.deb && sudo dpkg -i /tmp/nfpm.deb) || true
  fi
  command -v nfpm >/dev/null 2>&1 || { echo "error: nfpm not found" >&2; exit 1; }
  export VERSION
  export NFPM_ARCH="$DEB_ARCH"
  sed "s|\${STAGE}|$STAGE|g" "$HERE/nfpm.yaml" >"$WORK/nfpm.yaml"
  if has deb; then
    (cd "$ROOT" && nfpm package -f "$WORK/nfpm.yaml" -p deb -t "$DIST/$BASENAME.deb")
    cp "$DIST/$BASENAME.deb" "$DIST/tanit-linux-$ARCH.deb" 2>/dev/null || true
    echo "wrote $DIST/$BASENAME.deb"
  fi
  if has rpm; then
    (cd "$ROOT" && nfpm package -f "$WORK/nfpm.yaml" -p rpm -t "$DIST/$BASENAME.rpm")
    cp "$DIST/$BASENAME.rpm" "$DIST/tanit-linux-$ARCH.rpm" 2>/dev/null || true
    echo "wrote $DIST/$BASENAME.rpm"
  fi
  if has pkg || has archlinux; then
    (cd "$ROOT" && nfpm package -f "$WORK/nfpm.yaml" -p archlinux -t "$DIST/$BASENAME.pkg.tar.zst")
    cp "$DIST/$BASENAME.pkg.tar.zst" "$DIST/tanit-linux-$ARCH.pkg.tar.zst" 2>/dev/null || true
    echo "wrote $DIST/$BASENAME.pkg.tar.zst"
  fi
fi

# ---- Flatpak bundle -----------------------------------------------------------------------------
if has flatpak; then
  if [ -f "$HERE/flatpak-bundle.sh" ]; then
    echo "==> Packaging Flatpak bundle..."
    bash "$HERE/flatpak-bundle.sh" --no-test "$TARBALL_PATH"
    if [ -f "$DIST/$BASENAME.flatpak" ]; then
      cp "$DIST/$BASENAME.flatpak" "$DIST/tanit-linux-$ARCH.flatpak" 2>/dev/null || true
    fi
  fi
fi

# ---- Snap package -------------------------------------------------------------------------------
if has snap; then
  if [ -f "$HERE/snap-pack.sh" ]; then
    echo "==> Packaging Snap..."
    bash "$HERE/snap-pack.sh" "$TARBALL_PATH"
    if [ -f "$DIST/$BASENAME.snap" ]; then
      cp "$DIST/$BASENAME.snap" "$DIST/tanit-linux-$ARCH.snap" 2>/dev/null || true
    fi
  fi
fi

# ---- AppImage -----------------------------------------------------------------------------------
if has appimage; then
  APPDIR="$WORK/TANIT.AppDir"
  cp -R "$STAGE" "$APPDIR"
  mv "$APPDIR/usr/share/doc" "$WORK/doc-unused"
  install -Dm755 "$HERE/AppRun" "$APPDIR/AppRun"
  cp "$ROOT/assets/platforms/linux/$APP_ID.desktop" "$APPDIR/$APP_ID.desktop"
  cp "$WORK/icons/hicolor/256x256/apps/$APP_ID.png" "$APPDIR/$APP_ID.png"
  ln -s "$APP_ID.png" "$APPDIR/.DirIcon"

  TOOL="${APPIMAGETOOL:-$(command -v appimagetool || true)}"
  if [ -z "$TOOL" ]; then
    TOOL="$CARGO_TARGET_DIR/appimagetool-$ARCH.AppImage"
    if [ ! -x "$TOOL" ]; then
      curl -fsSL -o "$TOOL" "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-$ARCH.AppImage"
      chmod +x "$TOOL"
    fi
  fi
  OUT="$DIST/$BASENAME.AppImage"
  APPDIR="$(cd "$APPDIR" && pwd)"
  TOOL="$(cd "$(dirname "$TOOL")" && pwd)/$(basename "$TOOL")"
  rm -f "$OUT.zsync"
  REPO="${GITHUB_REPOSITORY:-Tanit-Engineering/TANIT}"
  UPDATE_INFO="gh-releases-zsync|${REPO%%/*}|${REPO#*/}|latest|TANIT-*-linux-$ARCH.AppImage.zsync"
  (cd "$DIST" && ARCH="$ARCH" APPIMAGE_EXTRACT_AND_RUN=1 "$TOOL" --no-appstream -u "$UPDATE_INFO" "$APPDIR" "$OUT")
  cp "$OUT" "$DIST/tanit-linux-$ARCH.AppImage" 2>/dev/null || true
  echo "wrote $OUT"
  if [ -s "$OUT.zsync" ]; then
    echo "wrote $OUT.zsync"
  else
    warn "zsyncmake not found, so $OUT.zsync was not written"
  fi
fi

if [ -x "$STAGE/usr/bin/tanit-cli" ]; then
  "$STAGE/usr/bin/tanit-cli" --version || true
fi
echo "==> done"
ls -lh "$DIST"
