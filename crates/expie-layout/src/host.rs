//! Layout [`Host`] implementation.

use std::collections::HashMap;

use expie_elab::{EffectDialect, Effects, ErasedNodeId, Hierarchy, Host};
use expie_solver::{Tolerance, error::ClassifyError};

use crate::{
    ErasedLayoutVar, LayoutStore, LayoutVar,
    error::RunDeferredError,
    primitive::{Float, Layout},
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
#[error("unable to solve layout")]
pub enum LayoutError {
    /// Deferred known/job fixpoint failed.
    #[error("during deferred phase")]
    Deferred(#[from] RunDeferredError),
    /// Classification found undetermined layout variables.
    #[error("layout left undetermined variables")]
    Classify(#[from] ClassifyError<ErasedLayoutVar>),
    /// Decoding the solution failed.
    #[error("during decode phase")]
    Decode(#[from] DecodeError),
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
        store
            .layout_nodes()
            .map(|node| {
                let aabb = LayoutVar::aabb_take(node).map(|var| session.value(&var).copied());
                aabb.transpose().map(|aabb| (node, aabb)).ok_or_else(|| {
                    let node = node.erased();
                    DecodeError { node }.into()
                })
            })
            .collect::<Result<HashMap<_, _>, _>>()
            .map(Into::into)
    }
}
