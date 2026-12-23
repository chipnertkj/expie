//! Fixed-size layout container [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Host, Marker, PassCx, Term};
use expie_solver::SeedProvenance;

use crate::{
    LayoutPass, LayoutStore, Sizing, TermInfo, helpers,
    primitive::{AaSize, Axes, Length, aa_size},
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
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build a [`Frame`] with the supplied width and height.
///
/// # Frame
/// A layout [`Term`] that takes a fixed size and pins its children against its
/// top-left origin.
///
/// The take-AABB and give-AABB of this term are equal to each other.
///
/// A frame may be supplied with a [`Marker`] (via [`Frame::mark`]) for
/// identification while constructing a term tree.
#[must_use = "constructor"]
#[track_caller]
pub fn frame<'id>(width: impl Into<Length<'id>>, height: impl Into<Length<'id>>) -> Frame<'id, ()> {
    Frame {
        child: (),
        marker: None,
        location: Location::caller(),
        size: aa_size(width.into(), height.into()),
    }
}

impl<'id> Frame<'id, ()> {
    /// Build a [`Frame`] with the supplied length for both width and height.
    ///
    /// See [`frame`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub fn uniform(length: impl Into<Length<'id>> + Clone) -> Self {
        frame(length.clone(), length)
    }

    /// Attach a child term.
    #[must_use = "builder"]
    pub const fn child<C>(self, child: C) -> Frame<'id, C> {
        Frame {
            child,
            marker: self.marker,
            location: self.location,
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

impl<'id, H, D, E, C> Term<'id, H, D, E> for Frame<'id, C>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
    <H as Host>::Store<'id>: AsMut<LayoutStore<'id>>,
    C: Term<'id, H, D, E>,
{
    fn lower(mut self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect,
    {
        cx.register(self.marker.take(), |cx, node| {
            let info = TermInfo::new("frame", self.location, Axes::uniform(Sizing::Own));
            cx.register_layout(node, info);
            let provenance = SeedProvenance::Authorative;
            helpers::bind_take_to_size(cx, node, self.size, provenance);
            helpers::bind_give_to_take(cx, node);
            self.child.lower(cx);
            let (store, hierarchy, ..) = cx.split_borrow();
            helpers::pin_children_to_give(store.as_mut(), hierarchy, node);
        });
    }
}
