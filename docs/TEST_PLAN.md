# Test plan

How xmsol-rs is verified: what the automatic suites prove, how to run them, the
known defects they document, and a manual checklist for the things a headless
test cannot judge (looks, feel, real window, real files).

Run everything: `cargo test --workspace` (about 25 s in debug incl. build of
tests, 162 tests) and `cargo test --workspace --release`.

Environment switches:

| Variable | Effect |
|---|---|
| `XMSOL_HEAVY=1` | 10x more proptest cases, longer scripts, 10x more stress actions (core, rules, store). Debug: about 2 min for core. Release: about 1 min. |
| `PROPTEST_CASES=n` | Overrides the case count of any proptest (standard proptest variable). |
| `-- --ignored` | Runs the tests that document known bugs (they fail on purpose; see "Known defects"). |
| `-- --nocapture` | Prints the timing table of `stress_games`. |

## 1. Automatic suites

### xmsol-core (engine)

| Suite | What it proves |
|---|---|
| `golden_rng` | The LCG and `rand`/`randUndo` match the C++ reference sequences (`testdata/golden/rng.json`). |
| `golden_deals` | For all 200 games x 5 seeds (1000 deals) the dealt cells, hidden flags and expanded cell definitions are identical to the original. |
| `golden_rules_text` | The generated rules summary text of all 200 games equals the original's. |
| `golden_traces` | 3 scripted play runs per game, 89,755 steps in total (drags, clicks, double and right clicks, undo/redo, fast forward, stock deals, shuffles): after every step cells, hidden flags and the 12-value state vector (score, moves, done, finished, undo/redo position, seed) are identical to the C++ engine, and the list of legal moves matches. Format: `testdata/golden/FORMAT.md`, `tools/golden-dump/ACTIONS.md`. |
| `layout` | Board scaling, card spacing, coordinates and hit testing (`layout.rs`). |
| `saved_games` | `save_position` / `load_position` round-trip on all 200 games after 60 mixed actions; `move_rel` group encoding. |
| `prop_engine` (new) | Property tests, one random script (seed plus 10-60 gestures; 20-200 heavy) played on **every one of the 200 games** per case, 12 cases (120 heavy). After every gesture: card conservation (the multiset of card bytes across all cells equals the dealt one, nothing lost or duplicated), `cards`/`hidden` lengths equal, `total_cards` constant, `done_percent` in 0..=100, undo/redo positions inside the history, the dealt deck only holds ranks/suits of the game and at most `decks` copies of each card, and when `is_finished` turns true the finish rule of the game holds (`Foundation`: only foundations hold cards; `FullFoundation`: every foundation full; `Fan` is not re-checked from outside) and a `Won` event was emitted. Further properties: `undo_all` returns exactly to the dealt position and `redo_all` to the end of the redo range; every entry of `legal_moves()` agrees with `test_move`, is accepted by `drag` moving exactly `count` cards and changes the cells; any drop `test_move` rejects leaves the cells untouched; the same game+seed+script gives identical cells, state vector and **event stream**; `save_position` -> `load_position` reproduces the cells and move count (for histories without a stale tail, see defects 3 and 4); out-of-range cell/card indices (+-1000) never panic; actions on a board with no game are harmless. |
| `stress_games` (new) | Per game 3,000 (30,000 heavy) random actions: legal drags, stock/double/right clicks, 1-5 undos, 1-3 redos, `undo_all`/`redo_all`, fast forward, new deal after a win. Invariants checked every 8 actions and after wins. Prints the time per action and per `legal_moves()`; in release it fails above 20 ms/action (the 1 ms target is only reported). |

### xmsol-rules (loader)

| Suite | What it proves |
|---|---|
| `standard` | `standard.xml` loads as 200 games; spot checks (Freecell, Klondike, Spider, Pyramid, Gaps); typed model <-> legacy ints round-trip for everything. |
| `golden` | Every game's `Tgame` attributes, cell templates and instantiated cells (incl. `prevInd`) equal the C++ dump. |
| `synthetic` | Shapes (braid, bind, pyramid ...), `under`/`next`, colours, defaults per cell kind, `Tgame::check` adjustments, XML quirks, error messages, lenient mode, invalid legacy values, `prev` cell indices. |
| `dir` | Directory loading order and duplicate names (no override, as in the original). |
| `fuzz_rules` (new) | proptest: 1-3 real games with up to 12 mutations (truncate, bit flips, deletes, duplicates, tokens such as `<`, `&#0;`, huge/negative numbers, attribute and rule words), every truncation point, random bytes, token soup, random text with/without BOM, UTF-16 and Latin-1 renderings. `parse_bytes`, `parse_str`, `parse_legacy` and `parse_legacy_lenient` must return Ok/Err and never panic; lenient results must convert. Also: every mutated game that still loads is dealt, played 20 moves and undone/redone with a 20 s watchdog. 300 cases per property (3,000 heavy). |

### xmsol-store (settings, profile, importers)

| Suite | What it proves |
|---|---|
| unit tests in `src` (34) | Settings TOML and legacy INI mapping, profile JSON versions and forward compatibility, statistics and best scores, `.xol` writer/reader round-trips, corrupt `.xol` inputs error instead of panic, atomic file writes. |
| `real_xol` | A `.xol` written by the **original** game imports with nothing skipped (known seeds and games present). |
| `fuzz_store` (new) | proptest, 400 cases per property (4,000 heavy): random and structurally mutated `.xol` (header words, offsets, lengths, truncation, valid signature plus noise), random/mutated/key-value TOML to `Settings::from_toml`, random text to `parse_legacy_ini`, random/mutated/nested JSON to `Profile::from_json`. Never a panic; whatever loads is exercised (statistics, best scores, lookups) and must serialise and re-parse identically. Garbage profile files on disk give errors. |

### xmsol-i18n

`i18n`: every catalogue parses, English has every key, placeholder counts match
across languages, bundled catalogues equal the files, fallback to English,
legacy numeric id <-> key mapping, `.lng` -> `.ftl` converter (original files
decode cleanly and regenerate identically), help index points at existing
files, the rules modding guide is complete.

### xmsol-app (headless; no window)

| Suite | What it proves |
|---|---|
| unit tests (18) | Shortcut parsing/formatting, default shortcut table, CLI arguments, dialog logic, theme colour/slicing/manifest parsing (unknown keys are errors). |
| `session` | Settings and preferences round-trip; a corrupt settings file falls back to defaults; an unfinished game is saved and restored, a finished or untouched one is not; starting a new game logs the abandoned one; a win is recorded and the saved copy dropped; switching player keeps each profile's game; legacy `.xol` import; random/default game; user rules are added and bad ones reported; light/dark preference migration; toolbar layout persistence; reload/last game use the current seed. |
| `themes` | Every bundled `theme.toml` validates; classic sheets slice like the C++ code; selection overrides (faces/back/cell/table from different themes); user theme folders are scanned; invalid manifests give readable errors; visuals follow theme and preference; **every theme paints headless** without error. |
| `ui_input` | The real egui app driven with synthetic pointer input: drag and drop moves cards like the engine, wrong drops change nothing, stock click and double click deal as specified, right click move, animation catches up with the engine events, undo/redo commands, the game list opens when there is nothing to resume. |
| `shows` | The six 3D win animations: each ends by itself with 1 to 208 cards on small, large and narrow boards, the same seed gives the same show, every position is finite, special wins run longer, the domino shape stays on the board, frame cost with four decks. |

### What the automatic suites do not cover

* Pixel-level appearance (only "paints without error" is checked), real window, DPI, drag feel, animation timing and smoothness.
* Real-time play-time counter, file dialogs, clipboard, OS integration (installers, icons, file association).
* Rules files that make the engine loop (defect 6) or huge repeat/deck counts.
* Windows/Linux/macOS differences beyond what CI builds and runs.
* Translation quality (only structure and placeholders are checked).
* `Fan` finish rule from the outside (it is exercised by golden traces only).

## 2. Known defects found by the suites (tests marked `#[ignore]`)

Run them with `cargo test -p xmsol-core --test prop_engine -- --ignored` and
`cargo test -p xmsol-rules --test fuzz_rules -- --ignored`. Fix, then remove the
`#[ignore]`. Items 2-5 exist in the C++ original, i.e. the port is faithful; the
golden data cannot catch them.

1. `double_click(cell, ..)` with `cell >= cells().len()` panics (index out of bounds in `dblclk_move`); `click`, `drag`, `right_click` reject it. Test: `double_click_out_of_range_cell_does_not_panic`.
2. (FIXED) Clicking an exhausted stock (nothing left, no redeal) with hidden-start tableaus (e.g. Scorpion II) adds junk `MOVE_UNHIDE` undo records, and Undo then turns face-up cards face down. Test: `empty_stock_click_pollutes_history` (seed 1, `click(4,0)` twice, `undo`).
3. A saved game whose history has a stale tail (play, undo, play on, save) can hang `load_position` forever (replay of a no-op stale record never advances `undo_pos`). Test: `stale_history_load_position_terminates`. The app saves unfinished games on exit, so the sequence play/undo/play/quit then restore can freeze the program.
4. The same stale tail can also make `load_position` produce a different (card-conserving) position than the one saved. Test: `stale_history_roundtrip_is_exact`. The property tests only use clean histories.
5. (FIXED) After a redeal, stock cards are flagged face down directly (not via undo records), so redo / `redo_all` / `load_position` of a redeal leave them face up. Cosmetic. Test: `redeal_hidden_flags_survive_redo` (Pyramid seed 1). The property tests ignore the hidden flags of stock cells in redo/load comparisons.
6. Rules with `fill` on a foundation make `auto_play` loop forever (cards ping-pong, undo history grows without bound). Only user-written rules can do this. Test: `fill_on_foundation_loops_forever` in `fuzz_rules.rs`.
7. `drag`/`click`/`double_click` with a card index of `i32::MIN` overflow `len - ind` (panic in debug, wraps in release). Unrealistic for UI input. Test: `extreme_i32_arguments_do_not_panic`.

Defects 2 and 5 were also present in the C++ original and have been fixed on
purpose (decision of the project owner); the generated property scripts no
longer avoid them and the stock hidden flags are compared like all others.

### Intentional differences from the golden traces

Fixing defects 2 and 5 makes 17 steps of `golden_traces.rs` differ from the C++
traces (the golden data is untouched). They are listed in the `INTENTIONAL`
table of that test, which fails if an entry stops differing, if the new
behaviour does not hold, or if any other step differs. The rest of such a run
is not replayed (it has diverged on purpose).

* Defect 2 (kind `A`, 16 steps): Big Spider runs 1/2/3 (steps 128/109/26),
  Easthaven 1/2/3 (73/69/76), Rouge Et Noir 1/2/3 (136/84/55), Scorpion II
  1/2/3 (75/23/34), Spider Two Suits run 2 (56), Triple Easthaven run 1 (119),
  Wasp Baby run 1 (70, double click) and run 2 (68). Click on an exhausted stock:
  no junk undo records. (In C++ the junk also re-enabled autoplay after an undo
  from a foundation, e.g. Easthaven.)
* Defect 5 (kind `B`, 1 step): Pyramid run 1 step 43 (redeal): stock hidden
  flags differ; `undo_all` + `redo_all` restores exactly this position.

## 3. Manual playthrough checklist

Do this on each OS before a release (Windows, Linux, macOS). Use the game list
(F3) or "Game number" (new game with a given number) to pick games. Tick a box
only if the behaviour matches the description in the in-app rules (F1) and the
original game.

### 3.1 Per cell type and deal style

- [ ] **Freecell** (foundation, tableau `alter`, free cells): drag single cards and sequences, the "too many cards" limit follows free cells, double click sends a card to a free cell / foundation, right click moves to the best pile, autoplay to foundations, win shows the finish.
- [ ] **Klondike** (stock + waste, hidden tableau cards, `hide`): stock click deals to waste, empty stock click redeals (limits per game), top face-down card turns up by itself after a move, kings only into empty piles, undo re-hides the card.
- [ ] **Klondike 3** (`deal` > 1): three cards per stock click.
- [ ] **Spider Two Suits** (4 decks, `suit="hs"`) and **Baker's Spider**: complete same-suit K-to-A runs leave the tableau; stock deals one card on every pile and is blocked while a pile is empty (if the rules say so).
- [ ] **Yukon** / **Double Yukon** (`anygroup`): move any face-up group regardless of order; a two-deck game (also **Forty Thieves 1**, **Up or Down**) uses 104 cards and 8 foundations.
- [ ] **Pyramid** (`shape="pyramid"`, `pair="13"`, `redeal`): cards blocked by overlapping cards cannot be picked; pairs summing to 13 vanish; kings go alone; the stock redeals twice.
- [ ] **Gaps** (`deal="gaps"`): redeal collects out-of-place cards, shuffles (`shuffle="rand"`) and re-fills gaps; the counter of redeals in the status bar.
- [ ] **Double Arctica** (`shape="braid"`, 2 decks) and one **Napoleon at ...** game: braid layout looks right at all window sizes, the blocking rules (`blocked`) hold.
- [ ] **Four Seasons** (foundation with `rand` start rank, cells with `anysuit down cont`): the random base rank is shown/used for all four foundations and is the same after "reload game" (F7).
- [ ] **La Belle Lucie** (`shuffle="rand"`, `redeal="2"`, `dir="right"` fans): stock click gathers and shuffles; the shuffle is deterministic per game number; undo of the redeal restores the exact previous layout; redo gives the same shuffle again.
- [ ] **Blind Patience 1** (`onhid="any"`, `hide="all"`): face-down cards turn up when clicked (also when not the top card where the rules allow), score counts unhides.
- [ ] A game with `autoplay="0"` (e.g. **Golf**, **Up or Down**): no automatic moves; "Fast forward" still works.
- [ ] A game with `fill` and one with `deal="bottomtotop"`, one with `shape` `incr2`/`decr2`: layout correct.
- [ ] Finished game: win message, statistics updated, game cannot be moved further (clicks ignored), new game starts.

### 3.2 Common functions

- [ ] Undo, Redo, Undo all, Redo all, Fast forward (menu, toolbar, shortcuts Ctrl+Z family as configured); counters (moves, score, done %) agree after each.
- [ ] New game, New game by number (same number gives the same deal, also after restart), Random game, Last game (F8), Reload game (F7).
- [ ] Mirror left/right and up/down, Spread/Tighten cards, toolbar and status bar toggles survive a restart.
- [ ] Resize the window from tiny to huge and to full screen; maximise/restore; high-DPI display; board stays usable.
- [ ] Drag a card off the board or onto a wrong pile: it returns, no change, no crash. Drag with the mouse outside the window and release.
- [ ] Animations on/off/speed options; a long undo-all with animations does not freeze.

### 3.3 Themes

- [ ] Switch between all bundled themes (classic, classic-small, vector-dark, vector-light) at runtime: faces, back, empty cells and table all change; no flicker or missing art.
- [ ] Mix: faces from one theme, back from another, table from a third; the choice persists after restart.
- [ ] Next/previous shortcuts for faces, backs, cells and backgrounds wrap around.
- [ ] Light/dark preference (and "follow system"): UI colours change, chosen theme stays.
- [ ] A user theme folder in `<config>/xmsol/themes/<name>/` appears in the menu; a broken `theme.toml` shows a readable error and does not stop the program; loose images dropped into `faces`, `backs`, `cells`, `backgrounds` appear as items.
- [ ] Corner radius and card spacing options look right on image and vector themes.

### 3.4 Languages

- [ ] Switch through every language (be, ca, cs, de, en, es, fr, it, pl, ru, sr-Latn, sv): menus, dialogs, status bar, rule texts update immediately; no missing-key placeholders, no clipped text, Cyrillic and accented characters render.
- [ ] The language persists after restart; the in-app help (F1/Help) opens in the language or falls back to English.
- [ ] The rules text of a game (F1 or Rules) reads correctly in at least two languages.

### 3.5 Profiles, statistics, saving

- [ ] Create a second player; the game list, statistics and saved game belong to the active player; switching back restores the first player's unfinished game.
- [ ] Statistics dialog: played/won, percentages, best scores per game and overall; compare with a hand count after 3-4 games (win, abandon, new game over an unfinished one is logged).
- [ ] Play a few moves, undo some, play on differently, quit with the window close button and restart: the same position, move count and undo/redo availability are restored. (Defects 3/4 above: repeat with a game with autoplay or unhide moves, and make sure the program does not freeze while restoring.)
- [ ] Quit without any move: nothing is saved. After a win: no saved copy remains.
- [ ] Kill the program during play (task manager) and restart: profile and settings are intact (atomic writes), at worst the last game is lost.
- [ ] Corrupt `settings.toml` (type garbage into it): the program starts with defaults and says so. Same for a corrupt profile (it must not overwrite it silently).

### 3.6 Legacy import

- [ ] Import a real `.xol` profile written by the original program (via the player dialog): games, statistics, best scores and saved positions appear; a saved position resumes.
- [ ] Import `xmsol.ini` of the original: window size, flip/mirror, spacing, score weights, animations, language and last game map to the new settings.
- [ ] Import a truncated or damaged `.xol`: a clear error message, nothing is lost or overwritten.
- [ ] User rules: put a valid `.xml` into the user rules folder: its games appear in the list and play; put an invalid one: the error names file and line and the other games still load.

### 3.7 Platform

- [ ] Installer/package starts, icon, window title, file locations (`%APPDATA%\xmsol`, `~/.config/xmsol`, `~/Library/Application Support/xmsol`).
- [ ] Keyboard-only play of the menus; shortcuts remappable in Options.
- [ ] 30 minutes of play, memory stays flat (Task Manager / `top`).
