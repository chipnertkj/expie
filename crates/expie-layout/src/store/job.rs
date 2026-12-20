//! Deferred layout work.

use std::{fmt::Debug, task::Poll};

use expie_elab::{Hierarchy, NodeId};
use expie_solver::{Seed, SeedProvenance, SolveSession, Tolerance, error::SeedError};

use crate::{
    ErasedLayoutVar, LayoutSlot, LayoutStore, LayoutVar, ProtocolSlot,
    primitive::{Aabb, Float},
    store::{KnownError, KnownKey},
    var::EraseLayoutKeys,
};

/// Errors that can occur when running fixpoint on the [`JobQueue`].
#[derive(Debug, Clone, thiserror::Error)]
pub enum JobError {
    /// Conflict when setting a known value.
    #[error("job conflicted with a known layout coordinate")]
    Known(#[from] KnownError),
    /// Conflicting seed while a job extended the session.
    #[error("job conflicted with a session bind")]
    Seed(#[from] SeedError<ErasedLayoutVar, Float>),
    /// Custom error message.
    #[error("{0}")]
    Custom(String),
}

/// Stable identity for an enqueued [`LayoutJob`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(in crate::store) struct JobId(pub(in crate::store) usize);

/// A job that has been enqueued onto a [`JobQueue`].
#[derive(Debug)]
pub(in crate::store) struct QueuedJob<'id> {
    /// The stable identity of the job.
    id: JobId,
    /// The job to poll.
    job: Box<dyn LayoutJob<'id>>,
}

impl<'id> QueuedJob<'id> {
    /// Create a new queued job.
    #[must_use = "constructor"]
    fn new<J: LayoutJob<'id> + 'id>(job: J, id: JobId) -> Self {
        let job = Box::new(job);
        Self { id, job }
    }

    /// Get the stable identity of the job.
    #[must_use = "getter"]
    pub(in crate::store) const fn id(&self) -> JobId {
        self.id
    }

    /// Poll the job. Forwards to [`LayoutJob::poll`].
    pub(in crate::store) fn poll(&mut self, cx: &mut JobCx<'id, '_>) -> Result<Poll<()>, JobError> {
        self.job.poll(cx)
    }
}

/// Deferred layout work that runs after elaboration and before residual solve.
///
/// Terms enqueue jobs onto a [`JobQueue`]. The store polls each job with a
/// [`JobCx`] until the job returns [`Poll::Ready`] or the queue stalls on
/// [`Poll::Pending`].
///
/// A pending job should [`JobCx::watch_slot`] any missing coordinates it needs,
/// so later known-propagation can wake the job once those coordinates are
/// known.
pub trait LayoutJob<'id>: Debug + 'id {
    /// Attempt to finish using the knowns currently available through `cx`.
    ///
    /// # Returns
    /// - [`Poll::Ready`] once the job has contributed its work and should not
    ///   be polled again.
    /// - [`Poll::Pending`] when a required coordinate is still missing (not
    ///   known). The job should call [`JobCx::watch_slot`] for that coordinate
    ///   before returning.
    fn poll(&mut self, cx: &mut JobCx<'id, '_>) -> Result<Poll<()>, JobError>;
}

/// Deferred layout job queue.
///
/// Enqueued jobs are drained and polled in rounds until the queue is empty or a
/// round makes no progress (every remaining job returns [`Poll::Pending`]).
#[derive(Debug, Default)]
pub(in crate::store) struct JobQueue<'id> {
    /// Contiguous job queue.
    jobs: Vec<QueuedJob<'id>>,
    /// Next job ID to assign.
    next_id: JobId,
}

impl<'id> JobQueue<'id> {
    /// Allocate a unique job ID.
    #[must_use = "allocates an id and increments internal counter as side effect"]
    const fn alloc_id(next_id: &mut JobId) -> JobId {
        let JobId(raw_id) = *next_id;
        *next_id = JobId(raw_id + 1);
        JobId(raw_id)
    }

    /// Push a job onto the queue.
    pub(in crate::store) fn push<J: LayoutJob<'id>>(&mut self, job: J) {
        let job = QueuedJob::new(job, Self::alloc_id(&mut self.next_id));
        self.jobs.push(job);
    }

    /// Extend the queue with a collection of jobs.
    pub(in crate::store) fn extend<J: LayoutJob<'id>>(
        &mut self,
        jobs: impl IntoIterator<Item = J>,
    ) {
        let iter = jobs
            .into_iter()
            .map(|job| QueuedJob::new(job, Self::alloc_id(&mut self.next_id)));
        self.jobs.extend(iter);
    }

    /// Extend the queue with a collection of jobs that were previously queued.
    pub(in crate::store) fn extend_queued(
        &mut self,
        jobs: impl IntoIterator<Item = QueuedJob<'id>>,
    ) {
        self.jobs.extend(jobs);
    }

    /// Drain the queue, returning an iterator over the enqueued jobs.
    pub(in crate::store) fn drain(&mut self) -> impl Iterator<Item = QueuedJob<'id>> {
        self.jobs.drain(..)
    }
}

/// Context for deferred layout jobs.
///
/// Allows for querying and mutation of layout state while a deferred job is
/// running.
#[derive(derive_more::Debug)]
pub struct JobCx<'id, 'pass> {
    /// The ID of the current job being polled.
    current: JobId,
    /// Mutable layout state access.
    store: &'pass mut LayoutStore<'id>,
    /// Progressive solve session jobs may seed.
    session: &'pass mut SolveSession<LayoutVar<'id>, Float>,
    /// Hierarchy for child discovery.
    hierarchy: &'pass Hierarchy<'id>,
    /// Floating-point tolerance for job computations.
    tolerance: Tolerance<Float>,
}

impl<'id> JobCx<'id, '_> {
    /// Iterate children of `node` in allocation order.
    pub fn children_of(&self, node: NodeId<'id>) -> impl Iterator<Item = NodeId<'id>> + '_ {
        self.hierarchy.children_of(node)
    }

    /// Get the number of children under `node`.
    #[must_use = "length check"]
    pub fn children_len(&self, node: NodeId<'id>) -> usize {
        self.hierarchy.children_len(node)
    }

    /// Get the `n`th child of `node` in allocation order, if present.
    #[must_use = "getter"]
    pub fn child_at(&self, node: NodeId<'id>, n: usize) -> Option<NodeId<'id>> {
        self.hierarchy.child_at(node, n)
    }

    /// Whether `node` declared layout participation.
    #[must_use = "participation check"]
    pub fn is_layout(&self, node: NodeId<'id>) -> bool {
        self.store.is_layout(node)
    }

    /// Value of `var` from the session, else from known protocol slots.
    #[must_use = "getter"]
    pub fn get(&self, var: LayoutVar<'id>) -> Option<Float> {
        self.session.get(&var).copied().or_else(|| {
            let LayoutSlot::Protocol(slot) = var.slot else {
                return None;
            };
            self.known_slot(var.node, slot)
        })
    }

    /// AABB value when all four coordinates of `aabb` are known.
    #[must_use = "getter"]
    pub fn get_aabb(&self, aabb: Aabb<LayoutVar<'id>>) -> Option<Aabb<Float>> {
        Some(crate::primitive::aabb(
            self.get(aabb.origin.x)?,
            self.get(aabb.origin.y)?,
            self.get(aabb.size.width)?,
            self.get(aabb.size.height)?,
        ))
    }

    /// Get the known value for a protocol slot, if present.
    #[must_use = "getter"]
    pub fn known_slot(&self, node: NodeId<'id>, slot: ProtocolSlot) -> Option<Float> {
        self.store.known.known_slot(node, slot)
    }

    /// Wake current job when the known value for `node` and `slot` becomes set.
    ///
    /// Jobs should call this if they return [`Poll::Pending`] for a missing
    /// coordinate.
    pub fn watch_slot(&mut self, node: NodeId<'id>, slot: ProtocolSlot) {
        let key = KnownKey { node, slot };
        self.store.deps.watch(key, self.current);
    }

    /// Watch protocol coordinates of `aabb` that are still unbound.
    ///
    /// Ignores local layout variables.
    pub fn watch_aabb(&mut self, aabb: Aabb<LayoutVar<'id>>) {
        for var in aabb {
            if self.get(var).is_some()
                && let LayoutSlot::Protocol(slot) = var.slot
            {
                self.watch_slot(var.node, slot);
            }
        }
    }

    /// Set a known protocol slot value. Enqueues a known event on first bind.
    ///
    /// # Errors
    /// - [`KnownError`] when the known value is already set.
    pub fn set_known_slot(
        &mut self,
        node: NodeId<'id>,
        slot: ProtocolSlot,
        value: Float,
    ) -> Result<bool, KnownError> {
        self.store
            .known
            .set_known_slot(self.tolerance, node, slot, value)
    }

    /// Seed a variable into the progressive solver session.
    ///
    /// # Errors
    /// - [`JobError::Seed`] when the seed conflicts with an existing bind.
    pub fn push_seed(&mut self, seed: Seed<LayoutVar<'id>, Float>) -> Result<(), JobError> {
        let value = seed.value;
        let node = seed.target.node;
        let slot = seed.target.slot;
        self.session
            .push_seed(seed, self.tolerance)
            .map_err(EraseLayoutKeys::erased)?;
        if let LayoutSlot::Protocol(target_slot) = slot {
            self.set_known_slot(node, target_slot, value)?;
        }
        Ok(())
    }

    /// Seed all four coordinates of `target` from `values`.
    ///
    /// # Errors
    /// - [`JobError::Seed`] or [`JobError::Known`] on conflict.
    pub fn seed_aabb(
        &mut self,
        target: Aabb<LayoutVar<'id>>,
        values: Aabb<Float>,
        provenance: SeedProvenance,
    ) -> Result<(), JobError> {
        target
            .into_iter()
            .zip(values)
            .try_for_each(|(var, value)| self.push_seed(Seed::new(var, value, provenance)))
    }
}

impl<'id> LayoutStore<'id> {
    /// Create a new [`JobCx`] for a given job.
    #[must_use = "constructor"]
    pub(in crate::store) const fn job_cx<'pass>(
        &'pass mut self,
        current: JobId,
        tolerance: Tolerance<Float>,
        hierarchy: &'pass Hierarchy<'id>,
        session: &'pass mut SolveSession<LayoutVar<'id>, Float>,
    ) -> JobCx<'id, 'pass> {
        JobCx {
            current,
            store: self,
            session,
            hierarchy,
            tolerance,
        }
    }
}
