//! Constraint propagation for forward equations.

use num_traits::real::Real;

use crate::{
    ForwardEq, Tolerance,
    solve::{
        BindError,
        seed::SeededSystem,
        var_table::{Binding, VarId},
    },
};

/// Error types that may occur during forward equation propagation.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForwardPropagateError<K, V> {
    /// The forward equation is inconsistent with the existing value.
    #[error("inconsistent forward eq")]
    Inconsistent {
        /// Exact bind error that caused the conflict.
        source: BindError<K, V>,
        /// The [`Constraint`] in a system that provided conflicting
        /// information.
        ///
        /// [`Constraint`]: crate::Constraint
        eq_index: usize,
    },
}

impl<K, V> SeededSystem<K, V> {
    /// Propagate a forward equation.
    ///
    /// Returns [`Ok`] if the equation is satisfied or no changes were made.
    ///
    /// # Errors
    /// - [`ForwardPropagateError::Inconsistent`] if the result is inconsistent
    ///   with the existing value of the target variable.
    pub(in crate::solve::propagate) fn propagate_forward_eq(
        &mut self,
        index: usize,
        tolerance: Tolerance<V>,
    ) -> Result<(), ForwardPropagateError<K, V>>
    where
        K: Clone,
        V: Real,
    {
        let forward_eq = &self.forward_eqs[index];
        let eq_index = forward_eq.eq_index;
        let Some((target, expected)) = self.eval_forward(&forward_eq.inner) else {
            return Ok(());
        };
        match self.vars.binding(target) {
            None => {
                self.bind_derived(target, expected, eq_index);
                Ok(())
            }
            Some(&Binding { value: has, .. }) if tolerance.eq_residual(has, expected) => Ok(()),
            Some(&Binding { value: has, origin }) => Err(ForwardPropagateError::Inconsistent {
                source: BindError {
                    target: self.vars.key(target).clone(),
                    has,
                    tried: expected,
                    origin: origin.get(),
                },
                eq_index: eq_index.get(),
            }),
        }
    }

    /// Evaluate a forward equation, returning its target variable and value.
    ///
    /// Returns [`None`] if there are unknown inputs remaining.
    fn eval_forward(&self, forward_eq: &ForwardEq<VarId, V>) -> Option<(VarId, V)>
    where
        V: Real,
    {
        let [&target, &lhs, &rhs] = forward_eq.vars();
        let left = *self.vars.value(lhs)?;
        let right = *self.vars.value(rhs)?;
        let value = match forward_eq {
            ForwardEq::AbsDiff(abs_diff) => ((left - right) * abs_diff.coeff).abs(),
            ForwardEq::Min(_) => left.min(right),
            ForwardEq::Max(_) => left.max(right),
        };
        Some((target, value))
    }
}
