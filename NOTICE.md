# Copyright and licence notices

## XM-rs Solitaire

Copyright (C) 2026 John Draughn

XM-rs Solitaire is free software: you can redistribute it and/or modify it under the terms of
the GNU General Public License as published by the Free Software Foundation, either version 3
of the License, or (at your option) any later version (SPDX: `GPL-3.0-or-later`).

It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even
the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See
[LICENSE.md](LICENSE.md) for the full text of the GNU General Public License, version 3.

## Based on XM Solitaire

XM-rs Solitaire is a derivative work of **XM Solitaire**, Copyright (C) 2005-2024 Petr
Laštovička, <https://github.com/plastovicka/xmsol> (<https://plastovicka.github.io>).

XM Solitaire is distributed under the GNU General Public License without a stated version.
The game rules (`assets/rules/*.xml`), translations, help text, the Classic card art and the
game engine (ported to Rust and checked against the original) come from it. Section 14 of the
GPL lets a program that names no version be used under any version; this derivative uses
version 3 or later, which the LGPL-3.0 card art and the Apache-2.0 Rust libraries it includes
also require.

## Third-party art

Card, back, empty-cell and table images keep their own licences. Each bundled theme lists its
author and licence in `assets/themes/<theme>/theme.toml`; see also `assets/themes/README.md`.

- `classic`, `classic-small`: art bundled with the original XM Solitaire; credits in each
  folder's `_COPYRIGHT_.txt`.
- `aguilar-*`: Vector Playing Cards 3.2, (c) 2011, 2021 Chris Aguilar,
  <https://totalnonsense.com/open-source-vector-playing-cards/>, LGPL-3.0; see each folder's
  `COPYING-cards.txt`.
- `ace-dark`, `ace-white`: openclipart.org "ace" playing cards, public domain.
- `vector-light`, `vector-dark`: drawn by XM-rs Solitaire's own code (GPL-3.0-or-later).

## Rust libraries

The executable includes Rust crates from crates.io (egui, eframe, resvg, image, fluent and
others) under their own licences, mostly MIT and/or Apache-2.0, all compatible with
GPL-3.0. `cargo tree` lists them for a given build.
