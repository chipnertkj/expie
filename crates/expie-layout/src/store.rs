//! State accumulation for the layout [`Pass`].
//!
//! [`Pass`]: expie_elab::Pass

use expie_elab::NodeId;
use expie_solver::{Constraint, SeedProvenance};

use crate::{
    LayoutVar,
    primitive::{Float, LengthPending, unit::SceneMetrics},
};

mod info;
mod job;
mod pass;
mod report;
mod rule;
mod session;
mod solve;

use self::{info::TermTable, job::JobQueue, rule::RuleSpans, session::LayoutSession};
pub use self::{
    info::{Sizing, TermInfo},
    job::{JobCx, JobError, LayoutJob},
    pass::LayoutPass,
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
