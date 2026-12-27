//! Implementation of the constraint propagation solver.
//!
//! See [`System::solve`] for more information.

use std::hash::Hash;

use num_traits::real::Real;

use crate::{Constraint, DenseKey, System, Tolerance};

mod bind_log;
mod classify;
mod propagate;
mod seed;
mod session;
mod var_table;
mod watch_map;

use self::var_table::VarTable;
pub use self::{
    classify::{ClassifyError, Undetermined},
    propagate::{ForwardPropagateError, LinearPropagateError, PropagateError},
    seed::SeedError,
    session::SolveSession,
    var_table::BindError,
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
    /// The variable table backing the solution.
    vars: VarTable<K, V>,
}

impl<K, V> Solution<K, V> {
    /// Get the value of a variable in the solution.
    pub fn get(&self, var: &K) -> Option<&V>
    where
        K: Eq + Hash,
    {
        self.vars.get(var)
    }

    /// Iterate over all variable-value tuple pairs in the solution.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.vars.iter()
    }
}

/// Implement [`IntoIterator`] for [`Solution`] over variable-value tuple pairs.
impl<K, V> IntoIterator for Solution<K, V> {
    type Item = (K, V);
    type IntoIter = std::vec::IntoIter<(K, V)>;
    fn into_iter(self) -> Self::IntoIter {
        self.vars.into_iter()
    }
}

impl<I, K, V> System<K, V> for I
where
    I: IntoIterator<Item = Constraint<K, V>>,
    K: DenseKey + Hash + Ord,
    V: Real,
{
    fn solve(self, tolerance: Tolerance<V>) -> SolverOutput<K, V> {
        let mut session = SolveSession::new(self, tolerance)?;
        session.propagate(tolerance)?;
        session.classify()?;
        Ok(session.finish())
    }
}
