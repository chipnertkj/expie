//! Private scoped slot types.

/// A layout variable slot type for implementation-defined private local
/// variables.
// PERF: Layout variables are stored in large numbers, so the name used in errors
// is kept in the store instead of here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalSlot {
    /// Unique identity for the slot.
    identity: u32,
}

impl LocalSlot {
    /// Create a new local slot with a given serial number.
    ///
    /// # Panics
    /// If the serial number exceeds [`u32::MAX`].
    #[must_use = "constructor"]
    pub fn new(identity: usize) -> Self {
        let identity = u32::try_from(identity).expect("too many local variables");
        Self { identity }
    }

    /// Get the unique identity of the slot.
    #[must_use = "getter"]
    pub const fn identity(self) -> usize {
        self.identity as usize
    }
}
