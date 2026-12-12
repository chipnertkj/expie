//! Common operations for lowering layout terms.

use expie_elab::{Hierarchy, NodeId};
use expie_solver::{LinearEq, LinearEqTerm, Seed, Var};

use crate::{
    LayoutPass, LayoutVar, LengthBind,
    primitive::{AaSize, Float, Length},
};

/// Bind lengths for the take-aabb size of a given node.
pub fn bind_size_take<'id>(
    cx: &mut impl LayoutPass<'id>,
    node: NodeId<'id>,
    size: AaSize<impl Into<Length<'id>>>,
) {
    size.into_iter()
        .zip(LayoutVar::size_take(node))
        .for_each(|(length, sink)| {
            bind_length(cx, length.into(), sink);
        });
}

/// Bind a [`Length`] dependency to a [`LayoutVar`], if the [`Length`] is
/// dependent on another node, or seed it directly if it can be derived.
pub fn bind_length<'id>(
    cx: &mut impl LayoutPass<'id>,
    length: impl Into<Length<'id>>,
    sink: LayoutVar<'id>,
) {
    let result = length.into().to_layout(cx.scene_metrics());
    match result {
        Ok(length) => cx.push_constraint(Seed::authorative(Var(sink), length.raw())),
        Err(pending) => cx.push_length_bind(LengthBind { sink, pending }),
    }
}

/// Equality constraints between pairs of [`LayoutVar`]s.
pub fn constrain_eq<'id>(
    pairs: impl IntoIterator<Item = (LayoutVar<'id>, LayoutVar<'id>)>,
) -> impl Iterator<Item = LinearEq<LayoutVar<'id>, Float>> {
    let pairs = pairs.into_iter();
    pairs.map(|(lhs, rhs)| LinearEq::zero_with([lhs.into(), -LinearEqTerm::from(rhs)]))
}

/// Equality constraints which enforce that the take-aabb of a node equals its
/// give-aabb.
pub fn constrain_eq_aabb_give_take(
    node: NodeId<'_>,
) -> impl Iterator<Item = LinearEq<LayoutVar<'_>, Float>> {
    let pairs = LayoutVar::aabb_take(node)
        .into_iter()
        .zip(LayoutVar::aabb_give(node));
    constrain_eq(pairs)
}

/// Equality constraints which enforce that the origin of a node's children
/// equals the give-aabb position of the node.
pub fn constrain_eq_pin_children_to_give<'id>(
    hierarchy: &Hierarchy<'id>,
    node: NodeId<'id>,
) -> impl Iterator<Item = LinearEq<LayoutVar<'id>, Float>> {
    hierarchy.children_of(node).flat_map(move |c| {
        let pairs = LayoutVar::position_give(node)
            .into_iter()
            .zip(LayoutVar::position_take(c));
        constrain_eq(pairs)
    })
}
