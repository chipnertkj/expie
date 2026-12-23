//! Shapes that can be painted.
//!
//! A shape describes an outline in terms of the layout. It becomes a concrete
//! path only after the layout has been solved.

use std::fmt::Debug;

use expie_elab::{Hierarchy, MarkerRef, NodeId};
use expie_layout::{
    ProtocolSlot,
    primitive::{
        Aabb, Float, Layout, Length, LengthConvertError, LengthPending, unit::SceneMetrics,
    },
};

use crate::{
    error::PaintErrorKind,
    kurbo::{self, Rect, RoundedRect},
    peniko::Brush,
    term::Paint,
};

/// Explicit prelude for this module to be exported from
/// [`crate::term_prelude`].
pub(crate) mod prelude {
    pub use super::{Content, Full, Line, Rounded, Shape as _, content, full, line, rounded};
}

/// An outline that depends on the solved layout.
///
/// Use [`Self::fill`] or [`Self::stroke`] to turn a shape into a [`Paint`]
/// term.
pub trait Shape<'id>: Debug + 'id {
    /// The type of path this shape resolves to.
    type Path: kurbo::Shape;

    /// Compute the outline of this shape in scene coordinates.
    ///
    /// # Errors
    /// If the layout does not provide the geometry this shape depends on.
    fn resolve(&self, cx: &ShapeCx<'id, '_>) -> Result<Self::Path, PaintErrorKind>;

    /// Compute the path to draw a stroke of `width` along, together with the
    /// actual width to use.
    ///
    /// The stroke is centered on the outline by default. Shapes that cover an
    /// area should keep the stroke inside of it instead, limiting the width if
    /// necessary.
    ///
    /// # Errors
    /// Same as [`Self::resolve`].
    fn resolve_stroke(
        &self,
        cx: &ShapeCx<'id, '_>,
        width: f64,
    ) -> Result<(Self::Path, f64), PaintErrorKind> {
        Ok((self.resolve(cx)?, width))
    }

    /// Paint the interior of this shape.
    #[must_use = "constructor"]
    #[track_caller]
    fn fill(self, brush: impl Into<Brush>) -> Paint<'id, Self>
    where
        Self: Sized,
    {
        Paint::new(self).fill(brush)
    }

    /// Paint a stroke of the given `width` along the outline of this shape.
    #[must_use = "constructor"]
    #[track_caller]
    fn stroke(self, brush: impl Into<Brush>, width: impl Into<Length<'id>>) -> Paint<'id, Self>
    where
        Self: Sized,
    {
        Paint::new(self).stroke(brush, width)
    }
}

/// Context for resolving a [`Shape`] against a solved layout.
#[derive(Debug)]
pub struct ShapeCx<'id, 'a> {
    /// Hierarchy that the layout was solved for.
    hierarchy: &'a Hierarchy<'id>,
    /// The solved layout.
    layout: &'a Layout<'id, Float>,
    /// Metrics that the layout was solved with.
    scene_metrics: SceneMetrics,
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
        scene_metrics: SceneMetrics,
        target: Option<NodeId<'id>>,
    ) -> Result<Self, PaintErrorKind> {
        std::iter::successors(target, |&node| hierarchy.parent_of(node))
            .find_map(|node| {
                let take = to_rect(layout.get(node)?);
                Some(Self {
                    hierarchy,
                    layout,
                    scene_metrics,
                    node,
                    take,
                })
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

    /// The area taken by a marked layout term.
    ///
    /// # Errors
    /// - [`PaintErrorKind::UnknownNode`] or [`PaintErrorKind::NotLayout`] if
    ///   the marker refers to a node without layout.
    pub fn take_of(&self, target: MarkerRef<'id>) -> Result<Rect, PaintErrorKind> {
        let node = self.marked_node(target)?;
        self.layout_take(node).map(to_rect)
    }

    /// Get the node referenced by a marker.
    fn marked_node(&self, target: MarkerRef<'id>) -> Result<NodeId<'id>, PaintErrorKind> {
        let node = self.hierarchy.marked_node(target);
        node.ok_or(PaintErrorKind::UnknownNode)
    }

    /// Get the take-AABB of any layout node.
    fn layout_take(&self, node: NodeId<'id>) -> Result<&'a Aabb<Float>, PaintErrorKind> {
        self.layout.get(node).ok_or(PaintErrorKind::NotLayout)
    }

    /// Convert a [`Length`] to a distance in scene coordinates.
    ///
    /// The length may refer to any layout node in the tree.
    ///
    /// # Errors
    /// - [`PaintErrorKind::UnknownNode`] or [`PaintErrorKind::NotLayout`] if
    ///   the length refers to a node without layout.
    /// - [`PaintErrorKind::NoContent`] if the length depends on the area given
    ///   to children by a term that does not describe it.
    /// - [`PaintErrorKind::Infer`] if the length is to be inferred.
    pub fn length(&self, length: Length<'id>) -> Result<f64, PaintErrorKind> {
        let raw = match length.to_layout(self.scene_metrics) {
            Ok(length) => length.raw(),
            Err(LengthConvertError::Pending(LengthPending(length))) => {
                let node = self.marked_node(length.target)?;
                let take = self.layout_take(node)?;
                let coord = match length.slot {
                    ProtocolSlot::Take(slot) => slot.coord_ref(take),
                    ProtocolSlot::Give(slot) => {
                        let give = self.layout.give(node);
                        slot.coord_ref(give.ok_or(PaintErrorKind::NoContent)?)
                    }
                };
                coord * length.coeff
            }
            Err(LengthConvertError::Infer) => return Err(PaintErrorKind::Infer),
        };
        Ok(raw.into())
    }
}

/// Convert layout geometry to a path primitive.
fn to_rect(aabb: &Aabb<Float>) -> Rect {
    let Aabb { origin, size } = aabb.map(f64::from);
    Rect::from_origin_size((origin.x, origin.y), (size.width, size.height))
}

/// Shrink `rect` so that a stroke of `width` along the result stays inside of
/// `rect`.
///
/// Also returns the width to use, limited to what fits. At half of the shorter
/// side, the stroke covers all of `rect`.
fn inset_stroke(rect: Rect, width: f64) -> (Rect, f64) {
    let width = width.min(rect.width().min(rect.height()) / 2.);
    (rect.inset(-width / 2.), width)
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

    fn resolve_stroke(
        &self,
        cx: &ShapeCx<'id, '_>,
        width: f64,
    ) -> Result<(Self::Path, f64), PaintErrorKind> {
        Ok(inset_stroke(cx.take(), width))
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

    fn resolve_stroke(
        &self,
        cx: &ShapeCx<'id, '_>,
        width: f64,
    ) -> Result<(Self::Path, f64), PaintErrorKind> {
        Ok(inset_stroke(cx.give()?, width))
    }
}

/// The whole area of the surrounding layout term, with rounded corners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rounded<'id> {
    /// Radius of all corners.
    pub radius: Length<'id>,
}

/// The whole area of the surrounding layout term, with corners rounded by
/// `radius`.
///
/// The radius is limited to half of the shorter side. Strokes that are more
/// than twice as wide as the radius have square corners.
#[must_use = "constructor"]
pub fn rounded<'id>(radius: impl Into<Length<'id>>) -> Rounded<'id> {
    Rounded {
        radius: radius.into(),
    }
}

impl<'id> Shape<'id> for Rounded<'id> {
    type Path = RoundedRect;

    fn resolve(&self, cx: &ShapeCx<'id, '_>) -> Result<Self::Path, PaintErrorKind> {
        Ok(cx.take().to_rounded_rect(cx.length(self.radius)?))
    }

    fn resolve_stroke(
        &self,
        cx: &ShapeCx<'id, '_>,
        width: f64,
    ) -> Result<(Self::Path, f64), PaintErrorKind> {
        let (rect, width) = inset_stroke(cx.take(), width);
        // Corners of the outer edge should have the requested radius.
        let radius = (cx.length(self.radius)? - width / 2.).max(0.);
        Ok((rect.to_rounded_rect(radius), width))
    }
}

/// A straight line between two marked layout terms.
#[derive(Debug, Clone, Copy)]
pub struct Line<'id> {
    /// The term that the line starts in.
    pub from: MarkerRef<'id>,
    /// The term that the line ends in.
    pub to: MarkerRef<'id>,
}

/// A straight line connecting the centers of two marked layout terms.
///
/// Mark a [`point`] to use an exact position. The terms can be anywhere in the
/// tree.
///
/// Use [`Shape::stroke`] to draw it, as a line has no interior to fill.
///
/// [`point`]: expie_layout::term::point
#[must_use = "constructor"]
pub const fn line<'id>(from: MarkerRef<'id>, to: MarkerRef<'id>) -> Line<'id> {
    Line { from, to }
}

impl<'id> Shape<'id> for Line<'id> {
    type Path = kurbo::Line;

    fn resolve(&self, cx: &ShapeCx<'id, '_>) -> Result<Self::Path, PaintErrorKind> {
        let [from, to] = [cx.take_of(self.from)?, cx.take_of(self.to)?];
        Ok(kurbo::Line::new(from.center(), to.center()))
    }
}
