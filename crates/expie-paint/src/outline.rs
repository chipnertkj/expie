//! Outlines of resolved shapes.

use std::fmt::Debug;

use crate::{
    error::PaintErrorKind,
    kurbo::{BezPath, Point, Rect, RoundedRect, Shape as _},
    shape::{Shape, ShapeCx},
};

/// How far curves of an [`Outline::Path`] may be from the exact shape, in
/// pixels.
const TOLERANCE: f64 = 0.1;

/// Outline of a [`Shape`] in scene coordinates.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Outline {
    /// Outline of a box.
    Rect(Rect),
    /// Outline of a box with rounded corners.
    Rounded(RoundedRect),
    /// Any other outline.
    Path(BezPath),
}

impl Outline {
    /// Check if `position` is inside of the outline.
    pub(crate) fn contains(&self, position: Point) -> bool {
        match self {
            Self::Rect(rect) => rect.contains(position),
            Self::Rounded(rounded) => rounded.contains(position),
            Self::Path(path) => path.contains(position),
        }
    }

    /// Get the smallest box around the outline.
    pub(crate) fn bounds(&self) -> Rect {
        match self {
            Self::Rect(rect) => *rect,
            Self::Rounded(rounded) => rounded.rect(),
            Self::Path(path) => path.bounding_box(),
        }
    }
}

/// Dyn-compatible part of a [`Shape`].
pub(crate) trait ResolveOutline<'id>: Debug {
    /// Compute the outline using `cx`.
    fn outline(&self, cx: &ShapeCx<'id, '_>) -> Result<Outline, PaintErrorKind>;
}

impl<'id, S: Shape<'id>> ResolveOutline<'id> for S {
    fn outline(&self, cx: &ShapeCx<'id, '_>) -> Result<Outline, PaintErrorKind> {
        let path = self.resolve(cx)?;
        // PERF: Most shapes are boxes, which need no allocation.
        let rect = path.as_rect().map(Outline::Rect);
        let outline = rect.or_else(|| path.as_rounded_rect().map(Outline::Rounded));
        Ok(outline.unwrap_or_else(|| Outline::Path(path.to_path(TOLERANCE))))
    }
}
