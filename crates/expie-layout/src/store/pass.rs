//! Contributing to the store during a pass.

use expie_elab::{EffectDialect, Host, NodeId, PassCx};
use expie_solver::Constraint;

use crate::{
    LayoutStore, LayoutVar, LocalSlot,
    primitive::{Float, unit::SceneMetrics},
    store::{LayoutJob, LengthBind, QueuedLengthBind, Rule, RuleSource, TermInfo},
};

/// Extension trait for [`PassCx`] for elaborating layout constraints.
pub trait LayoutPass<'id> {
    /// Declare to this pass that a node participates in layout.
    ///
    /// This identity informs other nodes during lowering that they should
    /// include this node's layout in their own layout calculations, if
    /// applicable.
    ///
    /// The description is used for explaining why a layout can't be solved.
    fn register_layout(&mut self, node: NodeId<'id>, info: TermInfo);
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
    /// Push a deferred layout job onto the queue.
    fn push_job<J: LayoutJob<'id>>(&mut self, job: J);
    /// Extend the queue with a collection of deferred layout jobs.
    fn extend_jobs<J: LayoutJob<'id>>(&mut self, jobs: impl IntoIterator<Item = J>);
    /// Get a copy of the currently used [`SceneMetrics`].
    fn scene_metrics(&self) -> SceneMetrics;
    /// Push a [`LengthBind`] onto the [`LayoutStore`].
    fn push_length_bind(&mut self, length_bind: LengthBind<'id>);
    /// Allocate a node-local layout variable for intermediate equations.
    fn alloc_local(&mut self, node: NodeId<'id>, hint: &'static str) -> LayoutVar<'id>;
    /// Set the source that following constraints, length binds and jobs are
    /// attributed to. Returns the previous source.
    ///
    /// Prefer [`Self::with_rule`], which restores the previous source.
    fn set_source(&mut self, source: Option<RuleSource<'id>>) -> Option<RuleSource<'id>>;
    /// Attribute everything added by `f` to a `rule` applied by `node`.
    ///
    /// The source is used for explaining why a layout can't be solved.
    /// A nested call takes precedence over the outer one.
    fn with_rule<T>(&mut self, node: NodeId<'id>, rule: Rule, f: impl FnOnce(&mut Self) -> T) -> T
    where
        Self: Sized,
    {
        let previous = self.set_source(Some(RuleSource { node, rule }));
        let result = f(self);
        self.set_source(previous);
        result
    }
}

/// Implement [`LayoutPass`] for [`LayoutStore`].
impl<'id> LayoutPass<'id> for LayoutStore<'id> {
    fn register_layout(&mut self, node: NodeId<'id>, info: TermInfo) {
        self.terms.insert(node, info);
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
        self.jobs.push(job, self.rules.current());
    }

    fn extend_jobs<J: LayoutJob<'id>>(&mut self, jobs: impl IntoIterator<Item = J>) {
        self.jobs.extend(jobs, self.rules.current());
    }

    fn scene_metrics(&self) -> SceneMetrics {
        self.scene_metrics
    }

    fn push_length_bind(&mut self, length_bind: LengthBind<'id>) {
        self.length_binds.push(QueuedLengthBind {
            bind: length_bind,
            source: self.rules.current(),
        });
    }

    fn alloc_local(&mut self, node: NodeId<'id>, hint: &'static str) -> LayoutVar<'id> {
        let slot = LocalSlot::new(self.locals.len());
        self.locals.push(hint);
        LayoutVar::new(node, slot)
    }

    fn set_source(&mut self, source: Option<RuleSource<'id>>) -> Option<RuleSource<'id>> {
        let previous = self.rules.current();
        self.rules.begin(self.system.len(), source);
        previous
    }
}

/// Forward [`LayoutPass`] calls to the contained [`LayoutStore`].
impl<'id, H, D, E> LayoutPass<'id> for PassCx<'id, '_, '_, H, D, E>
where
    H: Host,
    D: EffectDialect,
    <H as Host>::Store<'id>: AsMut<LayoutStore<'id>> + AsRef<LayoutStore<'id>>,
{
    fn register_layout(&mut self, node: NodeId<'id>, info: TermInfo) {
        self.store_mut().as_mut().register_layout(node, info);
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

    fn set_source(&mut self, source: Option<RuleSource<'id>>) -> Option<RuleSource<'id>> {
        self.store_mut().as_mut().set_source(source)
    }
}
