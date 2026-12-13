//! Defines a [`Constraint`] applied to a [`System`].
//!
//! [`System`]: crate::System

use std::ops::{Mul, Neg, Sub};

use num_traits::{One, Zero};

use crate::Var;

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

/// Seed provenance refers to the source of information when seeding information
/// into the system.
///
/// A source of information can either be authorative or computed.
///
/// Authorative sources are ones we know are absolutely correct, down to
/// floating-point error. Computed sources are assumed to be correct within a
/// given [`Tolerance`].
///
/// [`Tolerance`]: crate::Tolerance
///
/// More specifically, all binds made to a variable using a computed source go
/// through a tolerance check against [`Tolerance::residual`]. A bind that
/// passes this check is ignored. Otherwise, seeding a [`Seed`] constraint
/// returns an error.
///
/// In the case of authorative sources, the value check is a direct equality
/// check (it is strict).
///
/// [`Tolerance::residual`]: crate::Tolerance::residual
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SeedProvenance {
    /// A source of information that is known to be absolutely correct, down to
    /// floating-point error.
    Authorative,
    /// A source of information that is assumed to be correct within a given
    /// [`Tolerance`]. This should be used for values computed through
    /// floating-point arithmetic.
    ///
    /// [`Tolerance`]: crate::Tolerance
    Computed,
}

/// A [`Constraint`] that assigns a fixed `value` to the `target` variable.
///
/// Applying such a constraint "seeds" the system with input data.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Seed<K, V> {
    /// The variable to seed.
    pub target: K,
    /// A known value.
    pub value: V,
    /// The provenance of the seed.
    pub provenance: SeedProvenance,
}

impl<K, V> Seed<K, V> {
    /// Creates a new [`Seed`] constraint with a specified provenance.
    #[must_use = "constructor"]
    pub const fn new(target: K, value: V, provenance: SeedProvenance) -> Self {
        Self {
            target,
            value,
            provenance,
        }
    }

    /// Creates a new [`Seed`] constraint with authorative [`SeedProvenance`].
    #[must_use = "constructor"]
    pub const fn authorative(target: K, value: V) -> Self {
        Self::new(target, value, SeedProvenance::Authorative)
    }

    /// Creates a new [`Seed`] constraint with computed [`SeedProvenance`].
    #[must_use = "constructor"]
    pub const fn computed(target: K, value: V) -> Self {
        Self::new(target, value, SeedProvenance::Computed)
    }

    /// Wrap `Self` into a [`Constraint`].
    #[must_use = "constructor"]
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
    pub target: K,
    /// The coefficient, by which the `target` is multiplied.
    pub coeff: V,
}

/// Conversion from any key-type to a one-coefficient [`LinearEqTerm`].
impl<K, V> From<K> for LinearEqTerm<K, V>
where
    V: One,
{
    fn from(target: K) -> Self {
        Self::new(target)
    }
}

/// Negation of a [`LinearEqTerm`] for readable equation terms.
impl<K, V> Neg for LinearEqTerm<K, V>
where
    V: Neg<Output = V>,
{
    type Output = Self;
    fn neg(self) -> Self::Output {
        Self {
            target: self.target,
            coeff: -self.coeff,
        }
    }
}

/// RHS multiplication of [`LinearEqTerm`] by a value for readable equation
/// terms.
impl<K, V> Mul<V> for LinearEqTerm<K, V>
where
    V: Mul<Output = V>,
{
    type Output = Self;
    fn mul(self, rhs: V) -> Self::Output {
        Self {
            target: self.target,
            coeff: self.coeff * rhs,
        }
    }
}

impl<K, V> LinearEqTerm<K, V> {
    /// Creates a new [`LinearEqTerm`] with a coefficient of 1.
    #[must_use = "constructor"]
    pub fn new(target: K) -> Self
    where
        V: One,
    {
        let coeff = V::one();
        Self { target, coeff }
    }

    /// Creates a new [`LinearEqTerm`] with a specified coefficient.
    #[must_use = "constructor"]
    pub const fn scaled(target: K, coeff: V) -> Self {
        Self { target, coeff }
    }

    /// Returns the target variable of this term.
    pub const fn target(&self) -> &K {
        &self.target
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
    /// Returns an iterator over the terms in the equation.
    pub fn terms(&self) -> impl Iterator<Item = &LinearEqTerm<K, V>> {
        self.terms.iter()
    }

    /// Creates a new [`LinearEq`] constraint with a specified constant term and
    /// [`LinearEqTerm`]s.
    #[must_use = "constructor"]
    pub fn new(const_term: V, terms: impl IntoIterator<Item = LinearEqTerm<K, V>>) -> Self {
        let terms = terms.into_iter().collect();
        Self { terms, const_term }
    }

    /// Creates a new [`LinearEq`] constraint with a constant term of 0 and a
    /// specified [`LinearEqTerm`]s.
    #[must_use = "constructor"]
    pub fn zero_with(terms: impl IntoIterator<Item = LinearEqTerm<K, V>>) -> Self
    where
        V: Zero,
    {
        Self::new(V::zero(), terms)
    }

    /// Creates a new [`LinearEq`] constraint representing an equality between
    /// two variables.
    #[must_use = "constructor"]
    pub fn between(lhs: K, rhs: K) -> Self
    where
        V: Zero + One + Neg<Output = V>,
    {
        Self::zero_with([LinearEqTerm::new(lhs), -LinearEqTerm::new(rhs)])
    }

    /// Create a new [`LinearEq`] constraint enforcing an equality between the
    /// left-hand side variable and the sum of the addends.
    pub fn eq_sum(lhs: K, addends: impl IntoIterator<Item = K>) -> Self
    where
        V: Zero + One + Neg<Output = V>,
    {
        let terms = std::iter::once(LinearEqTerm::new(lhs))
            .chain(addends.into_iter().map(|a| -LinearEqTerm::new(a)));
        Self::zero_with(terms)
    }

    /// Wrap `Self` into a [`Constraint`].
    #[must_use = "constructor"]
    pub fn constraint(self) -> Constraint<K, V> {
        self.into()
    }

    /// Returns an iterator over the input variables that this constraint
    /// depends on.
    pub fn wake_on(&self) -> impl Iterator<Item = &K>
    where
        K: Clone,
    {
        self.vars()
    }

    /// Returns an iterator over all variables referenced by this constraint.
    pub fn vars(&self) -> impl Iterator<Item = &K>
    where
        K: Clone,
    {
        self.terms.iter().map(LinearEqTerm::target)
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

/// Structured subtraction between two variables.
///
/// Has an implementation of [`Sub`] for following syntax:
/// ```
/// # use expie_solver::{Var, VarDiff};
/// # use std::assert_matches;
/// let a = Var(0);
/// let b = Var(1);
/// let c = a - b;
/// assert_matches!(c, VarDiff(0, 1));
/// ```
#[derive(Debug, Clone)]
pub struct VarDiff<K>(pub K, pub K);

impl<K> From<(K, K)> for VarDiff<K> {
    fn from((lhs, rhs): (K, K)) -> Self {
        Self(lhs, rhs)
    }
}

impl<K> Sub<Self> for Var<K> {
    type Output = VarDiff<K>;
    fn sub(self, rhs: Self) -> Self::Output {
        VarDiff(self.into_key(), rhs.into_key())
    }
}

impl<K> Sub<K> for Var<K> {
    type Output = VarDiff<K>;
    fn sub(self, rhs: K) -> Self::Output {
        VarDiff(self.into_key(), rhs)
    }
}

impl<K> Var<K> {
    /// Creates a new [`AbsDiff`] constraint with a coefficient of 1, pointing
    /// at the target variable `self`.
    ///
    /// # Syntax
    /// [`VarDiff`] may be constructed using the [`Sub`] operator.
    ///
    /// ```
    /// # use expie_solver::{Var, VarDiff, AbsDiff};
    /// # use std::assert_matches;
    /// let target = "target";
    /// let lhs = "lhs";
    /// let rhs = "rhs";
    /// let abs_diff = Var(target).abs_of(Var(lhs) - Var(rhs));
    /// assert_matches!(abs_diff, AbsDiff {
    ///     target,
    ///     lhs,
    ///     rhs,
    ///     coeff: 1.,
    /// });
    /// ```
    pub fn abs_of<V: One>(self, VarDiff(lhs, rhs): VarDiff<K>) -> AbsDiff<K, V> {
        AbsDiff {
            target: self.into_key(),
            lhs,
            rhs,
            coeff: V::one(),
        }
    }

    /// Creates a new [`AbsDiff`] constraint with a specified coefficient,
    /// pointing at the target variable `self`.
    ///
    /// # Syntax
    /// [`VarDiff`] may be constructed using the [`Sub`] operator.
    ///
    /// ```
    /// # use expie_solver::{Var, VarDiff, AbsDiff};
    /// # use std::assert_matches;
    /// let target = "target";
    /// let lhs = "lhs";
    /// let rhs = "rhs";
    /// let abs_diff = Var(target).abs_scaled(2., Var(lhs) - Var(rhs));
    /// assert_matches!(abs_diff, AbsDiff {
    ///     target,
    ///     lhs,
    ///     rhs,
    ///     coeff: 2.,
    /// });
    /// ```
    pub fn abs_scaled<V>(self, coeff: V, VarDiff(lhs, rhs): VarDiff<K>) -> AbsDiff<K, V> {
        AbsDiff {
            target: self.into_key(),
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
    pub target: K,
    /// Left-hand side variable.
    pub lhs: K,
    /// Right-hand side variable.
    pub rhs: K,
}

impl<K> Min<K> {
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

impl<K> Var<K> {
    /// Creates a new [`Min`] constraint, pointing at the target variable
    /// `self`.
    pub fn min_of(self, lhs: impl Into<Self>, rhs: impl Into<Self>) -> Min<K> {
        let lhs = lhs.into().into_key();
        let rhs = rhs.into().into_key();
        let Self(target) = self;
        Min { target, lhs, rhs }
    }

    /// Creates a new [`Max`] constraint, pointing at the target variable
    /// `self`.
    pub fn max_of(self, lhs: impl Into<Self>, rhs: impl Into<Self>) -> Max<K> {
        let lhs = lhs.into().into_key();
        let rhs = rhs.into().into_key();
        let Self(target) = self;
        Max { target, lhs, rhs }
    }
}
