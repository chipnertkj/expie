//! Painted shape [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Host, PassCx, Term};

use crate::{PaintPass, Shape, peniko::Brush};

/// Painted shape [`Term`].
///
/// Built from a [`Shape`], e.g. by calling [`Shape::fill`].
#[derive(Debug, Clone)]
pub struct Paint<S> {
    /// The shape to paint.
    pub shape: S,
    /// Brush for the interior of the shape.
    ///
    /// Gradients and images are positioned relative to the area of the layout
    /// term that the paint is placed in.
    pub fill: Option<Brush>,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

impl<S> Paint<S> {
    /// Create an empty paint, to be completed using [`Self::fill`].
    #[must_use = "constructor"]
    #[track_caller]
    pub const fn new(shape: S) -> Self {
        Self {
            shape,
            fill: None,
            location: Location::caller(),
        }
    }

    /// Paint the interior of the shape.
    #[must_use = "builder"]
    pub fn fill(mut self, brush: impl Into<Brush>) -> Self {
        self.fill = Some(brush.into());
        self
    }
}

impl<'id, H, D, E, S> Term<'id, H, D, E> for Paint<S>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: PaintPass<'id>,
    S: Shape<'id>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let node = cx.target_node();
        cx.push_paint(node, self);
    }
}
