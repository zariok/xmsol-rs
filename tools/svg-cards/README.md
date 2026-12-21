# svg-cards

Cuts SVG sheets of playing cards into one SVG per card, the layout `[cards] kind = "svg"`
themes use (`heart-a.svg` .. `spade-k.svg`, see `assets/themes/README.md`).

It renders the sheet to find each card (the islands of opaque pixels of the most common
size), then writes, for every card, the sheet's own XML for just the elements that reach
into that card, plus the gradients and other definitions they use, with the viewBox set to
the card. Drawings are copied byte for byte; cards that contain text are re-saved through
usvg so the text becomes paths (the game does not draw fonts).

```sh
# list the cards found, in reading order
cargo run --release -- regions sheet.svg
# rows top to bottom: a suit (A..K), suit@10 (A..10), or names:a,b,c for other cards
cargo run --release -- split sheet.svg out "club;heart;spade;diamond;names:joker-1,joker-2" "credit comment"
# rebuild the bundled SVG themes from the source sheets
./import.sh <folder with the sheets>
```

`SVG_CARDS_ALPHA` (default 200) is the opacity a pixel needs to count as card; lower it for
cards with see-through faces (e.g. 20). Not part of the game's workspace.
