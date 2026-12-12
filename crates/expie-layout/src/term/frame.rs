//! Fixed-size layout container [`Term`].

use expie_elab::{EffectDialect, Hierarchy, Host, Marker, NodeId, PassCx, Term};
use expie_solver::{LinearEq, LinearEqTerm, Seed, Var};

use crate::{
    LayoutPass, LayoutStore, LayoutVar, LengthBind,
    primitive::{AaSize, Float, Length},
};

/// Fixed-size layout container [`Term`].
#[derive(Debug)]
pub struct Frame<'id, C = ()> {
    /// Nested child term.
    pub child: C,
    /// Identity marker for this occurrence.
    pub marker: Option<Marker<'id>>,
    /// Exact take-aabb size.
    pub size: AaSize<Length<'id>>,
}

impl<'id> Frame<'id, ()> {
    /// Attach a child term.
    #[must_use = "builder"]
    pub const fn child<C>(self, child: C) -> Frame<'id, C> {
        Frame {
            child,
            marker: self.marker,
            size: self.size,
        }
    }
}

impl<'id, C> Frame<'id, C> {
    /// Attach a [`Marker`] for this occurrence.
    #[must_use = "builder"]
    pub const fn mark(mut self, marker: Marker<'id>) -> Self {
        self.marker = Some(marker);
        self
    }
}

/// Build a [`Frame`] with the supplied width and height.
// TODO: user-facing doc
#[must_use = "constructor"]
pub fn frame<'id>(width: impl Into<Length<'id>>, height: impl Into<Length<'id>>) -> Frame<'id, ()> {
    Frame {
        child: (),
        marker: None,
        size: AaSize {
            horizontal: width.into(),
            vertical: height.into(),
        },
    }
}

impl<'id, H, D, E, C> Term<'id, H, D, E> for Frame<'id, C>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
    // Needed for split borrow.
    <H as Host>::Store<'id>: AsMut<LayoutStore<'id>>,
    C: Term<'id, H, D, E>,
{
    fn lower(mut self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect,
    {
        cx.register(self.marker.take(), |cx, node| {
            bind_size_take(cx, node, self.size);
            cx.extend_constraints(constrain_eq_aabb_give_take(node));
            self.child.lower(cx);
            let (store, hierarchy, ..) = cx.split_borrow();
            store
                .as_mut()
                .extend_constraints(constrain_eq_pin_children_to_give(hierarchy, node));
        });
    }
}

/// Bind lengths for the take-aabb size of the given node.
fn bind_size_take<'id, 'a, 'b, H, D, E>(
    cx: &mut PassCx<'id, 'a, 'b, H, D, E>,
    node: NodeId<'id>,
    size: AaSize<Length<'id>>,
) where
    H: Host,
    D: EffectDialect,
    PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
{
    size.into_iter()
        .zip(LayoutVar::size_take(node))
        .for_each(|(length, sink)| {
            bind_length(cx, length, sink);
        });
}

/// Bind a [`Length`] dependency to a [`LayoutVar`], if the [`Length`] is
/// dependent on another node, or seed it directly if it can be derived.
fn bind_length<'id, 'a, 'b, H, D, E>(
    cx: &mut PassCx<'id, 'a, 'b, H, D, E>,
    length: Length<'id>,
    sink: LayoutVar<'id>,
) where
    H: Host,
    D: EffectDialect,
    PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
{
    let result = length.to_layout(cx.scene_metrics());
    match result {
        Ok(length) => cx.push_constraint(Seed::authorative(Var(sink), length.raw())),
        Err(pending) => cx.push_length_bind(LengthBind { sink, pending }),
    }
}

/// Equality constraints between pairs of [`LayoutVar`]s.
fn constrain_eq<'id>(
    pairs: impl IntoIterator<Item = (LayoutVar<'id>, LayoutVar<'id>)>,
) -> impl Iterator<Item = LinearEq<LayoutVar<'id>, Float>> {
    let pairs = pairs.into_iter();
    pairs.map(|(lhs, rhs)| LinearEq::zero_with([lhs.into(), -LinearEqTerm::from(rhs)]))
}

/// Equality constraints which enforce that the take-aabb of a node equals its
/// give-aabb.
fn constrain_eq_aabb_give_take(
    node: NodeId<'_>,
) -> impl Iterator<Item = LinearEq<LayoutVar<'_>, Float>> {
    let pairs = LayoutVar::aabb_take(node)
        .into_iter()
        .zip(LayoutVar::aabb_give(node));
    constrain_eq(pairs)
}

/// Equality constraints which enforce that the origin of a node's children
/// equals the give-aabb position of the node.
fn constrain_eq_pin_children_to_give<'id>(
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
