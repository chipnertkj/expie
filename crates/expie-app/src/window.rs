//! Description of a window to open.

use std::marker::PhantomData;

use expie_paint::{
    kurbo::Size,
    peniko::{Color, color::palette::css},
};
use expie_ui::{AllInputs, Kit, Ui};

use crate::{error::RunError, runtime};

/// Window that shows a [`Ui`].
///
/// Created by [`window`], and opened by [`Self::run`].
#[derive(derive_more::Debug)]
#[must_use = "a window is opened by `run`"]
pub struct AppWindow<'a, U: Ui<K>, K: Kit = AllInputs> {
    /// Creates the user interface.
    #[debug(skip)]
    pub(crate) open: Box<dyn FnMut() -> U + 'a>,
    /// Text in the title bar.
    pub(crate) title: String,
    /// Initial size of the contents in scene units, or [`None`] to let the
    /// system choose.
    pub(crate) size: Option<Size>,
    /// Color to fill the window with before drawing the view.
    pub(crate) background: Color,
    /// The kit used by the view.
    kit: PhantomData<K>,
}

/// Create a window that shows the [`Ui`] returned by `open`.
///
/// Use the methods of [`AppWindow`] to change how the window looks, then call
/// [`AppWindow::run`] to open it.
pub fn window<'a, U: Ui<K>, K: Kit>(open: impl FnMut() -> U + 'a) -> AppWindow<'a, U, K> {
    AppWindow {
        open: Box::new(open),
        title: String::new(),
        size: None,
        background: css::BLACK,
        kit: PhantomData,
    }
}

impl<U: Ui<K>, K: Kit> AppWindow<'_, U, K> {
    /// Set the text in the title bar.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Set the initial size of the contents, in scene units.
    pub const fn size(mut self, width: f64, height: f64) -> Self {
        self.size = Some(Size::new(width, height));
        self
    }

    /// Set the background color of the window, which is black by default.
    pub const fn background(mut self, color: Color) -> Self {
        self.background = color;
        self
    }

    /// Open the window, and wait until it is closed.
    ///
    /// Has to be called on the main thread.
    ///
    /// # Errors
    /// If the window can't be opened, or if its contents can't be drawn. See
    /// [`RunError`] for all of the reasons.
    pub fn run(self) -> Result<(), RunError>
    where
        K: Default,
    {
        runtime::run(self)
    }
}
