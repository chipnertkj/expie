//! Shapes that can be painted.
//!
//! A shape describes an outline in terms of the layout. It becomes a concrete
//! path only after the layout has been solved.

use std::fmt::Debug;

use expie_elab::{Hierarchy, NodeId};
use expie_layout::primitive::{Aabb, Float, Layout};

use crate::{
    error::PaintErrorKind,
    kurbo::{self, Rect},
    peniko::Brush,
    term::Paint,
};

/// Explicit prelude for this module to be exported from
/// [`crate::term_prelude`].
pub(crate) mod prelude {
    pub use super::{Content, Full, Shape as _, content, full};
}

/// An outline that depends on the solved layout.
///
/// Use [`Self::fill`] to turn a shape into a [`Paint`] term.
pub trait Shape<'id>: Debug + 'id {
    /// The type of path this shape resolves to.
    type Path: kurbo::Shape;

    /// Compute the outline of this shape in scene coordinates.
    ///
    /// # Errors
    /// If the layout does not provide the geometry this shape depends on.
    fn resolve(&self, cx: &ShapeCx<'id, '_>) -> Result<Self::Path, PaintErrorKind>;

    /// Paint the interior of this shape.
    #[must_use = "constructor"]
    #[track_caller]
    fn fill(self, brush: impl Into<Brush>) -> Paint<Self>
    where
        Self: Sized,
    {
        Paint::new(self).fill(brush)
    }
}

/// Context for resolving a [`Shape`] against a solved layout.
#[derive(Debug)]
pub struct ShapeCx<'id, 'a> {
    /// The solved layout.
    layout: &'a Layout<'id, Float>,
    /// The layout node that the shape belongs to.
    node: NodeId<'id>,
    /// Area taken by [`Self::node`].
    take: Rect,
}

impl<'id, 'a> ShapeCx<'id, 'a> {
    /// Create a context for a shape placed under `target`.
    ///
    /// The shape belongs to the closest layout node, starting with `target`.
    ///
    /// # Errors
    /// - [`PaintErrorKind::NoArea`] if there is no such node.
    pub(crate) fn new(
        hierarchy: &'a Hierarchy<'id>,
        layout: &'a Layout<'id, Float>,
        target: Option<NodeId<'id>>,
    ) -> Result<Self, PaintErrorKind> {
        std::iter::successors(target, |&node| hierarchy.parent_of(node))
            .find_map(|node| {
                let take = to_rect(layout.get(node)?);
                Some(Self { layout, node, take })
            })
            .ok_or(PaintErrorKind::NoArea)
    }

    /// The area taken by the layout term that the shape is placed in.
    #[must_use = "getter"]
    pub const fn take(&self) -> Rect {
        self.take
    }

    /// The area that the layout term gives to its children.
    ///
    /// # Errors
    /// - [`PaintErrorKind::NoContent`] if the term does not describe it.
    pub fn give(&self) -> Result<Rect, PaintErrorKind> {
        let give = self.layout.give(self.node);
        give.map(to_rect).ok_or(PaintErrorKind::NoContent)
    }
}

/// Convert layout geometry to a path primitive.
fn to_rect(aabb: &Aabb<Float>) -> Rect {
    let Aabb { origin, size } = aabb.map(f64::from);
    Rect::from_origin_size((origin.x, origin.y), (size.width, size.height))
}

/// The whole area of the surrounding layout term.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full;

/// The whole area of the surrounding layout term, i.e. its take-AABB.
#[must_use = "constructor"]
pub const fn full() -> Full {
    Full
}

impl<'id> Shape<'id> for Full {
    type Path = Rect;

    fn resolve(&self, cx: &ShapeCx<'id, '_>) -> Result<Self::Path, PaintErrorKind> {
        Ok(cx.take())
    }
}

/// The area that the surrounding layout term gives to its children.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Content;

/// The area that the surrounding layout term gives to its children, i.e. its
/// give-AABB.
///
/// This is smaller than [`full`] in terms such as `inset` and `margin`.
#[must_use = "constructor"]
pub const fn content() -> Content {
    Content
}

impl<'id> Shape<'id> for Content {
    type Path = Rect;

    fn resolve(&self, cx: &ShapeCx<'id, '_>) -> Result<Self::Path, PaintErrorKind> {
        cx.give()
    }
}
