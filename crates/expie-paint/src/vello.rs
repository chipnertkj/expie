//! Rendering into a vello [`Scene`].
//!
//! This is the only module that depends on the renderer.

use std::{fmt::Debug, panic::Location};

use ::vello::Scene;
use expie_elab::Hierarchy;
use expie_layout::primitive::{Float, Layout, unit::SceneMetrics};

use crate::{
    PaintStore, Shape, ShapeCx,
    error::{PaintError, PaintErrorKind},
    kurbo::{self, Affine, Cap, Join},
    peniko::Fill,
    store::PaintOp,
    term::{Paint, Stroke},
};

/// Dyn-compatible drawing of a [`Paint`] with any [`Shape`].
pub(crate) trait Draw<'id>: Debug {
    /// Draw into `scene`, resolving the shape using `cx`.
    fn draw(&self, cx: &ShapeCx<'id, '_>, scene: &mut Scene) -> Result<(), PaintErrorKind>;

    /// Source location to report in errors.
    fn location(&self) -> &'static Location<'static>;
}

impl<'id, S: Shape<'id>> Draw<'id> for Paint<'id, S> {
    fn draw(&self, cx: &ShapeCx<'id, '_>, scene: &mut Scene) -> Result<(), PaintErrorKind> {
        // Brushes are relative to the area, while shapes use scene coordinates.
        let brush_transform = Some(Affine::translate(cx.take().origin().to_vec2()));
        if let Some(brush) = &self.fill {
            let path = self.shape.resolve(cx)?;
            let rule = Fill::NonZero;
            scene.fill(rule, Affine::IDENTITY, brush, brush_transform, &path);
        }
        if let Some(Stroke { brush, width }) = &self.stroke {
            let width = cx.length(*width)?;
            let (path, width) = self.shape.resolve_stroke(cx, width)?;
            if width > 0. {
                // Keep box corners and line ends sharp.
                let style = kurbo::Stroke::new(width)
                    .with_join(Join::Miter)
                    .with_caps(Cap::Butt);
                scene.stroke(&style, Affine::IDENTITY, brush, brush_transform, &path);
            }
        }
        Ok(())
    }

    fn location(&self) -> &'static Location<'static> {
        self.location
    }
}

impl<'id> PaintStore<'id> {
    /// Draw all collected paints into a new [`Scene`].
    ///
    /// Hosts that embed a [`PaintStore`] in their own store should call this
    /// from [`Host::finalize_pass`], after solving `layout` for the same
    /// `hierarchy`. Pass the same `scene_metrics` that the [`LayoutStore`] was
    /// created with, so that paints are scaled along with the layout.
    ///
    /// [`Host::finalize_pass`]: expie_elab::Host::finalize_pass
    /// [`LayoutStore`]: expie_layout::LayoutStore
    ///
    /// # Errors
    /// If a paint depends on geometry that is not a part of `layout`. See
    /// [`PaintErrorKind`] for all of the reasons.
    pub fn render(
        &self,
        hierarchy: &Hierarchy<'id>,
        layout: &Layout<'id, Float>,
        scene_metrics: SceneMetrics,
    ) -> Result<Scene, PaintError> {
        let mut scene = Scene::new();
        for PaintOp { node, paint } in &self.ops {
            ShapeCx::new(hierarchy, layout, scene_metrics, *node)
                .and_then(|cx| paint.draw(&cx, &mut scene))
                .map_err(|kind| PaintError {
                    kind,
                    location: paint.location(),
                })?;
        }
        Ok(scene)
    }
}
