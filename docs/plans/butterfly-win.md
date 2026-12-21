# Plan: origami butterfly win animation

Branch: `feature/butterfly-win-cascade`

**Status: built.** Code in `crates/xmsol-app/src/win_anim/origami.rs` (paper model) and
`butterfly.rs` (flight and drawing); tests in `crates/xmsol-app/tests/butterflies.rs`. Where it
differs from the plan below:

- The folds are: a centre crease that half-closes like a book, three corner folds per side
  (head notch, tail notch, outer hem) that show the card back, and the hindwings tucking
  behind the forewings. The body, head and antennae are drawn over the centre strip rather
  than folded from it.
- The card tilts during the fold, and flies tilted slightly, so the folds read in 3D.
- Butterflies shrink on crowded boards (up to 0.6 of a card, down to 0.3), so a 4-deck game
  is a swarm rather than a wall.
- The new Options strings are English only, like the other app strings added in XM-rs.
- Frame cost with 208 butterflies at 1920x1000: about 3 ms in a release build.

When a game is won, each card lifts off its foundation, folds itself like origami into a
butterfly, and flutters around the board. After a configurable flight time the butterflies
fly off the edges of the screen, and the "You won" prompt appears.

## How it fits the existing code

Win animations already have a framework in `crates/xmsol-app/src/win_anim/`:

- An animation implements `WinAnimation` (`start`, fixed-step `step`, `launched`, `paint`)
  and is registered in `WIN_ANIMATIONS`. "Random" in Options then includes it automatically,
  and the debug command `--win-demo butterflies --win-at 6` works for free.
- The animation is simulated in fixed 1/120 s steps from a seeded random generator, so the
  same win always plays the same way, and screenshots and tests can jump to any time.
- `launched()` tells the board which cards have left their piles, so the board stops drawing
  them.
- Clicking or pressing a key already skips the animation.

So the new animation is one new module, `win_anim/butterfly.rs`, plus a setting and a slider.
Nothing in the engine or the board drawing changes.

## The look

### 1. Lift (about 0.3 s per card)
The card rises off its foundation: it grows slightly, gains a soft shadow and tilts toward
the viewer. Cards leave one at a time, about every 0.06 s, top card of each foundation in
turn (the existing `launch_order`), so the board empties in a ripple.

### 2. Fold (about 1.2 s)
The card is a sheet of paper with creases, and the fold is driven by hinge angles that
animate from flat (0°) to their final shape, each with an ease-in-out curve and slightly
staggered, so it reads as a sequence of folds:

1. **Centre valley fold:** the card creases down its vertical middle and partly closes like
   a book. This later becomes the body and the wing-flap hinge.
2. **Wing folds:** the top corners fold diagonally outward and up to form the larger
   forewings, and the bottom corners fold down and out to form the smaller hindwings.
3. **Body pinch:** a narrow centre strip folds forward to make the body; two thin crease
   tips flick up as antennae (drawn as short strokes).

Because the folds turn panels over, the **back of the card shows** on the folded parts, just
as real origami shows the other side of the paper. The wings end up patterned with the face
on one side and the current card back on the other.

### 3. Flight (configurable, default 12 s)
- **Flapping:** the left and right wing halves rotate about the body hinge, about 3–5 beats
  a second with a little per-butterfly variation. Faster when climbing, with occasional
  glides where the wings hold open.
- **Wandering flight:** each butterfly steers toward a slowly drifting target with smooth
  noise, so paths loop and swoop rather than travelling straight. Gentle rules keep the
  group pleasant:
  - stay inside the board, with a soft margin that turns butterflies back from the edges;
  - avoid crowding: butterflies push gently away from close neighbours;
  - a slight pull toward the middle of the board, so they spread over the felt.
- **Depth:** each butterfly has a depth that changes slowly. Nearer ones are bigger, move
  faster across the screen and are drawn on top. Shadows on the felt fade with height.
- **Orientation:** the body points along the direction of travel and banks into turns.

### 4. Exit
When the flight time is up, butterflies leave in a staggered wave over about 2 s. Each picks
the nearest edge (or upward), turns toward it, flaps faster and speeds up until it is off the
board. When the last one is gone the animation ends and the win prompt shows.

## Rendering

The board is a 2D egui painter, so the 3D paper is projected on the CPU:

- Each card is a small mesh of panels (centre strip, two forewing and two hindwing panels),
  each panel a grid of a few triangles so perspective looks right (egui's textured
  triangles are affine, so finer grids reduce warping).
- Each frame, panel vertices are transformed by their hinge rotations, the butterfly's
  orientation and position, then put through a simple perspective projection. The result
  is an `egui::Mesh` of textured triangles.
- **Textures:** each card face, plus the card back, is uploaded once as a texture at the
  card's pixel size, reusing the existing `CardBitmaps` rasteriser (it already makes face
  bitmaps for the cascade; I'd add a `back()` alongside `face()`). Triangles facing the
  viewer use the face texture; triangles facing away use the back texture.
- Simple lighting: each panel is shaded by how much it faces the light, so the folds and
  wing beats read clearly.
- Drawing order: back to front by depth, with shadows first.
- Budget: a 4-deck game has 208 cards. At about 40 triangles each that's roughly 8,000
  triangles a frame, which is small for both renderers. The meshes are rebuilt every frame;
  no extra GPU work is needed.

## Setting

- New setting `win_flight_seconds` (default 12, range 3–60) in `crates/xmsol-store`
  settings, with a serde default so old settings files still load.
- In **Options → Animations**, a "Butterfly flight time" slider appears under "Win
  animation" when Butterflies (or Random) is selected.
- English strings in the Fluent files: the animation's name ("Origami butterflies"), its
  description, and the slider label. Other languages fall back to English until translated.

## Safety limits

- A total cap (flight time plus about 10 s) ends the animation even if a butterfly gets
  stuck.
- A butterfly that is still on screen after its exit time plus 4 s is removed.
- Clicking or pressing a key skips to the prompt, as the cascade already does.

## Tests

- **Fold geometry:** at fold progress 0 the mesh exactly matches the flat card. At every
  step, panels that share a crease keep their shared edge (no tearing). At progress 1 the
  outline matches the intended butterfly.
- **Flight:** with the default and the extreme flight times, every butterfly stays inside
  the board (plus margin) during the flight. All leave the board during the exit, and the
  animation reports Finished within its cap.
- **Determinism:** the same seed gives identical positions at the same time.
- **Launch:** `launched()` rises to the card count, and the board stops drawing exactly those
  cards.
- **Setting:** old settings files load with the default, and the value round-trips.
- **Visual check (ignored dev-aid test, like the existing render tests):** renders PNGs at
  fold midpoint, mid-flight and exit for Klondike and a 4-deck Spider game, with a classic and
  a vector theme, for review.
- **Manual:** play it in the debug build with `--win-demo butterflies` on Windows with both
  renderers.

## Steps

1. Add `CardBitmaps::back()` and per-card textures shared with the cascade.
2. Paper model: panels, creases and hinge angles as a function of fold progress, with the
   geometry tests.
3. Projection and mesh building: face/back selection, shading, depth sort. Check with the
   screenshot mode on a single card (`--win-at` at several fold times).
4. Flight: wander steering, separation, margins, depth, banking, flapping, with the flight
   tests.
5. Lift, launch stagger, exit wave, caps; register `INFO` in `WIN_ANIMATIONS`.
6. Setting, slider and strings.
7. Review renders, tune timings and the look in the real app, then run fmt, clippy and the
   tests, and commit.

## Open choices (my defaults in brackets)

- Flight time range and default: [3–60 s, default 12 s].
- Exit direction: [nearest edge or upward] or all upward like a released swarm.
- Whether the cascade's painted trails should have a butterfly equivalent, such as a faint
  sparkle trail: [no, keep the felt clean].
