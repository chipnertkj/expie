//! Deferred layout work.

use std::{fmt::Debug, task::Poll};

use expie_elab::{Hierarchy, NodeId};
use expie_solver::{Seed, SeedProvenance, SolveSession, Tolerance};

use crate::{
    LayoutStore, LayoutVar,
    primitive::{Aabb, Float},
    var::EraseLayoutKeys,
};

/// Private module to limit re-export noise.
pub(crate) mod error {
    use expie_solver::error::SeedError;

    use crate::{ErasedLayoutVar, primitive::Float};

    /// Errors that can occur when running fixpoint on the [`JobQueue`].
    ///
    /// [`JobQueue`]: super::JobQueue
    #[derive(Debug, Clone, thiserror::Error)]
    pub enum JobError {
        /// Conflicting seed while a job extended the session.
        #[error("job conflicted with a session bind")]
        Seed(#[from] SeedError<ErasedLayoutVar, Float>),
        /// Custom error message.
        // TODO: We could replace with nice diagnostic system.
        #[error("{0}")]
        Custom(String),
    }
}

use self::error::JobError;

/// Transpose a [`Poll<Result<T, E>>`] into a [`Result<Poll<T>, E>`].
///
/// # Errors
/// - Forwards the error if [`Poll::Ready`] was [`Err`].
pub fn transpose_poll_result<T, E>(from: Poll<Result<T, E>>) -> Result<Poll<T>, E> {
    match from {
        Poll::Ready(Ok(t)) => Ok(Poll::Ready(t)),
        Poll::Pending => Ok(Poll::Pending),
        Poll::Ready(Err(e)) => Err(e),
    }
}

/// A job that has been enqueued onto a [`JobQueue`].
#[derive(Debug)]
pub(crate) struct QueuedJob<'id> {
    /// The type-erased job to poll.
    job: Box<dyn LayoutJob<'id>>,
}

impl<'id> QueuedJob<'id> {
    /// Create a new queued job.
    #[must_use = "constructor"]
    fn new<J: LayoutJob<'id> + 'id>(job: J) -> Self {
        let job = Box::new(job);
        Self { job }
    }

    /// Poll the job. Forwards to [`LayoutJob::poll`].
    pub(crate) fn poll(&mut self, cx: &mut JobCx<'id, '_>) -> Result<Poll<()>, JobError> {
        self.job.poll(cx)
    }
}

/// Deferred layout work that runs after elaboration and before residual solve.
///
/// Terms enqueue jobs onto a [`JobQueue`].
/// The host polls each job using a fixpoint algorithm with a [`JobCx`] until
/// the job returns [`Poll::Ready`] or the queue stalls on [`Poll::Pending`].
pub trait LayoutJob<'id>: Debug + 'id {
    /// Attempt to finish using the known values currently available through
    /// `cx`.
    ///
    /// # Returns
    /// - [`Poll::Ready`] once the job has contributed its work and should not
    ///   be polled again.
    /// - [`Poll::Pending`] when a required coordinate is still unknown.
    ///
    /// # Errors
    /// - [`JobError`] if it is not possible to finish the job.
    fn poll(&mut self, cx: &mut JobCx<'id, '_>) -> Result<Poll<()>, JobError>;
}

/// Deferred layout job queue.
///
/// Enqueued jobs are drained and polled in rounds until the queue is empty or a
/// round makes no progress (every remaining job returns [`Poll::Pending`]).
#[derive(Debug, Default)]
pub(crate) struct JobQueue<'id> {
    /// Contiguous job queue.
    jobs: Vec<QueuedJob<'id>>,
}

impl<'id> JobQueue<'id> {
    /// Push a job onto the queue.
    pub(crate) fn push<J: LayoutJob<'id>>(&mut self, job: J) {
        self.jobs.push(QueuedJob::new(job));
    }

    /// Extend the queue with a collection of jobs.
    pub(crate) fn extend<J: LayoutJob<'id>>(&mut self, jobs: impl IntoIterator<Item = J>) {
        self.jobs.extend(jobs.into_iter().map(QueuedJob::new));
    }

    /// Extend the queue with a collection of jobs that were previously queued.
    pub(crate) fn extend_queued(&mut self, jobs: impl IntoIterator<Item = QueuedJob<'id>>) {
        self.jobs.extend(jobs);
    }

    /// Drain the queue, returning an iterator over the enqueued jobs.
    pub(crate) fn drain(&mut self) -> impl Iterator<Item = QueuedJob<'id>> {
        self.jobs.drain(..)
    }

    /// Whether no jobs are queued.
    #[must_use = "getter"]
    pub(crate) const fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }
}

/// Context for deferred layout jobs.
///
/// Allows for querying and mutation of layout state while a deferred job is
/// running.
#[derive(derive_more::Debug)]
pub struct JobCx<'id, 'pass> {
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

    /// Value of `var` from the progressive solve session.
    ///
    /// Returns [`Poll::Pending`] if the value is not known yet.
    #[must_use = "getter"]
    pub fn query_value(&self, var: LayoutVar<'id>) -> Poll<Float> {
        self.session
            .value(&var)
            .copied()
            .map_or(Poll::Pending, Poll::Ready)
    }

    /// Query an AABB to convert it into known values.
    ///
    /// Returns [`Poll::Pending`] if the AABB is not known yet.
    #[must_use = "getter"]
    pub fn query_aabb(&self, aabb: Aabb<LayoutVar<'id>>) -> Poll<Aabb<Float>> {
        aabb.map(|var| self.session.value(&var).copied())
            .transpose()
            .map_or(Poll::Pending, Poll::Ready)
    }

    /// Seed a variable into the progressive solver session.
    ///
    /// # Errors
    /// - [`JobError::Seed`] when the seed conflicts with an existing bind.
    pub fn push_seed(&mut self, seed: Seed<LayoutVar<'id>, Float>) -> Result<(), JobError> {
        self.session
            .push_seed(seed, self.tolerance)
            .map_err(EraseLayoutKeys::erased)?;
        Ok(())
    }

    /// Seed multiple variables into the progressive solver session.
    ///
    /// # Errors
    /// - [`JobError::Seed`] when a seed conflicts with an existing bind.
    pub fn extend_seeds(
        &mut self,
        seeds: impl IntoIterator<Item = (LayoutVar<'id>, Float)>,
        provenance: SeedProvenance,
    ) -> Result<(), JobError> {
        seeds
            .into_iter()
            .try_for_each(|(var, value)| self.push_seed(Seed::new(var, value, provenance)))
    }
}

impl<'id> LayoutStore<'id> {
    /// Create a new [`JobCx`] for polling deferred layout jobs.
    #[must_use = "constructor"]
    pub(crate) const fn job_cx<'pass>(
        &'pass mut self,
        tolerance: Tolerance<Float>,
        hierarchy: &'pass Hierarchy<'id>,
        session: &'pass mut SolveSession<LayoutVar<'id>, Float>,
    ) -> JobCx<'id, 'pass> {
        JobCx {
            store: self,
            session,
            hierarchy,
            tolerance,
        }
    }
}
