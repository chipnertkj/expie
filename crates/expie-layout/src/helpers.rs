//! Common operations for lowering layout terms.

use expie_elab::{Hierarchy, NodeId};
use expie_solver::{LinearEq, LinearEqTerm, Max, Seed, SeedProvenance};

use crate::{
    LayoutPass, LayoutVar, LengthBind, Rule, map_axes,
    primitive::{
        AAlign, AaEdges, AaOffset, AaSize, Aabb, Axis, Extent, Float, Length, LengthConvertError,
        aa_offset,
    },
};

mod hug;
mod linear;

pub use self::{
    hug::{HugChildrenJob, hug_children},
    linear::LinearPack,
};

/// Bind lengths for the take-aabb size of a given node.
pub fn bind_take_to_size<'id>(
    cx: &mut impl LayoutPass<'id>,
    node: NodeId<'id>,
    size: AaSize<impl Into<Length<'id>>>,
    provenance: SeedProvenance,
) {
    cx.with_rule(node, Rule::Size, |cx| {
        size.into_iter()
            .zip(LayoutVar::size_take(node))
            .for_each(|(length, sink)| {
                bind_length(cx, length.into(), sink, provenance);
            });
    });
}

/// Bind a [`Length`] dependency to a [`LayoutVar`], if the [`Length`] is
/// dependent on another node, or seed it directly if it can be derived.
///
/// [`Length::Infer`] leaves `sink` unbound so the remaining constraints can
/// determine it.
pub fn bind_length<'id>(
    cx: &mut impl LayoutPass<'id>,
    length: impl Into<Length<'id>>,
    sink: LayoutVar<'id>,
    provenance: SeedProvenance,
) {
    match length.into().to_layout(cx.scene_metrics()) {
        Ok(length) => cx.push_constraint(Seed::new(sink, length.raw(), provenance)),
        Err(LengthConvertError::Pending(pending)) => {
            let bind = LengthBind {
                sink,
                pending,
                provenance,
            };
            cx.push_length_bind(bind);
        }
        Err(LengthConvertError::Infer) => {}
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
    cx.with_rule(node, Rule::Give, |cx| cx.extend_constraints(pairs));
}

/// Equality constraints which enforce that the origin of a node's layout
/// children equals the give-aabb position of the node.
pub fn pin_children_to_give<'id>(
    cx: &mut impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
) {
    for child in hierarchy.children_of(node) {
        if !cx.is_layout(child) {
            continue;
        }
        let constraints = LayoutVar::position_give(node)
            .merge(LayoutVar::position_take(child), LinearEq::between);
        cx.with_rule(node, Rule::Pin, |cx| cx.extend_constraints(constraints));
    }
}

/// Parent of `node`, if it participates in layout.
fn layout_parent<'id>(
    cx: &impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
) -> Option<NodeId<'id>> {
    let parent = hierarchy.parent_of(node)?;
    cx.is_layout(parent).then_some(parent)
}

/// Make `node`'s take AABB equal its parent's give AABB.
///
/// # Returns
/// - `false` (and no-ops) for hierarchy roots and non-layout parents. Caller
///   must size roots another way.
/// - `true` if the fill constraints were applied (if there is a parent).
pub fn fill_parent_give<'id>(
    cx: &mut impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
) -> bool {
    let Some(parent) = layout_parent(cx, hierarchy, node) else {
        return false;
    };
    let constraints =
        LayoutVar::aabb_take(node).merge(LayoutVar::aabb_give(parent), LinearEq::between);
    cx.with_rule(node, Rule::Fill, |cx| cx.extend_constraints(constraints));
    true
}

/// Make `node`'s take size equal its parent's give size along `axis`.
///
/// See [`fill_parent_give`] for the returned value.
pub fn fill_parent_give_along<'id>(
    cx: &mut impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
    axis: Axis,
) -> bool {
    let Some(parent) = layout_parent(cx, hierarchy, node) else {
        return false;
    };
    let constraint = LinearEq::between(take_size_along(node, axis), give_size_along(parent, axis));
    cx.with_rule(node, Rule::Fill, |cx| cx.push_constraint(constraint));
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
    cx.with_rule(owner, Rule::Inset, |cx| {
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
            LinearEq::eq_sum(inner.origin.x, [outer.origin.x, left]),
            LinearEq::eq_sum(inner.origin.y, [outer.origin.y, top]),
            LinearEq::eq_sum(outer.size.width, [inner.size.width, left, right]),
            LinearEq::eq_sum(outer.size.height, [inner.size.height, top, bottom]),
        ]);
    });
}

/// Bind `offset` on `node` and constrain each layout child's take-AABB
/// `target` anchor to `node`'s give-AABB `origin` anchor plus `offset`.
///
/// Locals for the offset lengths are allocated on `node`.
pub fn align_children<'id>(
    cx: &mut impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
    origin: AAlign,
    target: AAlign,
    offset: AaOffset<impl Into<Length<'id>>>,
    provenance: SeedProvenance,
) {
    let offset_vars = aa_offset("align-xoffset", "align-yoffset").map(|s| cx.alloc_local(node, s));
    cx.with_rule(node, Rule::Align, |cx| {
        offset.merge(offset_vars, |length, sink| {
            bind_length(cx, length, sink, provenance);
        });
        for child in hierarchy.children_of(node) {
            if !cx.is_layout(child) {
                continue;
            }
            let constraints = child_align(node, child, origin, target, offset_vars);
            cx.extend_constraints(constraints);
        }
    });
}

/// Equality constraints which place `child_id` by matching its take-AABB
/// `target` anchor to the give-AABB `origin` anchor of `node_id`, plus
/// `offset`.
///
/// For each axis:
///
/// `child.start + target * child.length`
/// ...equals:
///
/// `= parent.start + origin * parent.length + offset`
#[must_use = "constructor"]
pub fn child_align<'id>(
    node_id: NodeId<'id>,
    child_id: NodeId<'id>,
    origin: AAlign,
    target: AAlign,
    offset: AaOffset<LayoutVar<'id>>,
) -> impl IntoIterator<Item = LinearEq<LayoutVar<'id>, Float>> {
    map_axes!({
        parent = LayoutVar::aabb_give(node_id).extents(),
        child = LayoutVar::aabb_take(child_id).extents(),
        target = target.coeff(),
        origin = origin.coeff(),
        offset = offset.into_axes()
    } => {
        LinearEq::zero_with([
            LinearEqTerm::new(child.start),
            LinearEqTerm::scaled(child.length, target),
            -LinearEqTerm::new(parent.start),
            -LinearEqTerm::scaled(parent.length, origin),
            -LinearEqTerm::new(offset),
        ])
    })
}

/// Give-AABB size variable of `node` along `axis`.
#[must_use = "constructor"]
pub fn give_size_along(node: NodeId<'_>, axis: Axis) -> LayoutVar<'_> {
    axis.of(LayoutVar::size_give(node).into_axes())
}

/// Take-AABB size variable of `node` along `axis`.
#[must_use = "constructor"]
pub fn take_size_along(node: NodeId<'_>, axis: Axis) -> LayoutVar<'_> {
    axis.of(LayoutVar::size_take(node).into_axes())
}

/// Constrain the maximum take-AABB length of the layout children along `axis`.
///
/// Returns the child's size directly for a single layout child and [`None`]
/// when no child participates in layout.
#[must_use = "use the resulting size variable"]
pub fn max_child_take_size<'id>(
    cx: &mut impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
    axis: Axis,
) -> Option<LayoutVar<'id>> {
    let mut children = hierarchy.children_of(node);
    let first = children.find(|&child| cx.is_layout(child))?;
    let mut largest = take_size_along(first, axis);
    for child in children {
        if cx.is_layout(child) {
            let next = cx.alloc_local(node, "max-child-take-size");
            cx.push_constraint(Max::new(next, largest, take_size_along(child, axis)));
            largest = next;
        }
    }
    Some(largest)
}

/// Give-AABB extent of `node` along `axis`.
#[must_use = "constructor"]
pub fn give_extent(node: NodeId<'_>, axis: Axis) -> Extent<LayoutVar<'_>> {
    axis.of(LayoutVar::aabb_give(node).extents())
}

/// Take-AABB extent of `node` along `axis`.
#[must_use = "constructor"]
pub fn take_extent(node: NodeId<'_>, axis: Axis) -> Extent<LayoutVar<'_>> {
    axis.of(LayoutVar::aabb_take(node).extents())
}
