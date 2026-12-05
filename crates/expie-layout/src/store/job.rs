//! Deferred layout work.

use std::{fmt::Debug, task::Poll};

use expie_elab::NodeId;
use expie_solver::Tolerance;

use crate::{
    AabbSlot, Float, LayoutStore,
    geom::Aabb,
    store::{KnownError, KnownKey},
};

/// Errors that can occur when running fixpoint on the [`JobQueue`].
#[derive(Debug, Clone, Copy, thiserror::Error)]
pub enum JobError {
    /// Unable to make progress while jobs remain [`Poll::Pending`].
    // TODO: MUST include useful information like job ids, debug labels, job constraint labels,
    // owner node etc.
    #[error("job fixpoint stalled by pending jobs")]
    Stalled,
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
    pub(in crate::store) fn poll(&mut self, cx: &mut JobCx<'id, '_>) -> Poll<()> {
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
    fn poll(&mut self, cx: &mut JobCx<'id, '_>) -> Poll<()>;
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
#[derive(Debug)]
pub struct JobCx<'id, 'store> {
    /// The ID of the current job being polled.
    current: JobId,
    /// Mutable layout state access.
    store: &'store mut LayoutStore<'id>,
    /// Floating-point tolerance for job computations.
    tolerance: Tolerance<Float>,
}

impl<'id> JobCx<'id, '_> {
    /// Get the known [`Take`]-AABB for a given node.
    ///
    /// [`Take`]: crate::ProtocolSlot::Take
    #[must_use = "getter"]
    pub fn take_aabb(&mut self, node: NodeId<'id>) -> Aabb<Option<Float>> {
        self.store.known.take_aabb(node)
    }

    /// Wake current job when the known value for `node` and `slot` becomes set.
    ///
    /// Jobs should call this if they return [`Poll::Pending`] for a missing
    /// coordinate.
    pub fn watch_slot(&mut self, node: NodeId<'id>, slot: AabbSlot) {
        let key = KnownKey { node, slot };
        self.store.deps.watch(key, self.current);
    }

    /// Set a known take-axis value. Enqueues a known event on first bind.
    ///
    /// # Errors
    /// - [`KnownError`] when the known value is already set.
    pub fn set_known_slot(
        &mut self,
        node: NodeId<'id>,
        slot: AabbSlot,
        value: Float,
    ) -> Result<bool, KnownError> {
        self.store
            .known
            .set_known_slot(self.tolerance, node, slot, value)
    }
}

impl<'id> LayoutStore<'id> {
    /// Create a new [`JobCx`] for a given job.
    #[must_use = "constructor"]
    pub(in crate::store) const fn job_cx<'store>(
        &'store mut self,
        current: JobId,
        tolerance: Tolerance<Float>,
    ) -> JobCx<'id, 'store> {
        JobCx {
            current,
            store: self,
            tolerance,
        }
    }
}
