//! Deferred layout work.

use std::{fmt::Debug, task::Poll};

use expie_elab::NodeId;

use crate::{AabbSlot, Float, LayoutStore, geom::Aabb, store::KnownKey};

/// Deferred layout work that runs after elaboration and before residual solve.
///
/// Terms enqueue jobs onto a [`JobQueue`]. The store polls each job with a
/// [`JobCx`] until the job returns [`Poll::Ready`] or the queue stalls on
/// [`Poll::Pending`].
///
/// A pending job should [`JobCx::watch_slot`] any missing coordinates it needs,
/// so later known-propagating jobs can wake it once it is known.
pub trait LayoutJob<'id>: Debug {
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
    jobs: Vec<Box<dyn LayoutJob<'id>>>,
}

impl<'id> JobQueue<'id> {
    /// Push a job onto the queue.
    pub(in crate::store) fn push(&mut self, job: Box<dyn LayoutJob<'id>>) {
        self.jobs.push(job);
    }

    /// Extend the queue with a collection of jobs.
    pub(in crate::store) fn extend(
        &mut self,
        jobs: impl IntoIterator<Item = Box<dyn LayoutJob<'id>>>,
    ) {
        self.jobs.extend(jobs);
    }

    /// Drain the queue, returning an iterator over the enqueued jobs.
    pub(in crate::store) fn drain(&mut self) -> impl Iterator<Item = Box<dyn LayoutJob<'id>>> {
        self.jobs.drain(..)
    }
}

/// Context for deferred layout jobs.
///
/// Allows for querying and mutation of layout state while a deferred job is
/// running.
#[derive(Debug, derive_more::From)]
pub struct JobCx<'id, 'store> {
    /// Mutable layout state access.
    store: &'store mut LayoutStore<'id>,
}

impl<'id> JobCx<'id, '_> {
    /// Get the known [`Take`]-AABB for a given node.
    ///
    /// [`Take`]: crate::ProtocolSlot::Take
    #[must_use = "getter"]
    pub fn take_aabb(&mut self, node: NodeId<'id>) -> Aabb<Option<Float>> {
        self.store.known.take_aabb(node)
    }

    /// Wake `listener` when the known value for `node` and `slot` becomes set.
    ///
    /// Jobs should call this if they return [`Poll::Pending`] for a missing
    /// coordinate.
    pub fn watch_slot(&mut self, node: NodeId<'id>, slot: AabbSlot, listener: usize) {
        let key = KnownKey { node, slot };
        self.store.deps.watch(key, listener);
    }
}
