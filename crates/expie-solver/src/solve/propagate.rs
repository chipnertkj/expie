//! Solver constraint propagation.

use std::{collections::HashSet, hash::Hash};

use delegate_match::delegate_match;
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

/// Errors encountered during propagation.
#[derive(thiserror::Error, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropagateError<K, V> {
    /// An error encountered during linear constraint propagation.
    #[error("at linear eq propagation")]
    Linear(#[from] LinearPropagateError<K, V>),
    /// An error encountered during forward constraint propagation.
    #[error("at forward eq propagation")]
    Forward(#[from] ForwardPropagateError<K, V>),
}

/// Shared state of the [`propagate`] algorithm.
///
/// [`propagate`]: SeededSystem::propagate
pub(in crate::solve) struct Propagation<'s, K, V> {
    /// Working set of variable to value mappings with change tracking.
    tracked_map: TrackedVarMap<&'s mut VarMap<K, V>, K, V>,
    /// Map of variables to the equations that depend on them.
    /// These lists filter work only to changes triggered by associated variable
    /// binds.
    watching: &'s WatchMap<K>,
    /// Tolerance for checking the satisfaction of propagated equations.
    tolerance: Tolerance<V>,
}

impl<K, V> SeededSystem<K, V> {
    /// Run the propagation algorithm until fixpoint and verify that linear
    /// equations are satisfied afterwards.
    #[must_use = "constructor"]
    pub(in crate::solve) fn propagate(
        &mut self,
        tolerance: Tolerance<V>,
    ) -> Result<(), PropagateError<K, V>>
    where
        K: Eq + Hash + Clone,
        V: Real,
    {
        Propagation {
            tracked_map: self.var_map.track(),
            watching: &self.watching,
            tolerance,
        }
        .run_to_fixpoint(&self.linear_eqs, &self.forward_eqs)?;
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
        delegate_match!(match watch {
            EqWatchIndex::{
                Linear: linear_eqs,
                Forward: forward_eqs
            }(index) => self.$assoc_ts[*index].eq_index,
        })
    }
}

impl<'s, K, V> Propagation<'s, K, V> {
    /// Runs the propagation algorithm until no further progress can be made.
    fn run_to_fixpoint(
        mut self,
        linear_eqs: &'s [SeededLinearEq<K, V>],
        forward_eqs: &'s [SeededForwardEq<K, V>],
    ) -> Result<(), PropagateError<K, V>>
    where
        K: Eq + Hash + Clone + 's,
        V: Real + 's,
    {
        let mut work = Self::initial_work(linear_eqs, forward_eqs);

        loop {
            if work.is_empty() {
                break;
            }
            self.propagate_work(std::mem::take(&mut work), linear_eqs, forward_eqs)?;
            self.prepare_work(&mut work);
        }

        Ok(())
    }

    /// Prepare an initial set of work (queue all seeded constraints).
    fn initial_work(
        linear_eqs: &'s [SeededLinearEq<K, V>],
        forward_eqs: &'s [SeededForwardEq<K, V>],
    ) -> HashSet<EqWatchIndex> {
        let linear = (0..linear_eqs.len()).map(EqWatchIndex::Linear);
        let forward = (0..forward_eqs.len()).map(EqWatchIndex::Forward);
        linear.chain(forward).collect()
    }

    /// Propagate the queued workset.
    fn propagate_work(
        &mut self,
        work: impl IntoIterator<Item = EqWatchIndex>,
        linear_eqs: &'s [SeededLinearEq<K, V>],
        forward_eqs: &'s [SeededForwardEq<K, V>],
    ) -> Result<(), PropagateError<K, V>>
    where
        K: Eq + Hash + Clone + 's,
        V: Real + 's,
    {
        for id in work {
            delegate_match!(match id {
                EqWatchIndex::{
                    Linear: propagate_linear_eq(&linear_eqs[index]),
                    Forward: propagate_forward_eq(&forward_eqs[index])
                }(index) => self.$assoc_ts?,
            })
        }
        Ok(())
    }

    /// Append new work to the workset based on tracked changes.
    fn prepare_work(&mut self, work: &mut HashSet<EqWatchIndex>)
    where
        K: Eq + Hash,
    {
        for key in self.tracked_map.consume_delta() {
            work.extend(self.watching.watches(&key).iter().copied());
        }
    }
}
