use std::{
    collections::HashSet,
    hash::Hash,
    ops::{AddAssign, SubAssign},
};

use num_traits::real::Real;

use crate::{
    Tolerance,
    solve::{
        TrackedVarMap, VarMap,
        seed::{EqWatchIndex, SeededForwardEq, SeededLinearEq, SeededSystem, WatchMap},
    },
};

mod forward_eq;
mod linear_eq;

pub use self::{forward_eq::ForwardEqPropagationError, linear_eq::LinearEqPropagationError};

#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropagateError<K, V> {
    LinearEq(#[from] LinearEqPropagationError<K, V>),
    ForwardEq(#[from] ForwardEqPropagationError<K, V>),
}

pub(in crate::solve) struct UnitPropagation<'s, K, V> {
    tracked_map: TrackedVarMap<&'s mut VarMap<K, V>, K, V>,
    mentioned: &'s WatchMap<K>,
    tolerance: Tolerance<V>,
}

impl<K, V> SeededSystem<K, V> {
    #[must_use = "constructor"]
    pub(in crate::solve) fn propagate(
        &mut self,
        tolerance: Tolerance<V>,
    ) -> Result<&mut Self, PropagateError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real + SubAssign + AddAssign,
    {
        let Self {
            var_map,
            watching: mentioned,
            linear_eqs,
            forward_eqs,
        } = self;
        let tracked_map = var_map.track();
        UnitPropagation {
            tracked_map,
            mentioned,
            tolerance,
        }
        .run_to_fixpoint(linear_eqs, forward_eqs)?;
        self.verify_linears(tolerance)?;
        Ok(self)
    }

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
        V: Real + SubAssign + AddAssign + 's,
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
                work.extend(self.mentioned.watches(&key).iter().copied());
            }
        }

        Ok(())
    }
}
