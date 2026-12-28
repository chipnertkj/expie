//! Layout solving functionality for the collected constraints of a layout pass.

use std::task::Poll;

use expie_elab::{Hierarchy, NodeId};
use expie_solver::{Seed, Tolerance, error::SolveError};

use crate::{
    ErasedLayoutVar, LayoutStore, LayoutVar, LengthBind,
    error::JobError,
    primitive::{Float, LengthPending},
    store::LayoutSession,
    var::EraseLayoutKeys,
};

/// Error that may occur when running deferred layout jobs.
#[derive(Debug, Clone, thiserror::Error)]
#[error("unable to run deferred layout")]
pub enum RunDeferredError {
    /// Unable to resolve length binds.
    #[error("unable to resolve length binds")]
    ResolveLength(#[from] ResolveLengthError),
    /// A deferred layout job failed while polling.
    #[error("deferred layout job failed")]
    Job(#[from] JobError),
    /// The layout constraints contradict each other.
    #[error("unable to solve layout constraints")]
    Solve(#[from] SolveError<ErasedLayoutVar, Float>),
    /// Unable to make progress while jobs remain [`Poll::Pending`].
    // TODO: MUST include useful information like debug or job constraint labels,
    // owner node etc.
    #[error("job fixpoint stalled by pending jobs")]
    Stalled,
}

/// Error that may occur when resolving a [`LengthBind`] via
/// [`LayoutStore::resolve_length_binds`].
#[derive(Debug, Clone, thiserror::Error)]
pub enum ResolveLengthError {
    /// The node that the length bind is dependent on is unknown.
    // TODO: very little info here
    #[error("marker does not resolve to node")]
    UnknownNode,
    /// The marked node does not participate in layout.
    #[error("marker does not resolve to a layout node")]
    NotLayout,
    /// The resolved length contradicts the layout constraints.
    #[error("resolved length contradicts layout constraints")]
    Solve(#[from] SolveError<ErasedLayoutVar, Float>),
}

impl<'id> LayoutStore<'id> {
    /// Seed take-origin coordinates of `nodes` to zero.
    pub(crate) fn seed_take_origins_zero(&mut self, nodes: impl IntoIterator<Item = NodeId<'id>>) {
        for node in nodes {
            for var in LayoutVar::position_take(node) {
                let seed = Seed::authorative(var, 0.);
                self.system.push(seed.into());
            }
        }
    }

    /// Run a loop that resolves [`LengthBind`]s until fixpoint.
    ///
    /// Each round:
    /// - resolves length binds whose pending slots are already known, seeding
    ///   their targets into `session`;
    /// - propagates `session`.
    ///
    /// # Returns
    /// - `true` if at least one length bind was resolved.
    /// - `false` if every remaining bind still awaits a known pending slot.
    ///
    /// # Errors
    /// - From [`Self::resolve_length_binds`].
    /// - [`RunDeferredError::Solve`] when session propagation fails.
    pub(crate) fn propagate_known(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut LayoutSession<'id>,
    ) -> Result<bool, RunDeferredError> {
        let mut progressed = false;
        while self.resolve_length_binds(hierarchy, tolerance, session)? {
            session
                .propagate(tolerance)
                .map_err(EraseLayoutKeys::erased)?;
            progressed = true;
        }
        Ok(progressed)
    }

    /// Poll every queued job once, then propagate the seeds that were pushed by
    /// the polled jobs.
    ///
    /// After polling, [`Poll::Ready`] jobs are dropped.
    /// [`Poll::Pending`] jobs stay queued for the next round.
    ///
    /// # Returns
    /// - `true` if at least one job finished.
    /// - `false` if every job is still pending (algorithm is fixpoint stalled).
    ///
    /// # Errors
    /// - [`RunDeferredError::Job`] when a job fails.
    /// - [`RunDeferredError::Solve`] when session propagation fails.
    fn poll_jobs(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut LayoutSession<'id>,
    ) -> Result<bool, RunDeferredError> {
        let queue: Vec<_> = self.jobs.drain().collect();
        let mut progressed = false;
        let mut pending = vec![];
        // Poll jobs while tracking delta.
        for mut job in queue {
            let mut cx = self.job_cx(tolerance, hierarchy, session);
            match job.poll(&mut cx)? {
                Poll::Ready(()) => progressed = true,
                Poll::Pending => pending.push(job),
            }
        }
        self.jobs.extend_queued(pending);
        // Jobs may have pushed seeds. Propagate them!
        if progressed {
            session
                .propagate(tolerance)
                .map_err(EraseLayoutKeys::erased)?;
        }
        Ok(progressed)
    }

    /// Seed a [`LayoutSession`] from the stored system and run it to a deferred
    /// fixpoint, then return the session.
    ///
    /// Each round runs [`Self::propagate_known`] and [`Self::poll_jobs`].
    ///
    /// When a round ends with no resolved length binds or finished jobs, but
    /// jobs or unknown variables remain, the rounds continue using
    /// [`LayoutSession::use_solver`]. Stops when the solver can not make any
    /// progress either.
    ///
    /// # Errors
    /// - [`RunDeferredError::Solve`] when session propagation fails.
    /// - [`RunDeferredError::ResolveLength`]:
    ///     - [`ResolveLengthError::UnknownNode`] when a bind's marker has no
    ///       marked node.
    ///     - [`ResolveLengthError::NotLayout`] when a bind's marker resolves to
    ///       a node that does not participate in layout.
    ///     - [`ResolveLengthError::Solve`] when a resolved target variable
    ///       conflicts with a session bind.
    /// - [`RunDeferredError::Stalled`] when pending jobs remain but nothing
    ///   progressed.
    pub(crate) fn run_deferred(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
    ) -> Result<LayoutSession<'id>, RunDeferredError> {
        let mut session = LayoutSession::new(std::mem::take(&mut self.system), tolerance)
            .map_err(EraseLayoutKeys::erased)?;
        loop {
            let known_progress = self.propagate_known(hierarchy, tolerance, &mut session)?;
            let job_progress = self.poll_jobs(hierarchy, tolerance, &mut session)?;
            // New values may resolve more length binds and pending jobs.
            if known_progress || job_progress {
                continue;
            }
            if self.jobs.is_empty() && session.is_complete() {
                return Ok(session);
            }
            // The evaluation is stuck. The solver can explain why.
            let is_new_solver = session
                .use_solver(tolerance)
                .map_err(EraseLayoutKeys::erased)?;
            if is_new_solver {
                continue;
            }
            // There is nothing left to try. Unknown variables are reported by
            // `LayoutSession::classify`.
            if self.jobs.is_empty() {
                return Ok(session);
            }
            return Err(RunDeferredError::Stalled);
        }
    }

    /// Apply [`LengthBind`]s where we already know the pending take-aabb
    /// coordinate.
    ///
    /// For each length bind:
    /// 1. Read the value of the pending slot.
    /// 2. If the coordinate exists, seed the target variable with the computed
    ///    value.
    ///
    /// Unresolved binds are skipped.
    /// Resolved entries are removed from [`Self::length_binds`].
    ///
    /// # Returns
    /// - `true` if at least one bind was resolved.
    /// - `false` if all binds were skipped.
    ///
    /// # Errors
    /// - [`ResolveLengthError::UnknownNode`] when a marker has no marked node.
    /// - [`ResolveLengthError::NotLayout`] when a marker resolves to a node
    ///   that does not participate in layout.
    /// - [`ResolveLengthError::Solve`] when `session.push_seed` conflicts.
    fn resolve_length_binds(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut LayoutSession<'id>,
    ) -> Result<bool, ResolveLengthError> {
        let mut progress = false;
        // Incremented only when impossible to resolve.
        let mut skipped = 0;
        // Iterate until we skip all unresolvable.
        while skipped < self.length_binds.len() {
            // This is the next unskipped bind.
            let LengthBind {
                target,
                pending: LengthPending(pending),
                provenance,
            } = &self.length_binds[skipped];
            let Some(node) = hierarchy.marked_node(pending.target) else {
                return Err(ResolveLengthError::UnknownNode);
            };
            // Protocol lengths read take/give slots from layout nodes.
            if !self.is_layout(node) {
                return Err(ResolveLengthError::NotLayout);
            }
            // Get known value or skip if unknown.
            let Some(known) = session.value(&LayoutVar::new(node, pending.slot)) else {
                skipped += 1;
                continue;
            };
            // Compute the seed value using the known value.
            let value = known * pending.coeff;
            session
                .push_seed(Seed::new(*target, value, *provenance), tolerance)
                .map_err(EraseLayoutKeys::erased)?;
            // Delete index `skipped` by moving the last element into `skipped`.
            // Then shrinks length by 1. As such, must not increment `skipped`
            // here! We can do this (getting O(1) for remove) since bind order
            // is irrelevant.
            self.length_binds.swap_remove(skipped);
            progress = true;
        }
        Ok(progress)
    }
}
