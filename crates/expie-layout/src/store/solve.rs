//! Solving the collected constraints.

use std::task::Poll;

use expie_elab::{Hierarchy, NodeId};
use expie_solver::{Seed, Tolerance};

use crate::{
    LayoutPass, LayoutStore, LayoutVar,
    error::{LayoutError, LengthErrorKind},
    primitive::{Aabb, Float, Layout, LayoutNode, LengthPending},
    store::{LengthBind, QueuedLengthBind, Rule, session::LayoutSession},
};

impl<'id> LayoutStore<'id> {
    /// Solve the accumulated constraints into a [`Layout`].
    ///
    /// Roots of the hierarchy that participate in layout are placed at the
    /// origin.
    ///
    /// Hosts that embed a [`LayoutStore`] in their own store should call this
    /// from [`Host::finalize_pass`]. See [`LayoutHost`] for an example.
    ///
    /// [`Host::finalize_pass`]: expie_elab::Host::finalize_pass
    /// [`LayoutHost`]: crate::LayoutHost
    ///
    /// # Errors
    /// See [`LayoutError`] for all of the reasons why a layout can't be solved.
    pub fn solve(
        mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
    ) -> Result<Layout<'id, Float>, LayoutError> {
        for root in hierarchy.roots() {
            if self.is_layout(root) {
                self.seed_take_origins_zero([root]);
            }
        }
        let mut session = self.run_deferred(hierarchy, tolerance)?;
        self.decode(&session)
            .ok_or_else(|| self.unresolved(hierarchy, tolerance, &mut session))
    }

    /// Seed take-origin coordinates of `nodes` to zero.
    fn seed_take_origins_zero(&mut self, nodes: impl IntoIterator<Item = NodeId<'id>>) {
        for node in nodes {
            self.with_rule(node, Rule::Root, |store| {
                let origin = LayoutVar::position_take(node);
                store.extend_constraints(origin.map(|var| Seed::authorative(var, 0.)));
            });
        }
    }

    /// Propagate `session`, explaining any conflicts.
    ///
    /// # Errors
    /// - [`LayoutError::Conflict`] or [`LayoutError::Cycle`] when constraints
    ///   contradict each other.
    fn propagate(
        &self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut LayoutSession<'id>,
    ) -> Result<(), LayoutError> {
        session
            .propagate(tolerance)
            .map_err(|error| self.explain_solve(hierarchy, session, &error))
    }

    /// Run a fixpoint loop that grows `session` from pending [`LengthBind`]s.
    ///
    /// Each round:
    /// - resolves length binds whose pending slots are already known, seeding
    ///   their sinks into `session`;
    /// - propagates `session`.
    ///
    /// The loop continues while a round resolves at least one length bind.
    ///
    /// # Returns
    /// - `true` if at least one length bind was resolved.
    /// - `false` if every remaining bind still awaits a known pending slot.
    ///
    /// # Errors
    /// - From [`Self::resolve_length_binds`].
    /// - [`LayoutError::Conflict`] when session propagation fails.
    fn propagate_known(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut LayoutSession<'id>,
    ) -> Result<bool, LayoutError> {
        let mut progressed = false;
        while self.resolve_length_binds(hierarchy, tolerance, session)? {
            self.propagate(hierarchy, tolerance, session)?;
            progressed = true;
        }
        Ok(progressed)
    }

    /// Seed a [`LayoutSession`] from the stored system and run it to a deferred
    /// fixpoint, then return the session.
    ///
    /// Starts by propagating the session. Each later round:
    /// - runs [`Self::propagate_known`]
    /// - polls every queued job once ([`Poll::Ready`] jobs are dropped,
    ///   [`Poll::Pending`] jobs stay queued)
    ///
    /// Stops when the job queue is empty, or when a round leaves pending jobs
    /// with no known or job progress.
    ///
    /// # Errors
    /// - [`LayoutError::Conflict`] when seeds or constraints contradict each
    ///   other.
    /// - [`LayoutError::Length`]:
    ///     - [`LengthErrorKind::UnknownNode`] when a bind's marker has no
    ///       marked node.
    ///     - [`LengthErrorKind::NotLayout`] when a bind's marker resolves to a
    ///       node that does not participate in layout.
    /// - [`LayoutError::Unresolved`] or [`LayoutError::Cycle`] when pending
    ///   jobs remain but nothing progressed.
    fn run_deferred(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
    ) -> Result<LayoutSession<'id>, LayoutError> {
        let mut session = LayoutSession::new(std::mem::take(&mut self.system), tolerance)
            .map_err(|error| self.explain_seed(error))?;
        self.propagate(hierarchy, tolerance, &mut session)?;
        loop {
            let known_progress = self.propagate_known(hierarchy, tolerance, &mut session)?;
            let queue: Vec<_> = self.jobs.drain().collect();
            // Poll jobs while tracking delta.
            let mut job_progress = false;
            let mut pending = vec![];
            for mut job in queue {
                self.rules.begin(session.next_eq_index(), job.source());
                let mut cx = self.job_cx(tolerance, hierarchy, &mut session);
                let poll = job.poll(&mut cx);
                match poll.map_err(|error| self.explain_job(error, job.source()))? {
                    Poll::Ready(()) => job_progress = true,
                    Poll::Pending => pending.push(job),
                }
            }
            // Jobs may have pushed seeds.
            // Propagate them before the next length-bind round.
            if job_progress {
                self.propagate(hierarchy, tolerance, &mut session)?;
            }
            // If no jobs left, propagate further any knowns that may have been
            // resolved by jobs.
            if pending.is_empty() {
                while self.propagate_known(hierarchy, tolerance, &mut session)? {}
                return Ok(session);
            }
            // Add back any remaining jobs onto the queue.
            self.jobs.extend_queued(pending);
            // Stall if no delta. Pending jobs remain but nothing moved!
            if !(known_progress || job_progress) {
                return Err(self.unresolved(hierarchy, tolerance, &mut session));
            }
        }
    }

    /// Read the solved geometry of every layout node.
    ///
    /// Returns [`None`] if any variable was left undetermined.
    fn decode(&self, session: &LayoutSession<'id>) -> Option<Layout<'id, Float>> {
        session.classify().ok()?;
        let solved = |aabb: Aabb<_>| aabb.map(|var| session.get(&var).copied()).transpose();
        self.terms
            .nodes()
            .map(|node| {
                let take = solved(LayoutVar::aabb_take(node))?;
                let give = solved(LayoutVar::aabb_give(node));
                Some(LayoutNode { node, take, give })
            })
            .collect()
    }

    /// Explain why `session` can't determine every variable.
    fn unresolved(
        &self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut LayoutSession<'id>,
    ) -> LayoutError {
        match session.unmerge(tolerance) {
            Ok(()) => self.explain_unresolved(hierarchy, session),
            Err(error) => self.explain_solve(hierarchy, session, &error),
        }
    }

    /// Apply [`LengthBind`]s where we already know the pending coordinate.
    ///
    /// For each length bind:
    /// 1. Read pending target -> slot from the session.
    /// 2. If the coordinate exists, seed the sink with the computed value.
    ///
    /// Unresolved binds are skipped.
    /// Resolved entries are removed from [`Self::length_binds`].
    ///
    /// # Returns
    /// - `true` if at least one bind was resolved.
    /// - `false` if all binds were skipped.
    ///
    /// # Errors
    /// - [`LengthErrorKind::UnknownNode`] when a marker has no marked node.
    /// - [`LengthErrorKind::NotLayout`] when a marker resolves to a node that
    ///   does not participate in layout.
    /// - [`LayoutError::Conflict`] when `session.push_seed` conflicts.
    fn resolve_length_binds(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut LayoutSession<'id>,
    ) -> Result<bool, LayoutError> {
        let mut progress = false;
        // Incremented only when impossible to resolve.
        let mut skipped = 0;
        // Iterate until we skip all unresolvable.
        while skipped < self.length_binds.len() {
            // This is the next unskipped bind.
            let QueuedLengthBind { bind, source } = &self.length_binds[skipped];
            let LengthBind {
                sink,
                pending: LengthPending(pending),
                provenance,
            } = bind;
            let Some(target) = hierarchy.marked_node(pending.target) else {
                return Err(self
                    .explain_length(LengthErrorKind::UnknownNode, *source)
                    .into());
            };
            // Protocol lengths read take/give slots from layout nodes.
            if !self.is_layout(target) {
                return Err(self
                    .explain_length(LengthErrorKind::NotLayout, *source)
                    .into());
            }
            // Get known value or skip if not known.
            let Some(known) = session.get(&LayoutVar::new(target, pending.slot)) else {
                skipped += 1;
                continue; // Not known.
            };
            // Compute the seed value using the known coordinate.
            let value = known * pending.coeff;
            let sink = *sink;
            // Push a new seed into the progressive session.
            self.rules.begin(session.next_eq_index(), *source);
            let seed = Seed::new(sink, value, *provenance);
            session
                .push_seed(seed, tolerance)
                .map_err(|error| self.explain_solve(hierarchy, session, &error))?;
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
