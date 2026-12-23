//! Text shaping.

use std::{cell::RefCell, rc::Rc};

use parley::{FontContext, FontFeatures, InlineBox, LayoutContext, StyleProperty};

use crate::cache::{FontKey, ShapedText, TextCache, TextKey};

/// Fonts and a cache of shaped text.
///
/// Create one per app and keep it between passes. Clones share the same fonts
/// and cache.
#[derive(Debug, Clone, Default)]
pub struct TextEngine {
    /// Shared contents.
    state: Rc<RefCell<EngineState>>,
}

/// Contents of a [`TextEngine`].
#[derive(Default)]
struct EngineState {
    /// Available fonts.
    fonts: FontContext,
    /// Reusable memory for shaping.
    scratch: LayoutContext<Option<usize>>,
    /// Recently used texts.
    cache: TextCache,
}

impl std::fmt::Debug for EngineState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineState")
            .field("cache", &self.cache)
            .finish_non_exhaustive()
    }
}

impl TextEngine {
    /// Create an engine with the fonts installed on the system.
    #[must_use = "constructor"]
    pub fn new() -> Self {
        Self::default()
    }

    /// Access the available fonts, e.g. to register more.
    ///
    /// Clears the cache, since new fonts may change how a text is shaped.
    ///
    /// # Panics
    /// If `f` uses the same engine.
    pub fn with_fonts<T>(&self, f: impl FnOnce(&mut FontContext) -> T) -> T {
        let mut state = self.state.borrow_mut();
        state.cache.clear();
        f(&mut state.fonts)
    }

    /// Number of cached lines available to be overwritten.
    #[cfg(test)]
    pub(crate) fn unused_len(&self) -> usize {
        self.state.borrow().cache.unused_len()
    }

    /// Get a text from the cache, shaping it if it is missing.
    #[must_use = "getter"]
    pub(crate) fn shape(&self, key: TextKey) -> Rc<ShapedText> {
        /// Font sizes are already in pixels.
        const SCALE: f32 = 1.;
        /// Place lines on whole pixels.
        const QUANTIZE: bool = true;
        let EngineState {
            fonts,
            scratch,
            cache,
        } = &mut *self.state.borrow_mut();
        cache.get(key, |key, lines| {
            let TextKey {
                content,
                font,
                spans,
                boxes,
                alignment: _,
            } = key;
            let mut builder = scratch.ranged_builder(fonts, content, SCALE, QUANTIZE);
            for property in font_properties(font) {
                builder.push_default(property);
            }
            for (index, span) in spans.iter().enumerate() {
                builder.push(StyleProperty::Brush(Some(index)), span.range.clone());
                for property in font_properties(&span.font) {
                    builder.push(property, span.range.clone());
                }
            }
            for (id, item) in (0..).zip(boxes) {
                builder.push_inline_box(InlineBox {
                    id,
                    index: item.index,
                    width: item.size.width,
                    height: item.size.height,
                    baseline: None,
                    vertical_align: item.vertical_align,
                });
            }
            builder.build_into(lines, content);
        })
    }
}

/// Get the properties that affect the shape of a text.
fn font_properties(font: &FontKey) -> [StyleProperty<'static, Option<usize>>; 8] {
    let features = font.features.iter().copied().map(Into::into).collect();
    [
        StyleProperty::FontFamily(font.family.clone()),
        StyleProperty::FontSize(font.size),
        StyleProperty::FontWeight(font.weight),
        StyleProperty::FontStyle(font.slant),
        StyleProperty::LineHeight(font.line_height),
        StyleProperty::LetterSpacing(font.letter_spacing),
        StyleProperty::WordSpacing(font.word_spacing),
        StyleProperty::FontFeatures(FontFeatures::List(features)),
    ]
}

/// [`TextEngine`] used by a single pass.
///
/// Part of a host's store, next to a [`LayoutStore`] and a [`PaintStore`].
///
/// [`LayoutStore`]: expie_layout::LayoutStore
/// [`PaintStore`]: expie_paint::PaintStore
#[derive(Debug)]
pub struct TextStore {
    /// The engine to shape text with.
    engine: TextEngine,
}

impl TextStore {
    /// Begin a pass, removing text unused by several previous passes from the
    /// cache.
    #[must_use = "constructor"]
    pub fn new(engine: &TextEngine) -> Self {
        engine.state.borrow_mut().cache.advance();
        let engine = engine.clone();
        Self { engine }
    }

    /// Get the engine to shape text with.
    #[must_use = "getter"]
    pub(crate) const fn engine(&self) -> &TextEngine {
        &self.engine
    }

    /// Get a text from the cache, shaping it if it is missing.
    #[must_use = "getter"]
    pub(crate) fn shape(&self, key: TextKey) -> Rc<ShapedText> {
        self.engine.shape(key)
    }
}

/// Implement [`AsRef<Self>`] for [`Text`] usage.
///
/// [`Text`]: crate::term::Text
impl AsRef<Self> for TextStore {
    fn as_ref(&self) -> &Self {
        self
    }
}
