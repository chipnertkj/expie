use std::{collections::HashSet, hash::Hash};

use num_traits::real::Real;

use crate::{
    Tolerance,
    solve::{
        TrackedVarMap, VarMap,
        seed::{SeededForwardEq, SeededLinearEq, SeededSystem},
        watch_map::{EqWatchIndex, WatchMap},
    },
};

mod forward;
mod linear;

pub use self::{forward::ForwardPropagateError, linear::LinearPropagateError};

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropagateError<K, V> {
    Linear(#[from] LinearPropagateError<K, V>),
    Forward(#[from] ForwardPropagateError<K, V>),
}

pub(in crate::solve) struct UnitPropagation<'s, K, V> {
    tracked_map: TrackedVarMap<&'s mut VarMap<K, V>, K, V>,
    watching: &'s WatchMap<K>,
    tolerance: Tolerance<V>,
}

impl<K, V> SeededSystem<K, V> {
    #[must_use = "constructor"]
    pub(in crate::solve) fn propagate(
        &mut self,
        tolerance: Tolerance<V>,
    ) -> Result<(), PropagateError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        let Self {
            var_map,
            watching,
            linear_eqs,
            forward_eqs,
        } = self;
        let tracked_map = var_map.track();
        UnitPropagation {
            tracked_map,
            watching,
            tolerance,
        }
        .run_to_fixpoint(linear_eqs, forward_eqs)?;
        self.verify_linears(tolerance)?;
        Ok(())
    }

    /// Converts a [`EqWatchIndex`] to the absolute index of the corresponding
    /// [`LinearEq`] or [`ForwardEq`] in the source [`System`].
    ///
    /// [`System`]: crate::System
    /// [`LinearEq`]: crate::LinearEq
    /// [`ForwardEq`]: crate::ForwardEq
    pub(in crate::solve) fn watch_to_eq_ix(&self, watch: &EqWatchIndex) -> usize {
        match watch {
            EqWatchIndex::Linear(index) => self.linear_eqs[*index].eq_index,
            EqWatchIndex::Forward(index) => self.forward_eqs[*index].eq_index,
        }
    }
}

impl<'s, K, V> UnitPropagation<'s, K, V> {
    fn run_to_fixpoint(
        mut self,
        linear_eqs: &'s [SeededLinearEq<K, V>],
        forward_eqs: &'s [SeededForwardEq<K, V>],
    ) -> Result<(), PropagateError<K, V>>
    where
        K: Eq + Hash + Clone + 's,
        V: Real + 's,
    {
        let linear = (0..linear_eqs.len()).map(EqWatchIndex::Linear);
        let forward = (0..forward_eqs.len()).map(EqWatchIndex::Forward);
        let mut work: HashSet<_> = linear.chain(forward).collect();

        loop {
            if work.is_empty() {
                break;
            }

            for id in std::mem::take(&mut work) {
                match id {
                    EqWatchIndex::Linear(index) => self.propagate_linear_eq(&linear_eqs[index])?,
                    EqWatchIndex::Forward(index) => {
                        self.propagate_forward_eq(&forward_eqs[index])?;
                    }
                }
            }

            for key in self.tracked_map.consume_delta() {
                work.extend(self.watching.watches(&key).iter().copied());
            }
        }

        Ok(())
    }
}
