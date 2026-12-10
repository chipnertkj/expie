//! Fixed-size layout container [`Term`].

use expie_elab::{EffectDialect, Host, Marker, NodeId, PassCx, Term};
use expie_solver::{LinearEq, LinearEqTerm, Seed, Var};

use crate::{
    LayoutPass, LayoutVar, SizeBind,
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
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
    C: Term<'id, H, D, E>,
{
    fn lower(mut self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect,
    {
        cx.register(self.marker.take(), |cx, node| {
            emit_size_take(cx, node, self.size);
            cx.extend_constraints(equal_aabb_give_take(node));
            self.child.lower(cx);
        });
    }
}

/// Emit length constraints for the take-aabb size of the given node.
fn emit_size_take<'id, 'a, 'b, H, D, E>(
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
            size_bind_length(cx, length, sink);
        });
}

/// Bind a [`Length`] dependency to a [`LayoutVar`], if the [`Length`] is
/// dependent on another node, or seed it directly if it can be derived.
fn size_bind_length<'id, 'a, 'b, H, D, E>(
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
        Err(pending) => cx.push_size_bind(SizeBind { sink, pending }),
    }
}

/// Create linear equality constraints that enforce the take-aabb equals the
/// give-aabb.
fn equal_aabb_give_take(node: NodeId<'_>) -> impl Iterator<Item = LinearEq<LayoutVar<'_>, Float>> {
    LayoutVar::aabb_take(node)
        .into_iter()
        .zip(LayoutVar::aabb_give(node))
        .map(|(take_var, give_var)| {
            LinearEq::zero_with([take_var.into(), -LinearEqTerm::from(give_var)])
        })
}
