//! Style of text.

use expie_layout::primitive::{Length, unit::SceneMetrics};
use expie_paint::peniko::{Brush, color::palette::css};
use parley::LineHeight;
pub use parley::{Alignment, FontFamily, FontStyle, FontWeight, GenericFamily, VerticalAlign};

pub use crate::feature::Feature;
use crate::{cache::FontKey, feature};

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
    /// Height of lines, as a multiple of the font size.
    pub line_height: Option<f32>,
    /// Extra space between letters.
    pub letter_spacing: Option<Length<'static>>,
    /// Extra space between words.
    pub word_spacing: Option<Length<'static>>,
    /// Optional features of the font, added to those of the surrounding text.
    pub features: Vec<Feature>,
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
            line_height: None,
            letter_spacing: None,
            word_spacing: None,
            features: Vec::new(),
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

    /// Set the height of lines, as a multiple of the font size.
    ///
    /// The default depends on the font.
    #[must_use = "builder"]
    fn line_height(mut self, line_height: f32) -> Self {
        self.style_mut().line_height = Some(line_height);
        self
    }

    /// Set the extra space between letters.
    ///
    /// Negative values move them closer together.
    #[must_use = "builder"]
    fn letter_spacing(mut self, spacing: impl Into<Length<'static>>) -> Self {
        self.style_mut().letter_spacing = Some(spacing.into());
        self
    }

    /// Set the extra space between words.
    ///
    /// Negative values move them closer together.
    #[must_use = "builder"]
    fn word_spacing(mut self, spacing: impl Into<Length<'static>>) -> Self {
        self.style_mut().word_spacing = Some(spacing.into());
        self
    }

    /// Change an optional feature of the font.
    ///
    /// Can be used several times. Other features stay the same as in the
    /// surrounding text.
    #[must_use = "builder"]
    fn feature(mut self, feature: Feature) -> Self {
        self.style_mut().features.push(feature);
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
                size: to_pixels(Some(SIZE.into()), metrics).unwrap_or(0.),
                weight: FontWeight::NORMAL,
                slant: FontStyle::Normal,
                line_height: LineHeight::NORMAL,
                letter_spacing: 0.,
                word_spacing: 0.,
                features: Vec::new(),
            },
            paint: PaintStyle {
                brush: css::BLACK.into(),
                underline: false,
                strikethrough: false,
            },
        }
    }

    /// Replace the properties that are set in `style`.
    // PERF: Changing them in place avoids copying brushes and fonts for each
    // text.
    pub(crate) fn apply(&mut self, style: TextStyle, metrics: SceneMetrics) {
        let Self { font, paint } = self;
        let TextStyle {
            family,
            size,
            weight,
            slant,
            line_height,
            letter_spacing,
            word_spacing,
            features,
            brush,
            underline,
            strikethrough,
        } = style;
        let size = to_pixels(size, metrics).map(|size| size.max(0.));
        replace(&mut font.family, family);
        replace(&mut font.size, size);
        replace(&mut font.weight, weight);
        replace(&mut font.slant, slant);
        replace(
            &mut font.line_height,
            line_height.map(LineHeight::FontSizeRelative),
        );
        replace(&mut font.letter_spacing, to_pixels(letter_spacing, metrics));
        replace(&mut font.word_spacing, to_pixels(word_spacing, metrics));
        feature::merge(&mut font.features, features);
        replace(&mut paint.brush, brush);
        replace(&mut paint.underline, underline);
        replace(&mut paint.strikethrough, strikethrough);
    }
}

/// Replace `target`, if there is a new value for it.
fn replace<T>(target: &mut T, value: Option<T>) {
    if let Some(value) = value {
        *target = value;
    }
}

/// Convert a length to pixels, unless it is missing or [`Length::Infer`].
pub(crate) fn to_pixels(length: Option<Length<'static>>, metrics: SceneMetrics) -> Option<f32> {
    Some(length?.to_layout(metrics).ok()?.raw())
}
