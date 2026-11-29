//! Core abstraction for modeling an algebraic problem.

use crate::{Constraint, SolverOutput, Tolerance};

/// A *system* is simply a collection of [`Constraint`]s.
/// It is the core abstraction of this crate.
///
/// A system represents an abstract problem definition, where a number
/// of *variables* are related to each other via algebraic
/// constraints.
///
/// Variables are labels `K` (see newtype wrapper [`Var`]) derived from
/// constraints, that uniquely identify an algebraic term – each must resolve to
/// some value `V`. Constraints are generic over both `K` and `V`, and model the
/// relationships between them.
///
/// The `System` trait has an associated type `Constraint` that represents the
/// type of constraints used in the collection. This is meant to allow the user
/// to store metadata alongside constraints in items of the collection.
pub trait System<'s, K, V> {
    type Constraint: AsRef<Constraint<K, V>> + 's;
    fn solve(self, tolerance: Tolerance<V>) -> SolverOutput<K, V>;
}

/// Newtype wrapper around a key used as a system variable.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    derive_more::Display,
    derive_more::From,
)]
#[display("var:{_0}")]
pub struct Var<K>(pub K);

impl<K> AsRef<K> for Var<K> {
    fn as_ref(&self) -> &K {
        self.key()
    }
}

impl<K> AsRef<Self> for Var<K> {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl<K> Var<K> {
    /// Borrow the inner key.
    #[must_use = "getter"]
    pub const fn key(&self) -> &K {
        let Self(key) = self;
        key
    }

    /// Consume `Self` and return the inner key.
    #[must_use = "moves the original value"]
    pub fn into_key(self) -> K {
        let Self(key) = self;
        key
    }

    /// Map a function over the inner key.
    #[must_use = "moves the original value"]
    pub fn map<O>(self, f: impl FnOnce(K) -> O) -> Var<O> {
        let Self(key) = self;
        Var(f(key))
    }
}
