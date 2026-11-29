//! Constraint propagation for linear equations.

use std::{collections::HashMap, hash::Hash};

use num_traits::real::Real;

use crate::{
    LinearEq, LinearEqTerm, Tolerance,
    solve::{
        BindError, VarMap,
        propagate::Propagation,
        seed::{SeededLinearEq, SeededSystem},
    },
};

/// Error types that may occur during linear equation propagation.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinearPropagateError<K, V> {
    /// A term target variable is already bound to a different value.
    #[error("linear eq `{eq_index}` provides conflicting information")]
    AlreadyBound {
        /// Exact bind error that caused the conflict.
        source: BindError<K, V>,
        /// The index of the equation in the [`System`].
        ///
        /// [`System`]: crate::System
        eq_index: usize,
    },
    /// The linear equation is unsatisfied.
    #[error("linear eq `{eq_index}` is unsatisfied")]
    Unsatisfied {
        /// The index of the equation in the [`System`].
        ///
        /// [`System`]: crate::System
        eq_index: usize,
        /// The residual of the equation.
        ///
        /// Expected to be 0 if the equation is satisfied.
        residual: V,
    },
}

impl<'s, K, V> Propagation<'s, K, V> {
    /// Reduce a linear equation and bind its unique unknown when possible.
    pub(in crate::solve::propagate) fn propagate_linear_eq(
        &mut self,
        seeded: &'s SeededLinearEq<K, V>,
    ) -> Result<(), LinearPropagateError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        // Reduce known terms into the residual.
        let reduced = seeded
            .inner
            .reduce(self.tracked_map.as_ref(), self.tolerance);

        // Propagate based on unknowns left.
        let mut unknowns = reduced.unknowns.iter();
        match unknowns.next() {
            None => {
                // An equation with no unknowns is either perfectly satisfied or
                // inconsistent.
            }
            Some(term) => {
                if unknowns.next().is_some() {
                    // With multiple unknowns, the equation alone does not
                    // uniquely determine any variable.
                    // Wait until other propagations reduce it further.
                } else {
                    // After reduction, all remaining terms correspond to
                    // unbound variables.
                    // If exactly one remains, the equation uniquely determines
                    // its value, i.e. a one-unknown equation can be solved by
                    // directly binding that unknown.
                    let value = reduced.residual / term.coeff;
                    let eq_index = seeded.eq_index;
                    self.tracked_map
                        .bind(term.target.clone(), value)
                        .map_err(|source| LinearPropagateError::AlreadyBound {
                            source,
                            eq_index,
                        })?;
                }
            }
        }
        Ok(())
    }
}

impl<K, V> SeededSystem<K, V> {
    /// After fixpoint, ensure every fully-known linear has residual close to 0
    /// (within [`Tolerance`]).
    pub(in crate::solve::propagate) fn verify_linears(
        &self,
        tolerance: Tolerance<V>,
    ) -> Result<(), LinearPropagateError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        for linear_eq in &self.linear_eqs {
            // Fold known terms into the residual.
            let reduced = linear_eq.inner.reduce(self.var_map.as_ref(), tolerance);
            let unknowns = reduced.unknowns;
            // The equation still has unknowns, so we can't know if it's
            // satisfied.
            if !unknowns.is_empty() {
                continue;
            }
            // The equation is satisfied if the residual is close to 0.
            let residual = reduced.residual;
            let eq_index = linear_eq.eq_index;
            if tolerance.is_residual_relevant(residual) {
                return Err(LinearPropagateError::Unsatisfied { eq_index, residual });
            }
        }
        Ok(())
    }
}

/// A [`LinearEq`] that has been reduced to a residual and a list of unknowns.
/// All known terms have been folded into the residual.
///
/// If no changes have been made to the propagation state since the last
/// reduction, this equation is ensured to have no known terms (except for the
/// residual).
struct ReducedLinearEq<K, V> {
    /// The residual of the equation.
    residual: V,
    /// The remaining unknowns of the equation.
    unknowns: Vec<LinearEqTerm<K, V>>,
}

impl<'s, K, V> LinearEq<K, V> {
    /// Fold the linear equation into the residual, returning a new equation
    /// which includes only the remaining unknowns.
    fn reduce(&self, var_map: &'s VarMap<K, V>, tolerance: Tolerance<V>) -> ReducedLinearEq<K, V>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        let mut residual = self.const_term;
        // Layout eqs almost never have like terms, so seed-precombine as an
        // optimization pays cost for nothing (measured perf regression).
        // This is fine.
        let mut coefficients = HashMap::new();
        // Fold known terms into the residual.
        self.terms().for_each(|t| match var_map.get(&t.target) {
            Some(v) => residual = residual - t.coeff * (*v),
            None => {
                coefficients
                    .entry(t.target.clone())
                    .and_modify(|coeff| *coeff = *coeff + t.coeff)
                    .or_insert(t.coeff);
            }
        });
        // Filter out unknowns with below-tolerance coefficients.
        // This prevents stalling on irrelevant coefficients that might've been
        // introduced by floating-point error.
        let unknowns = coefficients
            .into_iter()
            .filter_map(|(target, coeff)| {
                tolerance
                    .is_coeff_relevant(coeff)
                    .then(|| LinearEqTerm { target, coeff })
            })
            .collect();
        // Return the reduced linear equation.
        ReducedLinearEq { residual, unknowns }
    }
}
