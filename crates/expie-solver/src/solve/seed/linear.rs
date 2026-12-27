//! Seeding of linear equations.

use std::{collections::HashMap, hash::Hash};

use num_traits::real::Real;

use crate::{
    DenseKey, LinearEq, LinearEqTerm, Tolerance,
    solve::{seed::SeededSystem, watch_map::EqWatchIndex},
};

/// A [`LinearEq`] that has been [seeded].
///
/// Carries an index (relative to the source [`System`]) plus the working
/// residual and remaining unknowns used during propagation.
///
/// Known terms are folded into [`Self::residual`] incrementally.
///
/// [`System`]: crate::System
/// [seeded]: super
#[derive(Debug)]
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

impl<K, V> SeededSystem<K, V> {
    /// Seeds a [`LinearEq`] into the [`SeededSystem`].
    ///
    /// This constraint becomes registered as dependent on the
    /// [`LinearEqTerm`]s' target variables.
    pub(super) fn seed_linear_eq(&mut self, linear_eq: LinearEq<K, V>, tolerance: Tolerance<V>)
    where
        K: DenseKey + Hash,
        V: Real,
    {
        let eq_index = self.alloc_eq_index();
        let eq = EqWatchIndex::Linear(self.linear_eqs.len());
        for var in linear_eq.vars() {
            self.watching.mention(var.clone(), eq);
            self.recorded.mention(var.clone(), eq);
        }
        let LinearEq { terms, const_term } = linear_eq;
        self.linear_eqs.push(SeededLinearEq {
            eq_index,
            residual: const_term,
            unknowns: combine_like_terms(terms, tolerance),
        });
    }
}

/// Combine terms with the same target variable, leaving out terms whose
/// combined coefficient is irrelevant.
// PERF: Combining terms once while seeding is cheaper than combining terms on
// every wake.
fn combine_like_terms<K, V>(
    terms: Vec<LinearEqTerm<K, V>>,
    tolerance: Tolerance<V>,
) -> Vec<LinearEqTerm<K, V>>
where
    K: Eq + Hash,
    V: Real,
{
    let mut coefficients = HashMap::new();
    for LinearEqTerm { target, coeff } in terms {
        coefficients
            .entry(target)
            .and_modify(|sum| *sum = *sum + coeff)
            .or_insert(coeff);
    }
    coefficients
        .into_iter()
        .filter(|&(_, coeff)| tolerance.relevant_coeff(coeff))
        .map(|(target, coeff)| LinearEqTerm { target, coeff })
        .collect()
}
