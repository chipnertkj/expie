//! Text [`Term`] with a single style.

use std::{borrow::Cow, panic::Location};

use expie_elab::{EffectDialect, Host, Marker, PassCx, Term};
use expie_layout::{
    LayoutPass, LayoutVar, Rule, Sizing, TermInfo,
    primitive::{Axes, aa_size, unit::SceneUnit},
};
use expie_paint::{
    PaintPass, ShapeCx,
    error::PaintErrorKind,
    glyphs::{Glyph, GlyphPaint, GlyphRun, Glyphs},
    peniko::{Brush, color::palette::css},
};
use expie_solver::Seed;
use parley::PositionedLayoutItem;

use crate::{TextStore, engine::Lines};

/// Default size of the font.
const FONT_SIZE: SceneUnit = SceneUnit(16.);

/// Text [`Term`] with a single style.
#[derive(Debug)]
pub struct Text<'id> {
    /// The text itself.
    pub content: Cow<'static, str>,
    /// Brush for the glyphs, relative to the area of the text.
    pub brush: Brush,
    /// Identity marker for this occurrence.
    pub marker: Option<Marker<'id>>,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Build a [`Text`].
///
/// # Text
/// A layout and paint [`Term`] that takes the size of its text.
///
/// Lines are split at line breaks in `content`. The default style is black, 16
/// scene units tall, and uses the font of the system's user interface.
#[must_use = "constructor"]
#[track_caller]
pub fn text<'id>(content: impl Into<Cow<'static, str>>) -> Text<'id> {
    Text {
        content: content.into(),
        brush: css::BLACK.into(),
        marker: None,
        location: Location::caller(),
    }
}

impl<'id> Text<'id> {
    /// Set the brush for the glyphs.
    ///
    /// Gradients and images are positioned relative to the area of the text.
    #[must_use = "builder"]
    pub fn fill(mut self, brush: impl Into<Brush>) -> Self {
        self.brush = brush.into();
        self
    }

    /// Attach a [`Marker`] for this occurrence.
    #[must_use = "builder"]
    pub const fn mark(mut self, marker: Marker<'id>) -> Self {
        self.marker = Some(marker);
        self
    }
}

impl<'id, H, D, E> Term<'id, H, D, E> for Text<'id>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id> + PaintPass<'id>,
    H::Store<'id>: AsRef<TextStore>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let Self {
            content,
            brush,
            marker,
            location,
        } = self;
        cx.register(marker, |cx, node| {
            let info = TermInfo::new("text", location, Axes::uniform(Sizing::Own));
            cx.register_layout(node, info);
            let font_size = FONT_SIZE.to_layout(cx.scene_metrics()).raw();
            let store: &TextStore = cx.store().as_ref();
            let lines = store.shape(&content, font_size);
            // Whole pixels keep the terms placed after the text sharp.
            let size = aa_size(lines.width().ceil(), lines.height().ceil());
            cx.with_rule(node, Rule::Size, |cx| {
                cx.extend_constraints(LayoutVar::size_take(node).merge(size, Seed::authorative));
            });
            let glyphs = TextGlyphs { lines };
            let paint = GlyphPaint {
                glyphs,
                brush,
                location,
            };
            cx.push_glyphs(Some(node), paint);
        });
    }
}

/// Glyphs of a [`Text`].
#[derive(Debug)]
struct TextGlyphs {
    /// Lines to draw.
    lines: Lines,
}

impl<'id> Glyphs<'id> for TextGlyphs {
    fn runs(
        &self,
        _cx: &ShapeCx<'id, '_>,
        draw: &mut dyn FnMut(GlyphRun<'_>),
    ) -> Result<(), PaintErrorKind> {
        // PERF: Both buffers are reused by all runs of the text.
        let mut glyphs = Vec::new();
        let mut coords = Vec::new();
        for item in self.lines.lines().flat_map(|line| line.items()) {
            let PositionedLayoutItem::GlyphRun(positioned) = item else {
                continue;
            };
            let run = positioned.run();
            glyphs.clear();
            glyphs.extend(positioned.positioned_glyphs().map(|glyph| Glyph {
                id: glyph.id,
                x: glyph.x,
                y: glyph.y,
            }));
            coords.clear();
            coords.extend(run.normalized_coords().iter().map(|coord| coord.to_bits()));
            draw(GlyphRun {
                font: run.font(),
                font_size: run.font_size(),
                normalized_coords: &coords,
                skew: run.synthesis().skew(),
                embolden: run.synthesis().embolden(),
                glyphs: &glyphs,
            });
        }
        Ok(())
    }
}
