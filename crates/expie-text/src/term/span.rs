//! Part of a [`Text`] with its own style.
//!
//! [`Text`]: crate::term::Text

use crate::style::{Styled, TextStyle};

/// Part of a [`Text`] with its own style.
///
/// [`Text`]: crate::term::Text
#[derive(Debug, Clone)]
pub struct Span<I> {
    /// Contents of the span.
    pub items: I,
    /// Style of the span.
    pub style: TextStyle,
}

/// Build a [`Span`], a [`TextItem`] with its own style.
///
/// `items` can be a string, another span, or a tuple of them. Set the style
/// using methods of [`Styled`].
///
/// [`TextItem`]: crate::term::TextItem
#[must_use = "constructor"]
pub const fn span<I>(items: I) -> Span<I> {
    Span {
        items,
        style: TextStyle::new(),
    }
}

impl<I> Styled for Span<I> {
    fn style_mut(&mut self) -> &mut TextStyle {
        &mut self.style
    }
}
