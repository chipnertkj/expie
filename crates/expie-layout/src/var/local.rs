//! Private scoped slot types.

/// A layout variable slot type for implementation-defined private local
/// variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalSlot {
    /// Unique identity for the slot.
    identity: usize,
}

impl LocalSlot {
    /// Create a new local slot with a given serial number.
    #[must_use = "constructor"]
    pub const fn new(identity: usize) -> Self {
        Self { identity }
    }

    /// Get the unique identity of the slot.
    #[must_use = "getter"]
    pub(in crate::var) const fn identity(self) -> usize {
        self.identity
    }
}
