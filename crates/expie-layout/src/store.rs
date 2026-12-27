//! State accumulation for the layout [`Pass`].
//!
//! [`Pass`]: expie_elab::Pass

use std::collections::HashSet;

use expie_elab::NodeId;
use expie_solver::{Constraint, SeedProvenance};

use crate::{
    LayoutVar,
    job::JobQueue,
    primitive::{Float, LengthPending, unit::SceneMetrics},
};

mod evaluation;
mod pass;
mod session;
mod solve;

pub(crate) use self::session::LayoutSession;
pub use self::{
    pass::LayoutPass,
    solve::{ResolveLengthError, RunDeferredError},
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
    /// Deferred layout jobs to poll.
    jobs: JobQueue<'id>,
    /// The currently used [`SceneMetrics`].
    scene_metrics: SceneMetrics,
    /// Recorded length binds to resolve.
    length_binds: Vec<LengthBind<'id>>,
    /// Human-readable diagnostic hint of each local variable. The identity of a
    /// [`LocalSlot`] is the index of the hint.
    ///
    /// [`LocalSlot`]: crate::LocalSlot
    // PERF: Hints are not stored in `LocalSlot`, because every constraint
    // contains copies of its variables. A hint in each copy would make all
    // constraints larger.
    local_hints: Vec<&'static str>,
    /// Layout participation declarations.
    participation: HashSet<NodeId<'id>>,
}

impl<'id> LayoutStore<'id> {
    /// Whether `node` declared layout participation.
    #[must_use = "participation check"]
    pub fn is_layout(&self, node: NodeId<'id>) -> bool {
        self.participation.contains(&node)
    }

    /// Iterate over the nodes that declared layout participation, in arbitrary
    /// order.
    pub(crate) fn layout_nodes(&self) -> impl Iterator<Item = NodeId<'id>> {
        self.participation.iter().copied()
    }
}

/// Deferred binding of a layout variable to a node-relative [`Length`].
///
/// [`Length`]: crate::primitive::Length
#[derive(Debug)]
pub struct LengthBind<'id> {
    /// Variable that receives the resolved length.
    pub target: LayoutVar<'id>,
    /// Dependency that must become known before the target can be seeded.
    pub pending: LengthPending<'id>,
    /// Provenance of the seed once the pending length is resolved.
    pub provenance: SeedProvenance,
}
