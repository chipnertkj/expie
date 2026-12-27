//! Seeding of linear equations.

use std::ops::Range;

use num_traits::real::Real;

use crate::{
    DenseKey, LinearEq, LinearEqTerm, Tolerance,
    solve::{
        packed_index::PackedIndex,
        seed::{SeedScratch, SeededSystem},
        watch_map::{EqWatchIndex, Watch},
    },
};

/// A [`LinearEq`] that has been [seeded].
///
/// Carries an index (relative to the source [`System`]) plus the working
/// residual and number of remaining unknowns used during propagation.
///
/// Known terms are folded into [`Self::residual`] incrementally.
///
/// [`System`]: crate::System
/// [seeded]: super
#[derive(Debug)]
pub(in crate::solve) struct SeededLinearEq<V> {
    /// The index of the [`LinearEq`] in the source [`System`].
    ///
    /// [`System`]: crate::System
    pub(in crate::solve) eq_index: PackedIndex,
    /// Start of the equation's terms in [`SeededSystem::terms`].
    ///
    /// Like terms are combined.
    /// Terms with an irrelevant coefficient stay in the list with a coefficient
    /// of zero, so that [`classify`] can report their variables.
    ///
    /// [`classify`]: SeededSystem::classify
    terms_start: PackedIndex,
    /// End of the equation's terms in [`SeededSystem::terms`].
    terms_end: PackedIndex,
    /// Constant term minus the contributions of the terms folded so far.
    pub(in crate::solve) residual: V,
    /// Number of terms with a relevant coefficient that are not folded into
    /// [`Self::residual`] yet.
    pub(in crate::solve) unknowns: u32,
}

impl<V> SeededLinearEq<V> {
    /// Range of the equation's terms in [`SeededSystem::terms`].
    #[must_use = "getter"]
    pub(in crate::solve) const fn terms(&self) -> Range<usize> {
        self.terms_start.raw()..self.terms_end.raw()
    }
}

impl<K, V> SeededSystem<K, V> {
    /// Seeds a [`LinearEq`] into the [`SeededSystem`].
    ///
    /// This constraint becomes registered as dependent on the
    /// [`LinearEqTerm`]s' target variables.
    pub(super) fn seed_linear_eq(
        &mut self,
        linear_eq: LinearEq<K, V>,
        scratch: &mut SeedScratch<V>,
        tolerance: Tolerance<V>,
    ) where
        K: DenseKey,
        V: Real,
    {
        let eq_index = self.alloc_eq_index();
        let eq = EqWatchIndex::Linear(PackedIndex::new(self.linear_eqs.len()));
        let LinearEq {
            terms,
            const_term: residual,
        } = linear_eq;
        let terms = self.push_terms(terms, scratch);
        let unknowns = self.watch_terms(terms.clone(), eq, scratch, tolerance);
        self.linear_eqs.push(SeededLinearEq {
            eq_index,
            terms_start: PackedIndex::new(terms.start),
            terms_end: PackedIndex::new(terms.end),
            residual,
            unknowns,
        });
    }

    /// Push the terms of one equation, combining like terms.
    ///
    /// Returns the range of the pushed terms in [`Self::terms`].
    fn push_terms(
        &mut self,
        terms: Vec<LinearEqTerm<K, V>>,
        scratch: &mut SeedScratch<V>,
    ) -> Range<usize>
    where
        K: DenseKey,
        V: Real,
    {
        let start = self.terms.len();
        for LinearEqTerm { target, coeff } in terms {
            let target = self.vars.mention(target);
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
        start..self.terms.len()
    }

    /// Register an equation as dependent on the variables of its terms.
    ///
    /// Only terms with a relevant coefficient take part in propagation. The
    /// coefficients of all other terms are set to zero.
    ///
    /// Returns the number of terms with a relevant coefficient.
    fn watch_terms(
        &mut self,
        terms: Range<usize>,
        eq: EqWatchIndex,
        scratch: &mut SeedScratch<V>,
        tolerance: Tolerance<V>,
    ) -> u32
    where
        V: Real,
    {
        let mut relevant = 0;
        for term in &mut self.terms[terms] {
            term.coeff = tolerance.coeff_or_zero(term.coeff);
            if !term.coeff.is_zero() {
                relevant += 1;
                let coeff = term.coeff;
                scratch.watches.push((term.target, Watch { eq, coeff }));
            }
        }
        relevant
    }
}
