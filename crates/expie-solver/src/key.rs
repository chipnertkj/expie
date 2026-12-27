//! Dense variable keys.

/// A variable key backed by a dense index.
///
/// # Invariant
/// Two keys are equal if and only if their indices are equal.
///
/// Indices should stay proportional to the number of variables in the
/// [`System`].
///
/// [`System`]: crate::System
pub trait DenseKey: Clone + Eq {
    /// Get the index which uniquely identifies this key in a [`System`].
    ///
    /// [`System`]: crate::System
    fn index(&self) -> usize;
}

impl DenseKey for usize {
    fn index(&self) -> usize {
        *self
    }
}
