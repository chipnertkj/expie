//! Text [`Term`] with a single style.

use std::{borrow::Cow, panic::Location, rc::Rc};

use expie_elab::{EffectDialect, Host, Marker, PassCx, Term};
use expie_layout::{
    LayoutPass, LayoutVar, Rule, Sizing, TermInfo,
    primitive::{Axes, Length, aa_size, unit::SceneMetrics},
};
use expie_paint::{
    PaintPass, ShapeCx,
    error::PaintErrorKind,
    glyphs::{Glyph, GlyphPaint, GlyphRun, Glyphs},
    peniko::{Brush, color::palette::css},
};
use expie_solver::Seed;
use parley::{FontFamily, FontStyle, FontWeight, GenericFamily, PositionedLayoutItem};

use crate::{
    TextStore,
    cache::{Lines, TextKey},
};

/// Text [`Term`] with a single style.
#[derive(Debug)]
pub struct Text<'id> {
    /// The text itself.
    pub content: Cow<'static, str>,
    /// Font of the text.
    pub font: Font,
    /// Brush for the glyphs, relative to the area of the text.
    pub brush: Brush,
    /// Identity marker for this occurrence.
    pub marker: Option<Marker<'id>>,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Font properties of a [`Text`].
#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    /// Font to use, with fallbacks.
    pub family: FontFamily<'static>,
    /// Size of the font. [`Length::Infer`] selects the default size.
    pub size: Length<'static>,
    /// Weight of the font.
    pub weight: FontWeight,
    /// Slant of the font.
    pub style: FontStyle,
}

impl Default for Font {
    fn default() -> Self {
        Self {
            family: GenericFamily::SystemUi.into(),
            size: Length::Infer,
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
        }
    }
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
        font: Font::default(),
        brush: css::BLACK.into(),
        marker: None,
        location: Location::caller(),
    }
}

impl<'id> Text<'id> {
    /// Set the size of the font.
    #[must_use = "builder"]
    pub fn size(mut self, size: impl Into<Length<'static>>) -> Self {
        self.font.size = size.into();
        self
    }

    /// Set the font.
    ///
    /// Accepts a [`GenericFamily`] or a list of names in the format of the CSS
    /// `font-family` property, e.g. `"Inter, sans-serif"`.
    #[must_use = "builder"]
    pub fn family(mut self, family: impl Into<FontFamily<'static>>) -> Self {
        self.font.family = family.into();
        self
    }

    /// Set the weight of the font.
    #[must_use = "builder"]
    pub const fn weight(mut self, weight: FontWeight) -> Self {
        self.font.weight = weight;
        self
    }

    /// Set the weight of the font to [`FontWeight::BOLD`].
    #[must_use = "builder"]
    pub const fn bold(self) -> Self {
        self.weight(FontWeight::BOLD)
    }

    /// Set the slant of the font to [`FontStyle::Italic`].
    #[must_use = "builder"]
    pub const fn italic(mut self) -> Self {
        self.font.style = FontStyle::Italic;
        self
    }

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
            font,
            brush,
            marker,
            location,
        } = self;
        cx.register(marker, |cx, node| {
            let info = TermInfo::new("text", location, Axes::uniform(Sizing::Own));
            cx.register_layout(node, info);
            let key = TextKey {
                content,
                font_size: font_size(font.size, cx.scene_metrics()),
                family: font.family,
                weight: font.weight,
                style: font.style,
            };
            let store: &TextStore = cx.store().as_ref();
            let lines = Rc::clone(store.shape(key).unwrapped());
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

/// Convert the size of a font to pixels.
fn font_size(size: Length<'static>, metrics: SceneMetrics) -> f32 {
    /// Default size in scene units.
    const DEFAULT: i32 = 16;
    let size = size
        .to_layout(metrics)
        .or_else(|_| Length::from(DEFAULT).to_layout(metrics));
    size.map_or(0., |size| size.raw().max(0.))
}

/// Glyphs of a [`Text`].
#[derive(Debug)]
struct TextGlyphs {
    /// Lines to draw.
    lines: Rc<Lines>,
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
