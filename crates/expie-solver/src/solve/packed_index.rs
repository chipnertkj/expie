//! Compact indices for solver tables.

use std::num::NonZeroU32;

/// An index stored in 32 bits.
// PERF: Smaller indices let more of the solver tables fit in the CPU cache.
// The non-zero value makes `Option<PackedIndex>` the same size as `PackedIndex`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::solve) struct PackedIndex(
    /// The index plus one.
    NonZeroU32,
);

impl PackedIndex {
    /// Construct a new packed index.
    ///
    /// # Panics
    /// Panics when the index does not fit in 32 bits.
    #[must_use = "constructor"]
    pub(in crate::solve) fn new(index: usize) -> Self {
        let raw = u32::try_from(index + 1).ok().and_then(NonZeroU32::new);
        Self(raw.expect("index exceeds 32 bits"))
    }

    /// Get the original index.
    #[must_use = "getter"]
    pub(in crate::solve) const fn raw(self) -> usize {
        let Self(non_zero) = self;
        non_zero.get() as usize - 1 // chill because non-zero
    }
}
