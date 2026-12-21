# Themes

A theme is a folder with a `theme.toml` plus the files it references. Bundled themes live
here and are embedded in the executable; your own go in `<config dir>/xmsol/themes/<name>/`
(Windows: `%APPDATA%\xmsol`, Linux: `~/.config/xmsol`, macOS: `~/Library/Application Support/xmsol`).
Every section is optional; a missing part falls back to built-in vector art.

You can also drop plain image files into `<config dir>/xmsol/faces`, `backs`, `cells` and
`backgrounds` (like the original's `cards\`, `back\`, `cell\`, `bkgnd\` folders). Each file
becomes a selectable item, sorted by file name. Formats: png, jpg/jpeg, gif, bmp, svg/svgz
(TIFF is not supported). An SVG used as an image is drawn with its long side at 1536 pixels.
SVG text is not drawn; convert text to paths first.

A card face, back, empty-cell set and table can each be picked from a different theme.

## Slicing rules (identical to the original XM Solitaire)

* **Faces**: a sheet of 13 columns (Ace, 2 ... King) by 4 rows (hearts, diamonds, clubs, spades).
  Card size = `sheet_width / 13` by `sheet_height / 4` using integer division; leftover pixels are ignored.
* **Back**: the whole image, stretched to the card size.
* **Cell**: a horizontal strip of 16 equal slots stretched to the card height:
  slots 0-12 = cell restricted to rank A..K, 13 = free cell, 14 = blocked cell, 15 = redeal button.
  (The strip has no per-suit art; suit hints use the free cell in image themes.)
* **Table**: tiled at native pixel size.
* Rounded corners: `radius = (card_w + card_h) * corner_radius / 400` (original option "corners", default 15).
  The one-pixel outline uses the colour of the sheet pixel at the top centre of the first card.

## SVG card decks

`[cards] kind = "svg"` draws each card from its own SVG file, at exactly the size shown, so
the cards stay sharp at any window size. The folder (default `cards`) holds 52 files named
`<suit>-<rank>.svg`: suits `heart`, `diamond`, `club`, `spade`; ranks `a`, `2` .. `10`, `j`,
`q`, `k` (e.g. `heart-a.svg`, `club-10.svg`, `spade-k.svg`). Any other files there (jokers) are
ignored. The card proportions come from `spade-a.svg`; the art brings its own corners and
border, so use `outline = "none"` and set `corner_radius` to match the art (it shapes the
shadow and highlights). `tools/svg-cards` cuts such files out of a sheet of cards.

## theme.toml

```toml
name = "My theme"            # shown in menus (default: folder name)
author = "..."
license = "..."              # licence of the art; please fill this in
description = "..."
parts_only = false           # true: a deck (cards/backs) only; offered under Cards, Card back ...
                             # but not in the Theme menu (picking it there keeps the default theme)

[cards]
kind = "image"               # "image" | "vector" | "svg" (default: image if `image` is set)
image = "cards.png"          # path relative to the theme folder
folder = "cards"             # kind = "svg": folder of heart-a.svg .. spade-k.svg (default "cards")
columns = 13                 # default 13
rows = 4                     # default 4
card_width = 147             # optional; default sheet_width / columns
card_height = 230            # optional; default sheet_height / rows
rank_order = "ace-low"       # "ace-low" (default) | "ace-high" (2..K, A)
suit_order = ["heart", "diamond", "club", "spade"]   # row order, top to bottom
corner_radius = 15           # percent, 0..50 (default 15)
outline = "auto"             # "auto" | "none" | "#rrggbb"

[cards.vector]               # only for kind = "vector"
four_color = false           # spades black, hearts red, diamonds blue, clubs green
face_color = "#fbfbf8"       # all optional; light/dark defaults come from [ui] base
border_color = "#4a4f58"
red = "#c62828"
black = "#1c1f26"
blue = "#1e5fc2"
green = "#1b7a3a"
court_color = "#eee9d8"
aspect = 0.7396              # width / height

[back]
images = ["back.jpg", "back2.jpg"]   # each becomes a selectable back (ids: theme, theme/back2)
# vector alternative:
# kind = "vector"; color = "#1f4e9c"; pattern_color = "#dbe6f7"; pattern = "lattice" | "stripes" | "solid"

[cell]
image = "cell.jpg"           # strip, see slicing rules
slots = 16                   # default 16 (minimum 16)
free_slot = 13               # defaults 13 / 14 / 15
blocked_slot = 14
redeal_slot = 15
# vector alternative: kind = "vector"; color = "#00000050"

[table]
mode = "tile"                # "tile" | "stretch" | "cover" | "solid" | "gradient" (default: from keys)
image = "table.jpg"
tile_scale = 1.0             # 1.0 = one image pixel per screen pixel
color = "#1b6b3a"            # solid
gradient = ["#3c9a62", "#2a7a4b"]   # top, bottom

[ui]                         # egui look
base = "system"              # "system" (follow the OS) | "light" | "dark"
font_scale = 1.0             # 0.5 .. 3
accent = "#2f7d4f"           # links, hover/active outlines, selection tint
panel_fill = "#202020"
window_fill = "#2a2a2a"
text = "#e0e0e0"
selection = "#2f7d4f80"
drop_highlight = "#ffd54a"   # outline of valid drop targets
[ui.dark]                    # optional overrides when the dark style is active
accent = "#4fb477"
[ui.light]                   # same keys, for light

[anim]
shadow = true                # shadow under cards
shadow_color = "#00000055"
shadow_offset = [1, 2]
shadow_blur = 4
highlight = "#ffd54a"        # selection / hint highlight
```

Colours are `#rgb`, `#rrggbb` or `#rrggbbaa`. Unknown keys are reported as errors so typos
do not go unnoticed; a theme with errors is skipped and the reason is shown in the theme list.

## Bundled themes

| Folder | Look | Art licence |
|---|---|---|
| `classic` | The original "modern" cards, back, table and empty cells | Pixabay vector (link in `_COPYRIGHT_.txt`); the file gives no licence text, see the project's licence notes |
| `classic-small` | The tiny 71x96 built-in images of xmsol.exe | **Unclear**: origin not documented in the original sources |
| `vector-light` | Code-drawn cards, light UI | GPL-3.0-or-later (generated) |
| `vector-dark` | Code-drawn cards (four-colour), dark UI | GPL-3.0-or-later (generated) |
| `aguilar-color`, `aguilar-black-white`, `aguilar-grayscale`, `aguilar-inverted`, `aguilar-platinum` | Chris Aguilar's Vector Playing Cards 3.2, SVG per card | LGPL-3.0, see each `COPYING-cards.txt` |
| `ace-dark`, `ace-white` | Glossy openclipart "ace" cards with their SVG back | Public domain (openclipart.org), see each `COPYING-cards.txt` |

The SVG decks are `parts_only`: they appear under Cards (and the ace backs under Card back),
not in the Theme menu. They are generated by `tools/svg-cards/import.sh` from the source sheets.
