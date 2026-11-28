use std::{
    hash::Hash,
    ops::{AddAssign, SubAssign},
};

use num_traits::real::Real;

use crate::{
    AbsDiff, ForwardEq, Max, Min, Var,
    solve::{AlreadyBoundError, seed::SeededForwardEq, unit_propagation::UnitPropagation},
};

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForwardEqPropagationError<K, V> {
    AlreadyBound {
        source: AlreadyBoundError<K, V>,
        eq_index: usize,
    },
    Inconsistent {
        target: Var<K>,
        has: V,
        expected: V,
        eq_index: usize,
    },
}

impl<'s, K, V> UnitPropagation<'s, K, V> {
    pub(in crate::solve::unit_propagation) fn propagate_forward_eq(
        &mut self,
        forward_eq: &'s SeededForwardEq<K, V>,
    ) -> Result<(), ForwardEqPropagationError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real + SubAssign + AddAssign,
    {
        let SeededForwardEq {
            forward_eq,
            eq_index,
        } = forward_eq;
        let eq_index = *eq_index;

        let Some((target, expected)) = self.eval_forward(forward_eq) else {
            return Ok(());
        };

        if let Some(has) = self.tracked_map.get(&target) {
            let has = *has;
            return self
                .tolerance
                .check_residual_eq(has, expected)
                .then_some(())
                .ok_or(ForwardEqPropagationError::Inconsistent {
                    target,
                    has,
                    expected,
                    eq_index,
                });
        }

        self.tracked_map
            .bind(target, expected)
            .map_err(|source| ForwardEqPropagationError::AlreadyBound { source, eq_index })
    }

    fn eval_forward(&self, forward_eq: &'s ForwardEq<K, V>) -> Option<(Var<K>, V)>
    where
        K: Eq + Hash + Clone,
        V: Real + Clone,
    {
        match forward_eq {
            ForwardEq::AbsDiff(AbsDiff {
                target,
                lhs,
                rhs,
                coeff,
            }) => {
                let coeff = *coeff;
                let left = *self.tracked_map.get(lhs)?;
                let right = *self.tracked_map.get(rhs)?;
                let v = ((left - right) * coeff).abs();
                Some((target.clone(), v))
            }
            ForwardEq::Min(Min { target, lhs, rhs }) => {
                let left = *self.tracked_map.get(lhs)?;
                let right = *self.tracked_map.get(rhs)?;
                let v = left.min(right);
                Some((target.clone(), v))
            }
            ForwardEq::Max(Max { target, lhs, rhs }) => {
                let left = *self.tracked_map.get(lhs)?;
                let right = *self.tracked_map.get(rhs)?;
                let v = left.max(right);
                Some((target.clone(), v))
            }
        }
    }
}
