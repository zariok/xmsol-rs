#!/usr/bin/env bash
# Build dist/XM-rs Solitaire.app and dist/XM-rs-Solitaire-<ver>-macos-<arch>.zip (macOS only; needs iconutil).
# Usually run by scripts/package.sh; alone: cargo build --release -p xmsol-app && packaging/macos/build-app.sh
# Set XMSOL_BIN to a (universal) binary to package instead of target/release/xmsol-app.
# Not signed or notarised (out of scope; see docs/BUILDING.md).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
bin="${XMSOL_BIN:-$root/target/release/xmsol-app}"
[ -x "$bin" ] || { echo "missing $bin; run cargo build --release -p xmsol-app" >&2; exit 1; }
ver="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
arch="${XMSOL_ARCH:-$(uname -m)}"
app="$root/dist/XM-rs Solitaire.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/xmsol-app"
sed "s/@VERSION@/$ver/g" "$here/Info.plist" > "$app/Contents/Info.plist"
cp "$root/LICENSE.md" "$root/NOTICE.md" "$app/Contents/Resources/"

iset="$root/target/xmsol.iconset"
rm -rf "$iset"; mkdir -p "$iset"
ic="$root/packaging/icons"
cp "$ic/icon-16.png"   "$iset/icon_16x16.png"
cp "$ic/icon-32.png"   "$iset/icon_16x16@2x.png"
cp "$ic/icon-32.png"   "$iset/icon_32x32.png"
cp "$ic/icon-64.png"   "$iset/icon_32x32@2x.png"
cp "$ic/icon-128.png"  "$iset/icon_128x128.png"
cp "$ic/icon-256.png"  "$iset/icon_128x128@2x.png"
cp "$ic/icon-256.png"  "$iset/icon_256x256.png"
cp "$ic/icon-512.png"  "$iset/icon_256x256@2x.png"
cp "$ic/icon-512.png"  "$iset/icon_512x512.png"
cp "$ic/icon-1024.png" "$iset/icon_512x512@2x.png"
iconutil -c icns "$iset" -o "$app/Contents/Resources/xmsol.icns"

zip="$root/dist/XM-rs-Solitaire-$ver-macos-$arch.zip"
rm -f "$zip"
(cd "$root/dist" && ditto -c -k --keepParent "XM-rs Solitaire.app" "$zip")
echo "wrote $zip"
