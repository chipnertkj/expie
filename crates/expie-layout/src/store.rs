//! State accumulation for the layout [`Pass`].
//!
//! [`Pass`]: expie_elab::Pass

use std::task::Poll;

use expie_elab::{EffectDialect, Host, NodeId, PassCx};
use expie_solver::{Constraint, Tolerance};

use crate::{
    LayoutSlot, LayoutVar, ProtocolSlot,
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
    /// Job phase error.
    #[error("during job fixpoint phase")]
    Job(#[from] JobError),
    /// Unable to make progress while jobs remain [`Poll::Pending`].
    // TODO: MUST include useful information like job ids, debug labels, job constraint labels,
    // owner node etc.
    #[error("job fixpoint stalled by pending jobs")]
    Stalled,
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
    /// Deferred layout jobs.
    jobs: JobQueue<'id>,
    /// The currently used [`SceneMetrics`].
    scene_metrics: SceneMetrics,
    /// Size binds.
    size_binds: Vec<SizeBind<'id>>,
}

impl<'id> LayoutStore<'id> {
    /// Get an immutable reference to the encoded [`System`].
    ///
    /// [`System`]: expie_solver::System
    #[must_use = "getter"]
    pub fn system(&self) -> &[Constraint<LayoutVar<'id>, Float>] {
        &self.system
    }

    /// Seed take-origin coordinates of `nodes` to zero.
    pub(crate) fn seed_take_origins_zero(&mut self, nodes: impl IntoIterator<Item = NodeId<'id>>) {
        use expie_solver::{Seed, Var};
        for node in nodes {
            for var in LayoutVar::position_take(node) {
                let seed = Seed::authorative(Var(var), 0.);
                self.system.push(seed.into());
            }
        }
    }

    /// Drain known-axis events until the queue is quiet.
    ///
    /// # Returns
    /// - `true` if at least one event was drained.
    /// - `false` if there were no known events to drain.
    pub(crate) fn propagate_known(&mut self) -> bool {
        let mut progress = false;
        loop {
            let mut delta = false;
            for event in self.known.drain_events() {
                delta = true;
                progress = true;
                let key = KnownKey::from(event);
                for _listener in self.deps.listeners(key) {}
            }
            if !delta {
                break;
            }
        }
        progress
    }

    /// Copy concrete [`Seed`] values for [`ProtocolSlot::Take`] coords into the
    /// known table.
    /// TODO: Seeds for give/local slots are solver-only for now.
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
                // Look only for Take slots.
                let var = seed.target.key();
                let LayoutSlot::Protocol(ProtocolSlot::Take(slot)) = var.slot else {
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
    /// - [`KnownError`] when bootstrap seeds disagree on the same take slot.
    /// - [`JobError::Stalled`] when pending jobs remain but nothing progressed.
    pub(crate) fn run_deferred(
        &mut self,
        tolerance: Tolerance<Float>,
    ) -> Result<(), RunDeferredError> {
        Self::bootstrap_knowns_from_seeds(&self.system, &mut self.known, tolerance)?;
        loop {
            let known_progress = self.propagate_known();
            let queue: Vec<_> = self.jobs.drain().collect();

            let mut job_progress = false;
            let mut pending = vec![];
            for mut job in queue {
                match job.poll(&mut self.job_cx(job.id(), tolerance))? {
                    Poll::Ready(()) => job_progress = true,
                    Poll::Pending => pending.push(job),
                }
            }

            if pending.is_empty() {
                // No jobs left, finish with any knowns that jobs may have
                // resolved.
                while self.propagate_known() {}
                return Ok(());
            }

            self.jobs.extend_queued(pending);

            if !(known_progress || job_progress) {
                // Stall. Pending jobs remain but nothing moved.
                return Err(RunDeferredError::Stalled);
            }
        }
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
    /// Push a size bind onto the [`LayoutStore`].
    fn push_size_bind(&mut self, size_bind: SizeBind<'id>);
}

impl<'id, H, D, E> LayoutPass<'id> for PassCx<'id, '_, '_, H, D, E>
where
    H: Host,
    D: EffectDialect,
    <H as Host>::Store<'id>: AsMut<LayoutStore<'id>> + AsRef<LayoutStore<'id>>,
{
    fn push_constraint(&mut self, constraint: impl Into<Constraint<LayoutVar<'id>, Float>>) {
        let layout = self.store_mut().as_mut();
        let system = &mut layout.system;
        system.push(constraint.into());
    }

    fn extend_constraints(
        &mut self,
        constraints: impl IntoIterator<Item = impl Into<Constraint<LayoutVar<'id>, Float>>>,
    ) {
        let layout = self.store_mut().as_mut();
        let system = &mut layout.system;
        system.extend(constraints.into_iter().map(Into::into));
    }

    fn push_job<J: LayoutJob<'id>>(&mut self, job: J) {
        let layout = self.store_mut().as_mut();
        layout.jobs.push(job);
    }

    fn extend_jobs<J: LayoutJob<'id>>(&mut self, jobs: impl IntoIterator<Item = J>) {
        let layout = self.store_mut().as_mut();
        layout.jobs.extend(jobs);
    }

    fn scene_metrics(&self) -> SceneMetrics {
        self.store().as_ref().scene_metrics
    }

    fn push_size_bind(&mut self, size_bind: SizeBind<'id>) {
        let layout = self.store_mut().as_mut();
        layout.size_binds.push(size_bind);
    }
}

/// Deferred binding of a layout variable to a node-relative [`Length`].
///
/// [`Length`]: crate::primitive::Length
#[derive(Debug)]
pub struct SizeBind<'id> {
    /// Variable that receives the resolved length.
    pub sink: LayoutVar<'id>,
    /// Dependency that must become known before the sink can be seeded.
    pub pending: LengthPending<'id>,
}
