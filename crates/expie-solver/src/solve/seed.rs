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
//!
//! [`SeedProvenance::Computed`]: crate::SeedProvenance::Computed

use num_traits::real::Real;

use crate::{
    Constraint, DenseKey, LinearEqTerm, Seed, Tolerance,
    solve::{
        BindError, Solution, VarTable,
        bind_log::BindLog,
        packed_index::PackedIndex,
        var_table::VarId,
        watch_map::{Watch, WatchMap},
    },
};

mod forward;
mod linear;

pub(in crate::solve) use self::{forward::SeededForwardEq, linear::SeededLinearEq};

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
    /// [`SeedProvenance::Computed`]: crate::SeedProvenance::Computed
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
/// [`seed`]: Self::seed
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
    pub(in crate::solve) vars: VarTable<K, V>,
    /// A map between variables and the equations that depend on them.
    pub(in crate::solve) watching: WatchMap<V>,
    /// Terms of all [`Self::linear_eqs`], grouped by equation.
    // PERF: One shared list avoids allocating a `Vec` for each equation.
    pub(in crate::solve) terms: Vec<LinearEqTerm<VarId, V>>,
    /// A list of [`LinearEq`]s that have been seeded.
    ///
    /// This list must only ever be pushed to.
    /// Removal / re-ordering would invalidate [`EqWatchIndex`]s.
    ///
    /// [`LinearEq`]: crate::LinearEq
    /// [`EqWatchIndex`]: crate::solve::watch_map::EqWatchIndex
    pub(in crate::solve) linear_eqs: Vec<SeededLinearEq<V>>,
    /// A list of [`ForwardEq`]s that have been seeded.
    ///
    /// This list must only ever be pushed to.
    /// Removal / re-ordering would invalidate [`EqWatchIndex`]s.
    ///
    /// [`ForwardEq`]: crate::ForwardEq
    /// [`EqWatchIndex`]: crate::solve::watch_map::EqWatchIndex
    pub(in crate::solve) forward_eqs: Vec<SeededForwardEq<V>>,
    /// Running constraint index for [`Self::push_seed`].
    ///
    /// After [`seed`](Self::seed), this is the number of constraints that were
    /// seeded. [`Self::push_seed`] takes the current value as
    /// [`SeedError::AlreadyBound::eq_index`] and increments afterward.
    next_eq_index: usize,
    /// Log of the variables bound by seeding and propagation.
    pub(in crate::solve) bind_log: BindLog,
    /// Whether [`propagate`] has already visited every linear equation once.
    ///
    /// [`propagate`]: crate::solve::propagate
    pub(in crate::solve) visited_initial: bool,
}

/// State that is only needed during [`SeededSystem::seed`].
#[derive(Debug)]
struct SeedScratch<V> {
    /// Watches collected so far, in the order equations are seeded.
    watches: Vec<(VarId, Watch<V>)>,
    /// Position in [`SeededSystem::terms`] of the last term that mentions each
    /// variable.
    // PERF: Finds like terms without searching the whole equation.
    // Searching could make seeding quadratic in the number of terms.
    last_term: Vec<usize>,
}

impl<K, V> SeededSystem<K, V> {
    /// Creates a new, empty [`SeededSystem`] structure.
    #[must_use = "constructor"]
    fn new() -> Self {
        Self {
            vars: VarTable::default(),
            terms: Vec::new(),
            linear_eqs: Vec::new(),
            forward_eqs: Vec::new(),
            watching: WatchMap::default(),
            next_eq_index: 0,
            bind_log: BindLog::default(),
            visited_initial: false,
        }
    }

    /// Consumes the [`SeededSystem`] and wraps the current [`VarTable`] in a
    /// [`Solution`].
    pub(in crate::solve) fn finish(self) -> Solution<K, V> {
        let Self { vars, .. } = self;
        Solution { vars }
    }

    /// Seeds the [`SeededSystem`] with a list of [`Constraint`]s.
    ///
    /// See [`seed`](self) for general information about the seeding phase.
    #[must_use = "constructor, performs solver seeding"]
    pub(in crate::solve) fn seed<I>(
        constraints: I,
        tolerance: Tolerance<V>,
    ) -> SeedResult<Self, K, V>
    where
        I: IntoIterator<Item = Constraint<K, V>>,
        K: DenseKey,
        V: Real,
    {
        let mut seeded = Self::new();
        let mut scratch = SeedScratch {
            watches: Vec::new(),
            last_term: Vec::new(),
        };
        for constraint in constraints {
            seeded.seed_constraint(constraint, &mut scratch, tolerance)?;
        }
        seeded.watching = WatchMap::new(seeded.vars.len(), &scratch.watches);
        Ok(seeded)
    }

    /// Allocates the index for the next constraint.
    fn alloc_eq_index(&mut self) -> PackedIndex {
        let eq_index = PackedIndex::new(self.next_eq_index);
        self.next_eq_index += 1;
        eq_index
    }

    /// Seeds a [`Constraint`] into the [`SeededSystem`].
    fn seed_constraint(
        &mut self,
        constraint: Constraint<K, V>,
        scratch: &mut SeedScratch<V>,
        tolerance: Tolerance<V>,
    ) -> SeedResult<(), K, V>
    where
        K: DenseKey,
        V: Real,
    {
        match constraint {
            Constraint::Seed(seed) => return self.push_seed(seed, tolerance),
            Constraint::LinearEq(eq) => self.seed_linear_eq(eq, scratch, tolerance),
            Constraint::AbsDiff(eq) => self.seed_forward_eq(eq.into(), scratch),
            Constraint::Min(eq) => self.seed_forward_eq(eq.into(), scratch),
            Constraint::Max(eq) => self.seed_forward_eq(eq.into(), scratch),
        }
        Ok(())
    }

    /// Seeds a known value via [`Seed`] into the [`SeededSystem`].
    ///
    /// The seed is assigned the next constraint index.
    /// Seeds pushed after [`seed`](Self::seed) continue from the last index of
    /// the initial system.
    ///
    /// Seeding a variable that is already bound is allowed when the seed agrees
    /// with the existing value. See [`SeedProvenance`].
    ///
    /// [`SeedProvenance`]: crate::SeedProvenance
    pub(in crate::solve) fn push_seed(
        &mut self,
        seed: Seed<K, V>,
        tolerance: Tolerance<V>,
    ) -> SeedResult<(), K, V>
    where
        K: DenseKey,
        V: Real,
    {
        let eq_index = self.alloc_eq_index();
        let Seed {
            target,
            value,
            provenance,
        } = seed;
        let var = self.vars.mention(target);
        match self.vars.bind(var, value, eq_index) {
            // First bind.
            Ok(()) => {
                self.bind_log.record(var);
                Ok(())
            }
            // The variable is already bound, but the seed does not contradict
            // the existing value.
            Err(BindError { has, .. }) if provenance.agrees(value, has, tolerance) => Ok(()),
            Err(source) => {
                let eq_index = eq_index.raw();
                Err(SeedError::AlreadyBound { source, eq_index })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        AbsDiff, Constraint, LinearEq, LinearEqTerm, Max, Min, Seed, Tolerance,
        solve::{packed_index::PackedIndex, seed::SeededSystem, watch_map::EqWatchIndex},
    };

    // Regression test.
    #[test]
    fn registers_expected_watches() {
        let lhs = 1;
        let rhs = 2;
        let s = 3;
        let target = 4;

        let seed = Seed::authorative(s, 1.);
        let linear_eq = LinearEq::zero_with([LinearEqTerm::new(s)]);
        let abs_diff = AbsDiff::new(target, lhs, rhs);
        let min = Min::new(target, lhs, rhs);
        let max = Max::new(target, lhs, rhs);

        let system: Vec<Constraint<_, _>> = vec![
            seed.into(),
            linear_eq.into(),
            abs_diff.into(),
            min.into(),
            max.into(),
        ];

        let tolerance = Tolerance::default();
        let seeded = SeededSystem::seed(system, tolerance).expect("seeded system");

        // Verify an equation mentions the variables it watches.
        macro_rules! assert_watch {
            ($yes:expr, !$no:expr, $index:expr) => {
                for v in $yes {
                    let var = seeded.vars.find(&v).expect("mentioned variable");
                    let mut watches = seeded.watching.watches(var).iter();
                    assert!(watches.any(|watch| watch.eq == $index));
                }
                for v in $no {
                    let var = seeded.vars.find(&v).expect("mentioned variable");
                    let mut watches = seeded.watching.watches(var).iter();
                    assert!(!watches.any(|watch| watch.eq == $index));
                }
            };
        }

        let [linear, first, second, third] = [0, 0, 1, 2].map(PackedIndex::new);
        assert_watch!([s], ![lhs, rhs, target], EqWatchIndex::Linear(linear)); // linear eq
        assert_watch!([lhs, rhs], ![s, target], EqWatchIndex::Forward(first)); // abs diff
        assert_watch!([lhs, rhs], ![s, target], EqWatchIndex::Forward(second)); // min
        assert_watch!([lhs, rhs], ![s, target], EqWatchIndex::Forward(third)); // max
    }

    // Regression test.
    #[test]
    fn never_creates_dangling_watch() {
        let a = 0;
        let b = 1;
        let out = 2;
        let linear_eq = LinearEq::zero_with([LinearEqTerm::new(a)]);
        let abs_diff = AbsDiff::new(out, a, b);

        let system: Vec<Constraint<_, _>> = vec![linear_eq.into(), abs_diff.into()];
        let tolerance = Tolerance::<f64>::default();
        let seeded = SeededSystem::seed(system, tolerance).expect("seeded system");

        for key in [a, b, out] {
            let var = seeded.vars.find(&key).expect("mentioned variable");
            for watch in seeded.watching.watches(var) {
                match watch.eq {
                    EqWatchIndex::Linear(index) => assert!(index.raw() < seeded.linear_eqs.len()),
                    EqWatchIndex::Forward(index) => assert!(index.raw() < seeded.forward_eqs.len()),
                }
            }
        }
    }
}
