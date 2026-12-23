//! Progressive solving session.

use num_traits::real::Real;

use crate::{
    Constraint, DenseKey, Seed, Solution, System, Tolerance,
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
    pub fn new<S>(system: S, tolerance: Tolerance<V>) -> Result<Self, SeedError<K, V>>
    where
        S: System<K, V> + IntoIterator<Item = Constraint<K, V>>,
        K: DenseKey,
        V: Real,
    {
        let seeded = SeededSystem::seed(system, tolerance)?;
        Ok(Self { seeded })
    }

    /// Seed a new session, storing variables that are equal to each other as
    /// one.
    ///
    /// Two variables are equal if a [`LinearEq`] with two opposite terms sums
    /// up to zero, or if both are equal to a third variable.
    ///
    /// [`LinearEq`]: crate::LinearEq
    ///
    /// # Differences from [`Self::new`]
    /// - Solving is faster, as values are not copied between equal variables.
    /// - [`Self::get`] accepts every variable, but wherever the session or its
    ///   errors name a variable, they name one for the whole group.
    /// - Equalities determine no values and have no [`Self::eq_vars`].
    /// - All seeds of a group must agree with each other according to their
    ///   [`SeedProvenance`]. [`Self::new`] compares the seeds of different
    ///   variables with [`Tolerance::residual`].
    /// - Merging may reveal the value of a variable that [`Self::new`] leaves
    ///   undetermined, e.g. `a` in `a + b = 10` if `a` equals `b`.
    ///
    /// Constraint indices are the same for both. A system that fails to solve
    /// can be solved again using [`Self::new`] for a more detailed error.
    ///
    /// [`SeedProvenance`]: crate::SeedProvenance
    ///
    /// # Errors
    /// - [`SeedError`] when initial seeds conflict.
    pub fn merged(
        system: &[Constraint<K, V>],
        tolerance: Tolerance<V>,
    ) -> Result<Self, SeedError<K, V>>
    where
        K: DenseKey,
        V: Real,
    {
        let seeded = SeededSystem::seed_merged(system, tolerance)?;
        Ok(Self { seeded })
    }

    /// Propagate constraints to fixpoint.
    ///
    /// # Errors
    /// - [`PropagateError`] when an equation is unsatisfied or a bind
    ///   conflicts.
    pub fn propagate(&mut self, tolerance: Tolerance<V>) -> Result<(), PropagateError<K, V>>
    where
        K: DenseKey,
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
        seed: Seed<K, V>,
        tolerance: Tolerance<V>,
    ) -> Result<(), SeedError<K, V>>
    where
        K: DenseKey,
        V: Real,
    {
        self.seeded.push_seed(seed, tolerance)
    }

    /// Drain variable keys bound since the last drain.
    pub fn drain_newly_bound(&mut self) -> impl Iterator<Item = &K> {
        let SeededSystem { vars, bind_log, .. } = &mut self.seeded;
        let vars = &*vars;
        bind_log.drain().iter().map(|&var| vars.key(var))
    }

    /// Get the value of a variable in the session.
    #[must_use = "getter"]
    pub fn get(&self, var: &K) -> Option<&V>
    where
        K: DenseKey,
    {
        let vars = &self.seeded.vars;
        vars.value(vars.find(var)?)
    }

    /// Get the index of the constraint which determined the value of a
    /// variable.
    #[must_use = "getter"]
    pub fn origin(&self, var: &K) -> Option<usize>
    where
        K: DenseKey,
    {
        let vars = &self.seeded.vars;
        let binding = vars.binding(vars.find(var)?)?;
        Some(binding.origin.get())
    }

    /// Iterate over the variables referenced by the equation at a constraint
    /// index.
    ///
    /// Yields nothing for [`Seed`]s, as they are not retained by the session.
    pub fn eq_vars(&self, eq_index: usize) -> impl Iterator<Item = &K> {
        self.seeded.eq_vars(eq_index)
    }

    /// Get the index that will be assigned to the next constraint, i.e. the one
    /// added by the next call to [`Self::push_seed`].
    #[must_use = "getter"]
    pub const fn next_eq_index(&self) -> usize {
        self.seeded.next_eq_index()
    }

    /// Iterate over all variable-value tuples in the session.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.seeded.vars.iter()
    }

    /// Report undetermined variables among those referenced by constraints.
    ///
    /// # Errors
    /// - [`ClassifyError::Stalled`] when undetermined variables remain.
    pub fn classify(&self) -> Result<(), ClassifyError<K>>
    where
        K: Clone + Ord,
    {
        self.seeded.classify()
    }

    /// Consume the session into a [`Solution`].
    #[must_use = "constructor"]
    pub fn finish(self) -> Solution<K, V> {
        self.seeded.finish()
    }
}
