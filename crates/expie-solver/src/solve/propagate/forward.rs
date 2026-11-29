//! Constraint propagation for forward equations.

use std::hash::Hash;

use delegate_match::delegate_match;
use num_traits::real::Real;

use crate::{
    AbsDiff, ForwardEq, Max, Min, Var,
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
    /// If the target variable:
    /// - [`ForwardPropagateError::Inconsistent`] if the result is inconsistent
    ///   with the existing value.
    /// - [`ForwardPropagateError::AlreadyBound`] is already bound.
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
        if self.should_bind(target.clone(), expected, eq_index)? {
            self.bind_expected(target, expected, eq_index);
        }
        Ok(())
    }

    /// Binds the expected value to the target variable.
    /// Ensure that the target variable is not already bound by calling
    /// [`Self::should_bind`] first.
    ///
    /// # Panics
    /// If called when the target variable is already bound.
    fn bind_expected(&mut self, target: Var<K>, expected: V, eq_index: usize)
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        assert!(
            self.tracked_map.bind(target, expected).is_ok(),
            "attempted to rebind var while propagating forward eq `{eq_index}`"
        );
    }

    /// Checks if the target variable should be bound to the expected value.
    ///
    /// # Returns
    /// - `true` if the target variable is must be bound after this check.
    /// - `false` if the target variable is already bound to a value within
    ///   tolerance.
    ///
    /// # Errors
    /// - [`ForwardPropagateError::Inconsistent`] if the result is inconsistent
    ///   with the existing value.
    fn should_bind(
        &self,
        target: Var<K>,
        expected: V,
        eq_index: usize,
    ) -> Result<bool, ForwardPropagateError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        self.tracked_map.get(&target).map_or_else(
            || Ok(true),
            |has| {
                let has = *has;
                self.tolerance
                    .check_residual_eq(has, expected)
                    .then_some(false)
                    .ok_or(ForwardPropagateError::Inconsistent {
                        source: BindError {
                            target,
                            has,
                            tried: expected,
                        },
                        eq_index,
                    })
            },
        )
    }

    /// Delegate forward equation evaluation to the appropriate method.
    ///
    /// Returns [`None`] if there are unknown inputs remaining.
    fn eval_forward(&self, forward_eq: &'s ForwardEq<K, V>) -> Option<(Var<K>, V)>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        delegate_match!(match forward_eq {
            ForwardEq::{
                AbsDiff: eval_abs_diff,
                Min: eval_min,
                Max: eval_max
            }(c) => self.$assoc_ts(c),
        })
    }

    /// Evaluate an absolute difference equation.
    ///
    /// Returns [`None`] if there are unknown inputs remaining.
    fn eval_abs_diff(&self, abs_diff: &AbsDiff<K, V>) -> Option<(Var<K>, V)>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        let AbsDiff {
            target,
            lhs,
            rhs,
            coeff,
        } = abs_diff;
        let coeff = *coeff;
        let left = *self.tracked_map.get(lhs)?;
        let right = *self.tracked_map.get(rhs)?;
        let v = ((left - right) * coeff).abs();
        Some((target.clone(), v))
    }

    /// Evaluate a minimum equation.
    ///
    /// Returns [`None`] if there are unknown inputs remaining.
    fn eval_min(&self, min: &Min<K>) -> Option<(Var<K>, V)>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        let Min { target, lhs, rhs } = min;
        let left = *self.tracked_map.get(lhs)?;
        let right = *self.tracked_map.get(rhs)?;
        let v = left.min(right);
        Some((target.clone(), v))
    }

    /// Evaluate a maximum equation.
    ///
    /// Returns [`None`] if there are unknown inputs remaining.
    fn eval_max(&self, max: &Max<K>) -> Option<(Var<K>, V)>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        let Max { target, lhs, rhs } = max;
        let left = *self.tracked_map.get(lhs)?;
        let right = *self.tracked_map.get(rhs)?;
        let v = left.max(right);
        Some((target.clone(), v))
    }
}
