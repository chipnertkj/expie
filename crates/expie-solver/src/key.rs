//! Dense variable keys.

/// A variable key backed by a dense index.
///
/// The solver stores variables in contiguous tables instead of hashing their
/// keys. Every key must therefore be able to name its position.
///
/// # Contract
/// Two keys are equal if and only if their indices are equal.
///
/// The solver allocates a lookup table up to the largest index it encounters.
/// Indices may be sparse, but should stay proportional to the number of
/// variables in the [`System`].
///
/// [`System`]: crate::System
pub trait DenseKey: Clone {
    /// Get the index which uniquely identifies this key.
    fn index(&self) -> usize;
}

impl DenseKey for usize {
    fn index(&self) -> usize {
        *self
    }
}
