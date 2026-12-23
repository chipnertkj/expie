//! Part of a [`Text`] with its own style.
//!
//! [`Text`]: crate::term::Text

use std::borrow::Cow;

use crate::style::{Styled, TextStyle};

/// Part of a [`Text`] with its own style.
///
/// [`Text`]: crate::term::Text
#[derive(Debug, Clone)]
pub struct Span {
    /// Text of the span.
    pub content: Cow<'static, str>,
    /// Style of the span.
    pub style: TextStyle,
}

/// Build a [`Span`] to use with [`Text::append`].
///
/// Set its style using methods of [`Styled`].
///
/// [`Text::append`]: crate::term::Text::append
#[must_use = "constructor"]
pub fn span(content: impl Into<Cow<'static, str>>) -> Span {
    Span {
        content: content.into(),
        style: TextStyle::default(),
    }
}

impl<T: Into<Cow<'static, str>>> From<T> for Span {
    fn from(content: T) -> Self {
        span(content)
    }
}

impl Styled for Span {
    fn style_mut(&mut self) -> &mut TextStyle {
        &mut self.style
    }
}
