//! Deferred layout work.

use std::{fmt::Debug, task::Poll};

use expie_elab::{Hierarchy, NodeId};
use expie_solver::{Seed, SeedProvenance, Tolerance};

use crate::{
    LayoutStore, LayoutVar,
    error::{ConflictError, CycleError, LayoutError},
    primitive::{Aabb, Float},
    store::{LayoutSession, RuleSource},
};

/// Errors that can occur when running fixpoint on the [`JobQueue`].
#[derive(Debug, Clone, thiserror::Error)]
pub enum JobError {
    /// Conflicting seed while a job extended the session.
    #[error(transparent)]
    Conflict(#[from] ConflictError),
    /// Conflicting seed caused by sizes that depend on each other.
    #[error(transparent)]
    Cycle(#[from] CycleError),
    /// Custom error message.
    #[error("{0}")]
    Custom(String),
}

impl From<LayoutError> for JobError {
    fn from(error: LayoutError) -> Self {
        match error {
            LayoutError::Conflict(conflict) => conflict.into(),
            LayoutError::Cycle(cycle) => cycle.into(),
            LayoutError::Length(_) | LayoutError::Job(_) | LayoutError::Unresolved(_) => {
                Self::Custom(error.to_string())
            }
        }
    }
}

/// A job that has been enqueued onto a [`JobQueue`].
#[derive(Debug)]
pub(in crate::store) struct QueuedJob<'id> {
    /// The job to poll.
    job: Box<dyn LayoutJob<'id>>,
    /// The rule that the job originates from.
    source: Option<RuleSource<'id>>,
}

impl<'id> QueuedJob<'id> {
    /// Create a new queued job.
    #[must_use = "constructor"]
    fn new<J: LayoutJob<'id> + 'id>(job: J, source: Option<RuleSource<'id>>) -> Self {
        let job = Box::new(job);
        Self { job, source }
    }

    /// Get the rule that the job originates from.
    #[must_use = "getter"]
    pub(in crate::store) const fn source(&self) -> Option<RuleSource<'id>> {
        self.source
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
pub trait LayoutJob<'id>: Debug + 'id {
    /// Attempt to finish using the knowns currently available through `cx`.
    ///
    /// # Returns
    /// - [`Poll::Ready`] once the job has contributed its work and should not
    ///   be polled again.
    /// - [`Poll::Pending`] when a required coordinate is still missing (not
    ///   known). The job is polled again once more coordinates are known.
    ///
    /// # Errors
    /// - [`JobError::Conflict`] when a seeded value conflicts with the session.
    /// - [`JobError::Custom`] for failures specific to the job.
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
}

impl<'id> JobQueue<'id> {
    /// Push a job onto the queue.
    pub(in crate::store) fn push<J: LayoutJob<'id>>(
        &mut self,
        job: J,
        source: Option<RuleSource<'id>>,
    ) {
        self.jobs.push(QueuedJob::new(job, source));
    }

    /// Extend the queue with a collection of jobs.
    pub(in crate::store) fn extend<J: LayoutJob<'id>>(
        &mut self,
        jobs: impl IntoIterator<Item = J>,
        source: Option<RuleSource<'id>>,
    ) {
        let iter = jobs.into_iter().map(|job| QueuedJob::new(job, source));
        self.jobs.extend(iter);
    }

    /// Extend the queue with a collection of jobs that were previously queued.
    pub(in crate::store) fn extend_queued(
        &mut self,
        jobs: impl IntoIterator<Item = QueuedJob<'id>>,
    ) {
        self.jobs.extend(jobs);
    }

    /// Iterate over the rules that the enqueued jobs originate from.
    pub(in crate::store) fn sources(&self) -> impl Iterator<Item = RuleSource<'id>> {
        self.jobs.iter().filter_map(QueuedJob::source)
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
    /// Mutable layout state access.
    store: &'pass mut LayoutStore<'id>,
    /// Progressive solve session jobs may seed.
    session: &'pass mut LayoutSession<'id>,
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

    /// Value of `var` in the session, if known.
    #[must_use = "getter"]
    pub fn get(&self, var: LayoutVar<'id>) -> Option<Float> {
        self.session.get(&var).copied()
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

    /// Seed a variable into the progressive solver session.
    ///
    /// # Errors
    /// - [`JobError::Conflict`] or [`JobError::Cycle`] when the seed conflicts
    ///   with an existing bind.
    pub fn push_seed(&mut self, seed: Seed<LayoutVar<'id>, Float>) -> Result<(), JobError> {
        self.session
            .push_seed(seed, self.tolerance)
            .map_err(|error| {
                self.store
                    .explain_solve(self.hierarchy, self.session, &error)
                    .into()
            })
    }

    /// Seed all four coordinates of `target` from `values`.
    ///
    /// # Errors
    /// - [`JobError::Conflict`] or [`JobError::Cycle`] on conflict.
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
    /// Create a new [`JobCx`].
    #[must_use = "constructor"]
    pub(in crate::store) const fn job_cx<'pass>(
        &'pass mut self,
        tolerance: Tolerance<Float>,
        hierarchy: &'pass Hierarchy<'id>,
        session: &'pass mut LayoutSession<'id>,
    ) -> JobCx<'id, 'pass> {
        JobCx {
            store: self,
            session,
            hierarchy,
            tolerance,
        }
    }
}
