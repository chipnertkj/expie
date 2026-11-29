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
/// The `System` trait has an associated type [`Self::Constraint`] that
/// represents the type of constraints used in the collection. This is meant to
/// allow the user to store metadata alongside constraints in items of the
/// collection.
pub trait System<'s, K, V> {
    /// The type used in the collection for representing [`Constraint`]s.
    ///
    /// Note that the type must implement [`AsRef<Constraint<K, V>>`].
    type Constraint: AsRef<Constraint<K, V>> + 's;
    /// Attempts to assign a value to every variable constrained by the system.
    /// Returns a [`SolverOutput`] containing the solution if successful.
    ///
    /// # Solver
    ///
    /// Solving, in the provided implementation, is done through a primitive
    /// constraint propagation algorithm.
    ///
    /// Constraints are classified into one of two sets: forward and linear
    /// equations.
    /// A linear equation is as set of unknown terms which must sum up to a
    /// known constant. They are solved by checking the number of unknowns in
    /// the equation – if there is only one, the answer can be inferred
    /// directly. Otherwise, the solver must attempt to derive the missing
    /// information from forward constraints.
    ///
    /// A forward equation is a type of constraint that propagates information
    /// in one direction – specifically towards the target variable of the
    /// constraint. The value of the target variable is the result of a
    /// mathematical operation on its input variables. These operations are
    /// assumed to be irreversible – we are unable to derive the value of
    /// one input variable from the value of the target variable and the values
    /// of the other inputs.
    ///
    /// The solver scans for solvable constraints in each of these categories
    /// repeatedly, tracking any writes to the known variables set. If no
    /// further progress can be made, the system is not solvable using this
    /// method.
    ///
    /// # Errors
    ///
    /// If the system is unsolvable, all relevant information about the cause of
    /// the failure is encoded into and returned as a [`SolveError`].
    ///
    /// [`SolveError`]: crate::error::SolveError
    ///
    /// ## Constraint indices
    ///
    /// Errors returned by [`System::solve`] may contain indices into the
    /// system's constraints.
    ///
    /// Note that *if* the implementation of `solve` does not index the
    /// constraints in a deterministic order, the reported indices may not
    /// match the actual order, or may simply not provide useful information
    /// (if there is no defined order in the backing data structure).
    ///
    /// This is especially relevant considering that `System` has a native
    /// implementation for [`IntoIterator`], where `Item` is
    /// [`&'s Self::Constraint`](Self::Constraint).
    ///
    /// Please keep this in mind when relying on a collection that doesn't use
    /// deterministic iteration, like a [`HashMap`].
    ///
    /// [`HashMap`]: std::collections::HashMap
    fn solve(self, tolerance: Tolerance<V>) -> SolverOutput<K, V>;
}

/// Newtype wrapper around a key used as a [`System`] variable.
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

/// For conveniently borrowing the inner key.
impl<K> AsRef<K> for Var<K> {
    fn as_ref(&self) -> &K {
        self.key()
    }
}

/// For usage of `Self` in [`AsRef<Self>`].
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
