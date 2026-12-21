<#
.SYNOPSIS
  Build the Windows release packages of XM-rs Solitaire into dist\.
.DESCRIPTION
  1. cargo build --release (unless -SkipBuild).
  2. dist\XM-rs-Solitaire-<ver>-windows-<arch>.zip: a folder with xmsol-app.exe, README.md,
     LICENSE.md and NOTICE.md. The exe needs nothing else.
  3. An MSIX, if the Windows SDK (makeappx.exe) is installed and -NoMsix is not given. It is
     unsigned unless -DevSign; see packaging\windows\build-msix.ps1.
  Prints the SHA-256 of each package. The GitHub release workflow runs this same script.
.EXAMPLE
  pwsh scripts/package.ps1
  pwsh scripts/package.ps1 -SkipBuild -NoMsix
#>
param(
  [switch]$SkipBuild,
  [switch]$NoMsix,
  [switch]$DevSign
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..").Path
Set-Location $root

$ver = (Select-String -Path "$root\Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'aarch64' } else { 'x86_64' }
$exe = "$root\target\release\xmsol-app.exe"

if (-not $SkipBuild) {
  Write-Host "Building XM-rs Solitaire $ver (release)..."
  cargo build --release -p xmsol-app --locked
  if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}
if (-not (Test-Path $exe)) { throw "Missing $exe; run without -SkipBuild." }

$dist = "$root\dist"
New-Item -ItemType Directory $dist -Force | Out-Null
$name = "XM-rs-Solitaire-$ver-windows-$arch"
$stage = "$root\target\package\$name"
Remove-Item "$root\target\package" -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory $stage -Force | Out-Null
Copy-Item $exe, "$root\README.md", "$root\LICENSE.md", "$root\NOTICE.md" $stage
$zip = "$dist\$name.zip"
Remove-Item $zip -ErrorAction SilentlyContinue
Compress-Archive -Path $stage -DestinationPath $zip
Write-Host "Wrote $zip"

$made = @($zip)
if (-not $NoMsix) {
  & "$root\packaging\windows\build-msix.ps1" -DevSign:$DevSign
  $msix = "$dist\XM-rs-Solitaire-$ver-windows-x86_64.msix"
  if (Test-Path $msix) { $made += $msix }
}

Write-Host ""
foreach ($f in $made) {
  $h = (Get-FileHash -Algorithm SHA256 $f).Hash.ToLower()
  Write-Host "$h  $(Split-Path $f -Leaf)"
}
