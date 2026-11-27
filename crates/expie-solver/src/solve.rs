use std::{
    collections::hash_map::RandomState,
    hash::{BuildHasher, Hash},
};

mod seed;
mod var_map;

pub use self::{seed::SeedError, var_map::AlreadyBoundError};
use self::{seed::SeededSystem, var_map::VarMap};
use crate::{System, Tolerance, Var};

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("unable to solve system")]
pub enum SolveError<K, V> {
    #[error("during seeding phase")]
    SeedError(#[from] SeedError<K, V>),
}

pub type SolverOutput<K, V, S = RandomState> = Result<Solution<K, V, S>, SolveError<K, V>>;

pub struct Solution<K, V, S = RandomState> {
    var_map: VarMap<K, V, S>,
}

impl<K, V, S> Solution<K, V, S> {
    pub fn get<'a>(&'a self, var: &'a Var<K>) -> Option<&'a V>
    where
        K: Eq + Hash,
        S: BuildHasher,
    {
        self.var_map.get(var)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.var_map.iter().map(|(var, value)| (var.key(), value))
    }
}

impl<K, V> System<K, V> {
    pub fn solve(&self, tolerance: Tolerance<V>) -> SolverOutput<K, V, RandomState>
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        let mut seeded = self.seed()?;
        Ok(todo!())
    }
}
