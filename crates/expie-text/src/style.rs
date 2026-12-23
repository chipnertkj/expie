//! Style of text.

use expie_layout::primitive::{Length, unit::SceneMetrics};
use expie_paint::peniko::{Brush, color::palette::css};
use parley::{FontFamily, FontStyle, FontWeight, GenericFamily};

use crate::cache::FontKey;

/// Style of a [`Text`] or [`Span`].
///
/// Properties set to [`None`] are taken from the surrounding text.
///
/// [`Text`]: crate::term::Text
/// [`Span`]: crate::term::Span
#[derive(Debug, Clone, Default)]
pub struct TextStyle {
    /// Font to use, with fallbacks.
    pub family: Option<FontFamily<'static>>,
    /// Size of the font.
    pub size: Option<Length<'static>>,
    /// Weight of the font.
    pub weight: Option<FontWeight>,
    /// Slant of the font.
    pub slant: Option<FontStyle>,
    /// Brush for the glyphs, relative to the area of the whole text.
    pub brush: Option<Brush>,
    /// Whether to draw a line below the text.
    pub underline: Option<bool>,
    /// Whether to draw a line through the text.
    pub strikethrough: Option<bool>,
}

impl TextStyle {
    /// Style without any properties.
    #[must_use = "constructor"]
    pub const fn new() -> Self {
        Self {
            family: None,
            size: None,
            weight: None,
            slant: None,
            brush: None,
            underline: None,
            strikethrough: None,
        }
    }
}

/// Methods for setting properties of a [`TextStyle`].
pub trait Styled: Sized {
    /// Get the style to change.
    #[must_use = "getter"]
    fn style_mut(&mut self) -> &mut TextStyle;

    /// Set the size of the font.
    #[must_use = "builder"]
    fn size(mut self, size: impl Into<Length<'static>>) -> Self {
        self.style_mut().size = Some(size.into());
        self
    }

    /// Set the font.
    ///
    /// Accepts a [`GenericFamily`] or a list of names in the format of the CSS
    /// `font-family` property, e.g. `"Inter, sans-serif"`.
    #[must_use = "builder"]
    fn family(mut self, family: impl Into<FontFamily<'static>>) -> Self {
        self.style_mut().family = Some(family.into());
        self
    }

    /// Set the weight of the font.
    #[must_use = "builder"]
    fn weight(mut self, weight: FontWeight) -> Self {
        self.style_mut().weight = Some(weight);
        self
    }

    /// Set the weight of the font to [`FontWeight::BOLD`].
    #[must_use = "builder"]
    fn bold(self) -> Self {
        self.weight(FontWeight::BOLD)
    }

    /// Set the slant of the font to [`FontStyle::Italic`].
    #[must_use = "builder"]
    fn italic(mut self) -> Self {
        self.style_mut().slant = Some(FontStyle::Italic);
        self
    }

    /// Set the brush for the glyphs.
    ///
    /// Gradients and images are positioned relative to the area of the whole
    /// text.
    #[must_use = "builder"]
    fn fill(mut self, brush: impl Into<Brush>) -> Self {
        self.style_mut().brush = Some(brush.into());
        self
    }

    /// Draw a line below the text.
    #[must_use = "builder"]
    fn underline(mut self) -> Self {
        self.style_mut().underline = Some(true);
        self
    }

    /// Draw a line through the text.
    #[must_use = "builder"]
    fn strikethrough(mut self) -> Self {
        self.style_mut().strikethrough = Some(true);
        self
    }
}

/// A [`TextStyle`] with a value for every property.
#[derive(Debug, Clone)]
pub(crate) struct ResolvedStyle {
    /// Properties that affect the shape of the text.
    pub(crate) font: FontKey,
    /// Properties that only affect how the text is drawn.
    pub(crate) paint: PaintStyle,
}

/// Properties that only affect how text is drawn.
#[derive(Debug, Clone)]
pub(crate) struct PaintStyle {
    /// Brush for the glyphs and lines.
    pub(crate) brush: Brush,
    /// Whether to draw a line below the text.
    pub(crate) underline: bool,
    /// Whether to draw a line through the text.
    pub(crate) strikethrough: bool,
}

impl ResolvedStyle {
    /// Get the default style.
    #[must_use = "constructor"]
    pub(crate) fn new(metrics: SceneMetrics) -> Self {
        /// Default size in scene units.
        const SIZE: i32 = 16;
        Self {
            font: FontKey {
                family: GenericFamily::SystemUi.into(),
                size: to_pixels(SIZE.into(), metrics).unwrap_or(0.),
                weight: FontWeight::NORMAL,
                slant: FontStyle::Normal,
            },
            paint: PaintStyle {
                brush: css::BLACK.into(),
                underline: false,
                strikethrough: false,
            },
        }
    }

    /// Get the style of text inside of this one.
    #[must_use = "constructor"]
    pub(crate) fn nested(&self, style: TextStyle, metrics: SceneMetrics) -> Self {
        let Self { font, paint } = self;
        let TextStyle {
            family,
            size,
            weight,
            slant,
            brush,
            underline,
            strikethrough,
        } = style;
        Self {
            font: FontKey {
                family: family.unwrap_or_else(|| font.family.clone()),
                size: size
                    .and_then(|size| to_pixels(size, metrics))
                    .unwrap_or(font.size),
                weight: weight.unwrap_or(font.weight),
                slant: slant.unwrap_or(font.slant),
            },
            paint: PaintStyle {
                brush: brush.unwrap_or_else(|| paint.brush.clone()),
                underline: underline.unwrap_or(paint.underline),
                strikethrough: strikethrough.unwrap_or(paint.strikethrough),
            },
        }
    }
}

/// Convert a size to pixels, unless it is [`Length::Infer`].
fn to_pixels(size: Length<'static>, metrics: SceneMetrics) -> Option<f32> {
    let size = size.to_layout(metrics).ok()?;
    Some(size.raw().max(0.))
}
