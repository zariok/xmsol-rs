#!/usr/bin/env bash
# Build the Linux or macOS release package of XM-rs Solitaire into dist/.
#
#   scripts/package.sh                 # build for this machine, then package
#   scripts/package.sh --skip-build    # package an existing target/release/xmsol-app
#   scripts/package.sh --universal     # macOS: one app for Apple Silicon and Intel
#
# Linux: dist/xm-rs-solitaire-<ver>-linux-<arch>.tar.gz (binary, desktop file, AppStream
#        metadata, icons, README, LICENSE, NOTICE). Needs the GUI build dependencies, e.g.
#        sudo apt-get install libxkbcommon-dev libgtk-3-dev libwayland-dev
# macOS: dist/XM-rs Solitaire.app and dist/XM-rs-Solitaire-<ver>-macos-<arch>.zip
#        (not signed or notarised). --universal needs:
#        rustup target add aarch64-apple-darwin x86_64-apple-darwin
#
# Prints the SHA-256 of each package. The GitHub release workflow runs this same script.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

build=1
universal=0
for arg in "$@"; do
  case "$arg" in
    --skip-build) build=0 ;;
    --universal) universal=1 ;;
    -h|--help) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown option: $arg (see --help)" >&2; exit 2 ;;
  esac
done

ver="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)"
os="$(uname -s)"

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi
}

case "$os" in
  Linux)
    [ "$universal" = 0 ] || { echo "--universal is for macOS" >&2; exit 2; }
    if [ "$build" = 1 ]; then
      echo "Building XM-rs Solitaire $ver (release)..."
      cargo build --release -p xmsol-app --locked
    fi
    bash packaging/linux/build-tarball.sh
    out="dist/xm-rs-solitaire-$ver-linux-$(uname -m).tar.gz"
    ;;
  Darwin)
    if [ "$universal" = 1 ]; then
      bin="target/universal/xmsol-app"
      if [ "$build" = 1 ]; then
        echo "Building XM-rs Solitaire $ver (release, arm64 + x86_64)..."
        for t in aarch64-apple-darwin x86_64-apple-darwin; do
          cargo build --release -p xmsol-app --locked --target "$t"
        done
        mkdir -p target/universal
        lipo -create -output "$bin" \
          target/aarch64-apple-darwin/release/xmsol-app \
          target/x86_64-apple-darwin/release/xmsol-app
      fi
      arch=universal
    else
      bin="target/release/xmsol-app"
      if [ "$build" = 1 ]; then
        echo "Building XM-rs Solitaire $ver (release)..."
        cargo build --release -p xmsol-app --locked
      fi
      arch="$(uname -m)"
    fi
    XMSOL_BIN="$root/$bin" XMSOL_ARCH="$arch" bash packaging/macos/build-app.sh
    out="dist/XM-rs-Solitaire-$ver-macos-$arch.zip"
    ;;
  *)
    echo "scripts/package.sh is for Linux and macOS; on Windows run: pwsh scripts/package.ps1" >&2
    exit 2
    ;;
esac

echo
sha256 "$out"
