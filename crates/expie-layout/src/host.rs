//! Layout [`Host`] implementation.

use std::collections::HashMap;

use expie_elab::{EffectDialect, Effects, ErasedNodeId, Hierarchy, Host, NodeId};
use expie_solver::{Solution, Tolerance, error::ClassifyError};

use crate::{
    ErasedLayoutVar, LayoutSlot, LayoutStore, LayoutVar, ProtocolSlot,
    error::{ConflictError, JobError, ResolveLengthError},
    primitive::{Aabb, Float, Layout},
    var::EraseLayoutKeys,
};

/// Error that may occur when decoding a layout solution.
#[derive(Debug, Clone, Copy, thiserror::Error)]
#[error("incomplete take AABB for node `{node}`")]
pub struct DecodeError {
    /// The node whose layout could not be decoded.
    node: ErasedNodeId,
}

/// Error that may occur when solving a layout via
/// [`LayoutHost::finalize_pass`].
#[derive(Debug, Clone, thiserror::Error)]
pub enum LayoutError {
    /// Rules of the layout contradict each other.
    #[error(transparent)]
    Conflict(#[from] ConflictError),
    /// Unable to resolve length binds.
    #[error("unable to resolve length binds")]
    Length(#[from] ResolveLengthError),
    /// A deferred layout job failed while polling.
    #[error("deferred layout job failed: {_0}")]
    Job(String),
    /// Unable to make progress while jobs remain [`Poll::Pending`].
    ///
    /// [`Poll::Pending`]: std::task::Poll::Pending
    #[error("job fixpoint stalled by pending jobs")]
    Stalled,
    /// Classification found undetermined layout variables.
    #[error("layout left undetermined variables")]
    Classify(#[from] ClassifyError<ErasedLayoutVar>),
    /// Decoding the solution failed.
    #[error("during decode phase")]
    Decode(#[from] DecodeError),
}

impl From<JobError> for LayoutError {
    fn from(error: JobError) -> Self {
        match error {
            JobError::Conflict(conflict) => conflict.into(),
            JobError::Custom(message) => Self::Job(message),
        }
    }
}

/// The layout [`Host`] is responsible for collecting information about layout
/// [`Term`]s and computing an [`Aabb`] for each node that wishes to contribute.
///
/// [`Term`]: expie_elab::Term
/// [`Aabb`]: crate::primitive::Aabb
///
/// Layout is opt-in. Nodes that do not register with the [`LayoutStore`] will
/// not be included in the output [`Layout`].
///
/// [`Layout`]: crate::primitive::Layout
#[derive(Debug, Clone, Copy, Default)]
pub struct LayoutHost {
    /// Floating-point tolerance for the solver used to compute the [`Layout`].
    ///
    /// [`Layout`]: crate::primitive::Layout
    pub tolerance: Tolerance<Float>,
}

impl Host for LayoutHost {
    type Store<'id> = LayoutStore<'id>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = Result<Layout<'id, Float>, LayoutError>;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        LayoutStore::default()
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        hierarchy: Hierarchy<'id>,
        mut store: Self::Store<'id>,
        _effects: Effects<'id, D, E>,
    ) -> Self::Output<'id, D, E>
where {
        // Seed take origins for hierarchy roots that participate in layout.
        for root in hierarchy.roots() {
            if store.is_layout(root) {
                store.seed_take_origins_zero([root]);
            }
        }
        let session = store.run_deferred(&hierarchy, self.tolerance)?;
        session.classify().map_err(EraseLayoutKeys::erased)?;
        let solution = session.finish();
        decode_solution(solution)
            .into_iter()
            .map(|(node, aabb)| {
                aabb.transpose().map(|aabb| (node, aabb)).ok_or_else(|| {
                    let node = node.erased();
                    DecodeError { node }.into()
                })
            })
            .collect::<Result<HashMap<_, _>, _>>()
            .map(Into::into)
    }
}

/// Convert a [`Solution`] for layout variables into a [`HashMap`] of node IDs
/// to [`Aabb`]s with optional known values.
///
/// [`None`] fields are protocol slots that were never mentioned by the system.
fn decode_solution(
    solution: Solution<LayoutVar<'_>, Float>,
) -> HashMap<NodeId<'_>, Aabb<Option<Float>>> {
    let mut layout = HashMap::<_, _>::new();
    for (var, value) in solution {
        // Initialize and/or retrieve the Aabb for the associated node.
        let aabb: &mut Aabb<_> = layout.entry(var.node).or_default();
        // If the slot for this variable is a Take slot, map it to the
        // appropriate coordinate in the Aabb.
        if let LayoutSlot::Protocol(ProtocolSlot::Take(aabb_slot)) = var.slot {
            *aabb_slot.coord_mut(aabb) = Some(value);
        }
    }
    // The remaining coords for mentioned nodes will remain None.
    layout
}
