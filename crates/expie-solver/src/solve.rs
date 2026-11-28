use std::{
    hash::Hash,
    ops::{AddAssign, SubAssign},
};

use num_traits::real::Real;

use self::var_map::{TrackedVarMap, VarMap};
use crate::{System, Tolerance, Var};

mod leftovers;
mod seed;
mod unit_propagation;
mod var_map;

pub use self::{
    leftovers::{ClassifyError, UndeterminedError},
    seed::SeedError,
    unit_propagation::{ForwardEqPropagationError, LinearEqPropagationError, PropagateError},
    var_map::AlreadyBoundError,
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

impl<K, V> System<K, V> {
    pub fn solve(&self, tolerance: Tolerance<V>) -> SolverOutput<K, V>
    where
        K: Eq + Hash + Clone + Ord,
        V: Real + SubAssign + AddAssign,
    {
        let mut seeded = self.seed()?;
        seeded.propagate(tolerance)?.classify(tolerance)?;
        Ok(seeded.finish())
    }
}
