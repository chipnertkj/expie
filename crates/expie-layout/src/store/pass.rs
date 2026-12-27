//! Interface for layout elaboration.

use expie_elab::{EffectDialect, Host, NodeId, PassCx};
use expie_solver::Constraint;

use crate::{
    LayoutStore, LayoutVar, LengthBind, LocalSlot,
    job::LayoutJob,
    primitive::{Float, unit::SceneMetrics},
};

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
    ///
    /// [`JobQueue`]: crate::job::JobQueue
    fn push_job<J: LayoutJob<'id>>(&mut self, job: J);
    /// Extend the [`JobQueue`] with a collection of deferred layout jobs.
    ///
    /// [`JobQueue`]: crate::job::JobQueue
    fn extend_jobs<J: LayoutJob<'id>>(&mut self, jobs: impl IntoIterator<Item = J>);
    /// Get a copy of the currently used [`SceneMetrics`].
    fn scene_metrics(&self) -> SceneMetrics;
    /// Push a [`LengthBind`] onto the [`LayoutStore`].
    fn push_length_bind(&mut self, length_bind: LengthBind<'id>);
    /// Allocate a node-local layout variable for intermediate equations.
    ///
    /// # Panics
    /// If the number of local variables exceeds [`u32::MAX`].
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
        let identity = u32::try_from(self.local_hints.len())
            .expect("number of local variables exceeds `u32::MAX`");
        self.local_hints.push(hint);
        LayoutVar::new(node, LocalSlot::new(identity))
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
