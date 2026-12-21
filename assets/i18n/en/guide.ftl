# Readable game rules ("Rules" window), written by hand (not generated).
# The text is assembled by `xmsol_core::guide`: every message is a sentence or a fragment
# used inside one. Selector words: $kind is foundation, tableau, reserve, cell, stock, waste
# (and freecell in titles); $dir and $suit are listed at guide-dir and guide-suit.
# A language without this file shows the guide in English.

guide-heading-rules = The rules in detail
guide-heading-details = Rule details
guide-hover-hint = Point at a section to see its piles on the board.

## Section titles

guide-title-goal = Goal
guide-title-pairs = Pairs
guide-title-pile = { $kind ->
    [foundation] { $n ->
        [one] Foundation
       *[other] Foundations ({ $n })
    }
    [tableau] { $n ->
        [one] Tableau (1 pile)
       *[other] Tableau ({ $n } piles)
    }
    [reserve] { $n ->
        [one] Reserve
       *[other] Reserve ({ $n } piles)
    }
    [freecell] { $n ->
        [one] Free cell
       *[other] Free cells ({ $n })
    }
    [stock] Stock
    [waste] Waste
   *[cell] { $n ->
        [one] Cell
       *[other] Cells ({ $n })
    }
}

## Pile names inside sentences

guide-kind = { $n ->
    [one] { $kind ->
        [foundation] foundation
        [tableau] tableau pile
        [reserve] reserve
        [stock] stock
        [waste] waste
       *[cell] cell
    }
   *[other] { $kind ->
        [foundation] foundations
        [tableau] tableau piles
        [reserve] reserve piles
        [stock] stocks
        [waste] wastes
       *[cell] cells
    }
}
guide-list-or = { $a } or { $b }
guide-list-and = { $a } and { $b }
guide-list-comma = { $a }, { $b }

## Cards

guide-card = { $suit ->
    [red] { $rank ->
        [0] a red card
        [1] a red Ace
        [8] a red 8
        [11] a red Jack
        [12] a red Queen
        [13] a red King
       *[other] a red { $rank }
    }
    [black] { $rank ->
        [0] a black card
        [1] a black Ace
        [11] a black Jack
        [12] a black Queen
        [13] a black King
       *[other] a black { $rank }
    }
   *[any] { $rank ->
        [1] an Ace
        [8] an 8
        [11] a Jack
        [12] a Queen
        [13] a King
       *[other] a { $rank }
    }
    [hearts] { guide-card-in-suit }
    [diamonds] { guide-card-in-suit }
    [clubs] { guide-card-in-suit }
    [spades] { guide-card-in-suit }
}
guide-card-in-suit = { $rank ->
    [0] a card
    [1] an Ace
    [8] an 8
    [11] a Jack
    [12] a Queen
    [13] a King
   *[other] a { $rank }
} of { $suit }
guide-cards = { $rank ->
    [0] { $suit ->
        [red] red cards
        [black] black cards
        [any] cards
       *[other] { $suit }
    }
    [1] Aces
    [11] Jacks
    [12] Queens
    [13] Kings
   *[other] { $rank }s
}

## Building

guide-dir = { $dir ->
    [down] down
    [up] up
    [updown] up or down
    [down2] down by two ranks
    [up2] up by two ranks
    [updown2] up or down by two ranks
    [same] with cards of the same rank
    [updownsame] up, down or with the same rank
    [upsame] up or with the same rank
    [downsame] down or with the same rank
    [higher] with any higher card
    [lower] with any lower card
   *[any] with any card
}
guide-suit = { $suit ->
    [same] in the same suit
    [diff] in a different suit
    [color] in the same color
    [alter] in alternating colors
   *[any] regardless of suit
}

## Goal

guide-goal-foundation = Move all { $n } cards to the foundations.
guide-goal-spider = Build sequences of { $len } cards on the tableau, from { $first } { guide-dir } { guide-suit }. A complete sequence can be moved to a foundation; you win when all { $n } cards are there.
guide-goal-pairs = Remove all { $n } cards from the table in pairs (see Pairs).
guide-goal-full = Fill every foundation ({ $n } cards). Cards that are left elsewhere don't matter.
guide-goal-fan = There are no foundations to fill: arrange the cards so that every pile holding cards is one complete sequence, built as described below.
guide-goal-ranks = There are no foundations to fill: gather the cards so that every pile holding cards has the { $n } cards of one rank.
guide-goal-rows = Arrange the cards in order: every card must follow the card before it, as described below.
guide-decks = It is played with { $n } decks ({ $cards } cards).
guide-only-suits = { $n ->
    [one] Only { $suits } are used.
   *[other] Only { $suits } are used.
}
guide-only-ranks = Only these ranks are used: { $ranks }.
guide-suit-name = { $suit }
guide-rank-name = { $rank ->
    [1] Ace
    [11] Jack
    [12] Queen
    [13] King
   *[other] { $rank }
}

## Pairs

guide-pair-sum = Drop a card on another card to remove both when their ranks add up to { $sum } (Ace = 1, Jack = 11, Queen = 12, King = 13).
guide-pair-high = Two cards that are both higher than { $sum } also make a pair.
guide-pair-suit = Drop a card on another card of the same suit to remove both.
guide-pair-rank = Drop a card on another card of the same rank to remove both.
guide-pair-rankcolor = Drop a card on another card of the same rank and color to remove both.
guide-pair-discard = Removed pairs are put here.

## The deal

guide-deal-equal = { $piles ->
    [one] It starts with { $each ->
        [one] one card.
       *[other] { $each } cards.
    }
   *[other] Each pile starts with { $each ->
        [one] one card.
       *[other] { $each } cards.
    }
}
guide-deal-range = The piles start with { $from } to { $to } cards ({ $total } in all).
guide-deal-mixed = { $total } cards are dealt here, { $min } to { $max } per pile.
guide-deal-stock = The remaining { $n } cards start here, face down.
guide-deal-stock-empty = It starts empty.
guide-deal-found = { $piles ->
    [one] It starts with { $total ->
        [one] one card.
       *[other] { $total } cards.
    }
   *[other] { $full ->
        [one] The first foundation starts with { $total ->
            [one] one card.
           *[other] { $total } cards.
        }
       *[other] { $total } cards are dealt to the foundations at the start.
    }
}
guide-deal-start = During the deal, every card that can go to a foundation is put there.
guide-deal-start1 = During the deal, one card that fits is put on each foundation.
guide-deal-start-col = During the deal, cards that fit are put on the foundation of their column.
guide-face-top = { $piles ->
    [one] Only the top card is face up.
   *[other] Only the top card of each pile is face up.
}
guide-face-top-n = The top { $n } cards{ $piles ->
    [one] {""}
   *[other] {" "}of each pile
} are face up, the rest face down.
guide-face-bottom-n = The bottom { $n ->
    [one] card
   *[other] { $n } cards
}{ $piles ->
    [one] {""}
   *[other] {" "}of each pile
} { $n ->
    [one] is
   *[other] are
} face down.
guide-face-first = { $what } This applies to the first { $n } piles.
guide-face-some = { $what } This applies to { $n } of the piles.
guide-face-down-all = The cards are face down.
guide-face-alternate = Every other card is face down.
guide-start-bottom = The deal puts { $cards } at the bottom of the piles.
guide-start-base = The deal puts a card of the base rank at the bottom of each pile.
guide-start-own = Each pile is dealt its own starting card at the bottom.
guide-start-rank = Each pile is dealt cards of a single rank.
guide-start-built = Each pile is dealt in sequence, { guide-dir } { guide-suit }.
guide-start-suit = The cards of each pile are dealt { guide-suit }.
guide-shape-pyramid = The cards form a pyramid. A card can be played only when no card overlaps it.
guide-shape-overlap = The rows overlap. A card can be played only when no card overlaps it.

## What can be played on a pile

guide-empty-any = { $kind ->
    [foundation] { $n ->
        [one] It can start with any card.
       *[other] A foundation can start with any card.
    }
   *[other] An empty pile can be filled with any card.
}
guide-empty-card = { $kind ->
    [foundation] { $n ->
        [one] It starts with { $card }.
       *[other] Each foundation starts with { $card }.
    }
   *[other] An empty pile can only be filled with { $card }.
}
guide-empty-none = { $kind ->
    [foundation] Cards can't be played here.
   *[other] An empty pile can't be filled.
}
guide-empty-base = { $kind ->
    [foundation] Each foundation starts with a card of the base rank. The base rank changes from game to game and is shown on the empty piles.
   *[other] An empty pile can only be filled with a card of the base rank, shown on the empty pile.
}
guide-empty-base1 = { $kind ->
    [foundation] Each foundation starts with a card one rank above the base card. It is shown on the empty piles.
   *[other] An empty pile can only be filled with a card one rank above the base card, shown on the empty pile.
}
guide-empty-samebase = The first foundation can start with any card; the others must then start with the same rank.
guide-empty-king4 = An empty pile can only be filled with a King until all Kings have a pile of their own; after that, with any card.
guide-empty-ak = { $kind ->
    [foundation] { $n ->
        [one] It starts with an Ace or a King.
       *[other] Each foundation starts with an Ace or a King.
    }
   *[other] An empty pile can only be filled with an Ace or a King.
}
guide-empty-own-suit = { $kind ->
    [foundation] Each foundation starts with { $card } of its own suit, shown on the empty pile.
   *[other] An empty pile takes only { $card } of its own suit, shown on it.
}
guide-empty-own = An empty pile takes only its own card, which is shown on it.
guide-build = { $kind ->
    [foundation] Build { guide-dir } { guide-suit }.
   *[other] Build { guide-dir } { guide-suit }.
}
guide-wrap = { $dir ->
    [up] Building goes round the corner: an Ace can follow a King.
    [down] Building goes round the corner: a King can follow an Ace.
   *[both] Building goes round the corner between King and Ace.
}
guide-build-any = Any card can be put on any card.
guide-one-card = A card can only be put on an empty pile.
guide-freecell = Each free cell holds one card. Use them to park cards for a while.
guide-nobuild = Cards can't be put here; play them to other piles.
guide-nobuild-pair = Cards can't be put here, except to make a pair.
guide-max = A pile holds at most { $n } cards.
guide-prev-osmosis = A card can be played here only if the { $kind } { $where ->
    [up] above
    [down] below
    [left] to the left
    [right] to the right
   *[other] before it
} already holds a card of the same rank. The first one takes any card that fits.
guide-prev-synch = A { $kind } can be started only when the one { $where ->
    [up] above
    [down] below
    [left] to the left
    [right] to the right
   *[other] before it
} is complete.
guide-prev-build = A card can be put here only if it follows the card { $where ->
    [up] above it
    [down] below it
    [left] to its left
    [right] to its right
   *[other] before it
}: { guide-dir } { guide-suit }.
guide-same-build = Between two { $kind ->
    [foundation] foundations
    [tableau] tableau piles
    [reserve] reserve piles
   *[cell] cells
}, build { guide-dir } { guide-suit }.
guide-same-empty-none = An empty pile can't be filled from another pile of the same kind.
guide-same-empty = When a card comes from another pile of the same kind: { $rule }
guide-same-empty-any = An empty pile can take any card from another pile of the same kind.
guide-only-from = Cards can only come from the { $kinds }.
guide-only-to = Cards from here can only go to the { $kinds }.
guide-no-out = { $kind ->
    [foundation] Cards on a foundation can't be taken back.
   *[other] Cards put here can't be moved again.
}

## Moving several cards

guide-group-seq = A sequence that is built correctly can be moved as a unit.
guide-group-one = Move one card at a time.
guide-group-supermove = Several cards can be moved together when there are enough free cells and empty piles to do it one card at a time.
guide-group-notall = A sequence can be moved as a unit, but not a whole pile.
guide-group-any = Any group of face-up cards can be moved, in sequence or not.
guide-group-toempty = A sequence can be moved as a unit only into an empty pile; otherwise move one card at a time.
guide-group-anyfc = Any group of cards can be moved if there are enough free cells and empty piles to do it one card at a time.
guide-group-pile = A whole pile can be moved at once; otherwise move one card at a time.
guide-group-all13 = Only a complete sequence of { $n } cards can be moved here.
guide-out-built = Several cards can be moved together only if they are built { guide-dir } { guide-suit }.
guide-out-suit = Several cards can be moved together only if they are { guide-suit }.

## Face-down cards, blocking, automatic moves

guide-onhid-any = Cards can be put on face-down cards.
guide-onhid-king = Only a King can be put on a face-down card.
guide-blocked = Cards can be moved to or from here only while the { $by } is empty.
guide-blocked-same = A card can be played only when no card overlaps it.
guide-fill = When one of the { $kinds } is empty, it is filled from here automatically.
guide-no-autoplay = Cards are never moved from here to the foundations automatically.

## Stock and waste

guide-stock-fill = { $n ->
    [one] Whenever the { $to } is empty, it is filled from the stock automatically.
   *[other] Whenever one of the { $to } is empty, it is filled from the stock automatically.
}
guide-stock-deal = Click the stock to deal { $n ->
    [one] one card
   *[other] { $n } cards
} to the { $to }.
guide-stock-deal-each = Click the stock to deal one card onto each of the { $to }.
guide-stock-deal-round = Click the stock to deal { $n } cards over the { $to }, one pile after another.
guide-stock-max = Click the stock to top up the { $to } to { $max } cards each.
guide-stock-gaps = { $n ->
    [one] Once
   *[other] Up to { $n } times
}, click the stock to pick up every card that isn't in place yet, shuffle them and deal them again, leaving a gap after each row's finished part.
guide-stock-bottomtotop = { $n ->
    [one] Once
   *[other] Up to { $n } times
}, click the stock to move the bottom card of every tableau pile to its top.
guide-redeal-none = There is no redeal: you go through the stock only once.
guide-redeal-waste = When the stock is empty, click it to turn the waste over into a new stock{ $shuffle ->
    [yes] {" "}(it is shuffled first)
   *[no] {""}
}. { $times ->
    [inf] You can do this as often as you like.
   *[n] { $n ->
        [one] You can do this once.
       *[other] You can do this { $n } times.
    }
}
guide-redeal-gather = When the stock is empty, click it to pick up all cards from the { $from }{ $shuffle ->
    [yes] , shuffle them
   *[no] {""}
} and deal them again. { $times ->
    [inf] You can do this as often as you like.
   *[n] { $n ->
        [one] You can do this once.
       *[other] You can do this { $n } times.
    }
}
guide-waste = Cards dealt from the stock land here face up; the top card can be played.
guide-show = Only the top { $n } cards are shown.
