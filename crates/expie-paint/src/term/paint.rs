//! Painted shape [`Term`].

use std::panic::Location;

use expie_elab::{EffectDialect, Host, PassCx, Term};
use expie_layout::primitive::Length;

use crate::{
    PaintPass, Shape,
    kurbo::{Cap, Join},
    peniko::Brush,
};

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
    /// Style of [`Self::stroke`].
    pub stroke_style: StrokeStyle<'id>,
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

/// Style of a [`Stroke`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrokeStyle<'id> {
    /// Shape of line ends.
    pub cap: Cap,
    /// Shape of corners.
    pub join: Join,
    /// Pattern to split the stroke into, or [`None`] if it is solid.
    pub dash: Option<Dash<'id>>,
}

/// Repeating pattern of a dashed [`Stroke`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dash<'id> {
    /// Length of each dash, excluding its caps.
    pub on: Length<'id>,
    /// Length of the gap between neighboring dashes, which is approximate for
    /// boxes.
    pub off: Length<'id>,
}

impl StrokeStyle<'_> {
    /// Solid stroke with sharp corners and line ends.
    #[must_use = "constructor"]
    pub const fn new() -> Self {
        Self {
            cap: Cap::Butt,
            join: Join::Miter,
            dash: None,
        }
    }
}

impl Default for StrokeStyle<'_> {
    fn default() -> Self {
        Self::new()
    }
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
            stroke_style: StrokeStyle::new(),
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

    /// Set the shape of line ends in the stroke.
    ///
    /// Defaults to [`Cap::Butt`], which ends exactly where the line does.
    #[must_use = "builder"]
    pub const fn cap(mut self, cap: Cap) -> Self {
        self.stroke_style.cap = cap;
        self
    }

    /// Set the shape of corners in the stroke.
    ///
    /// Defaults to [`Join::Miter`], which keeps corners sharp.
    #[must_use = "builder"]
    pub const fn join(mut self, join: Join) -> Self {
        self.stroke_style.join = join;
        self
    }

    /// Split the stroke into dashes of length `on`, separated by gaps of length
    /// `off`.
    ///
    /// Caps are added to both ends of every dash, taking up space in the gaps.
    /// For round dots, set `on` to zero and use [`Cap::Round`].
    ///
    /// Boxes have a dash in the middle of every corner. The gaps on each side
    /// are resized to make the pattern fit.
    ///
    /// Patterns without a gap, and those too short to be visible, are drawn as
    /// a solid stroke.
    #[must_use = "builder"]
    pub fn dash(mut self, on: impl Into<Length<'id>>, off: impl Into<Length<'id>>) -> Self {
        self.stroke_style.dash = Some(Dash {
            on: on.into(),
            off: off.into(),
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
