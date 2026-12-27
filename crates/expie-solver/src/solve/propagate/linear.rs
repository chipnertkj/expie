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

impl<V: Real> SeededLinearEq<V> {
    /// Fold the contribution of a newly bound unknown into the residual.
    pub(in crate::solve::propagate) fn fold(&mut self, contribution: V) {
        self.residual = self.residual - contribution;
        self.unknowns -= 1;
    }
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
        let SeededLinearEq {
            eq_index,
            residual,
            unknowns,
            ..
        } = *eq;
        match unknowns {
            // This equation is fully known, so the residual must be close to 0.
            0 if tolerance.relevant_residual(residual) => {
                let eq_index = eq_index.raw();
                Err(LinearPropagateError::Unsatisfied { eq_index, residual })
            }
            // Exactly one unknown remains.
            // The equation uniquely determines its value, so we can bind it
            // directly.
            1 => {
                if let Some(LinearEqTerm { target, coeff }) = self.last_unknown(eq) {
                    self.bind_derived(target, residual / coeff, eq_index);
                }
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

    /// Find the relevant term of an equation whose variable is not bound.
    ///
    /// Returns [`None`] when every such variable is already bound. The equation
    /// is then woken later, by the variable that is not folded yet.
    fn last_unknown(&self, eq: &SeededLinearEq<V>) -> Option<LinearEqTerm<VarId, V>>
    where
        V: Real,
    {
        self.terms[eq.terms()]
            .iter()
            .find(|term| !term.coeff.is_zero() && self.vars.value(term.target).is_none())
            .cloned()
    }
}
