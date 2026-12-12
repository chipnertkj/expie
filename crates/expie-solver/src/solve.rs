//! Implementation of the constraint propagation solver.
//!
//! See [`System::solve`] for more information.

use std::hash::Hash;

use num_traits::real::Real;

use self::var_map::{TrackedVarMap, VarMap};
use crate::{Constraint, System, Tolerance, Var};

mod bind_log;
mod classify;
mod propagate;
mod seed;
mod session;
mod var_map;
mod watch_map;

pub use self::{
    classify::{ClassifyError, Undetermined},
    propagate::{ForwardPropagateError, LinearPropagateError, PropagateError},
    seed::SeedError,
    session::SolveSession,
    var_map::BindError,
};

/// An error encountered during a [`System::solve`] operation.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("unable to solve system")]
pub enum SolveError<K, V> {
    /// An error encountered during initial seeding.
    #[error("during seed phase")]
    Seed(#[from] SeedError<K, V>),
    /// An error encountered during constraint propagation.
    #[error("during propagate phase")]
    Propagate(#[from] PropagateError<K, V>),
    /// An error encountered during variable classification.
    #[error("during classify phase")]
    Classify(#[from] ClassifyError<K>),
}

/// The output of a [`System::solve`] operation.
pub type SolverOutput<K, V> = Result<Solution<K, V>, SolveError<K, V>>;

/// A solution to a [`System`], mapping system variables to computed values.
#[derive(Debug, Clone)]
pub struct Solution<K, V> {
    /// The variable-value map backing the solution.
    var_map: VarMap<K, V>,
}

impl<K, V> Solution<K, V> {
    /// Get the value of a variable in the solution.
    pub fn get(&self, var: impl AsRef<Var<K>>) -> Option<&V>
    where
        K: Eq + Hash,
    {
        self.var_map.get(var.as_ref())
    }

    /// Iterate over all variable-value tuples in the solution.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.var_map.iter()
    }
}

impl<K, V> IntoIterator for Solution<K, V> {
    type Item = (K, V);
    type IntoIter = std::collections::hash_map::IntoIter<K, V>;
    fn into_iter(self) -> Self::IntoIter {
        self.var_map.into_iter()
    }
}

impl<'s, I, K, V, C> System<'s, K, V> for I
where
    I: IntoIterator<Item = &'s C>,
    C: AsRef<Constraint<K, V>> + 's,
    K: Hash + Clone + Ord + 's,
    V: Real + 's,
{
    type Constraint = C;

    fn solve(self, tolerance: Tolerance<V>) -> SolverOutput<K, V> {
        let mut session = SolveSession::new(self, tolerance)?;
        session.propagate(tolerance)?;
        session.classify()?;
        Ok(session.finish())
    }
}
