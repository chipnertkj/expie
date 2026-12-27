//! Defines a [`Constraint`] applied to a [`System`].
//!
//! [`System`]: crate::System

mod forward;
mod linear;
mod seed;

pub(crate) use self::forward::ForwardEq;
pub use self::{
    forward::{AbsDiff, Max, Min},
    linear::{LinearEq, LinearEqTerm},
    seed::{Seed, SeedProvenance},
};

/// An algebraic relationship expressed between variables in a [`System`].
///
/// [`System`]: crate::System
#[derive(Debug, Clone, PartialEq, Eq, Hash, derive_more::From)]
pub enum Constraint<K, V> {
    /// Feed known values for specified variables.
    Seed(Seed<K, V>),
    /// Operate on linear equations.
    LinearEq(LinearEq<K, V>),
    /// Compute the absolute difference between two variables.
    AbsDiff(AbsDiff<K, V>),
    /// Choose the minimum of two variables.
    Min(Min<K>),
    /// Choose the maximum of two variables.
    Max(Max<K>),
}

impl<K, V> AsRef<Self> for Constraint<K, V> {
    fn as_ref(&self) -> &Self {
        self
    }
}
