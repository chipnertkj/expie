//! Zero-sized layout primitive for positioning.

use std::panic::Location;

use expie_elab::{EffectDialect, Host, Marker, PassCx, Term};
use expie_solver::SeedProvenance;

use crate::{
    LayoutPass, Sizing, TermInfo, helpers,
    primitive::{AaSize, Axes, IntoLength},
};

/// Zero-sized layout primitive for positioning.
#[derive(Debug)]
pub struct Point<'id> {
    /// Identity marker for this occurrence.
    ///
    /// Mandatory as unmarked points don't provide anything meaningful.
    pub marker: Marker<'id>,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build a [`Point`], taking a mandatory [`Marker`].
///
/// # Point
/// A layout [`Term`] that has no size, i.e. its take-AABB and give-AABB are
/// both zero-sized.
///
/// A point must be supplied with a [`Marker`] for identification.
/// The primary use of a point is referencing a dynamically calculated position
/// for use in another term's calculations.
#[must_use = "constructor"]
#[track_caller]
pub const fn point(marker: Marker<'_>) -> Point<'_> {
    Point {
        marker,
        location: Location::caller(),
    }
}

impl<'id, H, D, E> Term<'id, H, D, E> for Point<'id>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect,
    {
        cx.register(Some(self.marker), |cx, node| {
            let info = TermInfo::new("point", self.location, Axes::uniform(Sizing::Own));
            cx.register_layout(node, info);
            let size = AaSize::uniform(0.px());
            let provenance = SeedProvenance::Authorative;
            helpers::bind_take_to_size(cx, node, size, provenance);
            helpers::bind_give_to_take(cx, node);
        });
    }
}
