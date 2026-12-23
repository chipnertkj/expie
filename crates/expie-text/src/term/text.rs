//! Text [`Term`].

use std::{panic::Location, rc::Rc};

use expie_elab::{EffectDialect, Host, Marker, NodeId, PassCx, Term};
use expie_layout::{
    LayoutPass, LayoutStore, LayoutVar, Rule, Sizing, TermInfo, helpers,
    primitive::{Axes, Axis, Length, aa_size, unit::SceneMetrics},
};
use expie_paint::{
    PaintPass,
    error::PaintErrorKind,
    glyphs::{Glyph, GlyphPaint, GlyphRun, Glyphs},
    shape::ShapeCx,
};
use expie_solver::Seed;
use parley::{Alignment, PositionedLayoutItem};

mod item;

use self::item::TextContent;
pub use self::item::{TextCx, TextItem};
use crate::{
    TextStore,
    arrange::{ArrangeJob, ArrangedText, MaxWidth},
    cache::{Lines, TextKey},
    decoration::{Decorations, visible_extent},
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
/// `items` can be a string, or a tuple of strings, [`span`]s with their own
/// style, and [`inline`] terms. Set the style of the whole text using methods
/// of [`Styled`].
///
/// Lines are split at line breaks. Use [`Text::wrap`] or [`Text::max_width`] to
/// split long lines as well.
///
/// The default style is black, 16 scene units tall, and uses the font of the
/// system's user interface.
///
/// [`span`]: fn@crate::term::span
/// [`inline`]: fn@crate::term::inline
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

impl Wrap {
    /// Get how the size of the text is determined.
    #[must_use = "conversion"]
    const fn sizing(self) -> Axes<Sizing> {
        let horizontal = match self {
            Self::Parent => Sizing::Fill,
            Self::Never | Self::Width(_) => Sizing::Own,
        };
        Axes {
            horizontal,
            vertical: Sizing::Own,
        }
    }

    /// Get the width to fit the lines into.
    #[must_use = "conversion"]
    fn max_width(self, metrics: SceneMetrics) -> MaxWidth {
        match self {
            Self::Never => MaxWidth::None,
            Self::Parent => MaxWidth::Node,
            Self::Width(width) => {
                to_pixels(Some(width), metrics).map_or(MaxWidth::None, MaxWidth::Fixed)
            }
        }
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
            cx.register_layout(node, TermInfo::new("text", location, wrap.sizing()));
            let metrics = cx.scene_metrics();
            let mut base = ResolvedStyle::new(metrics);
            base.apply(style, metrics);
            // Terms within the text are drawn on top of it, so the text has to
            // be added first.
            let arranged = Rc::<ArrangedText>::default();
            let glyphs = TextGlyphs(Rc::clone(&arranged));
            let paint = GlyphPaint { glyphs, location };
            cx.push_glyphs(Some(node), paint);
            let (ResolvedStyle { font, paint }, content) = TextCx::collect(cx, node, base, items);
            let TextContent {
                text,
                spans,
                styles,
                inline,
            } = content;
            let _ = arranged.style.set(paint);
            let _ = arranged.spans.set(styles);
            let key = TextKey {
                content: text,
                font,
                spans,
                boxes: Vec::new(),
                alignment,
            };
            let max_width = wrap.max_width(metrics);
            let store: &TextStore = cx.store().as_ref();
            // PERF: Most texts don't depend on anything else, which avoids a
            // job.
            if inline.is_empty() && max_width != MaxWidth::Node {
                let text = store.shape(key);
                if let Some(lines) = max_width.arrange(&text, None) {
                    seed_size(cx, node, &lines);
                    let _ = arranged.lines.set(lines);
                }
                return;
            }
            let job = ArrangeJob {
                node,
                engine: store.engine().clone(),
                key: Some(key),
                inline,
                max_width,
                arranged,
            };
            let (store, hierarchy, ..) = cx.split_borrow();
            let store = store.as_mut();
            if wrap == Wrap::Parent {
                helpers::fill_parent_give_along(store, hierarchy, node, Axis::Horizontal);
            }
            store.with_rule(node, Rule::Custom("arranges its lines"), |store| {
                store.push_job(job);
            });
        });
    }
}

/// Make a node take the size of its `lines`.
fn seed_size<'id>(cx: &mut impl LayoutPass<'id>, node: NodeId<'id>, lines: &Lines) {
    let size = aa_size(lines.width(), lines.height()).map(f32::ceil);
    cx.with_rule(node, Rule::Size, |cx| {
        let size = LayoutVar::size_take(node).merge(size, Seed::authorative);
        cx.extend_constraints(size);
    });
}

/// Glyphs of a [`Text`].
#[derive(Debug)]
struct TextGlyphs(Rc<ArrangedText>);

impl<'id> Glyphs<'id> for TextGlyphs {
    fn runs(
        &self,
        _cx: &ShapeCx<'id, '_>,
        draw: &mut dyn FnMut(GlyphRun<'_>),
    ) -> Result<(), PaintErrorKind> {
        let ArrangedText {
            lines,
            style,
            spans,
        } = &*self.0;
        let (Some(lines), Some(base), Some(spans)) = (lines.get(), style.get(), spans.get()) else {
            return Ok(());
        };
        let is_decorated = |style: &PaintStyle| style.underline || style.strikethrough;
        let is_decorated = spans.iter().chain([base]).any(is_decorated);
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
                let span = positioned.style().brush;
                let style = span.and_then(|span| spans.get(span)).unwrap_or(base);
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
