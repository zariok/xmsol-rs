# Mapping of UI actions to engine calls

The traces replay what the real UI (`xmsol.cpp`: `Tboard::lbuttondown/lbuttonup/lbuttondblclk/rbuttondown`,
`WM_COMMAND` handlers) does for each user gesture. Hit-testing (pixel -> cell/card index) is replaced by
explicit `(cell, ind)` parameters; the driver only generates targets that a mouse could hit
(see "Reachable targets"). Everything else calls the original `Tboard` methods in the same order.
All code lives in `main.cpp` (`uiLeftDownUp`, `execute`). `Tboard::unhide` and `Tboard::testDrag` are
copied verbatim from `xmsol.cpp` into `stubs.cpp` (they are UI-file members but only use engine functions).

Return value `r` recorded per step is defined per action below.

## Options / globals (defaults of a fresh install, as in xmsol.cpp)
`globalAutoplay=1` (autoplay on), `SCORE_UNDO=100, SCORE_WRONG_MOVE=20, SCORE_REDEAL=20, SCORE_UNHIDE=10,
SCORE_FOUNDATION=100, SCORE_BONUS=5000, SCORE_TIME=4`, `notdraw=0`, `speedAccel=1`,
`playtime=0` and never incremented (timer is stubbed; so the win bonus is `cards*5000/52`),
animations irrelevant (the `animate` stub does nothing; it has no effect on game state).
Rules: `rules\standard.xml` loaded with the original `loadRules()`; games are in file order.

## Starting a game
`board.seed = S; board.newGame(game)` (this is what the "Game number" dialog does; "New game" does
`board.newSeed(); board.newGame(board.game)`, i.e. `seed = seedGlobal = seedGlobal*1386674153+265620371`).
NO `autoPlay()` runs after `newGame` (the first autoplay happens after the first user action that calls it).

## Actions

### `["drag", src, ind, dest]` - press on card `ind` of cell `src`, release over cell `dest` (`-1` = over nothing)
```
if finished: r=-1
lbuttondown:
  if cells[src].type == STOCK: r = stockClick(src); autoPlay(); done (no drag; release is a no-op)
  dragInd = ind
  if unhide(src, ind):  r=-3 (autoPlay already done inside unhide); done
  dragCount = Ncards - ind
  if testDrag() != 0:   r=-2; done   (testDrag: dragCount==0 -> 1; else 0 iff some cell accepts testMove(i,src,ind,drag=1))
  dragging = true
lbuttonup:
  n = move(dest, src, ind)      // testMove + move1 + moves++ ; dest=-1 -> 0
  if n: autoPlay()
  r = n                          // 0 = illegal drop
```
`unhide(cell, ind)`: if `hidden[ind] && ind==Ncards-1 && onhid != ONHID_BLOCKED` then `move(cell,cell,MOVE_UNHIDE)`
(counts as a move, scoreUnhide++), `autoPlay()`, returns 1.

### `["click", cell, ind]` - press and release on the same card/cell
Identical to `drag` with `dest = cell` (stock click, unhide, or nothing). The release lands on the same cell,
so `move(cell,cell,ind)` returns 0. `r` as for drag (stock: `stockClick` result, i.e. cards dealt; may be 0).

### `["dblclick", cell, ind]`
Windows delivers DOWN, UP, DBLCLK, UP. Replicated as
```
if finished: r=-1
uiLeftDownUp(cell, ind, cell)           // first click; for a STOCK this already deals once (+autoPlay)
if !finished:                           // lbuttondblclk
   dblclkMove(cell)                     // stock: stockClick again (if Ncards>0); else move top card to first
                                        // CELL/FOUNDATION cell that accepts it (animMove)
   autoPlay()
r = 1 if any cell/score/seed state changed during the whole gesture else 0
```
(the second UP is a no-op: `dragging` is false). A double-click on a stock therefore deals twice.

### `["rclick", cell, ind]` - rbuttondown
```
if finished: r=-1
if unhide(cell, ind): r=-3
else if rightclkMove(cell, ind): autoPlay(); r=1       // stock: stockClick; else best-destination search
else: calcDone(); r=0                                    // (rightclkMove already did scoreWrongMove++ for non-stock)
```

### Menu commands (no `finished` check, no autoPlay unless stated)
| action | call | r |
|---|---|---|
| `["undo"]` | `board.undo()` (`if(undo1()) calcDone()`) | 1 if any state changed else 0 |
| `["redo"]` | `board.redo()` | same |
| `["undoall"]` | `board.undoAll()` | same |
| `["redoall"]` | `board.redoAll()` | same |
| `["ff"]` | `board.autoPlay(1)` (Fast forward: forces `globalAutoplay=1` during the call) | same |

## Reachable targets (what the generator may emit)
* `ind` must be hit-testable: piles with `dir == DIR_NO` expose only their top card (`ind = Ncards-1`);
  other piles expose `ind in [max(0,Ncards-maxShow), Ncards-1]` (hidden cards included - they are clickable).
  Empty cells use `ind = 0`.
* The release point of a drag is described by the destination cell index; it is assumed that the centre of
  the dragged card lands on that cell only. Dropping on nothing = `dest -1`. A click's release is assumed
  to land back on the same cell.
* Not modelled: middle button (reveal), mouse-move, keyboard accelerators equal to the menu commands, new-game
  commands in the middle of a trace, timers/pause, saving/loading positions.

## Action selection (independent PRNG, not the game's)
splitmix64 seeded from (game index, seed). Per step: 55 % a legal move (`testMove>0`, UI-reachable), 8 % random
(mostly illegal) drag incl. `dest=-1`, 7 % click on a stock, 6 % dblclick, 7 % rclick, 6 % undo, 4 % redo,
1 % undoall, 1 % redoall, 2 % ff, 3 % click on a random cell. 150 steps max; a run stops 5 steps after the
game becomes `finished`. The Rust tests replay the recorded actions only, so the PRNG is irrelevant to them.
