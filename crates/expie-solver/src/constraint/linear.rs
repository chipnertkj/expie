//! Linear equation constraints.

use std::ops::{Mul, Neg};

use num_traits::{One, Zero};

use crate::Constraint;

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
    ///
    /// `const_term = terms.sum()`
    #[must_use = "constructor"]
    pub fn new(const_term: V, terms: impl IntoIterator<Item = LinearEqTerm<K, V>>) -> Self {
        let terms = terms.into_iter().collect();
        Self { terms, const_term }
    }

    /// Creates a new [`LinearEq`] constraint with a constant term of 0 and
    /// specified [`LinearEqTerm`]s.
    ///
    /// `0 = terms.sum()`
    #[must_use = "constructor"]
    pub fn zero_with(terms: impl IntoIterator<Item = LinearEqTerm<K, V>>) -> Self
    where
        V: Zero,
    {
        Self::new(V::zero(), terms)
    }

    /// Creates a new [`LinearEq`] constraint representing an equality between
    /// two variables.
    ///
    /// `lhs = rhs`
    #[must_use = "constructor"]
    pub fn between(lhs: K, rhs: K) -> Self
    where
        V: Zero + One + Neg<Output = V>,
    {
        Self::zero_with([LinearEqTerm::new(lhs), -LinearEqTerm::new(rhs)])
    }

    /// Create a new [`LinearEq`] constraint enforcing an equality between the
    /// left-hand side variable and the sum of the addends:
    ///
    /// `lhs = addends.sum()`
    pub fn eq_sum(lhs: K, addends: impl IntoIterator<Item = K>) -> Self
    where
        V: Zero + One + Neg<Output = V>,
    {
        let terms = std::iter::once(LinearEqTerm::new(lhs))
            .chain(addends.into_iter().map(|a| -LinearEqTerm::new(a)));
        Self::zero_with(terms)
    }

    /// Create a new [`LinearEq`] constraint enforcing an equality between the
    /// left-hand side variable and a scaled right-hand side variable:
    ///
    /// `lhs = rhs * coeff`
    pub fn eq_scaled(lhs: K, rhs: K, coeff: V) -> Self
    where
        V: Zero + One + Neg<Output = V>,
    {
        let terms = [LinearEqTerm::new(lhs), -LinearEqTerm::scaled(rhs, coeff)];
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
