//! Give-AABB inset layout container [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Host, Marker, PassCx, Term};
use expie_solver::SeedProvenance;

use crate::{
    LayoutPass, LayoutStore, LayoutVar, Sizing, TermInfo, helpers,
    primitive::{AaEdges, Axes, IntoLength as _, Length, aa_edges},
};

/// Give-AABB inset layout container [`Term`].
#[derive(Debug)]
pub struct Inset<'id, C = ()> {
    /// Nested child term.
    pub child: C,
    /// Identity marker for this occurrence.
    pub marker: Option<Marker<'id>>,
    /// Edges to inset the give-AABB by.
    pub edges: AaEdges<Length<'id>>,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build an [`Inset`] with the supplied edges.
///
/// # Inset
/// A layout [`Term`] whose children are pinned to a give-AABB inset by the
/// supplied edges.
///
/// The take-AABB instead fills its parent's give-AABB.
///
/// An inset may be supplied with a [`Marker`] (via [`Inset::mark`]) for
/// identification while constructing a term tree.
#[must_use = "constructor"]
#[track_caller]
pub fn inset<'id>(edges: AaEdges<impl Into<Length<'id>>>) -> Inset<'id, ()> {
    Inset {
        edges: edges.map(Into::into),
        child: (),
        marker: None,
        location: Location::caller(),
    }
}

impl<'id> Inset<'id, ()> {
    /// Build an [`Inset`] with the supplied length for both of the horizontal
    /// edges. The vertical edges are set to zero.
    ///
    /// See [`inset`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub fn horizontal(length: impl Into<Length<'id>>) -> Self {
        inset(AaEdges::cross_uniform(length.into(), 0.px().into()))
    }

    /// Build an [`Inset`] with the supplied length for both of the vertical
    /// edges. The horizontal edges are set to zero.
    ///
    /// See [`inset`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub fn vertical(length: impl Into<Length<'id>>) -> Self {
        inset(AaEdges::cross_uniform(0.px().into(), length.into()))
    }

    /// Build an [`Inset`] with the supplied length set uniformly for all four
    /// edges.
    ///
    /// See [`inset`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub fn uniform(length: impl Into<Length<'id>>) -> Self {
        inset(AaEdges::uniform(length.into()))
    }

    /// Build an [`Inset`] with the supplied edges.
    ///
    /// See [`inset`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub fn edges(
        left: impl Into<Length<'id>>,
        top: impl Into<Length<'id>>,
        right: impl Into<Length<'id>>,
        bottom: impl Into<Length<'id>>,
    ) -> Self {
        inset(aa_edges(
            left.into(),
            top.into(),
            right.into(),
            bottom.into(),
        ))
    }

    /// Attach a child term.
    #[must_use = "builder"]
    pub const fn child<C>(self, child: C) -> Inset<'id, C> {
        Inset {
            child,
            marker: self.marker,
            location: self.location,
            edges: self.edges,
        }
    }
}

impl<'id, C> Inset<'id, C> {
    /// Attach a [`Marker`] for this occurrence.
    #[must_use = "builder"]
    pub const fn mark(mut self, marker: Marker<'id>) -> Self {
        self.marker = Some(marker);
        self
    }
}

impl<'id, H, D, E, C> Term<'id, H, D, E> for Inset<'id, C>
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
            let info = TermInfo::new("inset", self.location, Axes::uniform(Sizing::Fill));
            cx.register_layout(node, info);
            // Fill the parent's give-AABB.
            let (store, hierarchy, ..) = cx.split_borrow();
            helpers::fill_parent_give(store.as_mut(), hierarchy, node);
            // Inset the take-AABB by the edges.
            let take = LayoutVar::aabb_take(node);
            let give = LayoutVar::aabb_give(node);
            let provenance = SeedProvenance::Authorative;
            helpers::inset_aabb(cx, node, take, give, self.edges, provenance);
            // Pin children to the give origin.
            self.child.lower(cx);
            let (store, hierarchy, ..) = cx.split_borrow();
            helpers::pin_children_to_give(store.as_mut(), hierarchy, node);
        });
    }
}
