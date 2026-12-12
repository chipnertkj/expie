//! State accumulation for the layout [`Pass`].
//!
//! [`Pass`]: expie_elab::Pass

use std::task::Poll;

use expie_elab::{EffectDialect, Hierarchy, Host, NodeId, PassCx};
use expie_solver::{Constraint, Seed, SolveSession, Tolerance, Var};

use crate::{
    LayoutSlot, LayoutVar, LocalSlot, ProtocolSlot,
    primitive::{Float, LengthPending, SceneMetrics},
};

mod deps;
mod job;
mod known;

use self::{
    deps::{KnownDeps, KnownKey},
    job::JobQueue,
    known::Known,
};
pub use self::{
    job::{JobCx, JobError, LayoutJob},
    known::KnownError,
};

/// Error that may occur when running deferred layout jobs.
#[derive(Debug, Clone, thiserror::Error)]
#[error("unable to run deferred layout")]
pub enum RunDeferredError {
    /// Conflicting known take-axis fact.
    #[error("during known phase")]
    Known(#[from] KnownError),
    /// Unable to resolve length binds.
    #[error("unable to resolve length binds")]
    ResolveLength(#[from] ResolveLengthError),
    /// Job phase error.
    #[error("during job fixpoint phase")]
    Job(#[from] JobError),
    /// Unable to make progress while jobs remain [`Poll::Pending`].
    // TODO: MUST include useful information like job ids, debug labels, job constraint labels,
    // owner node etc.
    #[error("job fixpoint stalled by pending jobs")]
    Stalled,
}

/// Error that may occur when resolving a [`LengthBind`] via
/// [`LayoutStore::resolve_length_binds`].
#[derive(Debug, Clone, Copy, thiserror::Error)]
pub enum ResolveLengthError {
    /// The node that the length bind is dependent on is unknown.
    // TODO: very little info here
    #[error("marker does not resolve to node")]
    UnknownNode,
    /// Seeding a sink conflicts with an existing known.
    #[error("seeding sink conflicts with existing known")]
    Known(#[from] KnownError),
}

/// Mutable state for the layout [`Pass`].
///
/// [`Pass`]: expie_elab::Pass
///
/// During a pass, layout [`Term`]s contribute information to the pass's state,
/// which is used by [`LayoutHost`] to compute the final node [`Layout`].
///
/// [`Term`]: expie_elab::Term
/// [`LayoutHost`]: crate::host::LayoutHost
/// [`Layout`]: crate::geom::Layout
#[derive(Debug, Default)]
pub struct LayoutStore<'id> {
    /// A collection of constraints encoding a [`System`].
    ///
    /// [`System`]: expie_solver::System
    system: Vec<Constraint<LayoutVar<'id>, Float>>,
    /// Known coordinate propagation state.
    known: Known<'id>,
    /// Dependency registry for known propagation.
    deps: KnownDeps<'id>,
    /// Deferred layout jobs to poll.
    jobs: JobQueue<'id>,
    /// The currently used [`SceneMetrics`].
    scene_metrics: SceneMetrics,
    /// Recorded length binds to resolve.
    length_binds: Vec<LengthBind<'id>>,
    /// Next identity for [`LocalSlot`] allocations during lowering.
    ///
    /// [`LocalSlot`]: crate::LocalSlot
    next_local: usize,
}

impl<'id> LayoutStore<'id> {
    /// Get an immutable reference to the encoded [`System`].
    ///
    /// [`System`]: expie_solver::System
    #[must_use = "getter"]
    pub fn system(&self) -> &[Constraint<LayoutVar<'id>, Float>] {
        &self.system
    }

    /// Known value for a protocol slot, if present.
    #[must_use = "getter"]
    pub fn known_slot(&self, node: NodeId<'id>, slot: ProtocolSlot) -> Option<Float> {
        self.known.known_slot(node, slot)
    }

    /// Record protocol bindings drained from `session` into the known table.
    ///
    /// # Returns
    /// - `true` if at least one protocol slot became newly known.
    ///
    /// # Errors
    /// - [`KnownError`] when a harvested value conflicts with an existing
    ///   known.
    pub fn harvest_session(
        &mut self,
        session: &mut SolveSession<LayoutVar<'id>, Float>,
        tolerance: Tolerance<Float>,
    ) -> Result<bool, KnownError> {
        let newly_bound: Vec<_> = session.drain_newly_bound().collect();
        let mut progressed = false;
        for var in newly_bound {
            let LayoutSlot::Protocol(slot) = var.slot else {
                continue;
            };
            let Some(&value) = session.get(Var(var)) else {
                continue;
            };
            progressed |= self
                .known
                .set_known_slot(tolerance, var.node, slot, value)?;
        }
        Ok(progressed)
    }

    /// Seed take-origin coordinates of `nodes` to zero.
    pub(crate) fn seed_take_origins_zero(&mut self, nodes: impl IntoIterator<Item = NodeId<'id>>) {
        for node in nodes {
            for var in LayoutVar::position_take(node) {
                let seed = Seed::authorative(Var(var), 0.);
                self.system.push(seed.into());
            }
        }
    }

    /// Drain [`KnownEvent`]s until the queue is quiet.
    ///
    /// [`KnownEvent`]: self::Known::drain_events
    ///
    /// # Returns
    /// - `true` if any known event was drained or any length bind was applied.
    /// - `false` if the known event queue was empty and no length binds could
    ///   be resolved.
    ///
    /// # Errors
    /// - From [`Self::resolve_length_binds`].
    pub(crate) fn propagate_known(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
    ) -> Result<bool, ResolveLengthError> {
        // Track overall delta.
        let mut progressed = false;
        // Fixpoint propagation loop.
        loop {
            // Track iteration delta.
            let mut delta = false;
            for event in self.known.drain_events() {
                // Any received event counts as iteration progress.
                let key = KnownKey::from(event);
                delta = true;
                for _listener in self.deps.listeners(key) {
                    // TODO: wake JobIds in deps.listeners(key) once the job
                    // queue tracks ready vs sleeping.
                    // Until then run_deferred polls all jobs.
                }
            }
            // If we can resolve binds from knowns, count as iteration progress.
            if self.resolve_length_binds(hierarchy, tolerance)? {
                delta = true;
            }
            // If delta is true, we made progress during fixpoint run.
            if delta {
                progressed = true;
            } else {
                // No progress means we've reached a fixpoint.
                break;
            }
        }
        // Return if any change occured whatsoever.
        Ok(progressed)
    }

    /// Copy concrete [`Seed`] values for protocol coords into the known table.
    ///
    /// TODO: Local-slot seeds are solver-only for now.
    ///
    /// [`Seed`]: expie_solver::Seed
    fn bootstrap_knowns_from_seeds<'c>(
        system: impl IntoIterator<Item = &'c Constraint<LayoutVar<'id>, Float>>,
        known: &mut Known<'id>,
        tolerance: Tolerance<Float>,
    ) -> Result<(), KnownError>
    where
        'id: 'c,
    {
        system
            .into_iter()
            .filter_map(|constraint| {
                // Look only for Seed constraints.
                let Constraint::Seed(seed) = constraint else {
                    return None;
                };
                // Look only for protocol slots.
                let var = seed.target.key();
                let LayoutSlot::Protocol(slot) = var.slot else {
                    return None;
                };
                Some((var.node, slot, seed.value))
            })
            .try_for_each(|(node, slot, value)| {
                known.set_known_slot(tolerance, node, slot, value)?;
                Ok(())
            })
    }

    /// Bootstrap knowns from seeds, then alternate known drain and job polls
    /// until the job queue is empty or a round makes no progress.
    ///
    /// Polls every job once per round:
    /// - [`Poll::Pending`] jobs are sent back on the queue.
    /// - [`Poll::Ready`] jobs are consumed.
    ///
    /// # Errors
    /// - [`RunDeferredError::Known`] when bootstrap seeds disagree on the same
    ///   protocol slot.
    /// - [`RunDeferredError::ResolveLength`]:
    ///     - [`ResolveLengthError::UnknownNode`] when a bind's marker has no
    ///       marked node.
    ///     - [`ResolveLengthError::Known`] when a resolved protocol sink
    ///       conflicts with an existing known.
    /// - [`RunDeferredError::Stalled`] when pending jobs remain but nothing
    ///   progressed.
    pub(crate) fn run_deferred(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
    ) -> Result<(), RunDeferredError> {
        Self::bootstrap_knowns_from_seeds(&self.system, &mut self.known, tolerance)?;
        loop {
            let known_progress = self.propagate_known(hierarchy, tolerance)?;
            let queue: Vec<_> = self.jobs.drain().collect();
            // Poll jobs while tracking delta.
            let mut job_progress = false;
            let mut pending = vec![];
            for mut job in queue {
                match job.poll(&mut self.job_cx(job.id(), tolerance))? {
                    Poll::Ready(()) => job_progress = true,
                    Poll::Pending => pending.push(job),
                }
            }
            // If no jobs left, propagate further any knowns that may have been
            // resolved by jobs.
            if pending.is_empty() {
                while self.propagate_known(hierarchy, tolerance)? {}
                return Ok(());
            }
            // Add back any remaining jobs onto the queue.
            self.jobs.extend_queued(pending);
            // Stall if no delta. Pending jobs remain but nothing moved!
            if !(known_progress || job_progress) {
                return Err(RunDeferredError::Stalled);
            }
        }
    }

    /// Apply [`LengthBind`]s where we already know the pending take-aabb
    /// coordinate.
    ///
    /// For each length bind:
    /// 1. Read pending target -> slot from the known take-aabb table.
    /// 2. If the coordinate exists, seed the sink with the computed value.
    /// 3. If sink is a take slot, record known length fact in known table.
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
    /// - [`ResolveLengthError::Known`] when seeding a take `sink` conflicts
    ///   with an existing known.
    fn resolve_length_binds(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
    ) -> Result<bool, ResolveLengthError> {
        let mut progress = false;
        // Incremented only when impossible to resolve.
        let mut skipped = 0;
        // Iterate until we skip all unresolvable.
        while skipped < self.length_binds.len() {
            // This is the next unskipped bind.
            let LengthBind {
                sink,
                pending: LengthPending(pending),
            } = &self.length_binds[skipped];
            let Some(target) = hierarchy.marked_node(pending.target) else {
                return Err(ResolveLengthError::UnknownNode);
            };
            // Get known value or skip if not known.
            let Some(known) = self.known.known_slot(target, pending.slot) else {
                skipped += 1;
                continue; // Not known.
            };
            // Compute the seed value using the known coordinate.
            let value = known * pending.coeff;
            // Push a new seed to the system.
            let seed = Seed::authorative(Var(*sink), value);
            self.system.push(seed.into());
            // Update known slot based on successful length bind resolve.
            if let LayoutSlot::Protocol(sink_slot) = sink.slot {
                self.known
                    .set_known_slot(tolerance, sink.node, sink_slot, value)?;
            }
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

/// Implement [`AsRef<Self>`] for [`LayoutPass`] usage.
impl AsRef<Self> for LayoutStore<'_> {
    fn as_ref(&self) -> &Self {
        self
    }
}

/// Implement [`AsMut<Self>`] for [`LayoutPass`] usage.
impl AsMut<Self> for LayoutStore<'_> {
    fn as_mut(&mut self) -> &mut Self {
        self
    }
}

/// Extension trait for [`PassCx`] for elaborating layout constraints.
pub trait LayoutPass<'id> {
    /// Push a constraint onto the contained [`System`].
    ///
    /// [`System`]: expie_solver::System
    fn push_constraint(&mut self, constraint: impl Into<Constraint<LayoutVar<'id>, Float>>);
    /// Extend the contained [`System`] with a collection of constraints.
    ///
    /// [`System`]: expie_solver::System
    fn extend_constraints(
        &mut self,
        constraints: impl IntoIterator<Item = impl Into<Constraint<LayoutVar<'id>, Float>>>,
    );
    /// Push a deferred layout job onto the [`JobQueue`].
    fn push_job<J: LayoutJob<'id>>(&mut self, job: J);
    /// Extend the [`JobQueue`] with a collection of deferred layout jobs.
    fn extend_jobs<J: LayoutJob<'id>>(&mut self, jobs: impl IntoIterator<Item = J>);
    /// Get a copy of the currently used [`SceneMetrics`].
    fn scene_metrics(&self) -> SceneMetrics;
    /// Push a [`LengthBind`] onto the [`LayoutStore`].
    fn push_length_bind(&mut self, length_bind: LengthBind<'id>);
    /// Allocate a node-local layout variable for intermediate equations.
    fn alloc_local(&mut self, node: NodeId<'id>, hint: &'static str) -> LayoutVar<'id>;
}

/// Implement [`LayoutPass`] for [`LayoutStore`].
impl<'id> LayoutPass<'id> for LayoutStore<'id> {
    fn push_constraint(&mut self, constraint: impl Into<Constraint<LayoutVar<'id>, Float>>) {
        self.system.push(constraint.into());
    }

    fn extend_constraints(
        &mut self,
        constraints: impl IntoIterator<Item = impl Into<Constraint<LayoutVar<'id>, Float>>>,
    ) {
        self.system.extend(constraints.into_iter().map(Into::into));
    }

    fn push_job<J: LayoutJob<'id>>(&mut self, job: J) {
        self.jobs.push(job);
    }

    fn extend_jobs<J: LayoutJob<'id>>(&mut self, jobs: impl IntoIterator<Item = J>) {
        self.jobs.extend(jobs);
    }

    fn scene_metrics(&self) -> SceneMetrics {
        self.scene_metrics
    }

    fn push_length_bind(&mut self, length_bind: LengthBind<'id>) {
        self.length_binds.push(length_bind);
    }

    fn alloc_local(&mut self, node: NodeId<'id>, hint: &'static str) -> LayoutVar<'id> {
        let identity = self.next_local;
        self.next_local += 1;
        LayoutVar::new(node, LocalSlot::new(identity, hint))
    }
}

/// Forward [`LayoutPass`] calls to the contained [`LayoutStore`].
impl<'id, H, D, E> LayoutPass<'id> for PassCx<'id, '_, '_, H, D, E>
where
    H: Host,
    D: EffectDialect,
    <H as Host>::Store<'id>: AsMut<LayoutStore<'id>> + AsRef<LayoutStore<'id>>,
{
    fn push_constraint(&mut self, constraint: impl Into<Constraint<LayoutVar<'id>, Float>>) {
        self.store_mut().as_mut().push_constraint(constraint);
    }

    fn extend_constraints(
        &mut self,
        constraints: impl IntoIterator<Item = impl Into<Constraint<LayoutVar<'id>, Float>>>,
    ) {
        self.store_mut().as_mut().extend_constraints(constraints);
    }

    fn push_job<J: LayoutJob<'id>>(&mut self, job: J) {
        self.store_mut().as_mut().push_job(job);
    }

    fn extend_jobs<J: LayoutJob<'id>>(&mut self, jobs: impl IntoIterator<Item = J>) {
        self.store_mut().as_mut().extend_jobs(jobs);
    }

    fn scene_metrics(&self) -> SceneMetrics {
        self.store().as_ref().scene_metrics()
    }

    fn push_length_bind(&mut self, length_bind: LengthBind<'id>) {
        self.store_mut().as_mut().push_length_bind(length_bind);
    }

    fn alloc_local(&mut self, node: NodeId<'id>, hint: &'static str) -> LayoutVar<'id> {
        self.store_mut().as_mut().alloc_local(node, hint)
    }
}

/// Deferred binding of a layout variable to a node-relative [`Length`].
///
/// [`Length`]: crate::primitive::Length
#[derive(Debug)]
pub struct LengthBind<'id> {
    /// Variable that receives the resolved length.
    pub sink: LayoutVar<'id>,
    /// Dependency that must become known before the sink can be seeded.
    pub pending: LengthPending<'id>,
}
