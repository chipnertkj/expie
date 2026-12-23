//! Text shaping.

use std::{cell::RefCell, rc::Rc};

use parley::FontContext;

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
}
