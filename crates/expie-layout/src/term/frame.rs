//! Fixed-size layout container [`Term`].

use expie_elab::{EffectDialect, Host, Marker, PassCx, Term};

use crate::{
    LayoutPass, LayoutStore, helpers,
    primitive::{AaSize, Length, aa_size},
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
pub fn frame<'id>(width: impl Into<Length<'id>>, height: impl Into<Length<'id>>) -> Frame<'id, ()> {
    Frame {
        child: (),
        marker: None,
        size: aa_size(width.into(), height.into()),
    }
}

/// Build a [`Frame`] with the supplied length for both width and height.
///
/// See [`frame`] for more details.
#[must_use = "constructor"]
pub fn frame_square<'id>(length: impl Into<Length<'id>> + Clone) -> Frame<'id, ()> {
    frame(length.clone(), length)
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
            helpers::bind_size_take(cx, node, self.size);
            cx.extend_constraints(helpers::constrain_eq_aabb_give_take(node));
            self.child.lower(cx);
            let (store, hierarchy, ..) = cx.split_borrow();
            let pin_children = helpers::constrain_eq_pin_children_to_give(hierarchy, node);
            store.as_mut().extend_constraints(pin_children);
        });
    }
}
