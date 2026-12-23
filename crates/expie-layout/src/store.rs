//! State accumulation for the layout [`Pass`].
//!
//! [`Pass`]: expie_elab::Pass

use std::task::Poll;

use expie_elab::{EffectDialect, Hierarchy, Host, NodeId, PassCx};
use expie_solver::{Constraint, Seed, SeedProvenance, Tolerance};

use crate::{
    LayoutSlot, LayoutVar, LocalSlot,
    error::{LayoutError, LengthErrorKind},
    primitive::{Aabb, Float, Layout, LayoutNode, LengthPending, unit::SceneMetrics},
};

mod deps;
mod info;
mod job;
mod report;
mod rule;
mod session;

use self::{
    deps::{KnownDeps, KnownKey},
    info::TermTable,
    job::JobQueue,
    rule::RuleSpans,
    session::LayoutSession,
};
pub use self::{
    info::{Sizing, TermInfo},
    job::{JobCx, JobError, LayoutJob},
    rule::{Rule, RuleSource},
};

/// Mutable state for the layout [`Pass`].
///
/// [`Pass`]: expie_elab::Pass
///
/// During a pass, layout [`Term`]s contribute information to the pass's state,
/// which is used by [`LayoutHost`] to compute the final node [`Layout`].
///
/// [`Term`]: expie_elab::Term
/// [`LayoutHost`]: crate::host::LayoutHost
/// [`Layout`]: crate::primitive::Layout
#[derive(Debug, Default)]
pub struct LayoutStore<'id> {
    /// A collection of constraints encoding a [`System`].
    ///
    /// [`System`]: expie_solver::System
    system: Vec<Constraint<LayoutVar<'id>, Float>>,
    /// Dependency registry for known propagation.
    deps: KnownDeps<'id>,
    /// Deferred layout jobs to poll.
    jobs: JobQueue<'id>,
    /// The currently used [`SceneMetrics`].
    scene_metrics: SceneMetrics,
    /// Recorded length binds to resolve.
    length_binds: Vec<QueuedLengthBind<'id>>,
    /// Rules that the constraints in [`Self::system`] originate from.
    rules: RuleSpans<'id>,
    /// Name of each allocated [`LocalSlot`], by identity.
    ///
    /// [`LocalSlot`]: crate::LocalSlot
    locals: Vec<&'static str>,
    /// Descriptions of nodes that declared layout participation.
    terms: TermTable<'id>,
}

impl<'id> LayoutStore<'id> {
    /// Create an empty store which converts lengths using `scene_metrics`.
    #[must_use = "constructor"]
    pub fn new(scene_metrics: SceneMetrics) -> Self {
        Self {
            scene_metrics,
            ..Self::default()
        }
    }

    /// Get an immutable reference to the encoded [`System`].
    ///
    /// [`System`]: expie_solver::System
    #[must_use = "getter"]
    pub fn system(&self) -> &[Constraint<LayoutVar<'id>, Float>] {
        &self.system
    }

    /// Whether `node` declared layout participation.
    #[must_use = "participation check"]
    pub fn is_layout(&self, node: NodeId<'id>) -> bool {
        self.terms.get(node).is_some()
    }

    /// Solve the accumulated constraints into a [`Layout`].
    ///
    /// Roots of the hierarchy that participate in layout are placed at the
    /// origin.
    ///
    /// Hosts that embed a [`LayoutStore`] in their own store should call this
    /// from [`Host::finalize_pass`]. See [`LayoutHost`] for an example.
    ///
    /// [`LayoutHost`]: crate::LayoutHost
    ///
    /// # Errors
    /// See [`LayoutError`] for all of the reasons why a layout can't be solved.
    pub fn solve(
        mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
    ) -> Result<Layout<'id, Float>, LayoutError> {
        for root in hierarchy.roots() {
            if self.is_layout(root) {
                self.seed_take_origins_zero([root]);
            }
        }
        let mut session = self.run_deferred(hierarchy, tolerance)?;
        self.decode(&session)
            .ok_or_else(|| self.unresolved(hierarchy, tolerance, &mut session))
    }

    /// Seed take-origin coordinates of `nodes` to zero.
    fn seed_take_origins_zero(&mut self, nodes: impl IntoIterator<Item = NodeId<'id>>) {
        for node in nodes {
            self.with_rule(node, Rule::Root, |store| {
                let origin = LayoutVar::position_take(node);
                store.extend_constraints(origin.map(|var| Seed::authorative(var, 0.)));
            });
        }
    }

    /// Propagate `session`, explaining any conflicts.
    ///
    /// # Errors
    /// - [`LayoutError::Conflict`] or [`LayoutError::Cycle`] when constraints
    ///   contradict each other.
    fn propagate(
        &self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut LayoutSession<'id>,
    ) -> Result<(), LayoutError> {
        session
            .propagate(tolerance)
            .map_err(|error| self.explain_solve(hierarchy, session, &error))
    }

    /// Run a fixpoint loop that grows `session` from pending [`LengthBind`]s.
    ///
    /// Each round:
    /// - drains newly bound variables of `session` for dependency listeners;
    /// - resolves length binds whose pending slots are already known, seeding
    ///   their sinks into `session`;
    /// - propagates `session`.
    ///
    /// The loop continues while a round resolves at least one length bind.
    ///
    /// # Returns
    /// - `true` if at least one length bind was resolved.
    /// - `false` if every remaining bind still awaits a known pending slot.
    ///
    /// # Errors
    /// - From [`Self::resolve_length_binds`].
    /// - [`LayoutError::Conflict`] when session propagation fails.
    fn propagate_known(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut LayoutSession<'id>,
    ) -> Result<bool, LayoutError> {
        let mut progressed = false;
        loop {
            for var in session.drain_newly_bound() {
                let LayoutSlot::Protocol(slot) = var.slot else {
                    continue;
                };
                let key = KnownKey {
                    node: var.node,
                    slot,
                };
                for _listener in self.deps.listeners(key) {
                    // TODO: wake JobIds in deps.listeners(key) once the job
                    // queue tracks ready vs sleeping.
                    // Until then run_deferred polls all jobs.
                }
            }
            if !self.resolve_length_binds(hierarchy, tolerance, session)? {
                break;
            }
            self.propagate(hierarchy, tolerance, session)?;
            progressed = true;
        }
        Ok(progressed)
    }

    /// Seed a [`LayoutSession`] from the stored system and run it to a deferred
    /// fixpoint, then return the session.
    ///
    /// Starts by propagating the session. Each later round:
    /// - runs [`Self::propagate_known`]
    /// - polls every queued job once ([`Poll::Ready`] jobs are dropped,
    ///   [`Poll::Pending`] jobs stay queued)
    ///
    /// Stops when the job queue is empty, or when a round leaves pending jobs
    /// with no known or job progress.
    ///
    /// # Errors
    /// - [`LayoutError::Conflict`] when seeds or constraints contradict each
    ///   other.
    /// - [`LayoutError::Length`]:
    ///     - [`LengthErrorKind::UnknownNode`] when a bind's marker has no
    ///       marked node.
    ///     - [`LengthErrorKind::NotLayout`] when a bind's marker resolves to a
    ///       node that does not participate in layout.
    /// - [`LayoutError::Unresolved`] or [`LayoutError::Cycle`] when pending
    ///   jobs remain but nothing progressed.
    fn run_deferred(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
    ) -> Result<LayoutSession<'id>, LayoutError> {
        let mut session = LayoutSession::new(std::mem::take(&mut self.system), tolerance)
            .map_err(|error| self.explain_seed(error))?;
        self.propagate(hierarchy, tolerance, &mut session)?;
        loop {
            let known_progress = self.propagate_known(hierarchy, tolerance, &mut session)?;
            let queue: Vec<_> = self.jobs.drain().collect();
            // Poll jobs while tracking delta.
            let mut job_progress = false;
            let mut pending = vec![];
            for mut job in queue {
                self.rules.begin(session.next_eq_index(), job.source());
                let mut cx = self.job_cx(job.id(), tolerance, hierarchy, &mut session);
                let poll = job.poll(&mut cx);
                match poll.map_err(|error| self.explain_job(error, job.source()))? {
                    Poll::Ready(()) => job_progress = true,
                    Poll::Pending => pending.push(job),
                }
            }
            // Jobs may have pushed seeds.
            // Propagate them before the next length-bind round.
            if job_progress {
                self.propagate(hierarchy, tolerance, &mut session)?;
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
                return Err(self.unresolved(hierarchy, tolerance, &mut session));
            }
        }
    }

    /// Read the solved geometry of every layout node.
    ///
    /// Returns [`None`] if any variable was left undetermined.
    fn decode(&self, session: &LayoutSession<'id>) -> Option<Layout<'id, Float>> {
        session.classify().ok()?;
        let solved = |aabb: Aabb<_>| aabb.map(|var| session.get(&var).copied()).transpose();
        self.terms
            .nodes()
            .map(|node| {
                let take = solved(LayoutVar::aabb_take(node))?;
                let give = solved(LayoutVar::aabb_give(node));
                Some(LayoutNode { node, take, give })
            })
            .collect()
    }

    /// Explain why `session` can't determine every variable.
    fn unresolved(
        &self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut LayoutSession<'id>,
    ) -> LayoutError {
        match session.unmerge(tolerance) {
            Ok(()) => self.explain_unresolved(hierarchy, session),
            Err(error) => self.explain_solve(hierarchy, session, &error),
        }
    }

    /// Apply [`LengthBind`]s where we already know the pending coordinate.
    ///
    /// For each length bind:
    /// 1. Read pending target -> slot from the session.
    /// 2. If the coordinate exists, seed the sink with the computed value.
    ///
    /// Unresolved binds are skipped.
    /// Resolved entries are removed from [`Self::length_binds`].
    ///
    /// # Returns
    /// - `true` if at least one bind was resolved.
    /// - `false` if all binds were skipped.
    ///
    /// # Errors
    /// - [`LengthErrorKind::UnknownNode`] when a marker has no marked node.
    /// - [`LengthErrorKind::NotLayout`] when a marker resolves to a node that
    ///   does not participate in layout.
    /// - [`LayoutError::Conflict`] when `session.push_seed` conflicts.
    fn resolve_length_binds(
        &mut self,
        hierarchy: &Hierarchy<'id>,
        tolerance: Tolerance<Float>,
        session: &mut LayoutSession<'id>,
    ) -> Result<bool, LayoutError> {
        let mut progress = false;
        // Incremented only when impossible to resolve.
        let mut skipped = 0;
        // Iterate until we skip all unresolvable.
        while skipped < self.length_binds.len() {
            // This is the next unskipped bind.
            let QueuedLengthBind { bind, source } = &self.length_binds[skipped];
            let LengthBind {
                sink,
                pending: LengthPending(pending),
                provenance,
            } = bind;
            let Some(target) = hierarchy.marked_node(pending.target) else {
                return Err(self
                    .explain_length(LengthErrorKind::UnknownNode, *source)
                    .into());
            };
            // Protocol lengths read take/give slots from layout nodes.
            if !self.is_layout(target) {
                return Err(self
                    .explain_length(LengthErrorKind::NotLayout, *source)
                    .into());
            }
            // Get known value or skip if not known.
            let Some(known) = session.get(&LayoutVar::new(target, pending.slot)) else {
                skipped += 1;
                continue; // Not known.
            };
            // Compute the seed value using the known coordinate.
            let value = known * pending.coeff;
            let sink = *sink;
            // Push a new seed into the progressive session.
            self.rules.begin(session.next_eq_index(), *source);
            let seed = Seed::new(sink, value, *provenance);
            session
                .push_seed(seed, tolerance)
                .map_err(|error| self.explain_solve(hierarchy, session, &error))?;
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

/// A [`LengthBind`] awaiting its dependency.
#[derive(Debug)]
struct QueuedLengthBind<'id> {
    /// The length bind to resolve.
    bind: LengthBind<'id>,
    /// The rule that the length bind originates from.
    source: Option<RuleSource<'id>>,
}
