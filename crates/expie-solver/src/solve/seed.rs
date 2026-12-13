//! Seeding phase.
//!
//! *Seeding* here is defined as the process of initializing solver state with
//! known facts. At first, we can only process the initial knowns - the
//! [`Constraint`]s we are given as input.
//!
//! Seeding does not derive any additional information, apart from what is
//! immediately obvious from a given constraint. We only register known constant
//! values as well as dependencies between variables and equations.
//!
//! Known constants are seeded into the system via [`Constraint::Seed`].
//!
//! Seeding also resolves conflicts between known constants. A variable may only
//! be bound to a value once. The only exception is if [`Seed::provenance`] is
//! set to [`SeedProvenance::Computed`], in which case a [`Tolerance`] check is
//! performed, to determine whether to emit the error or ignore it.

use std::hash::Hash;

use delegate_match::delegate_match;
use num_traits::real::Real;

use crate::{
    AbsDiff, Constraint, ForwardEq, LinearEq, LinearEqTerm, Max, Min, Seed, Tolerance, Var,
    constraint::SeedProvenance,
    solve::{
        BindError, Solution, VarMap,
        bind_log::BindLog,
        watch_map::{EqWatchIndex, WatchMap},
    },
};

/// Error types that may occur during [seeding].
///
/// [seeding]: self
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("unable to seed system")]
pub enum SeedError<K, V> {
    /// A [`Constraint`] provides conflicting [`Seed`] information.
    ///
    /// It is impossible to proceed with solving until this is resolved by
    /// providing different inputs.
    ///
    /// # Provenance
    ///
    /// If you encounter this error when attempting to seed computed values
    /// (e.g. for verification of stability between different sources of
    /// information), you should consider using
    /// [`SeedProvenance::Computed`].
    ///
    /// Computed provenance ignores consecutive binds if the values sit within
    /// residual [`Tolerance`].
    #[error("constraint `{eq_index}` provides conflicting information")]
    AlreadyBound {
        /// Exact bind error that caused the conflict.
        source: BindError<K, V>,
        /// The [`Constraint`] in a system that provided conflicting
        /// information.
        eq_index: usize,
    },
}

/// [`Result`] type alias with [`SeedError`] as the error type.
type SeedResult<T, K, V> = Result<T, SeedError<K, V>>;

/// Working solver state, prepared by [seeding] from a [`System`].
///
/// [seeding]: self
/// [`System`]: crate::System
///
/// This structure tracks bound variables and their values. It also performs
/// dependency tracking between variables and [`Constraint`]s.
///
/// Initially (after [`seed`]) it contains only the known constants plus
/// metadata used in further processing.
///
/// [`seed`]: crate::solve::SeededSystem::seed
///
/// [`propagate`] later fills in the blanks by propagating the recorded
/// constraints.
///
/// [`propagate`]: crate::solve::propagate
#[derive(derive_more::Debug)]
pub(in crate::solve) struct SeededSystem<K, V> {
    /// Working set of variable to value mappings.
    ///
    /// This is initialized during seeding with known constants via
    /// [`Constraint::Seed`].
    pub(in crate::solve) var_map: VarMap<K, V>,
    /// A map between all variables and the equations that reference them.
    pub(in crate::solve) recorded: WatchMap<K>,
    /// A map between variables and the equations that depend on them.
    pub(in crate::solve) watching: WatchMap<K>,
    /// A list of [`LinearEq`]s that have been seeded.
    ///
    /// This list must only ever be pushed to.
    /// Removal / re-ordering would invalidate [`EqWatchIndex`]s.
    pub(in crate::solve) linear_eqs: Vec<SeededLinearEq<K, V>>,
    /// A list of [`ForwardEq`]s that have been seeded.
    ///
    /// This list must only ever be pushed to.
    /// Removal / re-ordering would invalidate [`EqWatchIndex`]s.
    pub(in crate::solve) forward_eqs: Vec<SeededForwardEq<K, V>>,
    /// Running constraint index for [`Self::push_seed`].
    ///
    /// After [`seed`](Self::seed), this is the number of constraints that were
    /// seeded. [`Self::push_seed`] takes the current value as
    /// [`SeedError::AlreadyBound::eq_index`] and increments afterward.
    next_eq_index: usize,
    /// Keys bound by seeding and propagation since the last drain.
    pub(in crate::solve) bind_log: BindLog<K>,
}

/// A [`LinearEq`] that has been [seeded].
///
/// Carries an index (relative to the source [`System`]) plus the working
/// residual and remaining unknowns used during propagation. Known terms are
/// folded into [`Self::residual`] incrementally instead of rebuilding the
/// equation on every wake.
///
/// [`System`]: crate::System
/// [seeded]: self
#[derive(derive_more::Debug)]
pub(in crate::solve) struct SeededLinearEq<K, V> {
    /// The index of the [`LinearEq`] in the source [`System`].
    ///
    /// [`System`]: crate::System
    pub(in crate::solve) eq_index: usize,
    /// Constant term minus contributions from variables bound so far.
    pub(in crate::solve) residual: V,
    /// Terms whose targets are still unbound.
    pub(in crate::solve) unknowns: Vec<LinearEqTerm<K, V>>,
}

/// A [`ForwardEq`] that has been [seeded].
/// It carries an index (relative to the source [`System`]) for identification.
///
/// [`System`]: crate::System
/// [seeded]: self
#[derive(derive_more::Debug)]
pub(in crate::solve) struct SeededForwardEq<K, V> {
    /// The [`ForwardEq`] that has been seeded.
    pub(in crate::solve) inner: ForwardEq<K, V>,
    /// The index of the [`ForwardEq`] in the source [`System`].
    ///
    /// [`System`]: crate::System
    pub(in crate::solve) eq_index: usize,
}

impl<K, V> AsRef<ForwardEq<K, V>> for SeededForwardEq<K, V> {
    fn as_ref(&self) -> &ForwardEq<K, V> {
        &self.inner
    }
}

impl<K, V> SeededSystem<K, V> {
    /// Creates a new, empty [`SeededSystem`] structure.
    #[must_use = "constructor"]
    fn new() -> Self {
        Self {
            var_map: VarMap::new(),
            recorded: WatchMap::new(),
            linear_eqs: Vec::new(),
            forward_eqs: Vec::new(),
            watching: WatchMap::new(),
            next_eq_index: 0,
            bind_log: BindLog::default(),
        }
    }

    /// Consumes the [`SeededSystem`] and wraps the current [`VarMap`] in a
    /// [`Solution`].
    pub(in crate::solve) fn finish(self) -> Solution<K, V> {
        let var_map = self.var_map;
        Solution { var_map }
    }

    /// Registers a [`Constraint`], identified by an [`EqWatchIndex`], as
    /// dependent on a variable.
    fn watch(&mut self, var: &Var<K>, index: EqWatchIndex)
    where
        K: Eq + Hash + Clone,
    {
        self.watching.mention(var, index);
    }

    /// Registers a [`Constraint`], identified by an [`EqWatchIndex`], as
    /// dependent on a list of variables.
    fn watch_all<'a, I>(&mut self, vars: I, index: EqWatchIndex) -> &mut Self
    where
        I: IntoIterator<Item = &'a Var<K>>,
        K: 'a + Eq + Hash + Clone,
    {
        vars.into_iter().for_each(|var| self.watch(var, index));
        self
    }

    /// Registers a [`Constraint`], identified by an [`EqWatchIndex`], as
    /// mentioning a variable.
    fn record(&mut self, var: &Var<K>, index: EqWatchIndex)
    where
        K: Eq + Hash + Clone,
    {
        self.recorded.mention(var, index);
    }

    /// Registers a [`Constraint`], identified by an [`EqWatchIndex`], as
    /// mentioning a list of variables.
    fn record_all<'a, I>(&mut self, vars: I, index: EqWatchIndex) -> &mut Self
    where
        I: IntoIterator<Item = &'a Var<K>>,
        K: 'a + Eq + Hash + Clone,
    {
        vars.into_iter().for_each(|var| self.record(var, index));
        self
    }

    /// Binds a value to a variable.
    ///
    /// See [`VarMap::bind`] for more information.
    fn bind(&mut self, var: &Var<K>, value: &V) -> Result<&mut Self, BindError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        self.var_map.bind(var.clone(), value.clone()).map(|()| self)
    }

    /// Pushes a [`LinearEq`] to the [`SeededSystem`].
    /// The equation is identified by an index (relative to the source
    /// [`System`]).
    ///
    /// [`System`]: crate::System
    fn push_linear_eq(
        &mut self,
        linear_eq: &LinearEq<K, V>,
        eq_index: usize,
        tolerance: &Tolerance<V>,
    ) -> &mut Self
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        let seeded = SeededLinearEq::from_linear(linear_eq, eq_index, &self.var_map, *tolerance);
        self.linear_eqs.push(seeded);
        self
    }

    /// Pushes a [`ForwardEq`] to the [`SeededSystem`].
    /// The equation is identified by an index (relative to the source
    /// [`System`]).
    ///
    /// [`System`]: crate::System
    fn push_forward_eq<I>(&mut self, forward_eq: &I, eq_index: usize) -> &mut Self
    where
        I: Into<ForwardEq<K, V>> + Clone,
        K: Clone,
    {
        let inner = forward_eq.clone().into();
        let seeded = SeededForwardEq { inner, eq_index };
        self.forward_eqs.push(seeded);
        self
    }
}

impl<K, V> SeededSystem<K, V> {
    /// Seeds the [`SeededSystem`] with a list of [`Constraint`]s.
    ///
    /// See [`seed`](self) for general information about the seeding phase.
    #[must_use = "constructor, performs solver seeding"]
    pub(in crate::solve) fn seed<'a, I, C>(
        constraints: I,
        tolerance: Tolerance<V>,
    ) -> SeedResult<Self, K, V>
    where
        I: IntoIterator<Item = &'a C>,
        K: 'a + Eq + Hash + Clone,
        V: 'a + Real,
        C: AsRef<Constraint<K, V>> + 'a,
    {
        let mut seeded = Self::new();
        constraints
            .into_iter()
            .map(AsRef::as_ref)
            .enumerate()
            .try_for_each(|(i, c)| {
                seeded.next_eq_index = i.saturating_add(1);
                seeded.seed_constraint(c, i, &tolerance)
            })?;
        Ok(seeded)
    }

    /// Seeds a [`Constraint`] into the [`SeededSystem`].
    /// The constraint is identified by an index (relative to the source
    /// [`System`]).
    ///
    /// [`System`]: crate::System
    fn seed_constraint(
        &mut self,
        constraint: &Constraint<K, V>,
        eq_index: usize,
        tolerance: &Tolerance<V>,
    ) -> SeedResult<(), K, V>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        delegate_match!(match constraint {
            Constraint::Seed(seed) => self.seed_value(seed, eq_index, tolerance),
            Constraint::LinearEq(linear_eq) => {
                self.seed_linear_eq(linear_eq, eq_index, tolerance);
                Ok(())
            },
            Constraint::{
                AbsDiff: seed_abs_diff,
                Min: seed_min,
                Max: seed_max,
            }(c) => Ok(self.$assoc_ts(c, eq_index))
        })
    }

    /// Seeds a known value via [`Seed`] into the [`SeededSystem`].
    /// The constraint is identified by an index (relative to the source
    /// [`System`]).
    ///
    /// [`System`]: crate::System
    ///
    /// This function applies [`SeedProvenance`] rules to determine whether to
    /// allow the value to be bound to the variable, depending on tolerance and
    /// provenance kind.
    pub(in crate::solve) fn seed_value(
        &mut self,
        seed: &Seed<K, V>,
        eq_index: usize,
        tolerance: &Tolerance<V>,
    ) -> SeedResult<(), K, V>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        let Seed {
            target,
            value,
            provenance,
        } = seed;
        match self.bind(target, value) {
            // First bind.
            Ok(_) => {
                self.bind_log.record(target.key().clone());
                Ok(())
            }
            // Bind conflict!
            Err(
                source @ BindError {
                    has,
                    tried: _,
                    target: _,
                },
            ) => match *provenance {
                // Authorative values must match exactly.
                SeedProvenance::Authorative if *value == has => Ok(()),
                // Computed values are allowed to differ by residual error.
                SeedProvenance::Computed if tolerance.eq_residual(*value, has) => Ok(()),
                // Otherwise, the variable is already bound to a different
                // value.
                _ => Err(SeedError::AlreadyBound { source, eq_index }),
            },
        }
    }

    /// Push an additional [`Seed`] after the initial [`seed`](Self::seed) pass.
    ///
    /// Assigns a fresh constraint index continuing from the initial system.
    pub(in crate::solve) fn push_seed(
        &mut self,
        seed: &Seed<K, V>,
        tolerance: &Tolerance<V>,
    ) -> SeedResult<(), K, V>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        let eq_index = self.next_eq_index;
        self.next_eq_index = eq_index.saturating_add(1);
        self.seed_value(seed, eq_index, tolerance)
    }

    /// Seeds a [`LinearEq`] into the [`SeededSystem`].
    /// The equation is identified by an index (relative to the source
    /// [`System`]).
    ///
    /// [`System`]: crate::System
    ///
    /// This constraint becomes registered as dependent on the
    /// [`LinearEqTerm`]s' target variables.
    ///
    /// [`LinearEqTerm`]: crate::LinearEqTerm
    fn seed_linear_eq(
        &mut self,
        linear_eq: &LinearEq<K, V>,
        eq_index: usize,
        tolerance: &Tolerance<V>,
    ) where
        K: Eq + Hash + Clone,
        V: Real,
    {
        let ix = EqWatchIndex::Linear(self.linear_eqs.len());
        self.watch_all(linear_eq.wake_on(), ix)
            .record_all(linear_eq.vars(), ix)
            .push_linear_eq(linear_eq, eq_index, tolerance);
    }

    /// Seeds an [`AbsDiff`] into the [`SeededSystem`].
    /// The equation is identified by an index (relative to the source
    /// [`System`]).
    ///
    /// This constraint becomes registered as dependent on [`AbsDiff::lhs`] and
    /// [`AbsDiff::rhs`].
    ///
    /// [`System`]: crate::System
    fn seed_abs_diff(&mut self, abs_diff: &AbsDiff<K, V>, eq_index: usize)
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        let ix = EqWatchIndex::Forward(self.forward_eqs.len());
        self.watch_all(abs_diff.wake_on(), ix)
            .record_all(abs_diff.vars(), ix)
            .push_forward_eq(abs_diff, eq_index);
    }

    /// Seeds a [`Min`] into the [`SeededSystem`].
    /// The equation is identified by an index (relative to the source
    /// [`System`]).
    ///
    /// This constraint becomes registered as dependent on [`Min::lhs`] and
    /// [`Min::rhs`].
    ///
    /// [`System`]: crate::System
    fn seed_min(&mut self, min: &Min<K>, eq_index: usize)
    where
        K: Eq + Hash + Clone,
    {
        let ix = EqWatchIndex::Forward(self.forward_eqs.len());
        self.watch_all(min.wake_on(), ix)
            .record_all(min.vars(), ix)
            .push_forward_eq(min, eq_index);
    }

    /// Seeds a [`Max`] into the [`SeededSystem`].
    /// The equation is identified by an index (relative to the source
    /// [`System`]).
    ///
    /// This constraint becomes registered as dependent on [`Max::lhs`] and
    /// [`Max::rhs`].
    ///
    /// [`System`]: crate::System
    fn seed_max(&mut self, max: &Max<K>, eq_index: usize)
    where
        K: Eq + Hash + Clone,
    {
        let ix = EqWatchIndex::Forward(self.forward_eqs.len());
        self.watch_all(max.wake_on(), ix)
            .record_all(max.vars(), ix)
            .push_forward_eq(max, eq_index);
    }
}

impl<K, V> Default for SeededSystem<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::EqWatchIndex;
    use crate::{
        Constraint, LinearEq, LinearEqTerm, Seed, Tolerance, solve::seed::SeededSystem, vars,
    };

    // Regression test.
    #[test]
    fn registers_expected_watches() {
        vars! { lhs: 1, rhs: 2, s: 3, target: 4 };

        let seed = Seed::authorative(s, 1.);
        let linear_eq = LinearEq::zero_with([LinearEqTerm::new(s)]);
        let abs_diff = target.abs_of(lhs - rhs);
        let min = target.min_of(lhs, rhs);
        let max = target.max_of(lhs, rhs);

        let system: Vec<Constraint<_, _>> = vec![
            seed.into(),
            linear_eq.into(),
            abs_diff.into(),
            min.into(),
            max.into(),
        ];

        let tolerance = Tolerance::default();
        let seeded = SeededSystem::seed(&system, tolerance).expect("seeded system");

        // Verify an equation mentions the variables it watches.
        macro_rules! assert_watch {
            ($yes:expr, !$no:expr, $index:expr) => {
                for v in $yes {
                    let key = v.key();
                    let watches = seeded.watching.watches(key);
                    assert!(watches.contains(&$index));
                }
                for v in $no {
                    let key = v.key();
                    let watches = seeded.watching.watches(key);
                    assert!(!watches.contains(&$index));
                }
            };
        }

        assert_watch!([s], ![lhs, rhs, target], EqWatchIndex::Linear(0)); // linear eq
        assert_watch!([lhs, rhs], ![s, target], EqWatchIndex::Forward(0)); // abs diff
        assert_watch!([lhs, rhs], ![s, target], EqWatchIndex::Forward(1)); // min
        assert_watch!([lhs, rhs], ![s, target], EqWatchIndex::Forward(2)); // max
    }

    // Regression test.
    #[test]
    fn never_creates_dangling_watch() {
        vars! { a: "a", b: "b", out: "out" };

        let linear_eq = LinearEq::zero_with([LinearEqTerm::new(a)]);
        let abs_diff = out.abs_of(a - b);

        let constraints: Vec<Constraint<_, _>> = vec![linear_eq.into(), abs_diff.into()];

        let tolerance = Tolerance::<f64>::default();
        let seeded = SeededSystem::seed(&constraints, tolerance).expect("seeded system");

        for key in seeded.watching.keys() {
            for watch in seeded.watching.watches(key) {
                match watch {
                    EqWatchIndex::Linear(index) => assert!(*index < seeded.linear_eqs.len()),
                    EqWatchIndex::Forward(index) => assert!(*index < seeded.forward_eqs.len()),
                }
            }
        }
    }
}
