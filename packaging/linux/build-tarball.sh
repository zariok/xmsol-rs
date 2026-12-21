#!/usr/bin/env bash
# Build dist/xm-rs-solitaire-<ver>-linux-<arch>.tar.gz from target/release/xmsol-app.
# Usually run by scripts/package.sh; alone: cargo build --release -p xmsol-app && packaging/linux/build-tarball.sh
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
bin="${XMSOL_BIN:-$root/target/release/xmsol-app}"
[ -x "$bin" ] || { echo "missing $bin; run cargo build --release -p xmsol-app" >&2; exit 1; }
ver="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
arch="$(uname -m)"
name="xm-rs-solitaire-$ver-linux-$arch"
stage="$root/target/tarball/$name"
rm -rf "$root/target/tarball"
install -Dm755 "$bin" "$stage/bin/xmsol-app"
install -Dm644 "$here/xmsol.desktop" "$stage/share/applications/xmsol.desktop"
mkdir -p "$stage/share/metainfo"
sed -e "s/@VERSION@/$ver/" -e "s/@DATE@/$(date -u +%F)/" "$here/xmsol.metainfo.xml" \
  > "$stage/share/metainfo/io.github.xmsol_rs.xmsol.metainfo.xml"
for s in 16 24 32 48 64 128 256 512; do
  install -Dm644 "$root/packaging/icons/icon-$s.png" "$stage/share/icons/hicolor/${s}x${s}/apps/xmsol.png"
done
install -Dm644 "$root/LICENSE.md" "$stage/LICENSE.md"
install -Dm644 "$root/NOTICE.md" "$stage/NOTICE.md"
install -Dm644 "$root/README.md" "$stage/README.md"
mkdir -p "$root/dist"
tar -C "$root/target/tarball" -czf "$root/dist/$name.tar.gz" "$name"
echo "wrote dist/$name.tar.gz"
