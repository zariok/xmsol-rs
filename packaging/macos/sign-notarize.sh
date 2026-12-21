#!/usr/bin/env bash
# Sign, notarise and staple dist/XM-rs Solitaire.app, then rebuild its zip (macOS only).
# Run after scripts/package.sh; the GitHub release workflow runs it when the secrets exist.
#
# Needs these environment variables (the workflow takes them from repository secrets):
#   MACOS_CERT_P12       base64 of a .p12 export of your "Developer ID Application" certificate
#   MACOS_CERT_PASSWORD  the password of that .p12
#   APPLE_API_KEY_P8     base64 of an App Store Connect API key (.p8) for notarisation
#   APPLE_API_KEY_ID     that key's id
#   APPLE_API_ISSUER     the issuer id shown with App Store Connect keys
# Optional: MACOS_SIGN_IDENTITY (default "Developer ID Application", the first one found),
#           XMSOL_ARCH (zip name, as given to build-app.sh; default: uname -m).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
app="$root/dist/XM-rs Solitaire.app"
[ -d "$app" ] || { echo "missing $app; run scripts/package.sh first" >&2; exit 1; }
for v in MACOS_CERT_P12 MACOS_CERT_PASSWORD APPLE_API_KEY_P8 APPLE_API_KEY_ID APPLE_API_ISSUER; do
  [ -n "${!v:-}" ] || { echo "$v is not set" >&2; exit 1; }
done
ver="$(sed -n 's/^version *= *"\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)"
arch="${XMSOL_ARCH:-$(uname -m)}"
identity="${MACOS_SIGN_IDENTITY:-Developer ID Application}"

work="$(mktemp -d)"
kc="$work/signing.keychain-db"
kc_pass="$(uuidgen)"
old_keychains="$(security list-keychains -d user | tr -d '"')"
cleanup() {
  # shellcheck disable=SC2086
  security list-keychains -d user -s $old_keychains 2>/dev/null || true
  security delete-keychain "$kc" 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT

# A temporary keychain holding only the signing certificate.
printf '%s' "$MACOS_CERT_P12" | base64 --decode > "$work/cert.p12"
printf '%s' "$APPLE_API_KEY_P8" | base64 --decode > "$work/key.p8"
security create-keychain -p "$kc_pass" "$kc"
security set-keychain-settings -lut 3600 "$kc"
security unlock-keychain -p "$kc_pass" "$kc"
security import "$work/cert.p12" -k "$kc" -P "$MACOS_CERT_PASSWORD" -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple: -s -k "$kc_pass" "$kc" >/dev/null
# shellcheck disable=SC2086
security list-keychains -d user -s "$kc" $old_keychains

echo "Signing..."
codesign --force --timestamp --options runtime --keychain "$kc" --sign "$identity" "$app"
codesign --verify --strict --verbose=2 "$app"

echo "Notarising (usually a few minutes)..."
ditto -c -k --keepParent "$app" "$work/notarize.zip"
xcrun notarytool submit "$work/notarize.zip" --wait \
  --key "$work/key.p8" --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER" \
  --output-format plist > "$work/notary.plist"
status="$(/usr/libexec/PlistBuddy -c 'Print :status' "$work/notary.plist")"
if [ "$status" != "Accepted" ]; then
  id="$(/usr/libexec/PlistBuddy -c 'Print :id' "$work/notary.plist" 2>/dev/null || true)"
  echo "Notarisation $status" >&2
  [ -z "$id" ] || xcrun notarytool log "$id" \
    --key "$work/key.p8" --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER" >&2 || true
  exit 1
fi
xcrun stapler staple "$app"
spctl --assess --type execute --verbose "$app"

zip="$root/dist/XM-rs-Solitaire-$ver-macos-$arch.zip"
rm -f "$zip"
(cd "$root/dist" && ditto -c -k --keepParent "XM-rs Solitaire.app" "$zip")
echo "wrote $zip (signed and notarised)"
