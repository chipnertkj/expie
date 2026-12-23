//! Constraint propagation for linear equations.

use num_traits::real::Real;

use crate::{
    Tolerance,
    solve::seed::{SeededLinearEq, SeededSystem},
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
        index: usize,
        tolerance: Tolerance<V>,
    ) -> Result<(), LinearPropagateError<V>>
    where
        K: Clone,
        V: Real,
    {
        let SeededLinearEq {
            eq_index,
            const_term,
            ref terms,
        } = self.linear_eqs[index];
        // Fold known terms into the residual and look for unknown ones.
        let mut residual = const_term;
        let mut unknown = None;
        for term in &self.terms[terms.clone()] {
            if term.coeff.is_zero() {
                continue;
            }
            if let Some(&value) = self.vars.value(term.target) {
                residual = residual - term.coeff * value;
            } else if unknown.replace(term).is_some() {
                // With multiple unknowns, the equation does not uniquely
                // determine any variable. We must wait until further
                // propagation allows us to reduce it further.
                return Ok(());
            }
        }
        match unknown {
            // Exactly one unknown remains. The equation uniquely determines its
            // value, so we can bind it directly.
            Some(term) => {
                self.bind_derived(term.target, residual / term.coeff, eq_index);
                Ok(())
            }
            // This equation is fully known, so the residual must be close to 0.
            None if tolerance.relevant_residual(residual) => {
                Err(LinearPropagateError::Unsatisfied { eq_index, residual })
            }
            None => Ok(()),
        }
    }
}
