//! Description of a window to open.

use expie_paint::{
    kurbo::Size,
    peniko::{Color, color::palette::css},
};

use crate::WindowHandle;

/// Function that changes the state of a user interface.
type ChangeFn<U> = Box<dyn FnMut(&mut U)>;

/// Function that checks the state of a user interface.
type ConditionFn<U> = Box<dyn Fn(&U) -> bool>;

/// Description of a window that shows a [`Ui`].
///
/// Created by [`window`], and opened by [`run`].
///
/// [`Ui`]: expie_ui::Ui
/// [`run`]: crate::run
#[derive(derive_more::Debug)]
#[must_use = "a window is opened by `run`"]
pub struct AppWindow<U> {
    /// Creates the user interface.
    #[debug(skip)]
    pub(crate) open: Box<dyn FnOnce(WindowHandle<U>) -> U>,
    /// How the window looks and behaves.
    pub(crate) options: WindowOptions<U>,
}

/// How a window looks and behaves.
#[derive(derive_more::Debug)]
pub(crate) struct WindowOptions<U> {
    /// Text in the title bar.
    pub(crate) title: String,
    /// Initial size of the contents in scene units, or [`None`] to let the
    /// system choose.
    pub(crate) size: Option<Size>,
    /// Color to fill the window with before drawing the view.
    pub(crate) background: Color,
    /// Decides when to close the window.
    #[debug(skip)]
    pub(crate) close_when: ConditionFn<U>,
    /// Changes the state each time the close button of the window is clicked.
    ///
    /// If this is [`None`], the button closes the window.
    #[debug(skip)]
    pub(crate) on_close_request: Option<ChangeFn<U>>,
}

/// Describe a window that shows the [`Ui`] returned by `open`.
///
/// `open` receives a [`WindowHandle`], which other threads can use to change
/// the state of the user interface.
///
/// Use the methods of [`AppWindow`] to change how the window looks and when it
/// closes, and [`run`] to open it.
///
/// # Examples
///
/// ```no_run
/// # use expie_app::{AppWindow, run, window};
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
/// fn light() -> AppWindow<Light> {
///     window(|_| Light { on: false }).title("Light")
/// }
///
/// fn main() -> miette::Result<()> {
///     run(light)?;
///     Ok(())
/// }
/// ```
///
/// [`Ui`]: expie_ui::Ui
/// [`run`]: crate::run
pub fn window<U>(open: impl FnOnce(WindowHandle<U>) -> U + 'static) -> AppWindow<U> {
    AppWindow {
        open: Box::new(open),
        options: WindowOptions {
            title: String::new(),
            size: None,
            background: css::BLACK,
            close_when: Box::new(|_| false),
            on_close_request: None,
        },
    }
}

impl<U> AppWindow<U> {
    /// Set the text in the title bar.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.options.title = title.into();
        self
    }

    /// Set the initial size of the contents, in scene units.
    pub const fn size(mut self, width: f64, height: f64) -> Self {
        self.options.size = Some(Size::new(width, height));
        self
    }

    /// Set the background color of the window, which is black by default.
    pub const fn background(mut self, color: Color) -> Self {
        self.options.background = color;
        self
    }

    /// Close the window as soon as `condition` returns `true`.
    ///
    /// The condition is checked each time the state of the user interface may
    /// have changed.
    pub fn close_when(mut self, condition: impl Fn(&U) -> bool + 'static) -> Self {
        self.options.close_when = Box::new(condition);
        self
    }

    /// Change what the close button of the window does.
    ///
    /// By default, the button closes the window. After calling this method, the
    /// button calls `change` with the state of the user interface instead, for
    /// example to ask about unsaved changes. The window then has to be closed
    /// using [`Self::close_when`].
    pub fn on_close_request(mut self, change: impl FnMut(&mut U) + 'static) -> Self {
        self.options.on_close_request = Some(Box::new(change));
        self
    }
}
