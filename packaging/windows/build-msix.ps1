<#
.SYNOPSIS
  Build an UNSIGNED (or dev-signed) MSIX from target\release\xmsol-app.exe.
.DESCRIPTION
  Requires the Windows 10/11 SDK (makeappx.exe; signtool.exe only with -DevSign).
  Run `cargo build --release -p xmsol-app` first. Output: dist\XM-rs-Solitaire-<ver>-windows-x86_64.msix
  An unsigned MSIX cannot be installed; use -DevSign to create a throw-away self-signed
  certificate for local testing only.
  -Publisher (or the XMSOL_MSIX_PUBLISHER environment variable) replaces the manifest's DEV
  Publisher; it must be exactly the subject of the certificate that signs the package, e.g.
  "CN=John Draughn, O=John Draughn, L=..., S=..., C=US" for Artifact Signing.
#>
param([switch]$DevSign, [string]$Publisher = $env:XMSOL_MSIX_PUBLISHER)
$ErrorActionPreference = 'Stop'
$root = Resolve-Path "$PSScriptRoot\..\.."
$exe = "$root\target\release\xmsol-app.exe"
if (-not (Test-Path $exe)) { throw "Build the release exe first: cargo build --release -p xmsol-app" }

$kits = "${env:ProgramFiles(x86)}\Windows Kits\10\bin"
$makeappx = Get-ChildItem "$kits\*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
  Sort-Object FullName | Select-Object -Last 1
if (-not $makeappx) { Write-Warning "Windows SDK (makeappx.exe) not found; skipping MSIX."; exit 0 }

$ver = (Select-String -Path "$root\Cargo.toml" -Pattern '^version\s*=\s*"([\d.]+)"').Matches[0].Groups[1].Value
$ver4 = ($ver + '.0').Split('.')[0..3] -join '.'

$stage = "$root\target\msix-stage"
Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory "$stage" | Out-Null
Copy-Item $exe $stage
Copy-Item "$PSScriptRoot\Images" "$stage\Images" -Recurse
Copy-Item "$root\LICENSE.md", "$root\NOTICE.md" $stage
$manifest = (Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw).Replace('@VERSION@', $ver4)
if (-not $Publisher) { $Publisher = 'CN=xmsol-rs Dev' }
$manifest = $manifest.Replace('Publisher="CN=xmsol-rs Dev"', "Publisher=`"$([Security.SecurityElement]::Escape($Publisher))`"")
Set-Content "$stage\AppxManifest.xml" $manifest -Encoding utf8

New-Item -ItemType Directory "$root\dist" -Force | Out-Null
$out = "$root\dist\XM-rs-Solitaire-$ver-windows-x86_64.msix"
& $makeappx.FullName pack /d $stage /p $out /o
if ($LASTEXITCODE -ne 0) { throw "makeappx failed" }

if ($DevSign) {
  $signtool = Join-Path $makeappx.DirectoryName 'signtool.exe'
  $cert = New-SelfSignedCertificate -Type Custom -Subject $Publisher `
    -KeyUsage DigitalSignature -FriendlyName 'xmsol-rs dev' -CertStoreLocation 'Cert:\CurrentUser\My' `
    -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
  & $signtool sign /fd SHA256 /sha1 $cert.Thumbprint $out
  if ($LASTEXITCODE -ne 0) { throw "signtool failed" }
  Write-Host "Dev-signed with a self-signed cert; to install, trust it first (Cert:\CurrentUser\My -> Trusted People)."
}
Write-Host "Wrote $out"
