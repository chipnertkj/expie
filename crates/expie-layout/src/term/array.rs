//! Linear packing layout container [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Host, Marker, PassCx, Term};
use expie_solver::SeedProvenance;

use crate::{
    LayoutPass, LayoutStore, LayoutVar, Sizing, TermInfo, helpers,
    primitive::{
        Axes, Axis, CrossAlign, IntoLength as _, Length, LinearDirection, horizontal, vertical,
    },
};

/// Linear packing layout container [`Term`].
#[derive(Debug)]
pub struct Array<'id, C = ()> {
    /// Nested child term.
    pub child: C,
    /// Identity marker for this occurrence.
    pub marker: Option<Marker<'id>>,
    /// Main packing axis along which children are packed.
    pub axis: Axis,
    /// Travel direction along the main axis, [`Self::axis`].
    pub direction: LinearDirection,
    /// Gap between neighboring children on the main axis, [`Self::axis`].
    pub gap: Length<'id>,
    /// Placement of each child on the cross-axis to [`Self::axis`].
    pub cross_align: CrossAlign,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build an [`Array`] that packs children along `axis`.
///
/// # Array
/// A layout [`Term`] that packs each child along its packing axis and sizes
/// its take-AABB from the take-AABB sizes of its children.
///
/// The take-AABB and give-AABB of this term are equal to each other.
///
/// The defaults for this constructor are:
///
/// | Parameter | Value |
/// |-----------|-------|
/// | travel direction | [`forward`] |
/// | gap | `0.px()` |
/// | cross-axis placement | [`CrossAlign::Start`] |
///
/// An array may be supplied with a [`Marker`] (via [`Array::mark`]) for
/// identification while constructing a term tree.
///
/// [`forward`]: crate::primitive::forward
#[must_use = "constructor"]
#[track_caller]
pub fn array<'id>(main: Axis) -> Array<'id, ()> {
    Array {
        child: (),
        marker: None,
        location: Location::caller(),
        axis: main,
        direction: LinearDirection::Forward,
        gap: 0.px().into(),
        cross_align: CrossAlign::Start,
    }
}

impl<'id> Array<'id, ()> {
    /// Build an [`Array`] that packs children along the horizontal axis.
    ///
    /// See [`array()`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub fn horizontal() -> Self {
        array(horizontal())
    }

    /// Build an [`Array`] that packs children along the vertical axis.
    ///
    /// See [`array()`] for more details.
    #[must_use = "constructor"]
    #[track_caller]
    pub fn vertical() -> Self {
        array(vertical())
    }

    /// Attach a child term.
    #[must_use = "builder"]
    pub const fn child<C>(self, child: C) -> Array<'id, C> {
        Array {
            child,
            marker: self.marker,
            location: self.location,
            axis: self.axis,
            direction: self.direction,
            gap: self.gap,
            cross_align: self.cross_align,
        }
    }
}

impl<'id, C> Array<'id, C> {
    /// Attach a [`Marker`] for this occurrence.
    #[must_use = "builder"]
    pub const fn mark(mut self, marker: Marker<'id>) -> Self {
        self.marker = Some(marker);
        self
    }

    /// Set the travel direction along the main packing axis.
    #[must_use = "builder"]
    pub const fn direction(mut self, direction: LinearDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Reverse the travel direction.
    #[must_use = "builder"]
    pub const fn reverse(mut self) -> Self {
        self.direction = self.direction.reverse();
        self
    }

    /// Set the travel direction to [`Backward`].
    /// This causes the *last child* to be placed at the start of the main
    /// packing axis.
    ///
    /// [`Backward`]: LinearDirection::Backward
    #[must_use = "builder"]
    pub const fn backward(mut self) -> Self {
        self.direction = LinearDirection::Backward;
        self
    }

    /// Set the travel direction to [`Forward`].
    /// This causes the *first child* to be placed at the start of the main
    /// packing axis.
    ///
    /// [`Forward`]: LinearDirection::Forward
    #[must_use = "builder"]
    pub const fn forward(mut self) -> Self {
        self.direction = LinearDirection::Forward;
        self
    }

    /// Set the gap between neighboring children.
    #[must_use = "builder"]
    pub fn gap(mut self, gap: impl Into<Length<'id>>) -> Self {
        self.gap = gap.into();
        self
    }

    /// Set how each child is placed on the packing cross-axis.
    #[must_use = "builder"]
    pub const fn cross_align(mut self, cross_align: CrossAlign) -> Self {
        self.cross_align = cross_align;
        self
    }
}

impl<'id, H, D, E, C> Term<'id, H, D, E> for Array<'id, C>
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
            let info = TermInfo::new("array", self.location, Axes::uniform(Sizing::Hug));
            cx.register_layout(node, info);
            helpers::bind_give_to_take(cx, node);
            self.child.lower(cx);
            let (store, hierarchy, ..) = cx.split_borrow();
            let _ = helpers::LinearPack::begin(
                store.as_mut(),
                hierarchy,
                node,
                self.gap,
                SeedProvenance::Authorative,
            )
            .axis(self.axis)
            .direction(self.direction)
            .cross_align(self.cross_align)
            .pack()
            .hug(LayoutVar::aabb_take(node));
        });
    }
}
