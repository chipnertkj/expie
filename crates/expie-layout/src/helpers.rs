//! Common operations for lowering layout terms.

use expie_elab::{Hierarchy, NodeId};
use expie_solver::{LinearEq, Seed, SeedProvenance};

use crate::{
    LayoutPass, LayoutVar, LengthBind,
    primitive::{AaEdges, AaSize, Aabb, Length},
};

mod hug;

pub use self::hug::{HugChildrenJob, hug_children};

/// Bind lengths for the take-aabb size of a given node.
pub fn bind_take_to_size<'id>(
    cx: &mut impl LayoutPass<'id>,
    node: NodeId<'id>,
    size: AaSize<impl Into<Length<'id>>>,
    provenance: SeedProvenance,
) {
    size.into_iter()
        .zip(LayoutVar::size_take(node))
        .for_each(|(length, sink)| {
            bind_length(cx, length.into(), sink, provenance);
        });
}

/// Bind a [`Length`] dependency to a [`LayoutVar`], if the [`Length`] is
/// dependent on another node, or seed it directly if it can be derived.
pub fn bind_length<'id>(
    cx: &mut impl LayoutPass<'id>,
    length: impl Into<Length<'id>>,
    sink: LayoutVar<'id>,
    provenance: SeedProvenance,
) {
    let result = length.into().to_layout(cx.scene_metrics());
    match result {
        Ok(length) => cx.push_constraint(Seed::new(sink, length.raw(), provenance)),
        Err(pending) => cx.push_length_bind(LengthBind {
            sink,
            pending,
            provenance,
        }),
    }
}

/// Calls [`bind_length`] for each [`Length`] and [`LayoutVar`] in `aabb` and
/// `sink`.
pub fn bind_aabb<'id>(
    cx: &mut impl LayoutPass<'id>,
    aabb: Aabb<impl Into<Length<'id>>>,
    sink: Aabb<LayoutVar<'id>>,
    provenance: SeedProvenance,
) {
    aabb.into_iter()
        .zip(sink)
        .for_each(|(length, sink)| bind_length(cx, length, sink, provenance));
}

/// Equality constraints which enforce that the take-aabb of a node equals its
/// give-aabb.
pub fn bind_give_to_take<'id>(cx: &mut impl LayoutPass<'id>, node: NodeId<'id>) {
    let pairs = LayoutVar::aabb_take(node).merge(LayoutVar::aabb_give(node), LinearEq::between);
    cx.extend_constraints(pairs);
}

/// Equality constraints which enforce that the origin of a node's children
/// equals the give-aabb position of the node.
pub fn pin_children_to_give<'id>(
    cx: &mut impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
) {
    let constraints = hierarchy.children_of(node).flat_map(move |c| {
        LayoutVar::position_give(node).merge(LayoutVar::position_take(c), LinearEq::between)
    });
    cx.extend_constraints(constraints);
}

/// Make `node`'s take AABB equal its parent's give AABB.
///
/// # Returns
/// - `false` (and no-ops) for hierarchy roots (caller must size roots another
///   way).
/// - `true` if the fill constraints were applied (if there is a parent).
pub fn fill_parent_give<'id>(
    cx: &mut impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
) -> bool {
    let Some(parent) = hierarchy.parent_of(node) else {
        return false;
    };
    let constraints =
        LayoutVar::aabb_take(node).merge(LayoutVar::aabb_give(parent), LinearEq::between);
    cx.extend_constraints(constraints);
    true
}

/// Bind `edges` and constrain `inner` as `outer` inset by those edges:
///
/// - `inner.origin = outer.origin + (left, top)`
/// - `outer.size = inner.size + (left + right, top + bottom)`
///
/// Locals for the edge lengths are allocated on the `owner` node.
pub fn inset_aabb<'id>(
    cx: &mut impl LayoutPass<'id>,
    owner: NodeId<'id>,
    outer: Aabb<LayoutVar<'id>>,
    inner: Aabb<LayoutVar<'id>>,
    edges: AaEdges<impl Into<Length<'id>>>,
    provenance: SeedProvenance,
) {
    // Allocate edge length variables.
    let edge_vars = AaEdges {
        left: "inset-left",
        right: "inset-right",
        top: "inset-top",
        bottom: "inset-bottom",
    }
    .map(|s| cx.alloc_local(owner, s));
    // Bind edge lengths as variables.
    edges.merge(edge_vars, |length, sink| {
        bind_length(cx, length, sink, provenance);
    });
    // Build constraints for each edge of the inner AABB.
    let AaEdges {
        left,
        right,
        top,
        bottom,
    } = edge_vars;
    cx.extend_constraints([
        LinearEq::eq_sum(inner.origin.horizontal, [outer.origin.horizontal, left]),
        LinearEq::eq_sum(inner.origin.vertical, [outer.origin.vertical, top]),
        LinearEq::eq_sum(outer.size.horizontal, [inner.size.horizontal, left, right]),
        LinearEq::eq_sum(outer.size.vertical, [inner.size.vertical, top, bottom]),
    ]);
}
