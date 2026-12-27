//! Defines a [`Constraint`] applied to a [`System`].
//!
//! [`System`]: crate::System

use num_traits::One;

mod linear;
mod seed;

pub use self::{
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

/// A [`Constraint`] that is used to calculate the value of a target variable
/// purely from its input variables.
///
/// A forward constraint is one-directional – knowing the target value and other
/// input values does not allow for inference of a remaining unknown input
/// value.
#[derive(derive_more::Debug, derive_more::From)]
pub(crate) enum ForwardEq<K, V> {
    /// Compute the absolute difference between two variables, scaled by a
    /// coefficient.
    AbsDiff(AbsDiff<K, V>),
    /// Choose the minimum of two variables.
    Min(Min<K>),
    /// Choose the maximum of two variables.
    Max(Max<K>),
}

impl<K, V> ForwardEq<K, V> {
    /// Get the target, left-hand side and right-hand side variables, in that
    /// order.
    pub(crate) const fn vars(&self) -> [&K; 3] {
        match self {
            Self::AbsDiff(AbsDiff {
                target, lhs, rhs, ..
            })
            | Self::Min(Min { target, lhs, rhs })
            | Self::Max(Max { target, lhs, rhs }) => [target, lhs, rhs],
        }
    }
}

/// A [`Constraint`] that assigns the absolute difference between two
/// variables (`lhs` and `rhs`) to the `target`.
///
/// This relationship is only interpreted one-way.
/// A known value of the target cannot determine the values of the input
/// variables.
///
/// This operation additionally models a coefficient `coeff` applied to
/// `lhs` and `rhs` before taking the absolute value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AbsDiff<K, V> {
    /// This variable receives the computed value.
    pub target: K,
    /// Left-hand side variable.
    pub lhs: K,
    /// Right-hand side variable.
    pub rhs: K,
    /// Coefficient applied to `lhs` and `rhs` before taking the absolute
    /// value.
    pub coeff: V,
}

impl<K, V> AbsDiff<K, V> {
    /// Assign `|lhs - rhs|` to `target`.
    #[must_use = "constructor"]
    pub fn new(target: K, lhs: K, rhs: K) -> Self
    where
        V: One,
    {
        Self::scaled(target, V::one(), lhs, rhs)
    }

    /// Assign `coeff * |lhs - rhs|` to `target`.
    #[must_use = "constructor"]
    pub const fn scaled(target: K, coeff: V, lhs: K, rhs: K) -> Self {
        Self {
            target,
            lhs,
            rhs,
            coeff,
        }
    }

    /// Wrap `Self` into a [`Constraint`].
    #[must_use = "constructor"]
    pub fn constraint(self) -> Constraint<K, V> {
        self.into()
    }

    /// Returns an iterator over the input variables that this constraint
    /// depends on.
    pub fn wake_on(&self) -> impl Iterator<Item = &K> {
        [&self.lhs, &self.rhs].into_iter()
    }

    /// Returns an iterator over all variables referenced by this constraint.
    pub fn vars(&self) -> impl Iterator<Item = &K> {
        [&self.target, &self.lhs, &self.rhs].into_iter()
    }
}

/// A [`Constraint`] that assigns the minimum of two variables (`lhs` and
/// `rhs`) to the `target`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Min<K> {
    /// This variable receives the computed value.
    pub target: K,
    /// Left-hand side variable.
    pub lhs: K,
    /// Right-hand side variable.
    pub rhs: K,
}

impl<K> Min<K> {
    /// Assign `min(lhs, rhs)` to `target`.
    #[must_use = "constructor"]
    pub const fn new(target: K, lhs: K, rhs: K) -> Self {
        Self { target, lhs, rhs }
    }

    /// Wrap `Self` into a [`Constraint`].
    pub fn constraint<V>(self) -> Constraint<K, V> {
        self.into()
    }

    /// Returns an iterator over the input variables that this constraint
    /// depends on.
    pub fn wake_on(&self) -> impl Iterator<Item = &K> {
        [&self.lhs, &self.rhs].into_iter()
    }

    /// Returns an iterator over all variables referenced by this constraint.
    pub fn vars(&self) -> impl Iterator<Item = &K> {
        [&self.target, &self.lhs, &self.rhs].into_iter()
    }
}

/// A [`Constraint`] that assigns the maximum of two variables (`lhs` and
/// `rhs`) to the `target`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Max<K> {
    /// This variable receives the computed value.
    pub target: K,
    /// Left-hand side variable.
    pub lhs: K,
    /// Right-hand side variable.
    pub rhs: K,
}

impl<K> Max<K> {
    /// Assign `max(lhs, rhs)` to `target`.
    #[must_use = "constructor"]
    pub const fn new(target: K, lhs: K, rhs: K) -> Self {
        Self { target, lhs, rhs }
    }

    /// Wrap `Self` into a [`Constraint`].
    pub fn constraint<V>(self) -> Constraint<K, V> {
        self.into()
    }

    /// Returns an iterator over the input variables that this constraint
    /// depends on.
    pub fn wake_on(&self) -> impl Iterator<Item = &K> {
        [&self.lhs, &self.rhs].into_iter()
    }

    /// Returns an iterator over all variables referenced by this constraint.
    pub fn vars(&self) -> impl Iterator<Item = &K> {
        [&self.target, &self.lhs, &self.rhs].into_iter()
    }
}
