//! Seeding of linear equations.

use std::ops::Range;

use num_traits::real::Real;

use crate::{
    DenseKey, LinearEq, LinearEqTerm, Tolerance,
    solve::{
        seed::{SeedScratch, SeededSystem},
        watch_map::EqWatchIndex,
    },
};

/// A [`LinearEq`] that has been [seeded].
///
/// Carries an index (relative to the source [`System`]) for identification.
///
/// [`System`]: crate::System
/// [seeded]: super
#[derive(Debug)]
pub(in crate::solve) struct SeededLinearEq<V> {
    /// The index of the [`LinearEq`] in the source [`System`].
    ///
    /// [`System`]: crate::System
    pub(in crate::solve) eq_index: usize,
    /// Range of the equation's terms in [`SeededSystem::terms`].
    ///
    /// Like terms are combined.
    /// Terms with an irrelevant coefficient stay in the list with a coefficient
    /// of zero, so that [`classify`] can report their variables.
    ///
    /// [`classify`]: SeededSystem::classify
    pub(in crate::solve) terms: Range<usize>,
    /// A known value the terms must sum up to.
    pub(in crate::solve) const_term: V,
}

impl<K, V> SeededSystem<K, V> {
    /// Seeds a [`LinearEq`] into the [`SeededSystem`].
    ///
    /// This constraint becomes registered as dependent on the
    /// [`LinearEqTerm`]s' target variables.
    pub(super) fn seed_linear_eq(
        &mut self,
        linear_eq: LinearEq<K, V>,
        scratch: &mut SeedScratch,
        tolerance: Tolerance<V>,
    ) where
        K: DenseKey,
        V: Real,
    {
        let eq_index = self.alloc_eq_index();
        let eq = EqWatchIndex::Linear(self.linear_eqs.len());
        let LinearEq { terms, const_term } = linear_eq;
        let terms = self.push_terms(terms, scratch);
        for term in &mut self.terms[terms.clone()] {
            self.recorded.mention(term.target, eq);
            term.coeff = tolerance.coeff_or_zero(term.coeff);
            if !term.coeff.is_zero() {
                self.watching.mention(term.target, eq);
            }
        }
        self.linear_eqs.push(SeededLinearEq {
            eq_index,
            terms,
            const_term,
        });
    }

    /// Push the terms of one equation, combining like terms.
    ///
    /// Returns the range of the pushed terms in [`Self::terms`].
    fn push_terms(
        &mut self,
        terms: Vec<LinearEqTerm<K, V>>,
        scratch: &mut SeedScratch,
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
}
