//! Defines a [`Constraint`] applied to a [`System`].
//!
//! [`System`]: crate::System

use std::ops::Sub;

use num_traits::{One, Zero};

use super::system::Var;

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

#[derive(derive_more::From)]
pub(crate) enum ForwardEq<K, V> {
    AbsDiff(AbsDiff<K, V>),
    Min(Min<K>),
    Max(Max<K>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeedProvenance {
    Authorative,
    Computed,
}

/// A [`Constraint`] that assigns a fixed `value` to the `target` variable.
///
/// Applying such a constraint "seeds" the system with input data.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Seed<K, V> {
    /// The variable to seed.
    pub target: Var<K>,
    /// A known value.
    pub value: V,
    pub provenance: SeedProvenance,
}

impl<K, V> Seed<K, V> {
    pub const fn authorative(target: Var<K>, value: V) -> Self {
        let provenance = SeedProvenance::Authorative;
        Self {
            target,
            value,
            provenance,
        }
    }

    pub const fn computed(target: Var<K>, value: V) -> Self {
        let provenance = SeedProvenance::Computed;
        Self {
            target,
            value,
            provenance,
        }
    }

    /// Wrap `Self` into a [`Constraint`].
    pub fn constraint(self) -> Constraint<K, V> {
        self.into()
    }
}

/// A term in a [`LinearEq`].
///
/// Each term is a product of the `target` variable and a coefficient
/// `coeff`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LinearEqTerm<K, V> {
    /// The variable associated with this term.
    pub target: Var<K>,
    /// The coefficient, by which the `target` is multiplied.
    pub coeff: V,
}

impl<K, V> LinearEqTerm<K, V> {
    pub fn bare(target: impl Into<Var<K>>) -> Self
    where
        V: One,
    {
        let target = target.into();
        let coeff = V::one();
        Self { target, coeff }
    }

    pub fn scaled(target: impl Into<Var<K>>, coeff: V) -> Self {
        let target = target.into();
        Self { target, coeff }
    }
}

/// A [`Constraint`] modeling a standard-form linear equation.
/// Note that the equation does not have to be normalized (i.e. may contain
/// multiple terms with the same variable).
///
/// It consists of [`LinearEqTerm`]s and a known value, which the terms
/// must sum up to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LinearEq<K, V> {
    /// Terms of the equation.
    pub terms: Vec<LinearEqTerm<K, V>>,
    /// A known value the terms must sum up to.
    pub const_term: V,
}

impl<K, V> LinearEq<K, V> {
    pub fn terms(&self) -> impl Iterator<Item = &LinearEqTerm<K, V>> {
        self.terms.iter()
    }

    pub fn new(const_term: V, terms: impl IntoIterator<Item = LinearEqTerm<K, V>>) -> Self {
        let terms = terms.into_iter().collect();
        Self { terms, const_term }
    }

    pub fn zero_with(terms: impl IntoIterator<Item = LinearEqTerm<K, V>>) -> Self
    where
        V: Zero,
    {
        Self::new(V::zero(), terms)
    }

    /// Wrap `Self` into a [`Constraint`].
    pub fn constraint(self) -> Constraint<K, V> {
        self.into()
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
    pub target: Var<K>,
    /// Left-hand side variable.
    pub lhs: Var<K>,
    /// Right-hand side variable.
    pub rhs: Var<K>,
    /// Coefficient applied to `lhs` and `rhs` before taking the absolute
    /// value.
    pub coeff: V,
}

impl<K, V> AbsDiff<K, V> {
    /// Wrap `Self` into a [`Constraint`].
    pub fn constraint(self) -> Constraint<K, V> {
        self.into()
    }
}

/// Structured subtraction between two variables.
///
/// Has an implementation of [`Sub`] for following syntax:
/// ```
/// # use expie_solver::Var;
/// # use std::assert_matches;
/// let a = Var(0);
/// let b = Var(1);
/// let c = a - b;
/// assert_matches!(c, VarDiff(0, 1));
/// ```
#[derive(Debug, Clone)]
pub struct VarDiff<K>(pub Var<K>, pub Var<K>);

impl<K> From<(Var<K>, Var<K>)> for VarDiff<K> {
    fn from((lhs, rhs): (Var<K>, Var<K>)) -> Self {
        Self(lhs, rhs)
    }
}

impl<K> Sub<Self> for Var<K> {
    type Output = VarDiff<K>;
    fn sub(self, rhs: Self) -> Self::Output {
        VarDiff(self, rhs)
    }
}

impl<K> Sub<K> for Var<K> {
    type Output = VarDiff<K>;
    fn sub(self, rhs: K) -> Self::Output {
        VarDiff(self, Self(rhs))
    }
}

impl<K> Var<K> {
    pub fn abs_of<V: One>(self, VarDiff(lhs, rhs): VarDiff<K>) -> AbsDiff<K, V> {
        AbsDiff {
            target: self,
            lhs,
            rhs,
            coeff: V::one(),
        }
    }

    pub fn abs_scaled<V>(self, VarDiff(lhs, rhs): VarDiff<K>, coeff: V) -> AbsDiff<K, V> {
        AbsDiff {
            target: self,
            lhs,
            rhs,
            coeff,
        }
    }
}

/// A [`Constraint`] that assigns the minimum of two variables (`lhs` and
/// `rhs`) to the `target`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Min<K> {
    /// This variable receives the computed value.
    pub target: Var<K>,
    /// Left-hand side variable.
    pub lhs: Var<K>,
    /// Right-hand side variable.
    pub rhs: Var<K>,
}

impl<K> Min<K> {
    /// Wrap `Self` into a [`Constraint`].
    pub fn constraint<V>(self) -> Constraint<K, V> {
        self.into()
    }
}

/// A [`Constraint`] that assigns the maximum of two variables (`lhs` and
/// `rhs`) to the `target`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Max<K> {
    /// This variable receives the computed value.
    pub target: Var<K>,
    /// Left-hand side variable.
    pub lhs: Var<K>,
    /// Right-hand side variable.
    pub rhs: Var<K>,
}

impl<K> Max<K> {
    /// Wrap `Self` into a [`Constraint`].
    pub fn constraint<V>(self) -> Constraint<K, V> {
        self.into()
    }
}

impl<K> Var<K> {
    pub fn min_of(self, lhs: impl Into<Var<K>>, rhs: impl Into<Var<K>>) -> Min<K> {
        let lhs = lhs.into();
        let rhs = rhs.into();
        let target = self;
        Min { target, lhs, rhs }
    }

    pub fn max_of(self, lhs: impl Into<Var<K>>, rhs: impl Into<Var<K>>) -> Max<K> {
        let lhs = lhs.into();
        let rhs = rhs.into();
        let target = self;
        Max { target, lhs, rhs }
    }
}
