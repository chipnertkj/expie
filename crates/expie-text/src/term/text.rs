//! Text [`Term`].

use std::{borrow::Cow, cell::OnceCell, panic::Location, rc::Rc, task::Poll};

use expie_elab::{EffectDialect, Host, Marker, NodeId, PassCx, Term};
use expie_layout::{
    AabbSlot, JobCx, LayoutJob, LayoutPass, LayoutStore, LayoutVar, ProtocolSlot, Rule, Sizing,
    TermInfo,
    error::JobError,
    helpers,
    primitive::{Axes, Axis, aa_size},
};
use expie_paint::{
    PaintPass, ShapeCx,
    error::PaintErrorKind,
    glyphs::{Glyph, GlyphPaint, GlyphRun, Glyphs},
};
use expie_solver::Seed;
use parley::{Alignment, PositionedLayoutItem};

use crate::{
    TextStore,
    cache::{Lines, ShapedText, SpanKey, TextKey},
    style::{PaintStyle, ResolvedStyle, Styled, TextStyle},
    term::Span,
};

/// Text [`Term`].
#[derive(Debug)]
pub struct Text<'id> {
    /// Text before the spans.
    pub content: Cow<'static, str>,
    /// Parts of the text with their own style.
    pub spans: Vec<Span>,
    /// Style of the text.
    pub style: TextStyle,
    /// Whether to wrap lines to the width of the parent.
    pub wrap: bool,
    /// Horizontal position of the lines.
    pub alignment: Alignment,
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
/// Lines are split at line breaks in `content`. Use [`Text::wrap`] to fit them
/// into the parent term as well.
///
/// Set the style using methods of [`Styled`], and use [`Text::append`] to mix
/// several of them.
///
/// The default style is black, 16 scene units tall, and uses the font of the
/// system's user interface.
#[must_use = "constructor"]
#[track_caller]
pub fn text<'id>(content: impl Into<Cow<'static, str>>) -> Text<'id> {
    Text {
        content: content.into(),
        spans: Vec::new(),
        style: TextStyle::default(),
        wrap: false,
        alignment: Alignment::Start,
        marker: None,
        location: Location::caller(),
    }
}

impl<'id> Text<'id> {
    /// Add text to the end, optionally with its own style.
    ///
    /// Accepts strings and [`span`]s.
    ///
    /// [`span`]: fn@crate::term::span
    #[must_use = "builder"]
    pub fn append(mut self, span: impl Into<Span>) -> Self {
        self.spans.push(span.into());
        self
    }

    /// Fill the width of the parent term, wrapping lines that are too long.
    ///
    /// The parent must have a width of its own, e.g. a [`frame`].
    ///
    /// [`frame`]: expie_layout::term::frame
    #[must_use = "builder"]
    pub const fn wrap(mut self) -> Self {
        self.wrap = true;
        self
    }

    /// Set the horizontal position of the lines.
    ///
    /// Lines are aligned to the width of the parent term when using
    /// [`Self::wrap`], and to the longest line otherwise.
    #[must_use = "builder"]
    pub const fn align(mut self, alignment: Alignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Attach a [`Marker`] for this occurrence.
    #[must_use = "builder"]
    pub const fn mark(mut self, marker: Marker<'id>) -> Self {
        self.marker = Some(marker);
        self
    }
}

impl Styled for Text<'_> {
    fn style_mut(&mut self) -> &mut TextStyle {
        &mut self.style
    }
}

impl<'id, H, D, E> Term<'id, H, D, E> for Text<'id>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id> + PaintPass<'id>,
    H::Store<'id>: AsMut<LayoutStore<'id>> + AsRef<TextStore>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let Self {
            mut content,
            spans,
            style,
            wrap,
            alignment,
            marker,
            location,
        } = self;
        cx.register(marker, |cx, node| {
            let sizing = Axes {
                horizontal: if wrap { Sizing::Fill } else { Sizing::Own },
                vertical: Sizing::Own,
            };
            cx.register_layout(node, TermInfo::new("text", location, sizing));
            let metrics = cx.scene_metrics();
            let base = ResolvedStyle::new(metrics).nested(style, metrics);
            let mut paint = vec![base.paint.clone()];
            let spans = spans.into_iter().map(|span| {
                let start = content.len();
                content.to_mut().push_str(&span.content);
                let ResolvedStyle { font, paint: span } = base.nested(span.style, metrics);
                paint.push(span);
                let range = start..content.len();
                SpanKey { range, font }
            });
            let spans = spans.collect();
            let key = TextKey {
                content,
                font: base.font,
                spans,
                alignment,
            };
            let store: &TextStore = cx.store().as_ref();
            let text = store.shape(key);
            let lines = Rc::new(OnceCell::new());
            if wrap {
                let (store, hierarchy, ..) = cx.split_borrow();
                let store = store.as_mut();
                helpers::fill_parent_give_along(store, hierarchy, node, Axis::Horizontal);
                store.with_rule(node, Rule::Custom("wraps its lines"), |store| {
                    let lines = Rc::clone(&lines);
                    store.push_job(WrapJob { node, text, lines });
                });
            } else {
                let unwrapped = lines.get_or_init(|| Rc::clone(text.unwrapped()));
                let size = aa_size(unwrapped.width(), unwrapped.height()).map(f32::ceil);
                cx.with_rule(node, Rule::Size, |cx| {
                    let size = LayoutVar::size_take(node).merge(size, Seed::authorative);
                    cx.extend_constraints(size);
                });
            }
            let glyphs = TextGlyphs {
                lines,
                styles: paint,
            };
            let paint = GlyphPaint { glyphs, location };
            cx.push_glyphs(Some(node), paint);
        });
    }
}

/// Deferred wrapping of a [`Text`] to the width of its node.
///
/// Determines the height of the node.
#[derive(Debug)]
struct WrapJob<'id> {
    /// Node of the text.
    node: NodeId<'id>,
    /// The text to wrap.
    text: Rc<ShapedText>,
    /// Receives the wrapped lines.
    lines: Rc<OnceCell<Rc<Lines>>>,
}

impl<'id> LayoutJob<'id> for WrapJob<'id> {
    fn poll(&mut self, cx: &mut JobCx<'id, '_>) -> Result<Poll<()>, JobError> {
        let size = LayoutVar::size_take(self.node);
        let Some(width) = cx.get(size.width) else {
            cx.watch_slot(self.node, ProtocolSlot::Take(AabbSlot::Width));
            return Ok(Poll::Pending);
        };
        let lines = self.lines.get_or_init(|| self.text.wrapped(width));
        cx.push_seed(Seed::authorative(size.height, lines.height().ceil()))?;
        Ok(Poll::Ready(()))
    }
}

/// Glyphs of a [`Text`].
#[derive(Debug)]
struct TextGlyphs {
    /// Lines to draw, known once the layout is solved.
    lines: Rc<OnceCell<Rc<Lines>>>,
    /// Style outside of spans, followed by the style of each span.
    styles: Vec<PaintStyle>,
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
        let lines = self.lines.get().into_iter().flat_map(|lines| lines.lines());
        for item in lines.flat_map(|line| line.items()) {
            let PositionedLayoutItem::GlyphRun(positioned) = item else {
                continue;
            };
            let run = positioned.run();
            let style = positioned.style().brush.map_or(0, |span| span + 1);
            let Some(style) = self.styles.get(style) else {
                continue;
            };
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
                brush: &style.brush,
                glyphs: &glyphs,
            });
        }
        Ok(())
    }
}
