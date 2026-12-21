# Building and packaging

XM-rs Solitaire is a Cargo workspace; the app is the `xmsol-app` crate. Everything (rules,
themes, translations, help, icon) is embedded in the executable, so the binary runs
standalone, with no asset folders next to it. Settings and profiles are stored in the user's
data/config directory (folder name `xmsol`, unchanged from earlier builds).

```
cargo build --release -p xmsol-app      # target/release/xmsol-app[.exe]
cargo test --workspace
```

Linux needs `libxkbcommon-dev libgtk-3-dev libwayland-dev` (Debian/Ubuntu names).

## Release packages (local)

One script per system builds the release binary and packages it into `dist/`, printing each
package's SHA-256:

| On | Command | Produces |
|---|---|---|
| Windows | `pwsh scripts/package.ps1` | `XM-rs-Solitaire-<ver>-windows-x86_64.zip`, and `.msix` if the Windows SDK is installed |
| Linux | `scripts/package.sh` | `xm-rs-solitaire-<ver>-linux-<arch>.tar.gz` |
| macOS | `scripts/package.sh` (add `--universal` for arm64 + x86_64) | `XM-rs Solitaire.app` and `XM-rs-Solitaire-<ver>-macos-<arch>.zip` |

Options: `-SkipBuild` / `--skip-build` package an existing build; on Windows `-NoMsix` skips
the MSIX and `-DevSign` signs it with a throw-away certificate. Each package contains the
program, `README.md`, `LICENSE.md` and `NOTICE.md`.

The version comes from `version` in the root `Cargo.toml`.

Each system's package has to be built on that system: the GUI libraries (and macOS's
`lipo`, `iconutil` and `ditto`) make cross-compiling impractical. The GitHub workflow below
builds all three.

The scripts call the per-format packagers, which can also be run alone after a release build:

- `packaging/windows/build-msix.ps1`: MSIX (needs the Windows SDK's `makeappx.exe`).
- `packaging/linux/build-tarball.sh`: tarball with `bin/xmsol-app`, desktop file, AppStream
  metainfo and hicolor icons.
- `packaging/macos/build-app.sh`: app bundle and zip. `XMSOL_BIN` packages a specific binary
  (for example a `lipo`-made universal one).
- `packaging/macos/sign-notarize.sh`: signs, notarises and re-zips that app (see Signing).

## Releases on GitHub

`.github/workflows/release.yml` builds the packages on GitHub's own runners with the same
scripts:

1. Set `version` in `Cargo.toml` (for example `1.1.0`) and commit.
2. Tag and push: `git tag v1.1.0 && git push origin v1.1.0`.
3. The workflow checks that the tag matches `Cargo.toml`, then builds on `windows-latest`,
   `ubuntu-22.04` (older glibc, so the binary runs on more distributions) and `macos-latest`
   (universal binary).
4. It signs the packages for each system whose signing settings exist (see Signing).
5. It creates a **draft** GitHub release with the packages, a `SHA256SUMS.txt` and generated
   release notes. Check it, then press Publish.

Running the workflow by hand from the Actions tab builds the packages as downloadable
workflow artifacts without creating a release. `.github/workflows/ci.yml` runs formatting,
clippy, the tests and a release build on all three systems for every push and pull request.

### Signing

The release workflow signs each system's packages only when that system's settings are
present (repository **Settings → Secrets and variables → Actions**); without them it builds
unsigned packages and notes it in the run summary. Unsigned, Windows SmartScreen warns on
first run and macOS needs right-click, Open. An unsigned MSIX cannot be installed, so it is
left out of unsigned Windows builds.

**Windows: [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/quickstart)**
(signs `xmsol-app.exe` before it is zipped, then the MSIX). The workflow logs in to Azure with
OpenID Connect: create an app registration with a federated credential for this repository
(see the [artifact-signing-action OIDC notes](https://github.com/Azure/artifact-signing-action/blob/main/docs/OIDC.md))
and give it the *Artifact Signing Certificate Profile Signer* role on the signing account.

| Kind | Name | Value |
|---|---|---|
| Secret | `AZURE_CLIENT_ID` | the app registration's client id |
| Secret | `AZURE_TENANT_ID` | the Azure tenant id |
| Secret | `AZURE_SUBSCRIPTION_ID` | the subscription holding the signing account |
| Variable | `ARTIFACT_SIGNING_ENDPOINT` | the account's region endpoint, e.g. `https://eus.codesigning.azure.net/` |
| Variable | `ARTIFACT_SIGNING_ACCOUNT` | the signing account name |
| Variable | `ARTIFACT_SIGNING_PROFILE` | the certificate profile name |
| Variable | `MSIX_PUBLISHER` | the certificate's exact subject, e.g. `CN=John Draughn, O=John Draughn, L=…, S=…, C=US` |

`MSIX_PUBLISHER` replaces the placeholder `Publisher` in `AppxManifest.xml` (locally:
`-Publisher` on `build-msix.ps1` or the `XMSOL_MSIX_PUBLISHER` environment variable). A
Microsoft Store submission needs no certificate: upload the MSIX built with the identity
Partner Center assigns, and the Store signs it.

**macOS: Apple Developer ID** (Apple Developer Program). `packaging/macos/sign-notarize.sh`
signs the app with the hardened runtime, notarises it and staples the ticket.

| Secret | Value |
|---|---|
| `MACOS_CERT_P12` | base64 of the "Developer ID Application" certificate exported as `.p12` (`base64 -i cert.p12`) |
| `MACOS_CERT_PASSWORD` | the `.p12` password |
| `APPLE_API_KEY_P8` | base64 of an App Store Connect API key (`.p8`, Developer access) |
| `APPLE_API_KEY_ID` | that key's id |
| `APPLE_API_ISSUER` | the issuer id shown on the App Store Connect keys page |

**Linux:** unsigned; `SHA256SUMS.txt` covers integrity. An AppImage or Flatpak could be added
later (see below).

## Icons

`packaging/icons/make_icons.py` (needs Pillow) draws the icon and writes `icon-*.png`,
`xmsol.ico` and the MSIX logos in `packaging/windows/Images`. The generated files are committed;
rerun the script only when changing the design. The window icon at runtime is `icon-256.png`.

## Windows

`build.rs` embeds `xmsol.ico` and version info (product name, copyright) via `winresource`.
Release builds use the GUI subsystem (no console window); when started from a terminal the app
attaches to the parent console, so `--screenshot` errors are still printed.

The identity in `AppxManifest.xml` is a development placeholder (the original Store identity
belongs to the original author); signed builds replace its `Publisher` (see Signing).

## Linux

Optional AppImage with [linuxdeploy](https://github.com/linuxdeploy/linuxdeploy): extract the
tarball, then

```
linuxdeploy --appdir AppDir \
  -e xm-rs-solitaire-*/bin/xmsol-app -d xm-rs-solitaire-*/share/applications/xmsol.desktop \
  -i xm-rs-solitaire-*/share/icons/hicolor/256x256/apps/xmsol.png --output appimage
```

## Licence

GPL-3.0-or-later, see `LICENSE.md` and `NOTICE.md`.
