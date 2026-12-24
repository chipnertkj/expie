//! Description of a window to open.

use std::sync::mpsc::{self, Receiver};

use expie_mouse::input::MouseInput;
use expie_paint::{
    kurbo::Size,
    peniko::{Color, color::palette::css},
};
use expie_ui::{Kit, Ui};

use crate::{WindowHandle, error::RunError, handle::SentChangeFn, runtime};

/// Function that changes the state of a user interface.
type ChangeFn<'a, U> = Box<dyn FnMut(&mut U) + 'a>;

/// Window that shows a [`Ui`].
///
/// Created by [`window`], and opened by [`Self::run`].
#[derive(derive_more::Debug)]
#[must_use = "a window is opened by `run`"]
pub struct AppWindow<'a, U> {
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
    /// Decides when to close the window.
    #[debug(skip)]
    pub(crate) close_when: Box<dyn Fn(&U) -> bool + 'a>,
    /// Changes the state each time the close button of the window is clicked.
    ///
    /// If this is [`None`], the button closes the window.
    #[debug(skip)]
    pub(crate) on_close_request: Option<ChangeFn<'a, U>>,
    /// Sends changes to [`Self::changes`].
    pub(crate) handle: WindowHandle<U>,
    /// Receives changes from other threads.
    #[debug(skip)]
    pub(crate) changes: Receiver<SentChangeFn<U>>,
}

/// Create a window that shows the [`Ui`] returned by `open`.
///
/// Use the methods of [`AppWindow`] to change how the window looks and when it
/// closes, then call [`AppWindow::run`] to open it.
///
/// # Examples
///
/// ```no_run
/// # use expie_app::window;
/// # use expie_input::term_prelude::*;
/// # use expie_layout::term_prelude::*;
/// # use expie_mouse::term_prelude::*;
/// # use expie_paint::{peniko::color::palette::css, term_prelude::*};
/// # use expie_ui::{Ui, View, WindowInfo};
/// struct Light {
///     on: bool,
/// }
///
/// impl Ui for Light {
///     type Msg = ();
///
///     fn update(&mut self, (): ()) {
///         self.on = !self.on;
///     }
///
///     fn view<'id>(&self, _window: &WindowInfo) -> impl View<'id, ()> {
///         let color = if self.on { css::GOLD } else { css::DIM_GRAY };
///         let light = move |()| rounded(20).fill(color);
///         let light = area().contents(light).on_mouse_click(());
///         align().child(frame(40, 40).child(light))
///     }
/// }
///
/// fn main() -> miette::Result<()> {
///     window(|| Light { on: false }).title("Light").run()?;
///     Ok(())
/// }
/// ```
pub fn window<'a, U>(open: impl FnMut() -> U + 'a) -> AppWindow<'a, U> {
    let (sender, changes) = mpsc::channel();
    AppWindow {
        open: Box::new(open),
        title: String::new(),
        size: None,
        background: css::BLACK,
        close_when: Box::new(|_| false),
        on_close_request: None,
        handle: WindowHandle::new(sender),
        changes,
    }
}

impl<'a, U> AppWindow<'a, U> {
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

    /// Close the window as soon as `condition` returns `true`.
    ///
    /// The condition is checked each time the state of the user interface may
    /// have changed.
    pub fn close_when(mut self, condition: impl Fn(&U) -> bool + 'a) -> Self {
        self.close_when = Box::new(condition);
        self
    }

    /// Change what the close button of the window does.
    ///
    /// By default, the button closes the window. After calling this method, the
    /// button calls `change` with the state of the user interface instead, for
    /// example to ask about unsaved changes. The window then has to be closed
    /// using [`Self::close_when`].
    pub fn on_close_request(mut self, change: impl FnMut(&mut U) + 'a) -> Self {
        self.on_close_request = Some(Box::new(change));
        self
    }

    /// Create a handle that other threads can use to change the state of the
    /// user interface.
    ///
    /// # Examples
    ///
    /// Read a file without blocking the window:
    ///
    /// ```no_run
    /// # use expie_app::window;
    /// # use expie_layout::term_prelude::*;
    /// # use expie_text::term_prelude::*;
    /// # use expie_ui::{Ui, View, WindowInfo};
    /// struct Notes {
    ///     contents: String,
    /// }
    /// # impl Ui for Notes {
    /// #     type Msg = ();
    /// #     fn update(&mut self, (): ()) {}
    /// #     fn view<'id>(&self, _window: &WindowInfo) -> impl View<'id, ()> {
    /// #         align().child(text(self.contents.clone()))
    /// #     }
    /// # }
    ///
    /// # fn main() -> miette::Result<()> {
    /// let window = window(|| Notes { contents: "Loading".into() });
    /// let handle = window.handle();
    /// std::thread::spawn(move || {
    ///     let contents = std::fs::read_to_string("notes.txt").unwrap_or_default();
    ///     handle.change(|notes| notes.contents = contents)
    /// });
    /// window.run()?;
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn handle(&self) -> WindowHandle<U> {
        self.handle.clone()
    }

    /// Open the window, and wait until it is closed.
    ///
    /// Has to be called on the main thread.
    ///
    /// # Errors
    /// If the window can't be opened, or if its contents can't be drawn. See
    /// [`RunError`] for all of the reasons.
    pub fn run<K>(self) -> Result<(), RunError>
    where
        U: Ui<K>,
        K: Kit + Default,
        K::Input: From<MouseInput>,
    {
        runtime::run(self)
    }
}
