//! Constraint propagation for linear equations.

use num_traits::real::Real;

use crate::{
    LinearEqTerm, Tolerance,
    solve::{
        seed::{SeededLinearEq, SeededSystem},
        var_table::VarId,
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

impl<K, V> SeededSystem<K, V> {
    /// Unit-propagate a linear equation or check its residual.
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
        K: Clone,
        V: Real,
    {
        let eq = &self.linear_eqs[watch_index];
        let eq_index = eq.eq_index;
        let (residual, unknowns) = self.fold_known(eq);
        match *unknowns.as_slice() {
            // This equation is fully known, so the residual must be close to 0.
            [] if tolerance.relevant_residual(residual) => {
                Err(LinearPropagateError::Unsatisfied { eq_index, residual })
            }
            // Exactly one unknown remains.
            // The equation uniquely determines its value, so we can bind it
            // directly.
            [LinearEqTerm { target, coeff }] => {
                self.bind_derived(target, residual / coeff, eq_index);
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

    /// Subtract the contributions of known terms from the constant term.
    ///
    /// Returns the residual and the terms whose values are unknown.
    fn fold_known(&self, eq: &SeededLinearEq<V>) -> (V, Vec<LinearEqTerm<VarId, V>>)
    where
        V: Real,
    {
        let mut residual = eq.const_term;
        let mut unknowns = Vec::new();
        for term in &self.terms[eq.terms.clone()] {
            match self.vars.value(term.target) {
                Some(&value) => residual = residual - term.coeff * value,
                None if term.coeff.is_zero() => {}
                None => unknowns.push(term.clone()),
            }
        }
        (residual, unknowns)
    }
}
