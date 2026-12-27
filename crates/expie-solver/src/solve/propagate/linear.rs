//! Constraint propagation for linear equations.

use std::hash::Hash;

use num_traits::real::Real;

use crate::{
    DenseKey, LinearEqTerm, Tolerance,
    solve::{
        VarTable,
        seed::{SeededLinearEq, SeededSystem},
    },
};

/// Error types that may occur during linear equation propagation.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinearPropagateError<V> {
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

impl<K, V> SeededLinearEq<K, V> {
    /// Fold any unknowns that have become bound since the last wake into the
    /// residual, dropping them from [`Self::unknowns`].
    pub(in crate::solve::propagate) fn absorb_bound(&mut self, vars: &VarTable<K, V>)
    where
        K: DenseKey,
        V: Real,
    {
        self.unknowns.retain(|t| match vars.get(&t.target) {
            Some(&value) => {
                self.residual = self.residual - t.coeff * value;
                false
            }
            None => true,
        });
    }
}

impl<K, V> SeededSystem<K, V> {
    /// Absorb newly bound unknowns, then unit-propagate or check residual.
    ///
    /// # Errors
    /// [`LinearPropagateError::Unsatisfied`] when the equation is fully known
    /// but its residual is outside tolerance.
    pub(in crate::solve::propagate) fn propagate_linear_eq(
        &mut self,
        watch_index: usize,
        tolerance: Tolerance<V>,
    ) -> Result<(), LinearPropagateError<V>>
    where
        K: DenseKey + Hash,
        V: Real,
    {
        let eq = &mut self.linear_eqs[watch_index];
        eq.absorb_bound(&self.vars);
        let eq_index = eq.eq_index;
        let residual = eq.residual;
        match eq.unknowns.as_slice() {
            // This equation is fully known, so the residual must be close to 0.
            // We check here using the residual after absorbing bound unknowns.
            [] if tolerance.relevant_residual(residual) => {
                Err(LinearPropagateError::Unsatisfied { eq_index, residual })
            }
            // In this case, after absorption, exactly one unknown remains.
            // The equation uniquely determines its value, so we can bind it
            // directly.
            [LinearEqTerm { target, coeff }] => {
                let target = target.clone();
                let value = residual / *coeff;
                // The bound unknown is no longer open. Drop it and zero the
                // residual contribution so a later wake is a no-op.
                eq.unknowns.clear();
                eq.residual = V::zero();
                self.bind_derived(target, value, eq_index);
                Ok(())
            }
            // With multiple unknowns, the equation does not uniquely determine
            // any variable.
            // We must wait until further propagation allows us to reduce it
            // further.
            // This case also fires if the equation is fully known and the
            // residual is not relevant.
            _ => Ok(()),
        }
    }
}
