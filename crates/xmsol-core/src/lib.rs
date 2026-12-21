//! Core game model and engine of xmsol-rs.
//!
//! The engine is a bit-exact port of the original C++ `Tboard` (game.cpp);
//! it does no I/O, drawing or sleeping. UI code drives it through the user
//! action methods of [`Board`] and reads [`Board::take_events`].

pub mod actions;
pub mod autoplay;
pub mod board;
pub mod card;
pub mod describe;
pub mod events;
pub mod guide;
pub mod history;
pub mod layout;
pub mod moves;
pub mod rng;
pub mod rules;
pub mod rules_test;
pub mod saved;
pub mod score;

pub use board::{Board, Cell, FinishKind, GameInfo, LegalMove, Options, StateVector, UndoRec};
pub use card::Card;
pub use events::{AnimKind, Event};
pub use rng::Rng;
pub use score::{GameStatRec, ScoreParams};
