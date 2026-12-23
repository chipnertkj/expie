//! Contents of a [`Text`].
//!
//! [`Text`]: crate::term::Text

use std::borrow::Cow;

use expie_elab::{EffectDialect, Host, NodeId, PassCx, Place, for_each_tuple_12};
use expie_layout::LayoutPass;

use crate::{
    arrange::InlineNode,
    cache::SpanKey,
    style::{PaintStyle, ResolvedStyle, TextStyle},
    term::Span,
};

/// Part of the contents of a [`Text`].
///
/// Strings, [`Span`]s, [`Inline`] terms, and tuples or collections of them are
/// items.
///
/// [`Text`]: crate::term::Text
/// [`Span`]: crate::term::Span
/// [`Inline`]: crate::term::Inline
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
    /// Node of the text.
    node: NodeId<'id>,
    /// Pass context scoped to the text.
    #[debug("PassCx")]
    cx: &'cx mut PassCx<'id, 'host, 'pass, H, D, E>,
    /// Style of the items being added.
    style: ResolvedStyle,
    /// Whether the items being added are inside of a span.
    in_span: bool,
    /// Everything added so far.
    content: TextContent<'id>,
}

/// Contents collected from [`TextItem`]s.
#[derive(Debug, Default)]
pub(crate) struct TextContent<'id> {
    /// Text of all items.
    pub(crate) text: Cow<'static, str>,
    /// Parts of the text that are inside of spans.
    pub(crate) spans: Vec<SpanKey>,
    /// Style of each span.
    pub(crate) styles: Vec<PaintStyle>,
    /// Terms within the text.
    pub(crate) inline: Vec<InlineNode<'id>>,
}

impl<'cx, 'id, 'host, 'pass, H, D, E> TextCx<'cx, 'id, 'host, 'pass, H, D, E>
where
    H: Host,
    D: EffectDialect,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id>,
{
    /// Collect the contents of a text that has the given style, and return
    /// both.
    pub(crate) fn collect(
        cx: &'cx mut PassCx<'id, 'host, 'pass, H, D, E>,
        node: NodeId<'id>,
        style: ResolvedStyle,
        items: impl TextItem<'id, H, D, E>,
    ) -> (ResolvedStyle, TextContent<'id>) {
        let mut cx = Self {
            node,
            cx,
            style,
            in_span: false,
            content: TextContent::default(),
        };
        items.add(&mut cx);
        (cx.style, cx.content)
    }

    /// Change the style of everything added inside of `f`.
    fn with_style(&mut self, style: TextStyle, f: impl FnOnce(&mut Self)) {
        let mut nested = self.style.clone();
        nested.apply(style, self.cx.scene_metrics());
        let style = std::mem::replace(&mut self.style, nested);
        let in_span = std::mem::replace(&mut self.in_span, true);
        f(self);
        self.style = style;
        self.in_span = in_span;
    }
}

impl<'id, 'host, 'pass, H: Host, D: EffectDialect, E> TextCx<'_, 'id, 'host, 'pass, H, D, E> {
    /// Get the node of the text.
    #[must_use = "getter"]
    pub(crate) const fn node(&self) -> NodeId<'id> {
        self.node
    }

    /// Get the pass context, targeting the text.
    #[must_use = "getter"]
    pub(crate) const fn pass(&mut self) -> &mut PassCx<'id, 'host, 'pass, H, D, E> {
        self.cx
    }

    /// Change the place of everything added inside of `f`.
    fn with_place(&mut self, place: Place, f: impl FnOnce(&mut Self)) {
        let previous = self.cx.replace_place(place);
        f(self);
        self.cx.replace_place(previous);
    }

    /// Add a character to be replaced by a term, and get its position in bytes.
    pub(crate) fn push_box(&mut self) -> usize {
        /// Reserved for objects that are not text.
        const OBJECT_REPLACEMENT: &str = "\u{FFFC}";
        let index = self.content.text.len();
        self.push_str(OBJECT_REPLACEMENT.into());
        index
    }

    /// Add a term to the space created by [`Self::push_box`].
    pub(crate) fn push_inline(&mut self, inline: InlineNode<'id>) {
        self.content.inline.push(inline);
    }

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
                let (place, mut position) = (cx.cx.place(), 0..);
                $(cx.with_place(place.child(position.next().unwrap_or_default()), |cx| $name.add(cx));)*
            }
        }
    };
}

for_each_tuple_12!(impl_tuple_item);

impl<'id, H, D, E, I: TextItem<'id, H, D, E>> TextItem<'id, H, D, E> for Option<I> {
    fn add(self, cx: &mut TextCx<'_, 'id, '_, '_, H, D, E>)
    where
        H: Host,
        D: EffectDialect,
    {
        if let Some(item) = self {
            item.add(cx);
        }
    }
}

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
                let (place, len) = (cx.cx.place(), self.len());
                for (index, item) in self.into_iter().enumerate() {
                    cx.with_place(place.item(index, len), |cx| item.add(cx));
                }
            }
        }
    };
}

impl_collection_item!(Vec<I>);
impl_collection_item!([I; N], const N);
