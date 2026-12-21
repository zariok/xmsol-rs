# Win celebrations

Goal: six new win animations and three features that make a win feel earned. Branch:
`feature/win-celebrations`. It is merged only after the finished work has been checked by hand.

## Shared groundwork

- `win_anim/scene.rs`: poses (position + quaternion), a tilted camera, textured cards with
  smooth edges, ground shadows, additive lights. Used by every new animation.
- `win_anim/paper.rs`: folding models for the crane and the plane, on the crease maths of
  `origami.rs`.
- `WinOptions::length`: how long the show runs (see "Scaled shows").

## Animations

| Id | Show | Ends when |
|---|---|---|
| `dominoes` | Cards stand on edge along a suit outline or the word WIN; the first tips and the wave runs through all of them; a light then runs along the finished shape. | the light has gone round |
| `house` | Cards build a tower level by level. One card too many lands on top, it sways and collapses. | every card lies flat |
| `magician` | One deck: fan, ribbon spread turned over in a wave and back, arc from hand to hand, rosette, square-up. | the deck is square |
| `galaxy` | Night falls, cards spiral into a turning galaxy with trails, collapse to a point and burst out as stars. | the stars have faded |
| `cranes` | Each card folds into a crane; skeins sweep around the board in formation and leave. | all have left |
| `planes` | Each card folds into a paper plane, glides, loops, sometimes bumps into another, and leaves. | all have left |

All are simulated in fixed steps from the game's seed, end by themselves (with a hard cap), and
must work with 1 to 208 cards on any board size.

## Making a win count

1. **Personal bests and streaks.** `xmsol-store::WinReport` is worked out from the player's log
   when a win is recorded: first win, best time, fewest moves, best score, current and best
   streak, total wins. The prompt lists what was achieved; a record adds a gold burst.
   Statistics shows the streaks.
2. **Scaled shows.** A win is *ordinary*, *good* or *grand* (no undo, a record, a hard game, a
   streak). Grand wins run longer and end in a bigger gold burst. Can be switched off.
3. **Replay.** The prompt can play the show again or play another animation.

Opening the new animations one by one with the number of wins was tried and dropped: all are
there from the start.

## Checks

Per animation: same seed gives the same show; it ends before its cap; every position is finite
with 1, 52, 104 and 208 cards; cards leave their piles in order; frame cost. Plus store tests
for the report, app tests for the prompt and replay, and pictures of every phase.
