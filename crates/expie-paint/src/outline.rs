//! Outlines of resolved shapes.

use std::fmt::Debug;

use crate::{
    Shape, ShapeCx,
    error::PaintErrorKind,
    kurbo::{BezPath, Rect, RoundedRect, Shape as _},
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
