//! Text [`Term`].

use std::{cell::OnceCell, panic::Location, rc::Rc, task::Poll};

use expie_elab::{EffectDialect, Host, Marker, NodeId, PassCx, Term};
use expie_layout::{
    AabbSlot, JobCx, LayoutJob, LayoutPass, LayoutStore, LayoutVar, ProtocolSlot, Rule, Sizing,
    TermInfo,
    error::JobError,
    helpers,
    primitive::{Axes, Axis, Length, aa_size},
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
    cache::{Lines, ShapedText, TextKey},
    decoration::{Decorations, visible_extent},
    item::{TextContent, TextCx, TextItem},
    style::{PaintStyle, ResolvedStyle, Styled, TextStyle, to_pixels},
};

/// Text [`Term`].
#[derive(Debug)]
pub struct Text<'id, I> {
    /// Contents of the text.
    pub items: I,
    /// Style of the text.
    pub style: TextStyle,
    /// Which lines to split.
    pub wrap: Wrap,
    /// Horizontal position of the lines.
    pub alignment: Alignment,
    /// Identity marker for this occurrence.
    pub marker: Option<Marker<'id>>,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Which lines of a [`Text`] to split, besides at explicit line breaks.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Wrap {
    /// None of them.
    #[default]
    Never,
    /// Lines that are longer than the width of the parent term.
    Parent,
    /// Lines that are longer than the given width.
    Width(Length<'static>),
}

/// Build a [`Text`].
///
/// # Text
/// A layout and paint [`Term`] that takes the size of its text.
///
/// `items` can be a string, or a tuple of strings and [`span`]s with their own
/// style. Set the style of the whole text using methods of [`Styled`].
///
/// Lines are split at line breaks. Use [`Text::wrap`] or [`Text::max_width`] to
/// split long lines as well.
///
/// The default style is black, 16 scene units tall, and uses the font of the
/// system's user interface.
///
/// [`span`]: fn@crate::term::span
#[must_use = "constructor"]
#[track_caller]
pub const fn text<'id, I>(items: I) -> Text<'id, I> {
    Text {
        items,
        style: TextStyle::new(),
        wrap: Wrap::Never,
        alignment: Alignment::Start,
        marker: None,
        location: Location::caller(),
    }
}

impl<'id, I> Text<'id, I> {
    /// Fill the width of the parent term, wrapping lines that are too long.
    ///
    /// The parent must have a width of its own, e.g. a [`frame`].
    ///
    /// [`frame`]: expie_layout::term::frame
    #[must_use = "builder"]
    pub const fn wrap(mut self) -> Self {
        self.wrap = Wrap::Parent;
        self
    }

    /// Wrap lines that are longer than `width`.
    ///
    /// Takes the width of the longest resulting line.
    #[must_use = "builder"]
    pub fn max_width(mut self, width: impl Into<Length<'static>>) -> Self {
        self.wrap = Wrap::Width(width.into());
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

impl<I> Styled for Text<'_, I> {
    fn style_mut(&mut self) -> &mut TextStyle {
        &mut self.style
    }
}

impl<'id, H, D, E, I> Term<'id, H, D, E> for Text<'id, I>
where
    H: Host,
    for<'a, 'b> PassCx<'id, 'a, 'b, H, D, E>: LayoutPass<'id> + PaintPass<'id>,
    H::Store<'id>: AsMut<LayoutStore<'id>> + AsRef<TextStore>,
    I: TextItem<'id, H, D, E>,
{
    fn lower(self, cx: &mut PassCx<'id, '_, '_, H, D, E>)
    where
        D: EffectDialect,
    {
        let Self {
            items,
            style,
            wrap,
            alignment,
            marker,
            location,
        } = self;
        cx.register(marker, |cx, node| {
            let sizing = Axes {
                horizontal: if wrap == Wrap::Parent {
                    Sizing::Fill
                } else {
                    Sizing::Own
                },
                vertical: Sizing::Own,
            };
            cx.register_layout(node, TermInfo::new("text", location, sizing));
            let metrics = cx.scene_metrics();
            let base = ResolvedStyle::new(metrics).nested(style, metrics);
            let font = base.font.clone();
            let TextContent {
                text,
                spans,
                styles,
            } = TextCx::collect(cx, base, items);
            let key = TextKey {
                content: text,
                font,
                spans,
                boxes: Vec::new(),
                alignment,
            };
            let store: &TextStore = cx.store().as_ref();
            let text = store.shape(key);
            let lines = Rc::new(OnceCell::new());
            if wrap == Wrap::Parent {
                let (store, hierarchy, ..) = cx.split_borrow();
                let store = store.as_mut();
                helpers::fill_parent_give_along(store, hierarchy, node, Axis::Horizontal);
                store.with_rule(node, Rule::Custom("wraps its lines"), |store| {
                    let lines = Rc::clone(&lines);
                    store.push_job(WrapJob { node, text, lines });
                });
            } else {
                let max_width = match wrap {
                    Wrap::Width(width) => to_pixels(Some(width), metrics),
                    Wrap::Never | Wrap::Parent => None,
                };
                let lines = lines.get_or_init(|| {
                    max_width.map_or_else(
                        || Rc::clone(text.unwrapped()),
                        |max_width| text.wrapped_tight(max_width),
                    )
                });
                let size = aa_size(lines.width(), lines.height()).map(f32::ceil);
                cx.with_rule(node, Rule::Size, |cx| {
                    let size = LayoutVar::size_take(node).merge(size, Seed::authorative);
                    cx.extend_constraints(size);
                });
            }
            let glyphs = TextGlyphs { lines, styles };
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
        let Some(lines) = self.lines.get() else {
            return Ok(());
        };
        let is_decorated = |style: &PaintStyle| style.underline || style.strikethrough;
        let is_decorated = self.styles.iter().any(is_decorated);
        let mut decorations = Decorations::default();
        // PERF: The buffers are reused by all runs of the text.
        let mut rects = Vec::new();
        let mut glyphs = Vec::new();
        let mut coords = Vec::new();
        for line in lines.lines() {
            let extent = is_decorated.then(|| visible_extent(&line, lines.is_rtl()));
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(positioned) = item else {
                    continue;
                };
                let run = positioned.run();
                let style = positioned.style().brush.map_or(0, |span| span + 1);
                let Some(style) = self.styles.get(style) else {
                    continue;
                };
                rects.clear();
                if let Some(extent) = extent {
                    rects.extend(decorations.place(style, &positioned, extent));
                }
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
                    decorations: &rects,
                });
            }
        }
        Ok(())
    }
}
