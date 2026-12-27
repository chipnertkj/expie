//! Constraint propagation for forward equations.

use std::hash::Hash;

use num_traits::real::Real;

use crate::{
    ForwardEq,
    solve::{BindError, propagate::Propagation, seed::SeededForwardEq},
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

impl<'s, K, V> Propagation<'s, K, V> {
    /// Propagate a forward equation.
    ///
    /// Returns [`Ok`] if the equation is satisfied or no changes were made.
    ///
    /// # Errors
    /// - [`ForwardPropagateError::Inconsistent`] if the result is inconsistent
    ///   with the existing value of the target variable.
    pub(in crate::solve::propagate) fn propagate_forward_eq(
        &mut self,
        forward_eq: &'s SeededForwardEq<K, V>,
    ) -> Result<(), ForwardPropagateError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        let eq_index = forward_eq.eq_index;
        let forward_eq = &forward_eq.inner;
        let Some((target, expected)) = self.eval_forward(forward_eq) else {
            return Ok(());
        };
        match self.tracked_map.get(&target) {
            None => {
                self.bind_derived(target, expected, eq_index);
                Ok(())
            }
            Some(&has) if self.tolerance.eq_residual(has, expected) => Ok(()),
            Some(&has) => Err(ForwardPropagateError::Inconsistent {
                source: BindError {
                    target,
                    has,
                    tried: expected,
                },
                eq_index,
            }),
        }
    }

    /// Evaluate a forward equation, returning the target variable and the value
    /// of the equation.
    ///
    /// Returns [`None`] if there are unknown inputs remaining.
    fn eval_forward(&self, forward_eq: &ForwardEq<K, V>) -> Option<(K, V)>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        let [target, lhs, rhs] = forward_eq.vars();
        let left = *self.tracked_map.get(lhs)?;
        let right = *self.tracked_map.get(rhs)?;
        let value = match forward_eq {
            ForwardEq::AbsDiff(abs_diff) => ((left - right) * abs_diff.coeff).abs(),
            ForwardEq::Min(_) => left.min(right),
            ForwardEq::Max(_) => left.max(right),
        };
        Some((target.clone(), value))
    }
}
