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
        watch_map::{EqWatchIndex, WatchMap},
    },
};

/// Error types that may occur during [seeding].
///
/// [seeding]: self
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
#[error("unable to seed system")]
pub enum SeedError<K, V> {
    /// A [`Constraint`] provides conflicting information.
    ///
    /// It is impossible to proceed with solving until this is resolved by
    /// providing different inputs.
    #[error("constraint `{eq_index}` provides conflicting information")]
    AlreadyBound {
        /// Exact bind error that caused the conflict.
        source: BindError<K, V>,
        /// The equation that provided conflicting information.
        eq_index: usize,
    },
}

type SeedResult<T, K, V> = Result<T, SeedError<K, V>>;

/// Working solver state, prepared by [seeding] from a [`System`].
///
/// [seeding]: self
///
/// This structure tracks bound variables and their values. It also performs
/// dependency tracking between variables and [`Constraint`]s.
///
/// Initially (after [`System::seed`]) it contains only the known constants plus
/// metadata used in further processing.
///
/// [Unit propagation] later fills in the blanks by propagating the recorded
/// constraints.
///
/// [Unit propagation]: crate::solve::unit_propagation
pub(in crate::solve) struct SeededSystem<K, V> {
    /// Working set of variable to value mappings.
    ///
    /// This is initialized during seeding with known constants via
    /// [`Constraint::Seed`].
    pub(in crate::solve) var_map: VarMap<K, V>,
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
}

/// A [`LinearEq`] that has been [seeded].
/// It carries an index (relative to the source [`System`]) for identification.
///
/// [seeded]: self
// PERF: Wake-time `reduce` rebuilds coefficients each pass. If this shows
// up in profiling, consider keeping residual and unknowns here and update on
// bind instead.
pub(in crate::solve) struct SeededLinearEq<K, V> {
    /// The [`LinearEq`] that has been seeded.
    pub(in crate::solve) linear_eq: LinearEq<K, V>,
    /// The index of the [`LinearEq`] in the source [`System`].
    pub(in crate::solve) eq_index: usize,
}

/// A [`ForwardEq`] that has been [seeded].
/// It carries an index (relative to the source [`System`]) for identification.
///
/// [seeded]: self
pub(in crate::solve) struct SeededForwardEq<K, V> {
    /// The [`ForwardEq`] that has been seeded.
    pub(in crate::solve) forward_eq: ForwardEq<K, V>,
    /// The index of the [`ForwardEq`] in the source [`System`].
    pub(in crate::solve) eq_index: usize,
}

impl<K, V> SeededSystem<K, V> {
    #[must_use = "constructor"]
    fn new() -> Self {
        Self {
            var_map: VarMap::new(),
            linear_eqs: Vec::new(),
            forward_eqs: Vec::new(),
            watching: WatchMap::new(),
        }
    }

    pub(in crate::solve) fn finish(self) -> Solution<K, V> {
        let var_map = self.var_map;
        Solution { var_map }
    }

    fn watch(&mut self, var: &Var<K>, index: EqWatchIndex) -> &mut Self
    where
        K: Eq + Hash + Clone,
    {
        self.watching.mention(var, index);
        self
    }

    fn watch_all<'a, I>(&mut self, vars: I, index: EqWatchIndex) -> &mut Self
    where
        I: IntoIterator<Item = &'a Var<K>>,
        K: 'a + Eq + Hash + Clone,
    {
        vars.into_iter().for_each(|var| {
            self.watch(var, index);
        });
        self
    }

    fn bind(&mut self, var: &Var<K>, value: &V) -> Result<&mut Self, BindError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        self.var_map.bind(var.clone(), value.clone()).map(|()| self)
    }

    fn push_linear_eq(&mut self, linear_eq: &LinearEq<K, V>, eq_index: usize) -> &mut Self
    where
        K: Clone,
        V: Clone,
    {
        self.linear_eqs.push(SeededLinearEq {
            linear_eq: linear_eq.clone(),
            eq_index,
        });
        self
    }

    fn push_forward_eq<I>(&mut self, forward_eq: &I, eq_index: usize) -> &mut Self
    where
        I: Into<ForwardEq<K, V>> + Clone,
        K: Clone,
    {
        self.forward_eqs.push(SeededForwardEq {
            forward_eq: forward_eq.clone().into(),
            eq_index,
        });
        self
    }
}

impl<K, V> SeededSystem<K, V> {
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
            .try_for_each(|(i, c)| seeded.seed_constraint(c, i, &tolerance))?;
        Ok(seeded)
    }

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
            Constraint::{
                LinearEq: seed_linear_eq,
                AbsDiff: seed_abs_diff,
                Min: seed_min,
                Max: seed_max,
            }(c) => Ok(self.$assoc_ts(c, eq_index))
        })
    }

    fn seed_value(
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
            Ok(_) => Ok(()),
            Err(
                source @ BindError {
                    has,
                    tried: _,
                    target: _,
                },
            ) => {
                if *provenance == SeedProvenance::Computed
                    && tolerance.check_residual_eq(*value, has)
                {
                    Ok(())
                } else {
                    Err(SeedError::AlreadyBound { source, eq_index })
                }
            }
        }
    }

    fn seed_linear_eq(&mut self, linear_eq: &LinearEq<K, V>, eq_index: usize)
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        self.watch_all(
            linear_eq.terms().map(|LinearEqTerm { target, .. }| target),
            EqWatchIndex::Linear(self.linear_eqs.len()),
        )
        .push_linear_eq(linear_eq, eq_index);
    }

    fn seed_abs_diff(&mut self, abs_diff: &AbsDiff<K, V>, eq_index: usize)
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        let AbsDiff {
            target,
            lhs,
            rhs,
            coeff: _,
        } = abs_diff;
        self.watch_all(
            [target, lhs, rhs],
            EqWatchIndex::Forward(self.forward_eqs.len()),
        )
        .push_forward_eq(abs_diff, eq_index);
    }

    fn seed_min(&mut self, min: &Min<K>, eq_index: usize)
    where
        K: Eq + Hash + Clone,
    {
        let Min { target, lhs, rhs } = min;
        self.watch_all(
            [target, lhs, rhs],
            EqWatchIndex::Forward(self.forward_eqs.len()),
        )
        .push_forward_eq(min, eq_index);
    }

    fn seed_max(&mut self, max: &Max<K>, eq_index: usize)
    where
        K: Eq + Hash + Clone,
    {
        let Max { target, lhs, rhs } = max;
        self.watch_all(
            [target, lhs, rhs],
            EqWatchIndex::Forward(self.forward_eqs.len()),
        )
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
        vars! { a: "a", b: "b", c: "c", out: "out" };

        let seed = Seed::authorative(c, 1.);
        let linear_eq = LinearEq::zero_with([LinearEqTerm::bare(a)]);
        let abs_diff = out.abs_of(a - b);
        let min = c.min_of(a, b);
        let max = c.max_of(a, b);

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
            ($var:expr, $index:expr) => {
                for v in $var {
                    let key = v.key();
                    let watches = seeded.watching.watches(key);
                    assert!(watches.contains(&$index));
                }
            };
        }

        assert_watch!([a], EqWatchIndex::Linear(0)); // linear eq
        assert_watch!([out, a, b], EqWatchIndex::Forward(0)); // abs diff
        assert_watch!([c, a, b], EqWatchIndex::Forward(1)); // min
        assert_watch!([c, a, b], EqWatchIndex::Forward(2)); // max
    }

    // Regression test.
    #[test]
    fn never_creates_dangling_watch() {
        vars! { a: "a", b: "b", out: "out" };

        let linear_eq = LinearEq::zero_with([LinearEqTerm::bare(a)]);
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
