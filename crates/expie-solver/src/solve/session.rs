//! Progressive solving session.

use std::hash::Hash;

use num_traits::real::Real;

use crate::{
    Seed, Solution, System, Tolerance, Var,
    error::{ClassifyError, PropagateError, SeedError},
    solve::seed::SeededSystem,
};

/// An incomplete solve of a [`System`].
///
/// [`System`]: crate::System
///
/// A solve session keeps the seeded equations and every variable bound so far.
/// Propagation fills in values that are derived from those equations.
///
/// Further [`Seed`]s may be introduced after propagation, and the current
/// bindings may be read before classification (before conversion to a
/// [`Solution`]).
#[derive(derive_more::Debug)]
pub struct SolveSession<K, V> {
    /// Inner seeded solver state.
    seeded: SeededSystem<K, V>,
}

impl<K, V> SolveSession<K, V> {
    /// Seed a new session from a [`System`].
    ///
    /// # Errors
    /// - [`SeedError`] when initial seeds conflict.
    pub fn new<'s, S>(system: S, tolerance: Tolerance<V>) -> Result<Self, SeedError<K, V>>
    where
        S: System<'s, K, V> + IntoIterator<Item = &'s S::Constraint>,
        K: 's + Eq + Hash + Clone,
        V: 's + Real,
    {
        let seeded = SeededSystem::seed(system, tolerance)?;
        Ok(Self { seeded })
    }

    /// Propagate constraints to fixpoint.
    ///
    /// # Errors
    /// - [`PropagateError`] when an equation is unsatisfied or a bind
    ///   conflicts.
    pub fn propagate(&mut self, tolerance: Tolerance<V>) -> Result<(), PropagateError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        self.seeded.propagate(tolerance)
    }

    /// Push an additional [`Seed`] into the session.
    ///
    /// # Errors
    /// - [`SeedError`] when the seed conflicts with an existing bind.
    pub fn push_seed(
        &mut self,
        seed: &Seed<K, V>,
        tolerance: Tolerance<V>,
    ) -> Result<(), SeedError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        self.seeded.push_seed(seed, &tolerance)
    }

    /// Drain variable keys bound since the last drain.
    pub fn drain_newly_bound(&mut self) -> impl Iterator<Item = K> + '_ {
        self.seeded.bind_log.drain()
    }

    /// Get the value of a variable in the session.
    #[must_use = "getter"]
    pub fn get(&self, var: impl AsRef<Var<K>>) -> Option<&V>
    where
        K: Eq + Hash,
    {
        self.seeded.var_map.get(var.as_ref())
    }

    /// Iterate over all variable-value tuples in the session.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.seeded.var_map.iter()
    }

    /// Report undetermined variables among those referenced by constraints.
    ///
    /// # Errors
    /// - [`ClassifyError::Stalled`] when undetermined variables remain.
    pub fn classify(&self) -> Result<(), ClassifyError<K>>
    where
        K: Hash + Clone + Ord,
    {
        self.seeded.classify()
    }

    /// Consume the session into a [`Solution`].
    #[must_use = "constructor"]
    pub fn finish(self) -> Solution<K, V> {
        self.seeded.finish()
    }
}
