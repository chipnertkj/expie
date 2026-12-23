//! Margin layout container [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Host, Marker, PassCx, Term};
use expie_solver::SeedProvenance;

use crate::{
    LayoutPass, LayoutStore, LayoutVar, Sizing, TermInfo, helpers,
    primitive::{AaEdges, Axes, IntoLength as _, Length, aa_edges},
};

/// Margin layout container [`Term`].
#[derive(Debug)]
pub struct Margin<'id, C = ()> {
    /// Nested child term.
    pub child: C,
    /// Identity marker for this occurrence.
    pub marker: Option<Marker<'id>>,
    /// Outer edge lengths between take and give.
    pub edges: AaEdges<Length<'id>>,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build a [`Margin`] with the supplied edges.
///
/// # Margin
/// A layout [`Term`] whose take-AABB is the give-AABB outset by the supplied
/// edges.
///
/// Its children are pinned to the give origin, and the give-AABB is sized to
/// hug them via a deferred job.
///
/// A margin may be supplied with a [`Marker`] (via [`Margin::mark`]) for
/// identification while constructing a term tree.
#[must_use = "constructor"]
#[track_caller]
pub fn margin<'id>(edges: AaEdges<impl Into<Length<'id>>>) -> Margin<'id, ()> {
    Margin {
        edges: edges.map(Into::into),
        child: (),
        marker: None,
        location: Location::caller(),
    }
}

impl<'id> Margin<'id, ()> {
    /// Build a [`Margin`] with the supplied length for both of the horizontal
    /// edges. The vertical edges are set to zero.
    ///
    /// See [`margin`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub fn horizontal(length: impl Into<Length<'id>>) -> Self {
        margin(AaEdges::cross_uniform(length.into(), 0.px().into()))
    }

    /// Build a [`Margin`] with the supplied length for both of the vertical
    /// edges. The horizontal edges are set to zero.
    ///
    /// See [`margin`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub fn vertical(length: impl Into<Length<'id>>) -> Self {
        margin(AaEdges::cross_uniform(0.px().into(), length.into()))
    }

    /// Build a [`Margin`] with the supplied length set uniformly for all four
    /// edges.
    ///
    /// See [`margin`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub fn uniform(length: impl Into<Length<'id>>) -> Self {
        margin(AaEdges::uniform(length.into()))
    }

    /// Build a [`Margin`] with the supplied edges.
    ///
    /// See [`margin`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub fn edges(
        left: impl Into<Length<'id>>,
        top: impl Into<Length<'id>>,
        right: impl Into<Length<'id>>,
        bottom: impl Into<Length<'id>>,
    ) -> Self {
        margin(aa_edges(
            left.into(),
            top.into(),
            right.into(),
            bottom.into(),
        ))
    }

    /// Attach a child term.
    #[must_use = "builder"]
    pub const fn child<C>(self, child: C) -> Margin<'id, C> {
        Margin {
            child,
            marker: self.marker,
            location: self.location,
            edges: self.edges,
        }
    }
}

impl<'id, C> Margin<'id, C> {
    /// Attach a [`Marker`] for this occurrence.
    #[must_use = "builder"]
    pub const fn mark(mut self, marker: Marker<'id>) -> Self {
        self.marker = Some(marker);
        self
    }
}

impl<'id, H, D, E, C> Term<'id, H, D, E> for Margin<'id, C>
where
    H: Host,
    C: Term<'id, H, D, E>,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
    <H as Host>::Store<'id>: AsMut<LayoutStore<'id>>,
{
    fn lower(mut self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect,
    {
        cx.register(self.marker.take(), |cx, node| {
            let info = TermInfo::new("margin", self.location, Axes::uniform(Sizing::Hug));
            cx.register_layout(node, info);
            let margin = LayoutVar::aabb_take(node);
            let inner = LayoutVar::aabb_give(node);
            let provenance = SeedProvenance::Authorative;
            helpers::inset_aabb(cx, node, margin, inner, self.edges, provenance);
            self.child.lower(cx);
            let (store, hierarchy, ..) = cx.split_borrow();
            helpers::pin_children_to_give(store.as_mut(), hierarchy, node);
            helpers::hug_children(store.as_mut(), hierarchy, node, inner);
        });
    }
}
