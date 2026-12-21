//! The linear congruential generators of the original (`Tboard::rand`,
//! `randUndo`, `newSeed`).

/// Multiplier of [`Rng::rand`].
const MUL: u32 = 367_413_989;
/// Increment of [`Rng::rand`].
const ADD: u32 = 174_680_251;
/// Multiplicative inverse of [`MUL`] modulo 2^32.
const MUL_INV: u32 = 4_253_901_549;

/// Multiplier of the global seed generator (`newSeed`).
const GLOBAL_MUL: u32 = 1_386_674_153;
/// Increment of the global seed generator.
const GLOBAL_ADD: u32 = 265_620_371;

/// The deal/shuffle generator. Its entire state is the 32-bit `seed`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rng {
    /// `Tboard::seed`.
    pub seed: u32,
}

impl Rng {
    /// A generator starting at `seed`.
    pub const fn new(seed: u32) -> Self {
        Rng { seed }
    }

    /// `Tboard::rand(n)`: advance and return a value in `0..n`
    /// (`0` for `n == 0`).
    pub fn rand(&mut self, n: u32) -> u32 {
        self.seed = self.seed.wrapping_mul(MUL).wrapping_add(ADD);
        ((n as u64 * self.seed as u64) >> 32) as u32
    }

    /// `Tboard::randUndo(n)`: return the value for the *current* seed and
    /// step the generator backwards, so a sequence of `rand` calls is
    /// reproduced in reverse order.
    pub fn rand_undo(&mut self, n: u32) -> u32 {
        let result = ((n as u64 * self.seed as u64) >> 32) as u32;
        self.seed = self.seed.wrapping_sub(ADD).wrapping_mul(MUL_INV);
        result
    }
}

/// `Tboard::newSeed()`: advance the global seed generator `seed_global` and
/// return the new game seed (which is the new value of the global).
pub fn next_game_seed(seed_global: &mut u32) -> u32 {
    *seed_global = seed_global
        .wrapping_mul(GLOBAL_MUL)
        .wrapping_add(GLOBAL_ADD);
    *seed_global
}
