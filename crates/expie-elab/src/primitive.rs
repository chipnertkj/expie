//! Primitives for working with hierarchies and terms.

/// The result of an arity `n` check for a sequence.
///
/// Holds the element if arity is `n = 1`.
#[derive(derive_more::Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArityOrTarget<T> {
    /// The sequence is empty.
    Zero,
    /// The sequence has exactly one element.
    One(T),
    /// The sequence has more than one element.
    Many,
}

impl<T, I> From<I> for ArityOrTarget<T>
where
    I: IntoIterator<Item = T>,
{
    fn from(iter: I) -> Self {
        let mut iter = iter.into_iter();
        match (iter.next(), iter.next()) {
            (None, _) => Self::Zero,
            (Some(target), None) => Self::One(target),
            (Some(_), Some(_)) => Self::Many,
        }
    }
}
