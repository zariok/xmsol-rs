<#
 Builds the golden-dump tool (original game.cpp + xml.cpp compiled UNMODIFIED from $SourceDir,
 plus stubs) into tools/golden-dump/build/ and regenerates testdata/golden.
 Usage: powershell -File build.ps1 [-SourceDir C:\Projects\xmsol-master\source] [-RulesDir <dir with *.xml>] [-OutDir <testdata\golden>] [-NoRun]
#>
param(
  [string]$SourceDir = 'C:\Projects\xmsol-master\source',
  [string]$RulesDir  = '',
  [string]$OutDir    = '',
  [switch]$NoRun
)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
if (-not $RulesDir) { $RulesDir = Join-Path (Split-Path -Parent $SourceDir) 'rules' }
if (-not $OutDir)   { $OutDir = Join-Path (Split-Path -Parent (Split-Path -Parent $here)) 'testdata\golden' }
$build = Join-Path $here 'build'
New-Item -ItemType Directory -Force $build | Out-Null

$vcvars = $null
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path $vswhere) {
  $inst = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
  if ($inst) { $vcvars = Join-Path $inst 'VC\Auxiliary\Build\vcvars32.bat' }
}
if (-not $vcvars -or -not (Test-Path $vcvars)) {
  $vcvars = 'C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars32.bat'
}
if (-not (Test-Path $vcvars)) { throw "vcvars32.bat not found" }

$exe = Join-Path $build 'golden-dump.exe'
# 32-bit (like the shipped game), Unicode build (like "Release Unicode"), original sources untouched.
$cl = "cl /nologo /O2 /EHsc /MT /W1 /DWIN32 /DNDEBUG /DUNICODE /D_UNICODE /I`"$SourceDir`" /FI`"$here\pre.h`" " +
      "/Fo`"$build\\`" /Fe`"$exe`" " +
      "`"$SourceDir\game.cpp`" `"$SourceDir\xml.cpp`" `"$here\stubs.cpp`" `"$here\main.cpp`" " +
      "/link /NOLOGO user32.lib kernel32.lib"
$cmd = "`"$vcvars`" >nul && $cl"
cmd /c $cmd
if ($LASTEXITCODE -ne 0) { throw "build failed" }
if ($NoRun) { return }
& $exe $RulesDir $OutDir
if ($LASTEXITCODE -ne 0) { throw "golden-dump failed" }
