//! Constraint propagation for linear equations.

use std::hash::Hash;

use num_traits::real::Real;

use crate::solve::{VarMap, propagate::Propagation, seed::SeededLinearEq, watch_map::EqWatchIndex};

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
    pub(in crate::solve) fn absorb_bound(&mut self, var_map: impl AsRef<VarMap<K, V>>)
    where
        K: Eq + Hash,
        V: Real,
    {
        let var_map = var_map.as_ref();
        self.unknowns.retain(|t| match var_map.get(&t.target) {
            Some(v) => {
                let target_value = *v;
                self.residual = self.residual - t.coeff * target_value;
                false
            }
            None => true,
        });
    }
}

impl<K, V> Propagation<'_, K, V> {
    /// Absorb newly bound unknowns, then unit-propagate or check residual.
    ///
    /// # Errors
    /// [`LinearPropagateError::Unsatisfied`] when the equation is fully known
    /// but its residual is outside tolerance.
    ///
    /// # Panics
    /// If a one-unknown equation still finds the target already bound (the
    /// invariant between absorb and bind was broken).
    pub(in crate::solve::propagate) fn propagate_linear_eq(
        &mut self,
        watch: EqWatchIndex,
        seeded: &mut SeededLinearEq<K, V>,
    ) -> Result<(), LinearPropagateError<V>>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        seeded.absorb_bound(&self.tracked_map);
        let eq_index = seeded.eq_index;

        match seeded.unknowns.as_slice() {
            // This equation is fully known, so the residual must be close to 0.
            // We check here using the residual after absorbing bound unknowns.
            [] if self.tolerance.relevant_residual(seeded.residual) => {
                Err(LinearPropagateError::Unsatisfied {
                    eq_index,
                    residual: seeded.residual,
                })
            }
            // In this case, after absorption, exactly one unknown remains.
            // The equation uniquely determines its value, so we can bind it
            // directly.
            [term] => {
                let value = seeded.residual / term.coeff;
                let target = term.target.clone();
                self.bind_from(watch, target, value, eq_index);
                // The bound unknown is no longer open. Drop it and zero the
                // residual contribution so a later skip-self-free wake is a
                // no-op.
                seeded.unknowns.clear();
                seeded.residual = V::zero();
                Ok(())
            }
            // With multiple unknowns, the equation does not uniquely determine
            // any variable. We must wait until further propagation allows us to
            // reduce it further.
            // This case also fires if the equation is fully known and the
            // residual is not relevant.
            _ => Ok(()),
        }
    }

    /// Bind `target` while recording `watch` as the binder for skip-self
    /// enqueue.
    ///
    /// # Panics
    /// If `target` is already bound.
    fn bind_from(&mut self, watch: EqWatchIndex, target: K, value: V, eq_index: usize)
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        assert!(
            self.tracked_map.bind(target.clone(), value).is_ok(),
            "attempted to rebind var while propagating linear eq `{eq_index}`"
        );
        self.bound_by.insert(target, watch);
    }
}
