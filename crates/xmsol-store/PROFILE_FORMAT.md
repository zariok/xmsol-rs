# Player profile format (JSON, version 1)

One UTF-8 JSON file per player. Written atomically (temp file + rename).
Unknown fields are ignored on read and missing fields take defaults; a file
with `version` greater than the build supports is rejected.

```json
{
  "format": "xmsol-profile",
  "version": 1,
  "player_name": "",
  "game_names": ["Klondike", "Spider"],
  "log": [
    {
      "game": "Klondike", "seed": 12345,
      "date": "2024-05-01T12:34:56Z",
      "time": 321, "moves": 123, "won": true,
      "wrong_move": 1, "redeal": 2, "undo": 3, "unhide": 4, "done": 52
    }
  ],
  "saved": [
    {
      "game": "Spider", "seed": 77, "date": "...", "time": 0, "moves": 0,
      "won": false, "wrong_move": 0, "redeal": 0, "undo": 0, "unhide": 0, "done": 0,
      "history": [ { "src": 1, "dest": 2, "ind": 3, "move_rel": 0 } ]
    }
  ]
}
```

* `date`: RFC 3339 timestamp (legacy files import as UTC from unix seconds).
* `time` (seconds) and `moves` are `u16`; the counters are `u8`; values are
  saturated when recorded (like `toWord`/`toByte` in the original).
* `game_names`: every game name ever seen (first-seen order). On load, any game
  referenced by `log`/`saved` but missing here is appended.
* `saved`: at most one entry per `(game, seed)`; `history` is the engine's raw
  undo/redo list. `move_rel` is the undo-group delta versus the previous move
  (0 for the first), exactly the legacy `TsavedMoveRec.moveRel`.
* The log stores the game *name*, not a numeric id (the legacy id was just an
  index into the name table).
