//! Solver constraint propagation.

use std::{collections::HashSet, hash::Hash};

use delegate_match::delegate_match;
use num_traits::real::Real;

use crate::{
    Tolerance,
    solve::{
        TrackedVarMap,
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
    Linear(#[from] LinearPropagateError<V>),
    /// An error encountered during forward constraint propagation.
    #[error("at forward eq propagation")]
    Forward(#[from] ForwardPropagateError<K, V>),
}

/// Shared state of the [`propagate`] algorithm.
///
/// [`propagate`]: SeededSystem::propagate
pub(in crate::solve) struct Propagation<'s, K, V> {
    /// Working set of variable to value mappings with change tracking.
    tracked_map: TrackedVarMap<'s, K, V>,
    /// Map of variables to the equations that depend on them.
    /// These lists filter work only to changes triggered by associated variable
    /// binds.
    watching: &'s WatchMap<K>,
    /// Tolerance for checking the satisfaction of propagated equations.
    tolerance: Tolerance<V>,
}

impl<K, V> SeededSystem<K, V> {
    /// Run the propagation algorithm until fixpoint.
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
            bind_log,
            watching,
            linear_eqs,
            forward_eqs,
            ..
        } = self;
        Propagation {
            tracked_map: var_map.track(bind_log),
            watching,
            tolerance,
        }
        .run_to_fixpoint(linear_eqs, forward_eqs)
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
        linear_eqs: &'s mut [SeededLinearEq<K, V>],
        forward_eqs: &'s [SeededForwardEq<K, V>],
    ) -> Result<(), PropagateError<K, V>>
    where
        K: Eq + Hash + Clone + 's,
        V: Real + 's,
    {
        // Seeding does not fold known values, so we fold them here.
        for eq in linear_eqs.iter_mut() {
            eq.absorb_bound(&self.tracked_map);
        }

        let mut work = Self::initial_work(linear_eqs, forward_eqs);

        loop {
            if work.is_empty() {
                break;
            }
            self.propagate_work(std::mem::take(&mut work), linear_eqs, forward_eqs)?;
            self.prepare_work(&mut work, linear_eqs, forward_eqs);
        }

        Ok(())
    }

    /// Queue only equations that can make progress from the seeded map.
    ///
    /// Linears with two or more unknowns wait until a bind wakes them.
    /// PERF: Forwards stay in the initial set because a cheap no-op is cheaper
    /// than tracking which inputs are already known.
    fn initial_work(
        linear_eqs: &[SeededLinearEq<K, V>],
        forward_eqs: &[SeededForwardEq<K, V>],
    ) -> HashSet<EqWatchIndex> {
        let linear = linear_eqs
            .iter()
            .enumerate()
            .filter(|(_, eq)| eq.unknowns.len() <= 1)
            .map(|(index, _)| EqWatchIndex::Linear(index));
        let forward = (0..forward_eqs.len()).map(EqWatchIndex::Forward);
        linear.chain(forward).collect()
    }

    /// Propagate the queued workset.
    fn propagate_work(
        &mut self,
        work: impl IntoIterator<Item = EqWatchIndex>,
        linear_eqs: &mut [SeededLinearEq<K, V>],
        forward_eqs: &'s [SeededForwardEq<K, V>],
    ) -> Result<(), PropagateError<K, V>>
    where
        K: Eq + Hash + Clone + 's,
        V: Real + 's,
    {
        for id in work {
            delegate_match!(match id {
                EqWatchIndex::{
                    Linear: propagate_linear_eq(&mut linear_eqs[index]),
                    Forward: propagate_forward_eq(&forward_eqs[index])
                }(index) => self.$assoc_ts?,
            })
        }
        Ok(())
    }

    /// Append new work from binds this batch, skipping the equation that
    /// determined the value of each bound variable.
    fn prepare_work(
        &mut self,
        work: &mut HashSet<EqWatchIndex>,
        linear_eqs: &[SeededLinearEq<K, V>],
        forward_eqs: &[SeededForwardEq<K, V>],
    ) where
        K: Eq + Hash,
    {
        let eq_index = |watch| match watch {
            EqWatchIndex::Linear(index) => linear_eqs[index].eq_index,
            EqWatchIndex::Forward(index) => forward_eqs[index].eq_index,
        };
        for key in self.tracked_map.log.pending_wake() {
            let origin = self.tracked_map.inner.binding(key).map(|b| b.origin);
            let watches = self.watching.watches(key).iter().copied();
            work.extend(watches.filter(|&watch| Some(eq_index(watch)) != origin));
        }
        self.tracked_map.log().advance_wake();
    }

    /// Bind a derived value to `target`.
    ///
    /// # Panics
    /// Panics when `target` is already bound.
    fn bind_derived(&mut self, target: K, value: V, eq_index: usize)
    where
        K: Eq + Hash + Clone,
        V: Clone,
    {
        assert!(
            self.tracked_map.bind(target, value, eq_index).is_ok(),
            "attempted to rebind var while propagating eq `{eq_index}`"
        );
    }
}
