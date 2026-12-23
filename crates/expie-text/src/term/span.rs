//! Part of a [`Text`] with its own style.
//!
//! [`Text`]: crate::term::Text

use std::borrow::Cow;

use expie_layout::primitive::Length;
use expie_paint::peniko::Brush;
use parley::{FontFamily, FontStyle, FontWeight};

/// Part of a [`Text`] with its own style.
///
/// Properties set to [`None`] are the same as in the rest of the text.
///
/// [`Text`]: crate::term::Text
#[derive(Debug, Clone)]
pub struct Span {
    /// Text of the span.
    pub content: Cow<'static, str>,
    /// Font to use, with fallbacks.
    pub family: Option<FontFamily<'static>>,
    /// Size of the font.
    pub size: Option<Length<'static>>,
    /// Weight of the font.
    pub weight: Option<FontWeight>,
    /// Slant of the font.
    pub style: Option<FontStyle>,
    /// Brush for the glyphs, relative to the area of the whole text.
    pub brush: Option<Brush>,
}

/// Build a [`Span`] to use with [`Text::append`].
///
/// [`Text::append`]: crate::term::Text::append
#[must_use = "constructor"]
pub fn span(content: impl Into<Cow<'static, str>>) -> Span {
    Span {
        content: content.into(),
        family: None,
        size: None,
        weight: None,
        style: None,
        brush: None,
    }
}

impl<T: Into<Cow<'static, str>>> From<T> for Span {
    fn from(content: T) -> Self {
        span(content)
    }
}

impl Span {
    /// Set the size of the font.
    #[must_use = "builder"]
    pub fn size(mut self, size: impl Into<Length<'static>>) -> Self {
        self.size = Some(size.into());
        self
    }

    /// Set the font.
    ///
    /// Accepts the same values as [`Text::family`].
    ///
    /// [`Text::family`]: crate::term::Text::family
    #[must_use = "builder"]
    pub fn family(mut self, family: impl Into<FontFamily<'static>>) -> Self {
        self.family = Some(family.into());
        self
    }

    /// Set the weight of the font.
    #[must_use = "builder"]
    pub const fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = Some(weight);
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
        self.style = Some(FontStyle::Italic);
        self
    }

    /// Set the brush for the glyphs.
    ///
    /// Gradients and images are positioned relative to the area of the whole
    /// text.
    #[must_use = "builder"]
    pub fn fill(mut self, brush: impl Into<Brush>) -> Self {
        self.brush = Some(brush.into());
        self
    }
}
