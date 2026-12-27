//! Common operations for lowering layout terms.

use expie_elab::{Hierarchy, NodeId, primitive::ArityOrTarget};
use expie_solver::{LinearEq, LinearEqTerm, Max, Seed, SeedProvenance};

use crate::{
    LayoutPass, LayoutVar, LengthBind, map_axes,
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

/// Return an iterator over the layout children of `node`.
///
/// Borrows both `cx` and `hierarchy`.
/// Consider other helpers if you need access to either during iteration!
pub fn layout_children<'id>(
    cx: &impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
) -> impl Iterator<Item = NodeId<'id>> {
    hierarchy.children_of(node).filter(|&c| cx.is_layout(c))
}

/// Figure out how many children we're working with.
///
/// If there is only one child, return it in the result.
/// Otherwise, return the detected arity.
pub fn layout_child_targets<'id>(
    cx: &impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
) -> ArityOrTarget<NodeId<'id>> {
    layout_children(cx, hierarchy, node).into()
}

/// Call `f` for each layout child of `node`.
pub fn with_layout_children<'id, P>(
    cx: &mut P,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
    mut f: impl FnMut(&mut P, NodeId<'id>),
) where
    P: LayoutPass<'id>,
{
    for child in hierarchy.children_of(node) {
        if cx.is_layout(child) {
            f(cx, child);
        }
    }
}

/// Call `f` only for the layout parent of `node`.
///
/// # Returns
/// - `false` if there is no parent.
/// - `false` if the parent is not a layout node.
/// - `true` if parent is a layout node (so `f` was called).
pub fn with_layout_parent<'id, P>(
    cx: &mut P,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
    mut f: impl FnMut(&mut P, NodeId<'id>),
) -> bool
where
    P: LayoutPass<'id>,
{
    match hierarchy.parent_of(node) {
        Some(parent) if cx.is_layout(parent) => f(cx, parent),
        _ => return false,
    }
    true
}

/// Return the first layout child of `node`.
pub fn first_layout_child<'id>(
    cx: &impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
) -> Option<NodeId<'id>> {
    hierarchy.children_of(node).find(|&c| cx.is_layout(c))
}

/// Bind lengths for the take-aabb size of a given node.
pub fn bind_take_to_size<'id>(
    cx: &mut impl LayoutPass<'id>,
    node: NodeId<'id>,
    size: AaSize<impl Into<Length<'id>>>,
    provenance: SeedProvenance,
) {
    size.into_iter()
        .zip(LayoutVar::size_take(node))
        .for_each(|(l, t)| bind_length(cx, l.into(), t, provenance));
}

/// Bind a [`Length`] dependency to a [`LayoutVar`], if the [`Length`] is
/// dependent on another node, or seed it directly if it can be derived.
///
/// [`Length::Infer`] leaves `target` unbound so the remaining constraints can
/// determine it.
pub fn bind_length<'id>(
    cx: &mut impl LayoutPass<'id>,
    length: impl Into<Length<'id>>,
    target: LayoutVar<'id>,
    provenance: SeedProvenance,
) {
    match length.into().to_layout(cx.scene_metrics()) {
        // Length is known, immediately seed the target.
        Ok(length) => cx.push_constraint(Seed::new(target, length.raw(), provenance)),
        // Pending length binds are deferred until the length is resolved.
        Err(LengthConvertError::Pending(pending)) => {
            let bind = LengthBind {
                target,
                pending,
                provenance,
            };
            cx.push_length_bind(bind);
        }
        // Intentionally ignored! Seeded from rest of the system.
        Err(LengthConvertError::Infer) => {}
    }
}

/// Calls [`bind_length`] for each [`Length`] and [`LayoutVar`] in `aabb` and
/// `target`.
pub fn bind_aabb<'id>(
    cx: &mut impl LayoutPass<'id>,
    aabb: Aabb<impl Into<Length<'id>>>,
    target: Aabb<LayoutVar<'id>>,
    provenance: SeedProvenance,
) {
    aabb.into_iter()
        .zip(target)
        .for_each(|(l, t)| bind_length(cx, l, t, provenance));
}

/// Equality constraints which enforce that the take-aabb of a node equals its
/// give-aabb.
pub fn bind_give_to_take<'id>(cx: &mut impl LayoutPass<'id>, node: NodeId<'id>) {
    let eqs = LayoutVar::aabb_take(node).merge(LayoutVar::aabb_give(node), LinearEq::between);
    cx.extend_constraints(eqs);
}

/// Equality constraints which enforce that the origin of a node's layout
/// children equals the give-aabb position of the node.
pub fn pin_children_to_give<'id>(
    cx: &mut impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
) {
    with_layout_children(cx, hierarchy, node, |cx, child| {
        let eqs = LayoutVar::position_give(node)
            .merge(LayoutVar::position_take(child), LinearEq::between);
        cx.extend_constraints(eqs);
    });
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
    with_layout_parent(cx, hierarchy, node, |cx, parent| {
        let eqs = LayoutVar::aabb_take(node).merge(LayoutVar::aabb_give(parent), LinearEq::between);
        cx.extend_constraints(eqs);
    })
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
    let _: AaEdges<()> = edges.merge(edge_vars, |l, t| bind_length(cx, l, t, provenance));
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
    let _: AaOffset<()> = offset.merge(offset_vars, |l, t| bind_length(cx, l, t, provenance));
    with_layout_children(cx, hierarchy, node, |cx, child| {
        let constraints = child_align(node, child, origin, target, offset_vars);
        cx.extend_constraints(constraints);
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

/// Return a variable constrained to the maximum take-AABB size of the layout
/// children, along `axis`.
///
/// Returns [`None`] when no child participates in layout.
#[must_use = "output of solver operation"]
pub fn max_child_take_size<'id>(
    cx: &mut impl LayoutPass<'id>,
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
    axis: Axis,
) -> Option<LayoutVar<'id>> {
    let mut largest = None;
    with_layout_children(cx, hierarchy, node, |cx, child| {
        let size = take_size_along(child, axis);
        largest = Some(largest.map_or(size, |previous| {
            let next = cx.alloc_local(node, "max-child-take-size");
            cx.push_constraint(Max::new(next, previous, size));
            next
        }));
    });
    largest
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

/// Grow `acc` AABB's area so it also covers the `next` AABB.
pub fn extend_aabb(acc: Aabb<Float>, next: Aabb<Float>) -> Aabb<Float> {
    let origin = acc.origin.merge(next.origin, Float::min);
    let far_acc = acc.size.merge(acc.origin.into_axes(), std::ops::Add::add);
    let far_next = next.size.merge(next.origin.into_axes(), std::ops::Add::add);
    let far = far_acc.merge(far_next, Float::max);
    let size = far - origin.into_axes();
    Aabb::from_parts(origin, size)
}
