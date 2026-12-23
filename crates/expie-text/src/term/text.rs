//! Text [`Term`].

use std::{borrow::Cow, cell::OnceCell, panic::Location, rc::Rc, task::Poll};

use expie_elab::{EffectDialect, Host, Marker, NodeId, PassCx, Term};
use expie_layout::{
    AabbSlot, JobCx, LayoutJob, LayoutPass, LayoutStore, LayoutVar, ProtocolSlot, Rule, Sizing,
    TermInfo,
    error::JobError,
    helpers,
    primitive::{Axes, Axis, Length, aa_size, unit::SceneMetrics},
};
use expie_paint::{
    PaintPass, ShapeCx,
    error::PaintErrorKind,
    glyphs::{Glyph, GlyphPaint, GlyphRun, Glyphs},
    peniko::{Brush, color::palette::css},
};
use expie_solver::Seed;
use parley::{Alignment, FontFamily, FontStyle, FontWeight, GenericFamily, PositionedLayoutItem};

use crate::{
    TextStore,
    cache::{FontKey, Lines, ShapedText, SpanKey, TextKey},
    term::Span,
};

/// Text [`Term`].
#[derive(Debug)]
pub struct Text<'id> {
    /// Text before the spans.
    pub content: Cow<'static, str>,
    /// Parts of the text with their own style.
    pub spans: Vec<Span>,
    /// Font of the text.
    pub font: Font,
    /// Brush for the glyphs, relative to the area of the text.
    pub brush: Brush,
    /// Whether to wrap lines to the width of the parent.
    pub wrap: bool,
    /// Horizontal position of the lines.
    pub alignment: Alignment,
    /// Identity marker for this occurrence.
    pub marker: Option<Marker<'id>>,
    /// Source location of this occurrence.
    pub location: &'static Location<'static>,
}

/// Font properties of a [`Text`].
#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    /// Font to use, with fallbacks.
    pub family: FontFamily<'static>,
    /// Size of the font. [`Length::Infer`] selects the default size.
    pub size: Length<'static>,
    /// Weight of the font.
    pub weight: FontWeight,
    /// Slant of the font.
    pub style: FontStyle,
}

impl Default for Font {
    fn default() -> Self {
        Self {
            family: GenericFamily::SystemUi.into(),
            size: Length::Infer,
            weight: FontWeight::NORMAL,
            style: FontStyle::Normal,
        }
    }
}

/// Build a [`Text`].
///
/// # Text
/// A layout and paint [`Term`] that takes the size of its text.
///
/// Lines are split at line breaks in `content`. Use [`Text::wrap`] to fit them
/// into the parent term as well.
///
/// Use [`Text::append`] to mix several styles.
///
/// The default style is black, 16 scene units tall, and uses the font of the
/// system's user interface.
#[must_use = "constructor"]
#[track_caller]
pub fn text<'id>(content: impl Into<Cow<'static, str>>) -> Text<'id> {
    Text {
        content: content.into(),
        spans: Vec::new(),
        font: Font::default(),
        brush: css::BLACK.into(),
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

    /// Set the size of the font.
    #[must_use = "builder"]
    pub fn size(mut self, size: impl Into<Length<'static>>) -> Self {
        self.font.size = size.into();
        self
    }

    /// Set the font.
    ///
    /// Accepts a [`GenericFamily`] or a list of names in the format of the CSS
    /// `font-family` property, e.g. `"Inter, sans-serif"`.
    #[must_use = "builder"]
    pub fn family(mut self, family: impl Into<FontFamily<'static>>) -> Self {
        self.font.family = family.into();
        self
    }

    /// Set the weight of the font.
    #[must_use = "builder"]
    pub const fn weight(mut self, weight: FontWeight) -> Self {
        self.font.weight = weight;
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
        self.font.style = FontStyle::Italic;
        self
    }

    /// Set the brush for the glyphs.
    ///
    /// Gradients and images are positioned relative to the area of the text.
    #[must_use = "builder"]
    pub fn fill(mut self, brush: impl Into<Brush>) -> Self {
        self.brush = brush.into();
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
            font,
            brush,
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
            let font = FontKey {
                size: font_size(font.size, metrics),
                family: font.family,
                weight: font.weight,
                style: font.style,
            };
            let mut span_brushes = Vec::with_capacity(spans.len());
            let spans = spans.into_iter().map(|span| {
                let start = content.len();
                content.to_mut().push_str(&span.content);
                span_brushes.push(span.brush);
                SpanKey {
                    range: start..content.len(),
                    font: FontKey {
                        size: span.size.map_or(font.size, |size| font_size(size, metrics)),
                        family: span.family.unwrap_or_else(|| font.family.clone()),
                        weight: span.weight.unwrap_or(font.weight),
                        style: span.style.unwrap_or(font.style),
                    },
                }
            });
            let spans = spans.collect();
            let key = TextKey {
                content,
                font,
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
                brush,
                span_brushes,
            };
            let paint = GlyphPaint { glyphs, location };
            cx.push_glyphs(Some(node), paint);
        });
    }
}

/// Convert the size of a font to pixels.
fn font_size(size: Length<'static>, metrics: SceneMetrics) -> f32 {
    /// Default size in scene units.
    const DEFAULT: i32 = 16;
    let size = size
        .to_layout(metrics)
        .or_else(|_| Length::from(DEFAULT).to_layout(metrics));
    size.map_or(0., |size| size.raw().max(0.))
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
    /// Brush for glyphs outside of spans, and spans without a brush.
    brush: Brush,
    /// Brush of each span.
    span_brushes: Vec<Option<Brush>>,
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
            let span = positioned.style().brush;
            let span_brush = span.and_then(|index| self.span_brushes.get(index)?.as_ref());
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
                brush: span_brush.unwrap_or(&self.brush),
                glyphs: &glyphs,
            });
        }
        Ok(())
    }
}
