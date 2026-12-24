//! Description of a window to open.

use std::marker::PhantomData;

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
    /// The kit used by the view.
    kit: PhantomData<K>,
}

/// Create a window that shows the [`Ui`] returned by `open`.
///
/// Call [`AppWindow::run`] to open it.
pub fn window<'a, U: Ui<K>, K: Kit>(open: impl FnMut() -> U + 'a) -> AppWindow<'a, U, K> {
    AppWindow {
        open: Box::new(open),
        kit: PhantomData,
    }
}

impl<U: Ui<K>, K: Kit> AppWindow<'_, U, K> {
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
