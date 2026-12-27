//! Solver constraint propagation.

use num_traits::real::Real;

use crate::{
    Tolerance,
    solve::{
        packed_index::PackedIndex,
        seed::SeededSystem,
        var_table::VarId,
        watch_map::{EqWatchIndex, Watch},
    },
};

mod forward;
mod linear;

pub use self::{forward::ForwardPropagateError, linear::LinearPropagateError};

/// Errors encountered during propagation.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropagateError<K, V> {
    /// An error encountered during linear constraint propagation.
    #[error("at linear eq propagation")]
    Linear(#[from] LinearPropagateError<V>),
    /// An error encountered during forward constraint propagation.
    #[error("at forward eq propagation")]
    Forward(#[from] ForwardPropagateError<K, V>),
}

impl<K, V> SeededSystem<K, V> {
    /// Run the propagation algorithm until fixpoint.
    ///
    /// Each bound variable wakes the equations that depend on the variable.
    ///
    /// Calling this again after [`Self::push_seed`] only visits equations
    /// affected by new binds.
    pub(in crate::solve) fn propagate(
        &mut self,
        tolerance: Tolerance<V>,
    ) -> Result<(), PropagateError<K, V>>
    where
        K: Clone,
        V: Real,
    {
        // Equations with at most one unknown can make progress right away.
        // The rest must wait until a bind wakes them.
        if !std::mem::replace(&mut self.visited_initial, true) {
            for index in 0..self.linear_eqs.len() {
                self.propagate_linear_eq(index, tolerance)?;
            }
        }
        while let Some(var) = self.bind_log.next_wake() {
            self.wake(var, tolerance)?;
        }
        Ok(())
    }

    /// Propagate the bind of `var` to every equation that depends on `var`.
    fn wake(&mut self, var: VarId, tolerance: Tolerance<V>) -> Result<(), PropagateError<K, V>>
    where
        K: Clone,
        V: Real,
    {
        let binding = *self.vars.binding(var).expect("woken by a bind");
        for i in 0..self.watching.watches(var).len() {
            let Watch { eq, coeff } = self.watching.watches(var)[i];
            match eq {
                EqWatchIndex::Linear(index) => {
                    let eq = &mut self.linear_eqs[index.raw()];
                    // The equation that produced this bind is already
                    // satisfied by it.
                    if eq.eq_index == binding.origin {
                        continue;
                    }
                    eq.fold(coeff * binding.value);
                    self.propagate_linear_eq(index.raw(), tolerance)?;
                }
                EqWatchIndex::Forward(index) => {
                    self.propagate_forward_eq(index.raw(), tolerance)?;
                }
            }
        }
        Ok(())
    }

    /// Bind a derived value and record the variable in the bind log.
    ///
    /// # Panics
    /// Panics when `var` is already bound.
    fn bind_derived(&mut self, var: VarId, value: V, eq_index: PackedIndex)
    where
        K: Clone,
        V: Clone,
    {
        assert!(
            self.vars.bind(var, value, eq_index).is_ok(),
            "attempted to rebind var while propagating eq `{}`",
            eq_index.raw()
        );
        self.bind_log.record(var);
    }
}
