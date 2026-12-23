//! Painted shape [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Host, PassCx, Term};
use expie_layout::primitive::Length;

use crate::{PaintPass, Shape, peniko::Brush};

/// Painted shape [`Term`].
///
/// Built from a [`Shape`], by calling [`Shape::fill`] or [`Shape::stroke`].
///
/// The stroke is drawn on top of the fill.
#[derive(Debug, Clone)]
pub struct Paint<'id, S> {
    /// The shape to paint.
    pub shape: S,
    /// Brush for the interior of the shape.
    ///
    /// Gradients and images are positioned relative to the area of the layout
    /// term that the paint is placed in.
    pub fill: Option<Brush>,
    /// Stroke along the outline of the shape.
    pub stroke: Option<Stroke<'id>>,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Stroke along the outline of a [`Shape`].
#[derive(Debug, Clone)]
pub struct Stroke<'id> {
    /// Brush for the stroke, positioned the same as [`Paint::fill`].
    pub brush: Brush,
    /// Width of the stroke.
    pub width: Length<'id>,
}

impl<'id, S> Paint<'id, S> {
    /// Create an empty paint, to be completed using [`Self::fill`] and
    /// [`Self::stroke`].
    #[must_use = "constructor"]
    #[track_caller]
    pub const fn new(shape: S) -> Self {
        Self {
            shape,
            fill: None,
            stroke: None,
            location: Location::caller(),
        }
    }

    /// Paint the interior of the shape.
    #[must_use = "builder"]
    pub fn fill(mut self, brush: impl Into<Brush>) -> Self {
        self.fill = Some(brush.into());
        self
    }

    /// Paint a stroke of the given `width` along the outline of the shape.
    ///
    /// See [`Shape::resolve_stroke`] for where the stroke is placed.
    #[must_use = "builder"]
    pub fn stroke(mut self, brush: impl Into<Brush>, width: impl Into<Length<'id>>) -> Self {
        self.stroke = Some(Stroke {
            brush: brush.into(),
            width: width.into(),
        });
        self
    }
}

impl<'id, H, D, E, S> Term<'id, H, D, E> for Paint<'id, S>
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
