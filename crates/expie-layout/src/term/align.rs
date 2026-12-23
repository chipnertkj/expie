//! Axis-alignment layout container [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Host, Marker, PassCx, Term};
use expie_solver::SeedProvenance;

use crate::{
    LayoutPass, LayoutStore, Sizing, TermInfo, helpers,
    primitive::{AAlign, AaOffset, Axes, IntoLength as _, Length, middle_center},
};

/// Axis-alignment layout container [`Term`].
#[derive(Debug)]
pub struct Align<'id, C = ()> {
    /// Nested child term.
    child: C,
    /// Identity marker for this occurence.
    marker: Option<Marker<'id>>,
    /// Offset applied to the child origin point.
    offset: AaOffset<Length<'id>>,
    /// Anchor on this node's give-AABB.
    origin: AAlign,
    /// Anchor on each child's take-AABB.
    target: AAlign,
    /// Source location of this occurrence.
    location: &'static Location<'static>,
}

/// Build an [`Align`] with [`middle_center`] for both origin and target.
///
/// # Align
/// A layout [`Term`] that places each child by matching the child's `target`
/// anchor to this node's `origin` anchor plus `offset`.
///
/// Both the take- and give-AABB fill its parent's give-AABB.
///
/// An align may be supplied with a [`Marker`] (via [`Align::mark`]) for
/// identification while constructing a term tree.
#[must_use = "constructor"]
#[track_caller]
pub fn align<'id>() -> Align<'id, ()> {
    Align {
        child: (),
        marker: None,
        location: Location::caller(),
        offset: AaOffset::uniform(0.px().into()),
        origin: middle_center(),
        target: middle_center(),
    }
}

impl<'id> Align<'id, ()> {
    /// Attach a child term.
    #[must_use = "builder"]
    pub const fn child<C>(self, child: C) -> Align<'id, C> {
        Align {
            child,
            marker: self.marker,
            location: self.location,
            offset: self.offset,
            origin: self.origin,
            target: self.target,
        }
    }
}

impl<'id, C> Align<'id, C> {
    /// Attach a [`Marker`] for this occurrence.
    #[must_use = "builder"]
    pub const fn mark(mut self, marker: Marker<'id>) -> Self {
        self.marker = Some(marker);
        self
    }

    /// Set the origin [`AAlign`] on this node.
    #[must_use = "builder"]
    pub const fn origin(mut self, origin: AAlign) -> Self {
        self.origin = origin;
        self
    }

    /// Set the target [`AAlign`] on each child.
    #[must_use = "builder"]
    pub const fn target(mut self, target: AAlign) -> Self {
        self.target = target;
        self
    }

    /// Set the offset applied to the child origin point.
    #[must_use = "builder"]
    pub fn offset(mut self, offset: AaOffset<impl Into<Length<'id>>>) -> Self {
        self.offset = offset.map(Into::into);
        self
    }

    /// Set the horizontal offset applied to the child origin point.
    #[must_use = "builder"]
    pub fn offset_x(mut self, offset: impl Into<Length<'id>>) -> Self {
        self.offset.x = offset.into();
        self
    }

    /// Set the vertical offset applied to the child origin point.
    #[must_use = "builder"]
    pub fn offset_y(mut self, offset: impl Into<Length<'id>>) -> Self {
        self.offset.y = offset.into();
        self
    }

    /// Set the `target` and `origin` to the same [`AAlign`].
    #[must_use = "builder"]
    pub const fn side(mut self, side: AAlign) -> Self {
        self.target = side;
        self.origin = side;
        self
    }
}

impl<'id, H, D, E, C> Term<'id, H, D, E> for Align<'id, C>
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
            let info = TermInfo::new("align", self.location, Axes::uniform(Sizing::Fill));
            cx.register_layout(node, info);
            let (store, hierarchy, ..) = cx.split_borrow();
            helpers::fill_parent_give(store.as_mut(), hierarchy, node);
            helpers::bind_give_to_take(cx, node);
            self.child.lower(cx);
            let (store, hierarchy, ..) = cx.split_borrow();
            helpers::align_children(
                store.as_mut(),
                hierarchy,
                node,
                self.origin,
                self.target,
                self.offset,
                SeedProvenance::Authorative,
            );
        });
    }
}
