//! Solver constraint propagation.

use std::{collections::HashSet, hash::Hash};

use num_traits::real::Real;

use crate::{
    DenseKey, Tolerance,
    solve::{seed::SeededSystem, watch_map::EqWatchIndex},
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
    pub(in crate::solve) fn propagate(
        &mut self,
        tolerance: Tolerance<V>,
    ) -> Result<(), PropagateError<K, V>>
    where
        K: DenseKey + Hash,
        V: Real,
    {
        // Seeding does not fold known values, so we fold them here.
        for eq in &mut self.linear_eqs {
            eq.absorb_bound(&self.vars);
        }
        let mut work = self.initial_work();
        while !work.is_empty() {
            for eq in std::mem::take(&mut work) {
                match eq {
                    EqWatchIndex::Linear(index) => self.propagate_linear_eq(index, tolerance)?,
                    EqWatchIndex::Forward(index) => self.propagate_forward_eq(index, tolerance)?,
                }
            }
            self.prepare_work(&mut work);
        }
        Ok(())
    }

    /// Queue only equations that can make progress from the seeded values.
    ///
    /// Linears with two or more unknowns wait until a bind wakes them.
    // PERF: Forwards stay in the initial set because a cheap no-op is cheaper
    // than tracking which inputs are already known.
    fn initial_work(&self) -> HashSet<EqWatchIndex> {
        let linear = self
            .linear_eqs
            .iter()
            .enumerate()
            .filter(|(_, eq)| eq.unknowns.len() <= 1)
            .map(|(index, _)| EqWatchIndex::Linear(index));
        let forward = (0..self.forward_eqs.len()).map(EqWatchIndex::Forward);
        linear.chain(forward).collect()
    }

    /// Append new work from binds this batch, skipping the equation that
    /// determined the value of each bound variable.
    fn prepare_work(&mut self, work: &mut HashSet<EqWatchIndex>)
    where
        K: DenseKey + Hash,
    {
        for var in self.bind_log.pending_wake() {
            let binder = self
                .vars
                .find(var)
                .and_then(|id| self.vars.binding(id))
                .map(|binding| binding.origin);
            work.extend(
                self.watching
                    .watches(var)
                    .iter()
                    .copied()
                    .filter(|&watch| Some(self.watch_to_eq_ix(watch)) != binder),
            );
        }
        self.bind_log.advance_wake();
    }

    /// Converts a [`EqWatchIndex`] to the absolute index of the corresponding
    /// [`LinearEq`] or [`ForwardEq`] in the source [`System`].
    ///
    /// [`System`]: crate::System
    /// [`LinearEq`]: crate::LinearEq
    /// [`ForwardEq`]: crate::ForwardEq
    pub(in crate::solve) fn watch_to_eq_ix(&self, watch: EqWatchIndex) -> usize {
        match watch {
            EqWatchIndex::Linear(index) => self.linear_eqs[index].eq_index,
            EqWatchIndex::Forward(index) => self.forward_eqs[index].eq_index,
        }
    }

    /// Bind a derived value and record the variable in the bind log.
    ///
    /// # Panics
    /// Panics when `var` is already bound.
    fn bind_derived(&mut self, var: K, value: V, eq_index: usize)
    where
        K: DenseKey + Hash,
        V: Clone,
    {
        let id = self.vars.mention(var.clone());
        assert!(
            self.vars.bind(id, value, eq_index).is_ok(),
            "attempted to rebind var while propagating eq `{eq_index}`"
        );
        self.bind_log.record(var);
    }
}
