//! Contents of a [`Text`].
//!
//! [`Text`]: crate::term::Text

use std::borrow::Cow;

use expie_elab::{EffectDialect, Host, PassCx, for_each_tuple_12};
use expie_layout::LayoutPass;

use crate::{
    cache::SpanKey,
    style::{PaintStyle, ResolvedStyle, TextStyle},
    term::Span,
};

/// Part of the contents of a [`Text`].
///
/// Strings, [`Span`]s, and tuples or collections of them are items.
///
/// [`Text`]: crate::term::Text
/// [`Span`]: crate::term::Span
pub trait TextItem<'id, H, D, E> {
    /// Add this item to the end of the text.
    fn add(self, cx: &mut TextCx<'_, 'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect;
}

/// Context for adding [`TextItem`]s to a text.
#[derive(derive_more::Debug)]
pub struct TextCx<'cx, 'id, 'host, 'pass, H: Host, D: EffectDialect, E> {
    /// Pass context scoped to the text.
    #[debug("PassCx")]
    cx: &'cx mut PassCx<'id, 'host, 'pass, H, D, E>,
    /// Style of the items being added.
    style: ResolvedStyle,
    /// Whether the items being added are inside of a span.
    in_span: bool,
    /// Everything added so far.
    content: TextContent,
}

/// Contents collected from [`TextItem`]s.
#[derive(Debug, Default)]
pub(crate) struct TextContent {
    /// Text of all items.
    pub(crate) text: Cow<'static, str>,
    /// Parts of the text that are inside of spans.
    pub(crate) spans: Vec<SpanKey>,
    /// Style outside of spans, followed by the style of each span.
    pub(crate) styles: Vec<PaintStyle>,
}

impl<'cx, 'id, 'host, 'pass, H, D, E> TextCx<'cx, 'id, 'host, 'pass, H, D, E>
where
    H: Host,
    D: EffectDialect,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
{
    /// Collect the contents of a text that has the given style.
    pub(crate) fn collect(
        cx: &'cx mut PassCx<'id, 'host, 'pass, H, D, E>,
        style: ResolvedStyle,
        items: impl TextItem<'id, H, D, E>,
    ) -> TextContent {
        let content = TextContent {
            styles: vec![style.paint.clone()],
            ..TextContent::default()
        };
        let mut cx = Self {
            cx,
            style,
            in_span: false,
            content,
        };
        items.add(&mut cx);
        cx.content
    }

    /// Change the style of everything added inside of `f`.
    fn with_style(&mut self, style: TextStyle, f: impl FnOnce(&mut Self)) {
        let nested = self.style.nested(style, self.cx.scene_metrics());
        let style = std::mem::replace(&mut self.style, nested);
        let in_span = std::mem::replace(&mut self.in_span, true);
        f(self);
        self.style = style;
        self.in_span = in_span;
    }
}

impl<H: Host, D: EffectDialect, E> TextCx<'_, '_, '_, '_, H, D, E> {
    /// Add text using the current style.
    fn push_str(&mut self, text: Cow<'static, str>) {
        let content = &mut self.content;
        let start = content.text.len();
        if start == 0 {
            // PERF: Most texts are a single string, which is used as it is.
            content.text = text;
        } else {
            content.text.to_mut().push_str(&text);
        }
        let range = start..content.text.len();
        if self.in_span && !range.is_empty() {
            let ResolvedStyle { font, paint } = self.style.clone();
            content.spans.push(SpanKey { range, font });
            content.styles.push(paint);
        }
    }
}

/// Implement [`TextItem`] for a type of string.
macro_rules! impl_string_item {
    ($string:ty) => {
        impl<'id, H, D, E> TextItem<'id, H, D, E> for $string {
            fn add(self, cx: &mut TextCx<'_, 'id, '_, '_, H, D, E>)
            where
                H: Host,
                D: EffectDialect,
            {
                cx.push_str(self.into());
            }
        }
    };
}

impl_string_item!(&'static str);
impl_string_item!(String);
impl_string_item!(Cow<'static, str>);

impl<'id, H, D, E, I> TextItem<'id, H, D, E> for Span<I>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
    I: TextItem<'id, H, D, E>,
{
    fn add(self, cx: &mut TextCx<'_, 'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        cx.with_style(self.style, |cx| self.items.add(cx));
    }
}

/// Implement [`TextItem`] for a tuple of items.
macro_rules! impl_tuple_item {
    ($($name:ident),* $(,)?) => {
        impl<'id, HOST, DIALECT, EFFECT, $($name),*> TextItem<'id, HOST, DIALECT, EFFECT> for ($($name),*,)
        where
            $($name: TextItem<'id, HOST, DIALECT, EFFECT>),*
        {
            fn add(self, cx: &mut TextCx<'_, 'id, '_, '_, HOST, DIALECT, EFFECT>)
            where
                HOST: Host,
                DIALECT: EffectDialect,
            {
                #[allow(non_snake_case, reason = "macro expansion")]
                let ($($name),*,) = self;
                $($name.add(cx);)*
            }
        }
    };
}

for_each_tuple_12!(impl_tuple_item);

/// Implement [`TextItem`] for a collection of items.
macro_rules! impl_collection_item {
    ($collection:ty $(, const $len:ident)?) => {
        impl<'id, H, D, E, I $(, const $len: usize)?> TextItem<'id, H, D, E> for $collection
        where
            I: TextItem<'id, H, D, E>,
        {
            fn add(self, cx: &mut TextCx<'_, 'id, '_, '_, H, D, E>)
            where
                H: Host,
                D: EffectDialect,
            {
                for item in self {
                    item.add(cx);
                }
            }
        }
    };
}

impl_collection_item!(Option<I>);
impl_collection_item!(Vec<I>);
impl_collection_item!([I; N], const N);
