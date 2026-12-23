//! Painted runs of positioned glyphs.

use std::{fmt::Debug, panic::Location};

use crate::{
    error::PaintErrorKind,
    kurbo::Rect,
    peniko::{Brush, FontData},
    shape::ShapeCx,
};

/// A source of [`GlyphRun`]s, drawn by [`PaintPass::push_glyphs`].
///
/// [`PaintPass::push_glyphs`]: crate::PaintPass::push_glyphs
pub trait Glyphs<'id>: Debug + 'id {
    /// Call `draw` for each run, in drawing order.
    ///
    /// # Errors
    /// If the layout does not provide the geometry the glyphs depend on.
    fn runs(
        &self,
        cx: &ShapeCx<'id, '_>,
        draw: &mut dyn FnMut(GlyphRun<'_>),
    ) -> Result<(), PaintErrorKind>;
}

/// A sequence of glyphs that share a font, size and brush.
#[derive(Debug, Clone, Copy)]
pub struct GlyphRun<'a> {
    /// Font that contains the glyphs.
    pub font: &'a FontData,
    /// Size of the font in pixels.
    pub font_size: f32,
    /// Position on each axis of a variable font, as 2.14 fixed point numbers.
    ///
    /// Empty for the default instance.
    pub normalized_coords: &'a [i16],
    /// Angle in degrees to slant upright glyphs by, for fonts without italics.
    pub skew: Option<f32>,
    /// Whether to thicken the glyphs, for fonts without a bold weight.
    pub embolden: bool,
    /// Brush for the glyphs, relative to the area of the layout term.
    pub brush: &'a Brush,
    /// Glyphs to draw.
    pub glyphs: &'a [Glyph],
    /// Lines to draw below the glyphs using the same brush, e.g. an underline.
    ///
    /// Relative to the area of the layout term.
    pub decorations: &'a [Rect],
}

/// A single glyph of a [`GlyphRun`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    /// Index of the glyph in the font.
    pub id: u32,
    /// Horizontal position of the glyph's origin, relative to the area of the
    /// layout term.
    pub x: f32,
    /// Vertical position of the baseline, relative to the area of the layout
    /// term.
    pub y: f32,
}

/// [`Glyphs`] with a source location.
#[derive(Debug, Clone)]
pub struct GlyphPaint<G> {
    /// The glyphs to draw.
    pub glyphs: G,
    /// Source location to report in errors.
    pub location: &'static Location<'static>,
}
