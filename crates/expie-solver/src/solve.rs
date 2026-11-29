use std::hash::Hash;

use num_traits::real::Real;

use self::var_map::{TrackedVarMap, VarMap};
use crate::{Constraint, System, Tolerance, Var, solve::seed::SeededSystem};

mod classify;
mod seed;
mod unit_propagation;
mod var_map;
mod watch_map;

pub use self::{
    classify::{ClassifyError, Undetermined},
    seed::SeedError,
    unit_propagation::{ForwardPropagateError, LinearPropagateError, PropagateError},
    var_map::BindError,
};

#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("unable to solve system")]
pub enum SolveError<K, V> {
    #[error("during seeding phase")]
    Seed(#[from] SeedError<K, V>),
    #[error("during unit propagation phase")]
    Propagate(#[from] PropagateError<K, V>),
    #[error("during classification phase")]
    Classify(#[from] ClassifyError<K>),
}

pub type SolverOutput<K, V> = Result<Solution<K, V>, SolveError<K, V>>;

#[derive(Debug, Clone)]
pub struct Solution<K, V> {
    var_map: VarMap<K, V>,
}

impl<K, V> Solution<K, V> {
    pub fn get(&self, var: impl AsRef<Var<K>>) -> Option<&V>
    where
        K: Eq + Hash,
    {
        self.var_map.get(var.as_ref())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.var_map.iter()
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
        let mut seeded = SeededSystem::seed(self, tolerance)?;
        seeded.propagate(tolerance)?;
        seeded.classify()?;
        Ok(seeded.finish())
    }
}
