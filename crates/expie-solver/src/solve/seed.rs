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

use std::ops::Range;

use num_traits::real::Real;

use crate::{
    Constraint, DenseKey, ForwardEq, LinearEq, LinearEqTerm, Seed, Tolerance,
    constraint::SeedProvenance,
    solve::{
        BindError, Solution,
        bind_log::BindLog,
        packed_index::PackedIndex,
        var_table::{VarId, VarTable},
        watch_map::{EqWatchIndex, Watch, WatchMap},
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
/// [`seed`]: Self::seed
///
/// [`propagate`] later fills in the blanks by propagating the recorded
/// constraints.
///
/// [`propagate`]: crate::solve::propagate
#[derive(derive_more::Debug)]
pub(in crate::solve) struct SeededSystem<K, V> {
    /// Working set of variables and their values.
    ///
    /// Values are initialized during seeding with known constants via
    /// [`Constraint::Seed`].
    pub(in crate::solve) vars: VarTable<K, V>,
    /// A map between variables and the equations that depend on them.
    pub(in crate::solve) watching: WatchMap<V>,
    /// Terms of all [`Self::linear_eqs`], grouped by equation.
    // PERF: One shared list instead of a `Vec` per equation.
    pub(in crate::solve) terms: Vec<LinearEqTerm<VarId, V>>,
    /// A list of [`LinearEq`]s that have been seeded.
    ///
    /// This list must only ever be pushed to.
    /// Removal / re-ordering would invalidate [`EqWatchIndex`]s.
    pub(in crate::solve) linear_eqs: Vec<SeededLinearEq<V>>,
    /// A list of [`ForwardEq`]s that have been seeded.
    ///
    /// This list must only ever be pushed to.
    /// Removal / re-ordering would invalidate [`EqWatchIndex`]s.
    pub(in crate::solve) forward_eqs: Vec<SeededForwardEq<V>>,
    /// Running constraint index for [`Self::push_seed`].
    ///
    /// After [`seed`](Self::seed), this is the number of constraints that were
    /// seeded. [`Self::push_seed`] takes the current value as
    /// [`SeedError::AlreadyBound::eq_index`] and increments afterward.
    next_eq_index: usize,
    /// Variables bound by seeding and propagation.
    pub(in crate::solve) bind_log: BindLog,
    /// Whether [`propagate`] has already visited equations that can make
    /// progress without any bind waking them.
    ///
    /// [`propagate`]: crate::solve::propagate
    pub(in crate::solve) visited_initial: bool,
}

/// A [`LinearEq`] that has been [seeded].
///
/// Carries an index (relative to the source [`System`]) plus the working
/// residual and number of remaining unknowns used during propagation. Known
/// terms are folded into [`Self::residual`] incrementally instead of rebuilding
/// the equation on every wake.
///
/// [`System`]: crate::System
/// [seeded]: self
#[derive(Debug)]
pub(in crate::solve) struct SeededLinearEq<V> {
    /// The index of the [`LinearEq`] in the source [`System`].
    ///
    /// [`System`]: crate::System
    pub(in crate::solve) eq_index: PackedIndex,
    /// Start of the equation's terms in [`SeededSystem::terms`].
    ///
    /// Like terms are combined. Terms with an irrelevant coefficient are kept
    /// with a coefficient of zero, only to record that they were mentioned.
    terms_start: PackedIndex,
    /// End of the equation's terms in [`SeededSystem::terms`].
    terms_end: PackedIndex,
    /// Constant term minus contributions from variables folded so far.
    pub(in crate::solve) residual: V,
    /// Number of relevant terms that were not folded into the residual yet.
    pub(in crate::solve) unknowns: u32,
}

impl<V> SeededLinearEq<V> {
    /// Range of the equation's terms in [`SeededSystem::terms`].
    #[must_use = "getter"]
    pub(in crate::solve) const fn terms(&self) -> Range<usize> {
        self.terms_start.get()..self.terms_end.get()
    }
}

/// A [`ForwardEq`] that has been [seeded].
/// It carries an index (relative to the source [`System`]) for identification.
///
/// [`System`]: crate::System
/// [seeded]: self
#[derive(Debug)]
pub(in crate::solve) struct SeededForwardEq<V> {
    /// The [`ForwardEq`] that has been seeded.
    pub(in crate::solve) inner: ForwardEq<VarId, V>,
    /// The index of the [`ForwardEq`] in the source [`System`].
    ///
    /// [`System`]: crate::System
    pub(in crate::solve) eq_index: PackedIndex,
}

/// Bookkeeping needed only while constraints are being seeded.
#[derive(Debug)]
struct SeedScratch<V> {
    /// Collected dependencies between variables and equations.
    watches: Vec<(VarId, Watch<V>)>,
    /// Position of the last term which mentioned each variable.
    // PERF: Finds like terms without searching the equation, which matters for
    // equations with many terms (e.g. balancing a flex with many tracks).
    last_term: Vec<usize>,
}

impl<V> Default for SeedScratch<V> {
    fn default() -> Self {
        Self {
            watches: Vec::new(),
            last_term: Vec::new(),
        }
    }
}

impl<K, V> SeededSystem<K, V> {
    /// Creates a new [`SeededSystem`] structure without any constraints.
    #[must_use = "constructor"]
    fn new(vars: VarTable<K, V>) -> Self {
        Self {
            vars,
            watching: WatchMap::default(),
            terms: Vec::new(),
            linear_eqs: Vec::new(),
            forward_eqs: Vec::new(),
            next_eq_index: 0,
            bind_log: BindLog::default(),
            visited_initial: false,
        }
    }

    /// Consumes the [`SeededSystem`] and wraps the current [`VarTable`] in a
    /// [`Solution`].
    pub(in crate::solve) fn finish(self) -> Solution<K, V> {
        let vars = self.vars;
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
        let mut seeded = Self::new(VarTable::default());
        let mut scratch = SeedScratch::default();
        for constraint in constraints {
            seeded.seed_constraint(&constraint, &mut scratch, tolerance)?;
        }
        seeded.watching = WatchMap::new(seeded.vars.len(), &scratch.watches);
        Ok(seeded)
    }

    /// Seeds the [`SeededSystem`] with a list of [`Constraint`]s, storing equal
    /// variables as one.
    ///
    /// Every constraint is assigned the same index as in [`Self::seed`].
    #[must_use = "constructor, performs solver seeding"]
    pub(in crate::solve) fn seed_merged(
        constraints: &[Constraint<K, V>],
        tolerance: Tolerance<V>,
    ) -> SeedResult<Self, K, V>
    where
        K: DenseKey,
        V: Real,
    {
        let pairs = constraints.iter().filter_map(|c| c.equal_vars(tolerance));
        let mut seeded = Self::new(VarTable::merged(pairs));
        let mut scratch = SeedScratch::default();
        for constraint in constraints {
            if constraint.equal_vars(tolerance).is_some() {
                // Already satisfied by sharing the variable.
                seeded.alloc_eq_index();
            } else {
                seeded.seed_constraint(constraint, &mut scratch, tolerance)?;
            }
        }
        seeded.watching = WatchMap::new(seeded.vars.len(), &scratch.watches);
        Ok(seeded)
    }

    /// Get the index of the next constraint.
    #[must_use = "getter"]
    pub(in crate::solve) const fn next_eq_index(&self) -> usize {
        self.next_eq_index
    }

    /// Iterate over the variables referenced by the equation at a constraint
    /// index.
    pub(in crate::solve) fn eq_vars(&self, eq_index: usize) -> impl Iterator<Item = &K> {
        // Equations are seeded in order, so both lists are sorted by index.
        let linear = self
            .linear_eqs
            .binary_search_by_key(&eq_index, |eq| eq.eq_index.get())
            .into_iter()
            .flat_map(|index| &self.terms[self.linear_eqs[index].terms()])
            .map(|term| &term.target);
        let forward = self
            .forward_eqs
            .binary_search_by_key(&eq_index, |eq| eq.eq_index.get())
            .into_iter()
            .flat_map(|index| self.forward_eqs[index].inner.vars());
        linear.chain(forward).map(|&var| self.vars.key(var))
    }

    /// Allocates the index of the next constraint.
    fn alloc_eq_index(&mut self) -> PackedIndex {
        let eq_index = PackedIndex::new(self.next_eq_index);
        self.next_eq_index += 1;
        eq_index
    }

    /// Seeds a [`Constraint`] into the [`SeededSystem`].
    fn seed_constraint(
        &mut self,
        constraint: &Constraint<K, V>,
        scratch: &mut SeedScratch<V>,
        tolerance: Tolerance<V>,
    ) -> SeedResult<(), K, V>
    where
        K: DenseKey,
        V: Real,
    {
        match constraint {
            Constraint::Seed(seed) => return self.push_seed(seed.clone(), tolerance),
            Constraint::LinearEq(eq) => self.seed_linear_eq(eq, scratch, tolerance),
            Constraint::AbsDiff(eq) => self.seed_forward_eq(eq.clone().into(), scratch),
            Constraint::Min(eq) => self.seed_forward_eq(eq.clone().into(), scratch),
            Constraint::Max(eq) => self.seed_forward_eq(eq.clone().into(), scratch),
        }
        Ok(())
    }

    /// Seeds a known value via [`Seed`] into the [`SeededSystem`].
    ///
    /// May be called during the initial [`seed`](Self::seed) pass as well as
    /// after it. The constraint is assigned the next index, continuing from the
    /// initial system.
    ///
    /// This function applies [`SeedProvenance`] rules to determine whether to
    /// allow the value to be bound to the variable, depending on tolerance and
    /// provenance kind.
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
            // Bind conflict!
            Err(source) => match provenance {
                // Authorative values must match exactly.
                SeedProvenance::Authorative if value == source.has => Ok(()),
                // Computed values are allowed to differ by residual error.
                SeedProvenance::Computed if tolerance.eq_residual(value, source.has) => Ok(()),
                // Otherwise, the variable is already bound to a different
                // value.
                _ => Err(SeedError::AlreadyBound {
                    source,
                    eq_index: eq_index.get(),
                }),
            },
        }
    }

    /// Seeds a [`LinearEq`] into the [`SeededSystem`].
    ///
    /// This constraint becomes registered as dependent on the
    /// [`LinearEqTerm`]s' target variables.
    fn seed_linear_eq(
        &mut self,
        linear_eq: &LinearEq<K, V>,
        scratch: &mut SeedScratch<V>,
        tolerance: Tolerance<V>,
    ) where
        K: DenseKey,
        V: Real,
    {
        let eq_index = self.alloc_eq_index();
        let eq = EqWatchIndex::Linear(PackedIndex::new(self.linear_eqs.len()));
        // Gather terms by target, combining like terms.
        let start = self.terms.len();
        for &LinearEqTerm { ref target, coeff } in linear_eq.terms() {
            let target = self.vars.mention(target.clone());
            if target.index() >= scratch.last_term.len() {
                scratch.last_term.resize(self.vars.len(), 0);
            }
            let position = &mut scratch.last_term[target.index()];
            // The position may belong to a previous equation.
            match self.terms.get_mut(*position) {
                Some(term) if *position >= start && term.target == target => {
                    term.coeff = term.coeff + coeff;
                }
                _ => {
                    *position = self.terms.len();
                    self.terms.push(LinearEqTerm { target, coeff });
                }
            }
        }
        // Only relevant terms take part in propagation.
        let mut unknowns = 0;
        for term in &mut self.terms[start..] {
            term.coeff = tolerance.coeff_or_zero(term.coeff);
            if !term.coeff.is_zero() {
                unknowns += 1;
                let coeff = term.coeff;
                scratch.watches.push((term.target, Watch { eq, coeff }));
            }
        }
        self.linear_eqs.push(SeededLinearEq {
            eq_index,
            terms_start: PackedIndex::new(start),
            terms_end: PackedIndex::new(self.terms.len()),
            residual: linear_eq.const_term,
            unknowns,
        });
    }

    /// Seeds a [`ForwardEq`] into the [`SeededSystem`].
    ///
    /// This constraint becomes registered as dependent on its input variables.
    fn seed_forward_eq(&mut self, forward_eq: ForwardEq<K, V>, scratch: &mut SeedScratch<V>)
    where
        K: DenseKey,
        V: Real,
    {
        let eq_index = self.alloc_eq_index();
        let eq = EqWatchIndex::Forward(PackedIndex::new(self.forward_eqs.len()));
        let inner = forward_eq.map_vars(|key| self.vars.mention(key));
        let [_, &lhs, &rhs] = inner.vars();
        let coeff = V::one();
        scratch
            .watches
            .extend([lhs, rhs].map(|var| (var, Watch { eq, coeff })));
        self.forward_eqs.push(SeededForwardEq { inner, eq_index });
    }
}

#[cfg(test)]
mod tests {
    use super::EqWatchIndex;
    use crate::{
        AbsDiff, Constraint, LinearEq, LinearEqTerm, Max, Min, Seed, Tolerance,
        solve::{packed_index::PackedIndex, seed::SeededSystem},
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

        let [linear, first, second, third] = [0, 0, 1, 2].map(PackedIndex::new);
        // Verify an equation mentions the variables it watches.
        macro_rules! assert_watch {
            ($yes:expr, !$no:expr, $index:expr) => {
                let watches = |key| {
                    let var = seeded.vars.find(&key).expect("mentioned variable");
                    let mut watches = seeded.watching.watches(var).iter();
                    watches.any(|watch| watch.eq == $index)
                };
                for v in $yes {
                    assert!(watches(v));
                }
                for v in $no {
                    assert!(!watches(v));
                }
            };
        }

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
                    EqWatchIndex::Linear(index) => assert!(index.get() < seeded.linear_eqs.len()),
                    EqWatchIndex::Forward(index) => assert!(index.get() < seeded.forward_eqs.len()),
                }
            }
        }
    }
}
