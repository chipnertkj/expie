//! Layout [`Host`] implementation.

use std::collections::HashMap;

use delegate_match::delegate_match;
use expie_elab::{EffectDialect, Host, NodeId};
use expie_solver::{Constraint, Seed, Solution, System as _, Tolerance, Var};

use crate::{
    Float,
    geom::{self, AaOffset, AaSize, Aabb},
    pass::{KnownLength, LayoutStore},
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
    type Output<'id, D: EffectDialect + 'id, E: 'id> =
        Result<geom::Layout<'id, Float>, NodeId<'id>>;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        LayoutStore::default()
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        _hierarchy: expie_elab::Hierarchy<'id>,
        store: Self::Store<'id>,
        _effects: expie_elab::Effects<'id, D, E>,
    ) -> Self::Output<'id, D, E>
where {
        let system = known_to_constraints(store).collect::<Vec<_>>();
        let solution = system.solve(self.tolerance).expect("solved layout");
        decode_solution(solution)
            .into_iter()
            .map(|(node, aabb)| aabb.transpose().map(|aabb| (node, aabb)).ok_or(node))
            .collect::<Result<HashMap<_, _>, _>>()
            .map(Into::into)
    }
}

/// A [`System`] variable kind representable in the layout engine.
#[derive(Debug, Clone, Copy, PartialEq, Hash, Eq, PartialOrd, Ord, derive_more::From)]
enum LayoutSlot {
    /// A slot defined by the layout protocol.
    Protocol(ProtocolSlot),
}

/// A layout protocol defined slot representing a solver variable kind relevant
/// to the layout engine.
#[derive(Debug, Clone, Copy, PartialEq, Hash, Eq, PartialOrd, Ord)]
enum ProtocolSlot {
    /// The horizontal position of the node's bounding box.
    AabbHpos,
    /// The vertical position of the node's bounding box.
    AabbVpos,
    /// The horizontal size of the node's bounding box.
    AabbHsize,
    /// The vertical size of the node's bounding box.
    AabbVsize,
}

/// A layout variable uniquely identifying a value to be evaluated in a
/// [`System`].
///
/// [`System`]: expie_solver::System
#[derive(Debug, Clone, Copy, PartialEq, Hash, Eq, PartialOrd, Ord)]
struct LayoutVar<'id> {
    /// The node that the variable describes.
    node: NodeId<'id>,
    /// The slot that this variable refers to.
    slot: LayoutSlot,
}

impl<'id> LayoutVar<'id> {
    /// Create a new layout variable for a given node and slot.
    fn new(node: NodeId<'id>, slot: impl Into<LayoutSlot>) -> Self {
        Self {
            node,
            slot: slot.into(),
        }
    }

    /// Get an [`AaOffset`] with the layout variables of a nodes position.
    fn position(node: NodeId<'id>) -> AaOffset<Self> {
        AaOffset {
            horizontal: Self::new(node, ProtocolSlot::AabbHpos),
            vertical: Self::new(node, ProtocolSlot::AabbVpos),
        }
    }

    /// Get an [`AaSize`] with the layout variables of a nodes size.
    fn size(node: NodeId<'id>) -> AaSize<Self> {
        AaSize {
            horizontal: Self::new(node, ProtocolSlot::AabbHsize),
            vertical: Self::new(node, ProtocolSlot::AabbVsize),
        }
    }

    /// Get an [`Aabb`] with the layout variables of a nodes bounding box.
    fn aabb(node: NodeId<'id>) -> Aabb<Self> {
        let origin = Self::position(node);
        let size = Self::size(node);
        Aabb { origin, size }
    }
}

/// Convert recorded knowns for layout node bounding boxes into [`Seed`]
/// constraints for the [`System`].
///
/// [`System`]: expie_solver::System
fn known_to_constraints<'id>(
    known: impl IntoIterator<Item = (NodeId<'id>, Aabb<Option<KnownLength>>)>,
) -> impl Iterator<Item = Constraint<LayoutVar<'id>, Float>> {
    known.into_iter().flat_map(|(node, known)| {
        LayoutVar::aabb(node)
            .merge(known, |target, known| {
                known.map(|KnownLength { value, provenance }| {
                    Seed {
                        target: Var(target),
                        value,
                        provenance,
                    }
                    .constraint()
                })
            })
            .into_iter()
            .flatten()
    })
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
        let aabb: &mut Aabb<_> = layout.entry(var.node).or_default();
        if let LayoutSlot::Protocol(slot) = var.slot {
            let slot = delegate_match!(match slot {
                ProtocolSlot::{
                    AabbHpos: origin.horizontal,
                    AabbVpos: origin.vertical,
                    AabbHsize: size.horizontal,
                    AabbVsize: size.vertical,
                } => &mut aabb.$assoc_ts,
            });
            *slot = Some(value);
        }
    }
    layout
}
