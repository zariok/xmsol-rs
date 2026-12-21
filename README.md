# XM-rs Solitaire

**200 solitaire card games for Windows, Linux and macOS: Freecell, Klondike, Spider, Pyramid,
Gaps, Golf, Yukon and many more.**

> **XM-rs Solitaire is based on [XM Solitaire](https://github.com/plastovicka/xmsol) by
> Petr Laštovička.** It is a rewrite of his program in Rust. The games, their rules, the
> deals, the translations and the help come from his work; see
> [Attribution](#attribution) at the end of this page.

![Klondike with the Classic theme](docs/screenshots/klondike-classic.png)

## Features

Everything the original does is still here:

- 200 games, each defined in XML (`assets/rules/standard.xml`). Add your own games by
  dropping an XML file into the rules folder.
- Right-click sends a card to the best pile, double-click sends it to a free cell, and whole
  columns move at once when there are enough free cells.
- Unlimited undo and redo, saved games, per-player statistics, scores and best times.
- Shuffle numbers: the same number gives the same deal as the original program.
- Player profiles. Existing `.xol` files from the original import directly.
- Twelve languages: English, Czech, German, French, Spanish, Italian, Polish, Russian,
  Belarusian, Catalan, Serbian (Latin) and Swedish.

## What's new in XM-rs Solitaire

### Rewritten in Rust

- The whole program is now Rust: the game engine, rules loader, settings and profiles,
  translations and user interface.
- The engine was ported line by line and is checked against the original C++. A test
  harness built the original engine headless, played every game and recorded over 88,000
  steps; the Rust engine reproduces them exactly, apart from the bug fixes listed below.
- One self-contained executable: rules, themes, translations and help are built in, so
  nothing else needs installing.
- Property, stress and fuzz tests cover the engine, the rules loader and the profile
  importer.

### Cross-platform with GPU rendering

- Runs natively on Windows, Linux (X11 and Wayland) and macOS (Apple Silicon and Intel).
- Drawn on the GPU with [egui](https://github.com/emilk/egui): OpenGL by default on Windows,
  wgpu (Vulkan, Metal or DirectX 12) elsewhere, selectable with `--renderer`.
- Sharp on high-DPI screens and resizes smoothly, including very wide monitors.
- Cards grow to fill the window: the card size is fitted to each game's layout, and long
  columns squeeze together instead of running off the board.
- Light and dark interface modes, following the system setting or chosen by hand.

### Animations

- **Autoplay sparkles:** before autoplay moves a card to a foundation, the card pulses with a
  glow, a ring spreads out and sparkles fly off it.
- **Chains speed up:** in a run of automatic moves each card plays 1.5 times faster than the
  one before for the first three, then holds at about 3.4 times. A 52-card finish takes about
  12 seconds instead of 39.
- Clicks made during an autoplay chain wait and replay in order once it finishes, so the
  animation is never cut short.
- **Win animations:** cards leap off the foundations, bounce along the board and leave
  trails behind them; or each card folds itself, origami style, into a paper butterfly that
  flutters around the board for a time you choose, then flies away; or a fireworks show at
  night, where each card climbs into the sky on a tail of sparks and bursts into the shape of its
  suit, building up to a grand finale; or the cards drift down like falling leaves, swinging
  and spinning, and land flat in a loose pile across the whole bottom of the board.
- **Six more to win:** a domino run, a house of cards, a card magician, a galaxy of cards, a flock of
  paper cranes and a squadron of paper planes open one by one as you win games (or all at once,
  in Options). Any of them can be played again from the win prompt.
- **Records and streaks:** the win prompt tells you about a best time, fewest moves, best score
  or winning streak, with a burst of gold for records; special wins get a longer show.
- Pulse and move speeds are adjustable in Options, and the effects can be switched off.

### More cards and themes

- **Vector cards** drawn in code at any size, in light and dark (four-colour) styles, with
  faces laid out so that no parts ever overlap.
- **Seven SVG card decks**, drawn crisply at the exact size needed:
  - five versions of Chris Aguilar's Vector Playing Cards: colour, black-and-white,
    greyscale, inverted and platinum;
  - two glossy "ace" decks from openclipart, light and dark, with matching backs.
- The original Classic art and the tiny built-in deck from the original program.
- Card faces, backs, empty cells and table backgrounds can be mixed freely. Your own image
  folders (PNG, JPEG, GIF, BMP or SVG) and your own themes (`theme.toml`) are supported.
- Clear symbols on empty piles that can be redealt, or that are blocked.

![The bundled SVG card decks](docs/screenshots/svg-decks.png)

### Help for new players

- **The Rules window explains every game in plain language:** the goal, how the cards are
  dealt, what can be placed on each pile, how groups move and how the stock works. It is
  built from each game's own rule definition, so all 200 games are covered.
- Pointing at a section outlines the piles it describes on the board.
- Hand-written guides with first moves and tips for 25 popular games, including Klondike,
  Freecell, Spider, Pyramid, Golf, Yukon and Canfield.
- The full help is built in and written in Markdown.

![The Rules window outlining the tableau](docs/screenshots/rules-window.png)

### Bug fixes

Bugs fixed from the original program:

- Clicking an empty stock in some games recorded extra undo steps, and undoing them later
  turned face-up cards face down (for example in Scorpion II).
- After a redeal, cards turned face down in the stock came back face up after redo or after
  loading a saved game.
- Restoring a saved game could hang, or restore a different position, after playing, undoing
  and then making a different move.
- Two out-of-bounds memory reads in the engine.
- Two headings in the Czech help were swapped.

The engine is also hardened: a user rules file that fills a foundation can no longer make
autoplay loop forever, and out-of-range pile or card numbers are rejected instead of
crashing.

### Settings and files

- Settings are a readable TOML file and profiles are JSON. Settings from the original
  program's INI file are imported.

![Freecell with the Vector Dark theme](docs/screenshots/freecell-vector-dark.png)

## Download

Release packages are attached to the project's GitHub releases:

| System | Package |
|---|---|
| Windows 10/11 (x64) | `XM-rs-Solitaire-<version>-windows-x86_64.zip`: unzip and run `xmsol-app.exe` |
| Linux (x86_64) | `xm-rs-solitaire-<version>-linux-x86_64.tar.gz`: run `bin/xmsol-app`, or install it with the included desktop file and icons |
| macOS 11 or later (universal) | `XM-rs-Solitaire-<version>-macos-universal.zip`: the app is not notarised, so right-click it and choose Open the first time |

## Building from source

Install [Rust](https://rustup.rs) (stable), then:

```
cargo run --release -p xmsol-app
```

Linux also needs `libxkbcommon-dev libgtk-3-dev libwayland-dev` (Debian/Ubuntu names).

To build the release packages for the system you are on:

```
pwsh scripts/package.ps1        # Windows: zip, plus an MSIX if the Windows SDK is installed
scripts/package.sh              # Linux: tarball; macOS: .app in a zip (--universal for both CPUs)
```

They are written to `dist/`. [docs/BUILDING.md](docs/BUILDING.md) covers packaging and the
GitHub release workflow, and [docs/TEST_PLAN.md](docs/TEST_PLAN.md) covers testing.

### Project layout

| Crate | Purpose |
|---|---|
| `xmsol-core` | Game engine: cards, rules model, deals, moves, undo, scoring and the plain-language rules. No I/O, no UI. |
| `xmsol-rules` | Reads the rule XML (`assets/rules/*.xml`). |
| `xmsol-store` | Settings, player profiles, saved games and the `.xol` importer. |
| `xmsol-i18n` | Translations (Fluent), help pages and game guides. |
| `xmsol-app` | The desktop app: board, themes, animations and dialogs. |

`tools/golden-dump` builds the original C++ engine headless to produce `testdata/golden`, the
reference data the Rust engine is checked against.

## Licence

XM-rs Solitaire is free software under the GNU General Public License, version 3 or later.
See [LICENSE.md](LICENSE.md) for the licence and [NOTICE.md](NOTICE.md) for copyright
notices and the licences of the bundled card art.

## Attribution

XM-rs Solitaire is based on **XM Solitaire**:

- Copyright © 2005-2024 Petr Laštovička
- Source: <https://github.com/plastovicka/xmsol>
- Website: <https://plastovicka.github.io>
- Licence: GNU General Public License

The game rules, deal algorithm, scoring, translations, help text and Classic card art come
from XM Solitaire. Its translators were Marcin Zalewski, David Lecaude, Xavi, iervit and
Raymond Fürst.

Card art:

- Vector Playing Cards 3.2, © 2011, 2021 Chris Aguilar, LGPL-3.0,
  <https://totalnonsense.com/open-source-vector-playing-cards/>
- "Ace" playing cards from [openclipart.org](https://openclipart.org), public domain.
- The Classic card set credits are in `assets/themes/classic/_COPYRIGHT_.txt`.

XM-rs Solitaire © 2026 John Draughn.
