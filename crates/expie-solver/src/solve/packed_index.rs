//! Compact indices for solver tables.

use std::num::NonZeroU32;

/// An index stored in 32 bits.
// PERF: Solver tables are visited in an order that is hard to predict, so their
// size decides how many of them fit in the CPU cache. The non-zero value makes
// `Option<PackedIndex>` the same size as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::solve) struct PackedIndex(
    /// The index plus one.
    NonZeroU32,
);

impl PackedIndex {
    /// Pack an index.
    ///
    /// # Panics
    /// If the index does not fit.
    #[must_use = "constructor"]
    pub(in crate::solve) fn new(index: usize) -> Self {
        let raw = u32::try_from(index + 1).ok().and_then(NonZeroU32::new);
        Self(raw.expect("index exceeds 32 bits"))
    }

    /// Get the original index.
    #[must_use = "getter"]
    pub(in crate::solve) const fn get(self) -> usize {
        self.0.get() as usize - 1
    }
}
