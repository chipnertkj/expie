//! Rendering into a vello [`Scene`].
//!
//! This is the only module that depends on the renderer.

use std::{fmt::Debug, panic::Location};

use ::vello::{FontEmbolden, Scene};
use expie_elab::Hierarchy;
use expie_layout::primitive::{Layout, unit::SceneMetrics};

use crate::{
    PaintStore,
    dash::DashPattern,
    error::{PaintError, PaintErrorKind},
    glyphs::{GlyphPaint, GlyphRun, Glyphs},
    image::ImagePaint,
    kurbo,
    kurbo::{Affine, Cap, Diagonal2, Join, Rect},
    outline::Outline,
    peniko::{BlendMode, Brush, Fill},
    shape::{Shape, ShapeCx},
    store::PaintOp,
    term::{Dash, Paint, Stroke, StrokeStyle},
};

/// Clip for layers that should show all of their contents, since vello requires
/// one.
///
/// The bounds are far outside of any screen, and exact as [`f32`]s.
const UNCLIPPED: Rect = Rect::new(-1e6, -1e6, 1e6, 1e6);

/// Shortest dash pattern to draw, in pixels.
// PERF: Every dash becomes a separate path, so very short patterns could take
// up all memory without being visible.
const MIN_DASH_PERIOD: f64 = 0.1;

/// Shortest dash to draw, in pixels.
///
/// Vello leaves out lines without any length, along with their caps.
const MIN_DASH: f64 = 0.01;

/// How far to move outlines of emboldened glyphs, relative to the font size.
const EMBOLDEN: f64 = 1. / 48.;

/// Dyn-compatible drawing of a [`Paint`], [`GlyphPaint`] or [`ImagePaint`].
pub(crate) trait Draw<'id>: Debug {
    /// Draw into `scene`, resolving the shape using `cx`.
    fn draw(&self, cx: &ShapeCx<'id, '_>, scene: &mut Scene) -> Result<(), PaintErrorKind>;

    /// Source location to report in errors.
    fn location(&self) -> &'static Location<'static>;
}

impl<'id, S: Shape<'id>> Draw<'id> for Paint<'id, S> {
    fn draw(&self, cx: &ShapeCx<'id, '_>, scene: &mut Scene) -> Result<(), PaintErrorKind> {
        if let Some(brush) = &self.fill {
            let path = self.shape.resolve(cx)?;
            let rule = Fill::NonZero;
            let brush_transform = brush_transform(brush, cx);
            scene.fill(rule, Affine::IDENTITY, brush, brush_transform, &path);
        }
        if let Some(stroke) = &self.stroke {
            self.draw_stroke(stroke, cx, scene)?;
        }
        Ok(())
    }

    fn location(&self) -> &'static Location<'static> {
        self.location
    }
}

impl<'id, S: Shape<'id>> Paint<'id, S> {
    /// Draw a stroke along the outline of the shape.
    ///
    /// # Errors
    /// If the shape or a length can't be resolved.
    fn draw_stroke(
        &self,
        stroke: &Stroke<'id>,
        cx: &ShapeCx<'id, '_>,
        scene: &mut Scene,
    ) -> Result<(), PaintErrorKind> {
        let Stroke { brush, width } = stroke;
        let width = cx.length(*width)?;
        let (path, width) = self.shape.resolve_stroke(cx, width)?;
        if width <= 0. {
            return Ok(());
        }
        let StrokeStyle {
            cap,
            join,
            dash,
            dash_phase,
        } = self.stroke_style;
        let style = kurbo::Stroke::new(width).with_join(join).with_caps(cap);
        let brush_transform = brush_transform(brush, cx);
        let dash = dash.map(|dash| dash_lengths(dash, cx)).transpose()?;
        let pattern = dash.flatten().and_then(|[on, off]| {
            let pattern = DashPattern::along(&path, on, off, dash_phase)?;
            Some((on, pattern))
        });
        let Some((on, pattern)) = pattern else {
            scene.stroke(&style, Affine::IDENTITY, brush, brush_transform, &path);
            return Ok(());
        };
        // Dots in corners should be as round as the others.
        let is_dotted = cap == Cap::Round && on <= MIN_DASH;
        let join = if is_dotted { Join::Round } else { join };
        let DashPattern {
            path,
            offset,
            lengths,
        } = pattern;
        let style = style.with_join(join).with_dashes(offset, lengths);
        scene.stroke(&style, Affine::IDENTITY, brush, brush_transform, &path);
        Ok(())
    }
}

/// Get the lengths of a dash and a gap in pixels, or [`None`] if the line
/// should be solid.
///
/// # Errors
/// If a length can't be resolved.
fn dash_lengths<'id>(
    dash: Dash<'id>,
    cx: &ShapeCx<'id, '_>,
) -> Result<Option<[f64; 2]>, PaintErrorKind> {
    let Dash { on, off } = dash;
    let [on, off] = [cx.length(on)?.max(MIN_DASH), cx.length(off)?];
    let is_visible = off > 0. && on + off >= MIN_DASH_PERIOD;
    Ok(is_visible.then_some([on, off]))
}

/// Get the transform that places `brush` in the area of the layout term.
///
/// Brushes are relative to that area, while shapes use scene coordinates.
fn brush_transform(brush: &Brush, cx: &ShapeCx<'_, '_>) -> Option<Affine> {
    match brush {
        // PERF: Vello encodes the transform even if the brush does not use it,
        // and has to switch back to the previous one for the next path.
        Brush::Solid(_) => None,
        Brush::Gradient(_) | Brush::Image(_) => {
            Some(Affine::translate(cx.take().origin().to_vec2()))
        }
    }
}

/// Begin a layer limited to the interior of `outline`.
fn push_clip(scene: &mut Scene, outline: &Outline) {
    let (rule, transform) = (Fill::NonZero, Affine::IDENTITY);
    match outline {
        Outline::Rect(rect) => scene.push_clip_layer(rule, transform, rect),
        Outline::Rounded(rounded) => scene.push_clip_layer(rule, transform, rounded),
        Outline::Path(path) => scene.push_clip_layer(rule, transform, path),
    }
}

/// Move a horizontal line to whole pixels, given the vertical position that it
/// is relative to.
///
/// Keeps thin lines sharp, and at least one pixel thick.
fn snap_line(rect: Rect, origin: f64) -> Rect {
    let top = (origin + rect.y0).round() - origin;
    let height = rect.height().round().max(1.);
    Rect::new(rect.x0, top, rect.x1, top + height)
}

impl<'id, G: Glyphs<'id>> Draw<'id> for GlyphPaint<G> {
    fn draw(&self, cx: &ShapeCx<'id, '_>, scene: &mut Scene) -> Result<(), PaintErrorKind> {
        // Glyphs are positioned relative to the area, and so is the brush.
        let origin = cx.take().origin();
        let transform = Affine::translate(origin.to_vec2());
        self.glyphs.runs(cx, &mut |run| {
            let GlyphRun {
                font,
                font_size,
                normalized_coords,
                skew,
                embolden,
                brush,
                glyphs,
                decorations,
            } = run;
            for rect in decorations {
                let rect = snap_line(*rect, origin.y);
                scene.fill(Fill::NonZero, transform, brush, None, &rect);
            }
            let skew = skew.map(|angle| Affine::skew(f64::from(angle).to_radians().tan(), 0.));
            let amount = if embolden {
                f64::from(font_size) * EMBOLDEN
            } else {
                0.
            };
            let glyphs = glyphs.iter().map(|glyph| ::vello::Glyph {
                id: glyph.id,
                x: glyph.x,
                y: glyph.y,
            });
            scene
                .draw_glyphs(font)
                .font_size(font_size)
                .normalized_coords(normalized_coords)
                .font_embolden(FontEmbolden::new(Diagonal2::new(amount, amount)))
                .glyph_transform(skew)
                .transform(transform)
                // Also moves baselines to whole pixels, which keeps text sharp.
                .hint(true)
                .brush(brush)
                .draw(Fill::NonZero, glyphs);
        })
    }

    fn location(&self) -> &'static Location<'static> {
        self.location
    }
}

impl<'id> Draw<'id> for ImagePaint {
    fn draw(&self, cx: &ShapeCx<'id, '_>, scene: &mut Scene) -> Result<(), PaintErrorKind> {
        if let Some((visible, transform)) = self.place(cx.take()) {
            let rule = Fill::NonZero;
            scene.fill(
                rule,
                Affine::IDENTITY,
                &self.brush,
                Some(transform),
                &visible,
            );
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
        layout: &Layout<'id, f32>,
        scene_metrics: SceneMetrics,
    ) -> Result<Scene, PaintError> {
        let mut scene = Scene::new();
        for op in &self.ops {
            match op {
                PaintOp::Draw { node, draw } => {
                    ShapeCx::new(hierarchy, layout, scene_metrics, *node)
                        .and_then(|cx| draw.draw(&cx, &mut scene))
                        .map_err(|kind| PaintError {
                            kind,
                            location: draw.location(),
                        })?;
                }
                PaintOp::PushClip {
                    node,
                    shape,
                    location,
                } => {
                    let outline = ShapeCx::new(hierarchy, layout, scene_metrics, *node)
                        .and_then(|cx| shape.outline(&cx))
                        .map_err(|kind| PaintError { kind, location })?;
                    push_clip(&mut scene, &outline);
                }
                PaintOp::Region { .. } => {}
                PaintOp::PushOpacity(alpha) => {
                    let blend = BlendMode::default();
                    scene.push_layer(Fill::NonZero, blend, *alpha, Affine::IDENTITY, &UNCLIPPED);
                }
                PaintOp::PopLayer => scene.pop_layer(),
            }
        }
        Ok(scene)
    }
}
