# MODS - Game rules

Rules are simple XML files (standard text files using "extensible markup language" formating) located in the `rules` folder. You shouldn't edit `standard.xml`: create your own file instead as XM-rs Solitaire will parse every XML file located in `rules` on startup. <!-- updated for xmsol-rs -->

## XML basic concept

XML files are human-readable text files designed to organize data using tags. Each tag describes a function and can include attributes, which provides further informations as how to process that function. Tags embed elements (tags, or other), which belongs to their parents:

```xml
<List>
  <NewElement>
    <Name name="One" />
    <Color chroma="blue" />
  </NewElement>
  <NewElement>
    <ElementName name="Two" />
    <Color chroma="red" />
  </NewElement>
</List>
```

In the above example, `<List>` and `<NewElement>` are start-tags, `</List>` and `</NewElement>` are end-tags. `<Name />` and `<Color />` are empty-element tags (the tag close itself). Both `<NewElement>` tags belongs to (are elements of) `<List>`. Tags `<Name>` and `<Color>` are defined for each `<NewElement>`, both tags belong to their direct parent and so on. "name" is an attribute of `<Name>` and "chroma" is an attribute of `<Color>`, these tags (`<Name>` and `<Color>`) differentiate even further each `<NewElement>`.

```xml
<Paint color="blue">chair sheets car</Paint>
water air
<Paint color="red">box ashtray shoes</Paint>
```

In this second example, a list of elements ("chair sheets car", "water air" and "box ashtray shoes") are to be painted. The first list will be paint in "blue", the second list will not be paint at all and the third list will be paint in "red".

Even though both examples use random tag names, the concept remain the same: data is structured through the use of tags.

## Signature tag

The XML file must be signed properly for XM-rs Solitaire to load it, use `<xmsol>` and `</xmsol>` to encase your game rules.

### Tags

- `<xmsol>` — Tag content as an XMSol file.

### Attributes

There is no attribute for this tag.

### Elements

`<game>` is a direct subtag of `<xmsol>`.

## Game tag

### Tags

Encase the rules of a game between `<game>` and `</game>`. There can be more than one `<game>` tag per file, as long as each `<game>` is encased between the `<xmsol>` and `</xmsol>` tags.

- `<game>` — Defines parameters and rules of game.

### Attributes

- `name` — Name of the game as displayed in the rules list
  - `[string]` — Name of the game
- `decks` — How many decks this game requires (default: "1")
  - `[integer]` — Amount of decks
- `autoplay` — Autoplay mode (default: "1")
  - `0` — Forbid autoplay
  - `1` — Allow autoplay
- `pair` — Conditional pairing (default: "0" -- no condition)
  - `[integer]` — The value of both cards must add up to [integer]
  - `suit` — Both cards belongs to the same suit
  - `rank` — Both cards have the same value
  - `rankcolor` — Both cards have the same color and value
- `suit` — Suit(s) required for this game (default: "schd")
  - `s` — Spades cards are required
  - `c` — Clubs cards are required
  - `h` — Hearts cards are required
  - `d` — Diamonds cards are required
- `rank` — Value(s) required for this game (default: "a2345678910jqk")
  - `a` — Aces required
  - `2` — "2" cards required
  - `3` — "3" cards required
  - `4` — "4" cards required
  - `5` — "5" cards required
  - `6` — "6" cards required
  - `7` — "7" cards required
  - `8` — "8" cards required
  - `9` — "9" cards required
  - `10` — "10" cards required
  - `j` — Jacks required
  - `q` — Queens required
  - `k` — Kings required

### Elements

`<stock>`, `<reserve>`, `<tableau>`, `<waste>`, `<foundation>` and `<cell>` are direct subtags of `<game>`.

## Item tags

Defines one or more items (placeholders if you will) per tag; the attributes are shared through every item of the same batch.

### Tags

- `<stock>` — Add one (or more) stock
- `<reserve>` — Add one (or more) reserve
- `<tableau>` — Add one (or more) tableau
- `<waste>` — Add one waste
- `<foundation>` — Add one (or more) foundation
- `<cell>` — Add one (or more) cell

### Attributes

- `repeat` — Amount of items in the batch. (default: "1")
  - `[integer]` — Create [integer] piles.
- `lines` — How many lines are formed through this batch (default: "1")
  - `[integer from 1 to repeat]` — Spread through [integer] lines.
- `x` — Horizontal position of the first item of the batch. (default: "0")
  - `[integer from 0 to 1000]` — Leftmost coordinate of the first item.
- `y` — Vertical position of the first item of the batch. (default: "0", default for tableau: "320")
  - `[integer from 0 to 1000]` — Upmost coordinate of the first item.
- `w` — Width of one item on the board. (default: "1000")
  - `[integer from 0 to 1000]` — Each item is [integer] units wide.
- `h` — Height of one item on the board. (default: "1000")
  - `[integer from 0 to 1000]` — Each item is [integer] units tall.
- `count` — How many cards are distributed through the whole batch. (default: "0")
  - `[integer]` — Distribute [integer] cards through each item in the batch.
- `max` — Maximum amount of cards stacked per item. (default: "255")
  - `[integer]` — Each item can stack up to [integer] cards
- `show` — Maximum amount of visible cards. (default: "255")
  - `[integer]` — Only top [integer] cards are shown. Used in Klondike 3.
- `autoplay` — Autoplay mode
  - `0` — Always disable autoplay
  - `1` — User's setting
  - `base` — Last card can be removed from cell only if there is not a card in another cell which can be placed on this card. Rule must be rank, up or down.
- `deal` — How cards are dealt when the stock/foundation is used (default: "1")
  - `[integer]` — Amount of cards to distribute when the stock is used
  - `fill` — Cards are automatically moved from the stock to free cells
  - `gaps` — All cards except finished sequences are redealt so that there is one free cell after every sequence
  - `bottomtotop` — Bottom card is moved to top on every pile
  - `max` — Cards from the stock are moved to piles so that piles are full (number of cards is equal to "max" attribute).
  - `start` — Any suitable card is placed on this pile during initial deal when a new game starts
  - `start1` — Similar to "start", but no more than one card can be placed on any pile.
  - `start_col` — Similar to "start", but destination pile must be in the same column as pile where the card would be placed.
- `fill` — Cards are automatically moved from this pile to free cells
  - `[integer]` — number of moved cards (usually "1")
- `redeal` — How many times cards can be redealt
  - `[integer]` — Cards can be redealt [integer] times
  - `inf` — Cards can be redealt infinitely
- `shuffle`
  - `rand` — Randomly shuffle cards during redeal.
- `dir` — Defines the direction of the stack (default: "no", default for tableau: "down")
  - `left` — Cards are spreading to the left
  - `right` — Cards are spreading to the right
  - `up` — Cards are spreading upward
  - `down` — Cards are spreading downward
  - `no` — Cards are properly stacked. Only top card is visible.
- `spacing` — Card spacing (default: 100)
  - `[integer]` — Space each card in the stack by [integer] units
- `prev` — index or direction of previous cell, used only if `<prev>` sub-element exists (default: "left")
  - `[integer]` — cell index
  - `left`
  - `right`
  - `up`
  - `down`
- `hide` — Defines what cards are face down in the same stack (default: "0", default for stock: "all")
  - `[positive integer]` — [integer] cards are face down at the bottom of the stack
  - `[negative integer]` — [-integer] cards are face up at the top of the stack
  - `all` — Turn every card face down
  - `odd` — Turn every odd card face down (starts with the highest on the stack)
  - `even` — Turn every even card face down (starts with the second highest on the stack)
- `onhid` — what card can be placed on a hidden (face down) card, the card is not turned automatically if this attribute is defined
  - `any` — any card
  - `k` — only king
- `shape` — How cards are distributed through the batch. (default: "left")
  - `incr` — Add one more card for each new item
  - `decr` — Remove one card for each new item
  - `incr2` — Add two more cards for each new item
  - `decr2` — Remove two cards for each new item
  - `pyramid` — Each row has one more cell than previous row. Rows overlap. Every card (except bottom row) is blocked by 2 cards.
  - `braid` — Odd rows have 1 card. Even rows have 2 cards. Rows overlap.
  - `bind` — Even rows are shifted half card size rights. Rows overlap.
  - `left` — All cells have same number of cards. Extra cards are distributed from left if total number of cards is not divisible by number of stacks.
  - `right` — Extra cards are distributed from right.
  - `center` — Extra cards are in the center.
  - `side` — Extra cards are at both sides.
  - `first` — The first stack can have less cards than other stacks.
  - `last` — The last stack can have less cards than other stacks.
- `under` — cell is blocked if there is any card on waste or on the next cell
  - `next` — The first cell in the next batch.
  - `next+1` — The second cell in the next batch.
  - `waste` — waste
- `under2` — same meaning as under, use this attribute if this cell is blocked by two cells

### Values

Inner text contains words separated by spaces.

**The first card rank:**

- `a` — ace
- `2`
- `3`
- `4`
- `5`
- `6`
- `7`
- `8`
- `9`
- `10`
- `j` — jack
- `q` — queen
- `k` — king
- `no` — Spaces cannot be filled
- `rand` — random base (random rank is designated when new game is started)
- `rand+1` — random base + 1
- `base` — same base (all cells with this rule have same rank)
- `anyrank` — any rank
- `king4` — at first all kings and then any card
- `ak` — ace or king

**The first card suit:**

- `s` — spades
- `c` — clubs
- `h` — hearts
- `d` — diamonds
- `red` — hearts or diamonds
- `black` — spades or clubs
- `hdcs` — hearts, diamonds, clubs, spades (in that order, when repeat=4)
- `hsdc` — hearts, spades, diamonds, clubs
- `cdhs` — clubs, diamonds, hearts, spades
- `anycolor` — any suit

**Sequence suit:**

- `anysuit` — any suit
- `suit` — same suit
- `diffsuit` — different suit
- `color` — same color
- `alter` — alternating color

**Sequence rank:**

- `anyseq` — any
- `noseq` — No building
- `rank` — same rank
- `down` — descending
- `up` — ascending
- `updown` — up or down
- `down2` — descending odd/even
- `up2` — ascending odd/even
- `updown2` — up or down odd/even
- `updownequ` — up or down or same
- `osmosis` — previous pile has a card of the same rank as the moved card
- `synch` — previous pile is fully completed
- `lower` — lower
- `higher` — higher
- `upequ` — up or same
- `downequ` — down or same
- `cont` — continual

**Moving group of cards:**

- `group` — yes
- `all` — all 13 cards
- `nogroup` — no
- `noempty` — not all cards
- `anygroup` — any sequence
- `pilegroup` — entire pile regardless of sequence
- `fillempty` — to empty cell
- `anygroupfreecell` — any sequence when free cells

**Move only from:**

- `stock`
- `reserve`
- `tableau`
- `waste`
- `foundation`
- `cell`

**Default rules:**

- `foundation` — a up suit
- `tableau` — down
- `reserve` — no noseq
- `stock` — no noseq
- `waste` — stock
- `cell` — no

### Elements

<!-- updated for xmsol-rs -->
These elements are placed inside an item tag (`<foundation>`, `<tableau>`...). Their text contains the same kind of words as the item tag itself.

- `out` — rules for moving cards out of this cell
- `same` — rules for moving cards from cells of the same type
- `prev` — rules for previous cell (osmosis or synch)
- `init` — rules for initial deal when new game is started

### Notes on the words

<!-- updated for xmsol-rs -->

- Words may be combined in any order in the same text, for example `<tableau>alter down group</tableau>`. Two words that set the same property (for example `up` and `down`) cannot be used together; the file is then reported as having overlapping rules. Unknown words are reported as errors with the line and column.
- The suit words are also accepted in the long form: `spade`, `club`, `heart`, `diamond` (in addition to `s`, `c`, `h`, `d`).
- The cell-type words (`stock`, `reserve`, `tableau`, `waste`, `foundation`, `cell`) restrict where cards may come from. In the text of an item tag they mean "move only from" these piles; inside `<out>` they mean "move only to" these piles.
- `<init>` holds the rules used for the initial deal, `<out>` the rules for taking cards out of the pile, `<same>` the rules for moves between piles of the same type, and `<prev>` the rules relative to the previous pile (see the `prev` attribute).

### Example

<!-- updated for xmsol-rs -->

A complete game definition. This is the Freecell entry of `standard.xml`: four foundations starting at horizontal position 590, eight tableau piles that are built in alternating colors (the default direction is `down`), and four free cells in a row 400 units wide.

```xml
<xmsol>
  <game name="Freecell">
    <foundation repeat="4" x="590"/>
    <tableau repeat="8">alter</tableau>
    <cell repeat="4" w="400"/>
  </game>
</xmsol>
```
