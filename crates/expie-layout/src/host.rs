//! Layout [`Host`] implementation.

use std::collections::HashMap;

use expie_elab::{EffectDialect, Effects, Hierarchy, Host, NodeId};
use expie_solver::{Solution, System as _, Tolerance};

use crate::{
    Float, LayoutSlot, LayoutVar, ProtocolSlot,
    geom::{Aabb, Layout},
    store::LayoutStore,
};

/// The layout [`Host`] is responsible for collecting information about layout
/// [`Term`]s and computing an [`Aabb`] for each node that wishes to contribute.
///
/// [`Term`]: expie_elab::Term
/// [`Aabb`]: crate::geom::Aabb
///
/// Layout is opt-in. Nodes that do not register with the [`LayoutStore`] will
/// not be included in the output [`Layout`].
///
/// [`Layout`]: crate::geom::Layout
#[derive(Debug, Clone, Copy)]
pub struct LayoutHost {
    /// Floating-point tolerance for the solver used to compute the [`Layout`].
    ///
    /// [`Layout`]: crate::geom::Layout
    pub tolerance: Tolerance<Float>,
}

impl Host for LayoutHost {
    type Store<'id> = LayoutStore<'id>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = Result<Layout<'id, Float>, NodeId<'id>>;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        LayoutStore::default()
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        _hierarchy: Hierarchy<'id>,
        mut store: Self::Store<'id>,
        _effects: Effects<'id, D, E>,
    ) -> Self::Output<'id, D, E>
where {
        store
            .propagate_known(self.tolerance)
            .map_err(|err| err.node)?;
        store.run_deferred();
        let solution = store.system().solve(self.tolerance).expect("solved layout");
        decode_solution(solution)
            .into_iter()
            .map(|(node, aabb)| aabb.transpose().map(|aabb| (node, aabb)).ok_or(node))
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
