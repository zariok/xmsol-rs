# golden-dump

Headless test-oracle generator for the Rust port. It compiles the **unmodified** original
`game.cpp` and `xml.cpp` straight from the C++ source directory (default
`C:\Projects\xmsol-master\source`) together with stubs for the Win32/UI parts, then dumps
reference data into `testdata/golden/` (format: see `testdata/golden/FORMAT.md`; the mapping from
mouse/menu actions to engine calls: see `ACTIONS.md`).

* `pre.h` - forced include (`cl /FI`): original `hdr.h` preamble + redirects `SetWindowText`, `GetDlgItem`,
  `SetTimer`, `KillTimer` to stubs by macro (so `generRules` text is captured, timers do nothing).
* `stubs.cpp` - globals/functions that live in `xmsol.cpp`, `lang.cpp`, `save.cpp` (drawing, status bar,
  `lng()`, `dtprintf`, player-file stats, ...). Functions copied verbatim from the original are marked.
* `main.cpp` - the dump driver (RNG, rules, deals, scripted play traces with its own PRNG).
* `build.ps1` - builds (32-bit, Unicode, `/O2`) into `build/` (git-ignored) and regenerates `testdata/golden`.

```powershell
powershell -File tools\golden-dump\build.ps1                       # build + regenerate
powershell -File tools\golden-dump\build.ps1 -SourceDir D:\other\source -RulesDir D:\other\rules
powershell -File tools\golden-dump\build.ps1 -NoRun                # build only
build\golden-dump.exe <rules dir> <out dir>                        # run manually
```

Requirements: Visual Studio 2022 with the C++ x86 toolset (`vcvars32.bat` is located via vswhere or the
default Community path). Takes about 2 seconds to run; output is byte-identical between runs
(also between /O2 and /Od debug-heap builds) and is ~14 MB.
