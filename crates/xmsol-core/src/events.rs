//! Notifications for the UI. The engine never draws or sleeps; wherever the
//! original calls `animate(...)` or `invalidateColumn(...)` it records an
//! [`Event`] here instead. Drain them with [`crate::Board::take_events`].

/// Kind of animation requested (`ANIM_*` of the original).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnimKind {
    /// `ANIM_NO`: the user dropped the cards by hand (the UI already showed
    /// the movement; `animate` is false in the event).
    Drop,
    /// `ANIM_RIGHTCLICK`: right click and double click moves.
    RightClick,
    /// `ANIM_AUTOPLAY`: automatic move to a foundation.
    Autoplay,
    /// `ANIM_UNDO`: undo and redo.
    Undo,
    /// `ANIM_STOCK`: dealing from / returning to the stock, fill moves.
    Stock,
}

/// Something that happened on the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A new game was dealt (all cells changed).
    NewGame,
    /// `count` cards starting at index `ind` of cell `src` move on top of
    /// cell `dest` (at index `dest_ind`). Emitted at the moment of the move
    /// (the original's `animate` call, i.e. just before the cards change
    /// piles). `animate` is false while undo-all / redo-all run (the
    /// original suppresses the animation then, `notdraw`).
    CardsMoved {
        /// Source cell.
        src: usize,
        /// Destination cell.
        dest: usize,
        /// Index of the first moved card in `src` (before the move).
        ind: usize,
        /// Index in `dest` where the first moved card lands.
        dest_ind: usize,
        /// Number of cards moved.
        count: usize,
        /// Which animation the original would use.
        anim: AnimKind,
        /// False if the original would skip the animation (`notdraw`).
        animate: bool,
    },
    /// A face-down card was turned face up.
    Revealed {
        /// Cell.
        cell: usize,
        /// Card index in the cell.
        ind: usize,
    },
    /// A face-up card was turned face down.
    Hidden {
        /// Cell.
        cell: usize,
        /// Card index in the cell.
        ind: usize,
    },
    /// The cards of a cell were shuffled (or the shuffle was undone).
    Shuffled {
        /// Cell.
        cell: usize,
    },
    /// The game became finished (the original saves statistics here).
    Won,
}
