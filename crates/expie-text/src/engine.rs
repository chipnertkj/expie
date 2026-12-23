//! Text shaping.

use std::{cell::RefCell, rc::Rc};

use parley::{FontContext, Layout, LayoutContext, StyleProperty};

use crate::term::Font;

/// Shaped text arranged into lines.
pub(crate) type Lines = Layout<()>;

/// Fonts available to text.
///
/// Create one per app and keep it between passes. Clones share the same fonts.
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
    scratch: LayoutContext<()>,
}

impl std::fmt::Debug for EngineState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineState").finish_non_exhaustive()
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
    /// # Panics
    /// If `f` uses the same engine.
    pub fn with_fonts<T>(&self, f: impl FnOnce(&mut FontContext) -> T) -> T {
        f(&mut self.state.borrow_mut().fonts)
    }

    /// Shape a text and split it at explicit line breaks.
    #[must_use = "shapes text"]
    fn shape(&self, content: &str, font: &Font, font_size: f32) -> Lines {
        /// Font sizes are already in pixels.
        const SCALE: f32 = 1.;
        /// Place lines on whole pixels.
        const QUANTIZE: bool = true;
        let EngineState { fonts, scratch } = &mut *self.state.borrow_mut();
        let mut builder = scratch.ranged_builder(fonts, content, SCALE, QUANTIZE);
        builder.push_default(StyleProperty::FontFamily(font.family.clone()));
        builder.push_default(StyleProperty::FontSize(font_size));
        builder.push_default(StyleProperty::FontWeight(font.weight));
        builder.push_default(StyleProperty::FontStyle(font.style));
        let mut lines = builder.build(content);
        lines.break_all_lines(None);
        lines
    }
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
    /// Begin a pass.
    #[must_use = "constructor"]
    pub fn new(engine: &TextEngine) -> Self {
        let engine = engine.clone();
        Self { engine }
    }

    /// Shape a text and split it at explicit line breaks.
    #[must_use = "shapes text"]
    pub(crate) fn shape(&self, content: &str, font: &Font, font_size: f32) -> Lines {
        self.engine.shape(content, font, font_size)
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
