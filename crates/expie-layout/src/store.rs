//! State accumulation for the layout [`Pass`].
//!
//! [`Pass`]: expie_elab::Pass

use std::{collections::HashSet, task::Poll};

use expie_elab::{EffectDialect, Hierarchy, Host, NodeId, PassCx};
use expie_solver::{
    Constraint, Seed, SeedProvenance, SolveSession, Tolerance,
    error::{PropagateError, SeedError},
};

use crate::{
    ErasedLayoutVar, LayoutSlot, LayoutVar, LocalSlot, ProtocolSlot,
    primitive::{Float, LengthPending, unit::SceneMetrics},
    var::EraseLayoutKeys,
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
    #[error("conflicting known layout coordinate")]
    Known(#[from] KnownError),
    /// Unable to resolve length binds.
    #[error("unable to resolve length binds")]
    ResolveLength(#[from] ResolveLengthError),
    /// A deferred layout job failed while polling.
    #[error("deferred layout job failed")]
    Job(#[from] JobError),
    /// Conflicting seed while building or extending the layout solve.
    #[error("unable to seed layout constraints")]
    Seed(#[from] SeedError<ErasedLayoutVar, Float>),
    /// Layout constraint propagation failed.
    #[error("unable to propagate layout constraints")]
    Propagate(#[from] PropagateError<ErasedLayoutVar, Float>),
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
    /// The marked node does not participate in layout.
    #[error("marker does not resolve to a layout node")]
    NotLayout,
    /// Seeding a sink conflicts with an existing known.
    #[error("seeding sink conflicts with existing known")]
    Known(#[from] KnownError),
    /// Seeding a sink conflicts with an existing session bind.
    #[error("seeding sink conflicts with session bind")]
    Seed(#[from] SeedError<ErasedLayoutVar, Float>),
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
    /// Layout participation declarations.
    participation: HashSet<NodeId<'id>>,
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

    /// Whether `node` declared layout participation.
    #[must_use = "participation check"]
    pub fn is_layout(&self, node: NodeId<'id>) -> bool {
        self.participation.contains(&node)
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
        let newly_bound: Vec<_> = session.drain_newly_bound().copied().collect();
        let mut progressed = false;
        for var in newly_bound {
            let LayoutSlot::Protocol(slot) = var.slot else {
                continue;
            };
            let Some(&value) = session.get(&var) else {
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
                let seed = Seed::authorative(var, 0.);
                self.system.push(seed.into());
            }
        }
    }

    /// Run a fixpoint loop that grows the known table from pending
    /// [`LengthBind`]s and `session`.
    ///
    /// Each round:
    /// - drains [`KnownEvent`]s for dependency listeners;
    /// - resolves length binds whose pending slots are already known, seeding
    ///   their sinks into `session`;
    /// - propagates `session` and harvests new protocol binds into knowns.
    ///
    /// The loop continues while a round resolves at least one length bind.
    ///
    /// [`KnownEvent`]: self::Known::drain_events
    ///
    /// # Returns
    /// - `true` if at least one length bind was resolved.
    /// - `false` if every remaining bind still awaits a known pending slot.
    ///
    /// # Errors
    /// - From [`Self::resolve_length_binds`].
    /// - [`RunDeferredError::Propagate`] when session propagation fails.
    /// - [`RunDeferredError::Known`] when harvest conflicts.
    pub(crate) fn propagate_known(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut SolveSession<LayoutVar<'id>, Float>,
    ) -> Result<bool, RunDeferredError> {
        let mut progressed = false;
        loop {
            for event in self.known.drain_events() {
                let key = KnownKey::from(event);
                for _listener in self.deps.listeners(key) {
                    // TODO: wake JobIds in deps.listeners(key) once the job
                    // queue tracks ready vs sleeping.
                    // Until then run_deferred polls all jobs.
                }
            }
            if !self.resolve_length_binds(hierarchy, tolerance, session)? {
                break;
            }
            session
                .propagate(tolerance)
                .map_err(EraseLayoutKeys::erased)?;
            self.harvest_session(session, tolerance)?;
            progressed = true;
        }
        Ok(progressed)
    }

    /// Seed a [`SolveSession`] from the stored system and run it to a deferred
    /// fixpoint, then return the session.
    ///
    /// Starts by propagating the session and harvesting protocol binds into
    /// knowns. Each later round:
    /// - runs [`Self::propagate_known`]
    /// - polls every queued job once ([`Poll::Ready`] jobs are dropped,
    ///   [`Poll::Pending`] jobs stay queued)
    ///
    /// Stops when the job queue is empty, or when a round leaves pending jobs
    /// with no known or job progress.
    ///
    /// # Errors
    /// - [`RunDeferredError::Seed`] when the initial session seed conflicts.
    /// - [`RunDeferredError::Propagate`] when session propagation fails.
    /// - [`RunDeferredError::Known`] when harvested binds disagree on the same
    ///   protocol slot.
    /// - [`RunDeferredError::ResolveLength`]:
    ///     - [`ResolveLengthError::UnknownNode`] when a bind's marker has no
    ///       marked node.
    ///     - [`ResolveLengthError::NotLayout`] when a bind's marker resolves to
    ///       a node that does not participate in layout.
    ///     - [`ResolveLengthError::Known`] when a resolved protocol sink
    ///       conflicts with an existing known.
    ///     - [`ResolveLengthError::Seed`] when a resolved sink conflicts with a
    ///       session bind.
    /// - [`RunDeferredError::Stalled`] when pending jobs remain but nothing
    ///   progressed.
    pub(crate) fn run_deferred(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
    ) -> Result<SolveSession<LayoutVar<'id>, Float>, RunDeferredError> {
        let mut session = SolveSession::new(std::mem::take(&mut self.system), tolerance)
            .map_err(EraseLayoutKeys::erased)?;
        session
            .propagate(tolerance)
            .map_err(EraseLayoutKeys::erased)?;
        self.harvest_session(&mut session, tolerance)?;
        loop {
            let known_progress = self.propagate_known(hierarchy, tolerance, &mut session)?;
            let queue: Vec<_> = self.jobs.drain().collect();
            // Poll jobs while tracking delta.
            let mut job_progress = false;
            let mut pending = vec![];
            for mut job in queue {
                let mut cx = self.job_cx(job.id(), tolerance, hierarchy, &mut session);
                match job.poll(&mut cx)? {
                    Poll::Ready(()) => job_progress = true,
                    Poll::Pending => pending.push(job),
                }
            }
            // Jobs may have pushed seeds.
            // Fold them into knowns before the next known/length-bind round.
            if job_progress {
                session
                    .propagate(tolerance)
                    .map_err(EraseLayoutKeys::erased)?;
                self.harvest_session(&mut session, tolerance)?;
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
    /// - [`ResolveLengthError::NotLayout`] when a marker resolves to a node
    ///   that does not participate in layout.
    /// - [`ResolveLengthError::Known`] when seeding a take `sink` conflicts
    ///   with an existing known.
    /// - [`ResolveLengthError::Seed`] when `session.push_seed` conflicts.
    fn resolve_length_binds(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut SolveSession<LayoutVar<'id>, Float>,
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
                provenance,
            } = &self.length_binds[skipped];
            let Some(target) = hierarchy.marked_node(pending.target) else {
                return Err(ResolveLengthError::UnknownNode);
            };
            // Protocol lengths read take/give slots from layout nodes.
            if !self.is_layout(target) {
                return Err(ResolveLengthError::NotLayout);
            }
            // Get known value or skip if not known.
            let Some(known) = self.known.known_slot(target, pending.slot) else {
                skipped += 1;
                continue; // Not known.
            };
            // Compute the seed value using the known coordinate.
            let value = known * pending.coeff;
            let sink = *sink;
            // Push a new seed into the progressive session.
            let seed = Seed::new(sink, value, *provenance);
            session
                .push_seed(seed, tolerance)
                .map_err(EraseLayoutKeys::erased)?;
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
    /// Declare to this pass that a node participates in layout.
    ///
    /// This identity informs other nodes during lowering that they should
    /// include this node's layout in their own layout calculations, if
    /// applicable.
    fn register_layout(&mut self, node: NodeId<'id>);
    /// Check if a node is registered as participating in layout.
    fn is_layout(&self, node: NodeId<'id>) -> bool;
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
    fn register_layout(&mut self, node: NodeId<'id>) {
        self.participation.insert(node);
    }

    fn is_layout(&self, node: NodeId<'id>) -> bool {
        Self::is_layout(self, node)
    }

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
    fn register_layout(&mut self, node: NodeId<'id>) {
        self.store_mut().as_mut().register_layout(node);
    }

    fn is_layout(&self, node: NodeId<'id>) -> bool {
        self.store().as_ref().is_layout(node)
    }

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
    /// Provenance of the seed once the pending length is resolved.
    pub provenance: SeedProvenance,
}
