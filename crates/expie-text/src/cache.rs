//! Cache of shaped text.

use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::HashMap,
    hash::{Hash, Hasher},
    ops::Range,
    rc::Rc,
};

use expie_layout::primitive::AaSize;
use parley::{
    Alignment, AlignmentOptions, FontFamily, FontStyle, FontWeight, Layout, LineHeight,
    VerticalAlign,
};

use crate::feature::Feature;

/// Shaped text arranged into lines.
///
/// Glyphs are labeled with the index of their span, if they are inside of one.
// PERF: Brushes are left out, so that changing a color reuses the cached text.
pub(crate) type Lines = Layout<Option<usize>>;

/// Number of passes that unused text is kept for.
///
/// Leaves room for several windows sharing a cache, each with its own passes.
const MAX_AGE: u32 = 8;

/// Difference in width that is explained by rounding.
const WIDTH_TOLERANCE: f32 = 0.01;

/// Properties that determine the shape of a text.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TextKey {
    /// The text itself.
    pub(crate) content: Cow<'static, str>,
    /// Font outside of the spans.
    pub(crate) font: FontKey,
    /// Parts of the text with their own font.
    pub(crate) spans: Vec<SpanKey>,
    /// Space left between characters for other content.
    pub(crate) boxes: Vec<BoxKey>,
    /// Horizontal position of the lines.
    pub(crate) alignment: Alignment,
}

/// Properties of a style that affect the shape of a text.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FontKey {
    /// Font to use, with fallbacks.
    pub(crate) family: FontFamily<'static>,
    /// Size of the font in pixels.
    pub(crate) size: f32,
    /// Weight of the font.
    pub(crate) weight: FontWeight,
    /// Slant of the font.
    pub(crate) slant: FontStyle,
    /// Height of lines.
    pub(crate) line_height: LineHeight,
    /// Extra space between letters in pixels.
    pub(crate) letter_spacing: f32,
    /// Extra space between words in pixels.
    pub(crate) word_spacing: f32,
    /// Optional features of the font.
    pub(crate) features: Vec<Feature>,
}

/// Part of a text with its own font.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SpanKey {
    /// Bytes of the text that belong to the span.
    pub(crate) range: Range<usize>,
    /// Font of the span.
    pub(crate) font: FontKey,
}

/// Space left within a text for other content.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BoxKey {
    /// Position of the box in bytes. The text must contain an object
    /// replacement character (U+FFFC) there.
    pub(crate) index: usize,
    /// Size of the box in pixels.
    pub(crate) size: AaSize<f32>,
    /// Vertical position of the box within its line.
    pub(crate) vertical_align: VerticalAlign,
}

impl Eq for TextKey {}

impl Hash for TextKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Texts rarely differ only by the remaining properties.
        self.content.hash(state);
        self.font.size.to_bits().hash(state);
    }
}

/// Number of passes since a value was last used.
#[derive(Debug, Default)]
struct Age(Cell<u32>);

impl Age {
    /// Mark the value as used.
    fn reset(&self) {
        self.0.set(0);
    }

    /// Count another pass. Returns whether to keep the value.
    fn advance(&self) -> bool {
        self.0.update(|age| age + 1);
        self.0.get() <= MAX_AGE
    }
}

/// A cached text.
#[derive(Debug)]
pub(crate) struct ShapedText {
    /// Lines split only at explicit line breaks.
    unwrapped: Rc<Lines>,
    /// Whether lines that fit stay in place when there is more space.
    left_aligned: bool,
    /// Lines wrapped to recently used widths.
    wrapped: RefCell<Vec<WrappedText>>,
    /// Age of the text.
    age: Age,
}

/// Lines of a [`ShapedText`] wrapped to a limited width.
#[derive(Debug)]
struct WrappedText {
    /// The width limit.
    max_width: f32,
    /// The resulting lines.
    lines: Rc<Lines>,
    /// Age of the lines.
    age: Age,
}

impl ShapedText {
    /// Arrange shaped text into lines.
    #[must_use = "constructor"]
    fn new(mut shaped: Lines, alignment: Alignment) -> Self {
        shaped.set_alignment(alignment, AlignmentOptions::default());
        shaped.break_all_lines(None);
        Self {
            left_aligned: matches!(
                (alignment, shaped.is_rtl()),
                (Alignment::Left, _)
                    | (Alignment::Start | Alignment::Justify, false)
                    | (Alignment::End, true)
            ),
            unwrapped: Rc::new(shaped),
            wrapped: RefCell::default(),
            age: Age::default(),
        }
    }

    /// Get the lines split only at explicit line breaks.
    #[must_use = "getter"]
    pub(crate) const fn unwrapped(&self) -> &Rc<Lines> {
        &self.unwrapped
    }

    /// Get the lines wrapped to a limited width, and aligned to the longest
    /// one.
    #[must_use = "getter"]
    pub(crate) fn wrapped_tight(&self, max_width: f32) -> Rc<Lines> {
        if self.unwrapped.width() <= max_width {
            return Rc::clone(&self.unwrapped);
        }
        let lines = self.wrapped(max_width);
        // Words that don't fit would make space for more words in other lines.
        if self.left_aligned || lines.width() > max_width {
            return lines;
        }
        // The same lines still fit, but no longer have space around them.
        self.wrapped(lines.width())
    }

    /// Get the lines wrapped to a limited width.
    #[must_use = "getter"]
    pub(crate) fn wrapped(&self, max_width: f32) -> Rc<Lines> {
        let max_width = max_width.max(0.) + WIDTH_TOLERANCE;
        // PERF: Most labels fit, so they don't need a copy for each width.
        if self.left_aligned && self.unwrapped.width() <= max_width {
            return Rc::clone(&self.unwrapped);
        }
        let mut wrapped = self.wrapped.borrow_mut();
        let cached = wrapped
            .iter()
            .find(|wrapped| wrapped.max_width.to_bits() == max_width.to_bits());
        if let Some(cached) = cached {
            cached.age.reset();
            return Rc::clone(&cached.lines);
        }
        // PERF: Breaking a copy of the lines avoids shaping the text again
        // whenever the width changes, e.g. while resizing a window.
        let mut lines = Lines::clone(&self.unwrapped);
        lines.break_all_lines(Some(max_width));
        let lines = Rc::new(lines);
        wrapped.push(WrappedText {
            max_width,
            lines: Rc::clone(&lines),
            age: Age::default(),
        });
        lines
    }
}

/// Recently used texts.
// PERF: Shaping is the slowest part of drawing text, while most texts stay the
// same from one frame to the next.
#[derive(Debug, Default)]
pub(crate) struct TextCache {
    /// Shaped texts.
    texts: HashMap<TextKey, Rc<ShapedText>>,
    /// Lines of texts removed by the current pass, to be overwritten.
    // PERF: Reusing their memory saves several allocations per text, which add
    // up when many short texts change every frame.
    unused: Vec<Lines>,
}

impl TextCache {
    /// Get a text, calling `shape` to overwrite the given lines if it is
    /// missing.
    pub(crate) fn get(
        &mut self,
        key: TextKey,
        shape: impl FnOnce(&TextKey, &mut Lines),
    ) -> Rc<ShapedText> {
        if let Some(text) = self.texts.get(&key) {
            text.age.reset();
            return Rc::clone(text);
        }
        let mut lines = self.unused.pop().unwrap_or_default();
        shape(&key, &mut lines);
        let text = Rc::new(ShapedText::new(lines, key.alignment));
        self.texts.insert(key, Rc::clone(&text));
        text
    }

    /// Count another pass and remove unused texts.
    pub(crate) fn advance(&mut self) {
        let removed = self.texts.extract_if(|_, text| {
            let mut wrapped = text.wrapped.borrow_mut();
            wrapped.retain(|wrapped| wrapped.age.advance());
            !text.age.advance()
        });
        self.unused.clear();
        self.unused.extend(removed.filter_map(|(_, text)| {
            let text = Rc::into_inner(text)?;
            Rc::into_inner(text.unwrapped)
        }));
    }

    /// Number of lines available to be overwritten.
    #[cfg(test)]
    pub(crate) const fn unused_len(&self) -> usize {
        self.unused.len()
    }

    /// Remove all texts.
    pub(crate) fn clear(&mut self) {
        self.texts.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use expie_layout::primitive::aa_size;
    use parley::{
        Alignment, FontFamily, FontStyle, FontWeight, GenericFamily, LineHeight,
        PositionedLayoutItem, VerticalAlign,
    };

    use super::{BoxKey, FontKey, MAX_AGE, SpanKey, TextKey};
    use crate::{TextEngine, TextStore};

    /// The default font in the given size.
    fn font(size: f32) -> FontKey {
        FontKey {
            family: FontFamily::from(GenericFamily::SystemUi),
            size,
            weight: FontWeight::NORMAL,
            slant: FontStyle::Normal,
            line_height: LineHeight::NORMAL,
            letter_spacing: 0.,
            word_spacing: 0.,
            features: Vec::new(),
        }
    }

    /// Key of `content` in the default font.
    fn key(content: &'static str) -> TextKey {
        TextKey {
            content: content.into(),
            font: font(16.),
            spans: Vec::new(),
            boxes: Vec::new(),
            alignment: Alignment::Start,
        }
    }

    #[test]
    fn text_is_shaped_once() {
        let engine = TextEngine::new();
        let first = TextStore::new(&engine).shape(key("hello"));
        let second = TextStore::new(&engine).shape(key("hello"));
        assert!(Rc::ptr_eq(&first, &second));
        let larger = TextKey {
            font: font(32.),
            ..key("hello")
        };
        let larger = TextStore::new(&engine).shape(larger);
        assert!(larger.unwrapped().width() > first.unwrapped().width());
    }

    /// Fonts of spans affect the size, while their boundaries don't.
    #[test]
    fn spans_are_shaped_together() {
        let store = TextStore::new(&TextEngine::new());
        let shape = |sizes: &[f32]| {
            let spans = sizes.iter().enumerate();
            let spans = spans.map(|(index, &size)| SpanKey {
                range: index..index + 1,
                font: font(size),
            });
            let spans = spans.collect();
            let key = key("AVA");
            store.shape(TextKey { spans, ..key })
        };
        let plain = shape(&[]);
        // Letters that overlap still do so.
        let same = shape(&[16., 16.]);
        assert_eq!(same.unwrapped().width(), plain.unwrapped().width());
        let larger = shape(&[16., 32.]);
        assert!(larger.unwrapped().width() > plain.unwrapped().width());
        assert!(larger.unwrapped().height() > plain.unwrapped().height());
        let line = larger.unwrapped().get(0).expect("line");
        let labels = line.items().filter_map(|item| match item {
            PositionedLayoutItem::GlyphRun(run) => Some(run.style().brush),
            PositionedLayoutItem::InlineBox(_) => None,
        });
        assert_eq!(labels.collect::<Vec<_>>(), [Some(0), Some(1), None]);
    }

    /// Boxes take up space in the text, and are numbered in order.
    #[test]
    fn boxes_are_placed_between_text() {
        let store = TextStore::new(&TextEngine::new());
        let space = |index, width| BoxKey {
            index,
            size: aa_size(width, 50.),
            vertical_align: VerticalAlign::BASELINE,
        };
        let content = "a\u{FFFC}b\u{FFFC}";
        let text = store.shape(TextKey {
            boxes: vec![space(1, 20.), space(5, 30.)],
            ..key(content)
        });
        let lines = text.unwrapped();
        let letters = store.shape(key("ab")).unwrapped().width();
        assert!((lines.width() - letters - 50.).abs() < 1.);
        assert!(lines.height() >= 50.);
        let line = lines.get(0).expect("line");
        let boxes = line.items().filter_map(|item| match item {
            PositionedLayoutItem::InlineBox(item) => Some((item.id, item.width)),
            PositionedLayoutItem::GlyphRun(_) => None,
        });
        assert_eq!(boxes.collect::<Vec<_>>(), [(0, 20.), (1, 30.)]);
    }

    #[test]
    fn unused_text_is_removed() {
        let engine = TextEngine::new();
        let first = TextStore::new(&engine).shape(key("hello"));
        let mut store = TextStore::new(&engine);
        for _ in 1..MAX_AGE {
            store = TextStore::new(&engine);
        }
        assert!(Rc::ptr_eq(&first, &store.shape(key("hello"))));
        for _ in 0..=MAX_AGE {
            store = TextStore::new(&engine);
        }
        assert!(!Rc::ptr_eq(&first, &store.shape(key("hello"))));
    }

    #[test]
    fn memory_of_removed_text_is_reused() {
        let engine = TextEngine::new();
        let store = TextStore::new(&engine);
        drop(store.shape(key("two\nlines")));
        for _ in 0..=MAX_AGE {
            drop(TextStore::new(&engine));
        }
        assert_eq!(engine.unused_len(), 1);
        let reused = store.shape(key("hello"));
        assert_eq!(engine.unused_len(), 0);
        // Nothing is left of the previous text.
        engine.with_fonts(|_| ());
        let fresh = store.shape(key("hello"));
        assert!(!Rc::ptr_eq(&reused, &fresh));
        let [reused, fresh] = [&reused, &fresh].map(|text| format!("{:#?}", text.unwrapped()));
        assert_eq!(reused, fresh);
    }

    #[test]
    fn text_is_wrapped_once() {
        let engine = TextEngine::new();
        let text = TextStore::new(&engine).shape(key("words that need more than one line"));
        let width = text.unwrapped().width();
        // Enough space, except for rounding.
        assert!(Rc::ptr_eq(&text.wrapped(width - 0.001), text.unwrapped()));
        let half = text.wrapped(width / 2.);
        assert!(half.len() > 1 && half.width() <= width / 2. + 0.01);
        assert!(Rc::ptr_eq(&text.wrapped(width / 2.), &half));
        assert!(!Rc::ptr_eq(&text.wrapped(width / 3.), &half));
    }

    /// Start of the first line, when wrapped to a width.
    fn start(content: &'static str, alignment: Alignment, max_width: f32) -> f32 {
        let key = TextKey {
            alignment,
            ..key(content)
        };
        let text = TextStore::new(&TextEngine::new()).shape(key);
        let lines = text.wrapped(max_width);
        lines.get(0).expect("line").metrics().offset
    }

    /// Text that fits into a single line is aligned to the available space.
    #[test]
    fn short_text_is_aligned() {
        let start = |content, alignment| start(content, alignment, 1000.);
        assert_eq!(start("hello", Alignment::Start), 0.);
        assert_eq!(start("hello", Alignment::Justify), 0.);
        let end = start("hello", Alignment::End);
        assert!(end > 900.);
        let center = start("hello", Alignment::Center);
        assert!((center - end / 2.).abs() < 0.01);
        // Right-to-left text starts on the right.
        assert!(start("שלום", Alignment::Start) > 900.);
        assert!(start("שלום", Alignment::Justify) > 900.);
        assert_eq!(start("שלום", Alignment::End), 0.);
        assert_eq!(start("שלום", Alignment::Left), 0.);
    }

    #[test]
    fn changing_fonts_clears_cache() {
        let engine = TextEngine::new();
        let store = TextStore::new(&engine);
        let first = store.shape(key("hello"));
        engine.with_fonts(|_| ());
        assert!(!Rc::ptr_eq(&first, &store.shape(key("hello"))));
    }
}
