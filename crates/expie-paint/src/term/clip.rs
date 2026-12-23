//! Clipped group [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Host, PassCx, Term};

use crate::{PaintPass, shape::Shape};

/// Clipped group [`Term`].
#[derive(Debug, Clone)]
pub struct Clip<S, C = ()> {
    /// The shape to clip to.
    pub shape: S,
    /// Nested child term.
    pub child: C,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build a [`Clip`], limiting paints of its child to the interior of `shape`.
///
/// # Clip
/// A paint [`Term`] that affects all paints inside of its child, no matter how
/// deep they are. The shape uses the area of the layout term that surrounds the
/// clip.
///
/// The child is laid out as if it was placed directly in the surrounding term.
#[must_use = "constructor"]
#[track_caller]
pub const fn clip<S>(shape: S) -> Clip<S> {
    Clip {
        shape,
        child: (),
        location: Location::caller(),
    }
}

impl<S> Clip<S> {
    /// Attach a child term.
    #[must_use = "builder"]
    pub fn child<C>(self, child: C) -> Clip<S, C> {
        Clip {
            shape: self.shape,
            child,
            location: self.location,
        }
    }
}

impl<'id, H, D, E, S, C> Term<'id, H, D, E> for Clip<S, C>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: PaintPass<'id>,
    S: Shape<'id>,
    C: Term<'id, H, D, E>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let Self {
            shape,
            child,
            location,
        } = self;
        let clip = Clip {
            shape,
            child: (),
            location,
        };
        let node = cx.target_node();
        cx.with_clip(node, clip, |cx| child.lower(cx));
    }
}
