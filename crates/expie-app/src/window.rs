//! Description of a window to open.

use std::{marker::PhantomData, time::Duration};

use expie_paint::{
    kurbo::Size,
    peniko::{Color, color::palette::css},
};
use serde::{Serialize, de::DeserializeOwned};

use crate::{WindowHandle, error::ReloadError};

/// Function that changes the state of a user interface.
type ChangeFn<U> = Box<dyn FnMut(&mut U)>;

/// Function that changes the state of a user interface before a frame is drawn,
/// and returns whether to draw another frame.
type FrameFn<U> = Box<dyn FnMut(&mut U, Duration) -> bool>;

/// Function that checks the state of a user interface.
type ConditionFn<U> = Box<dyn Fn(&U) -> bool>;

/// Description of a window that shows a [`Ui`].
///
/// `S` is the part of the state that is saved by [`Self::on_reload`].
///
/// Created by [`window`], and opened by [`run`].
///
/// [`Ui`]: expie_ui::Ui
/// [`run`]: crate::run
#[derive(derive_more::Debug)]
#[must_use = "a window is opened by `run`"]
pub struct AppWindow<U, S = ()> {
    /// Creates the user interface.
    #[debug(skip)]
    pub(crate) open: Box<dyn FnOnce(WindowHandle<U>) -> U>,
    /// How the window looks and behaves.
    pub(crate) options: WindowOptions<U>,
    /// Keeps the state when the code is replaced, see [`Self::on_reload`].
    #[debug(skip)]
    #[cfg(feature = "hot-reload")]
    pub(crate) reload: Option<Reload<U, S>>,
    /// Type of the part of the state that is saved.
    #[debug(skip)]
    saved: PhantomData<fn() -> S>,
}

/// Functions that keep the state when the code of a running app is replaced.
#[cfg(feature = "hot-reload")]
pub(crate) struct Reload<U, S> {
    /// Gets the part of the state to save.
    pub(crate) save: SaveFn<U, S>,
    /// Creates the state from the part that was saved.
    pub(crate) restore: RestoreFn<U, S>,
}

/// Function that gets the part of the state to save, if there is any.
#[cfg(feature = "hot-reload")]
pub(crate) type SaveFn<U, S> = Box<dyn Fn(&U) -> Option<S>>;

/// Function that creates the state of a user interface after the code was
/// replaced.
#[cfg(feature = "hot-reload")]
type RestoreFn<U, S> =
    Box<dyn FnOnce(Result<S, ReloadError>, WindowHandle<U>) -> Result<U, ReloadError>>;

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
    /// Changes the state before each frame, see [`AppWindow::on_frame`].
    #[debug(skip)]
    pub(crate) on_frame: FrameFn<U>,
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
            on_frame: Box::new(|_, _| false),
            close_when: Box::new(|_| false),
            on_close_request: None,
        },
        #[cfg(feature = "hot-reload")]
        reload: None,
        saved: PhantomData,
    }
}

impl<U> AppWindow<U> {
    /// Keep the state when the code of the running app is replaced.
    ///
    /// The code is replaced each time it changes, if the app is started using
    /// `dx serve --hot-patch` with the `hot-reload` feature enabled. The app
    /// has to be restarted after changing `main`, a static, or a crate that is
    /// not part of the workspace.
    ///
    /// The previous code calls `save` to get the part of the state to keep. The
    /// new code then calls `restore` with this part to create the state again.
    /// Without this method, the state is created by the function passed to
    /// [`window`] each time the code is replaced.
    ///
    /// `restore` receives an error if the state can't be used by the new code,
    /// or if the view can't be drawn. It can either return a state that
    /// shows the error, or return the error, which closes the window and is
    /// then returned by [`run`]. While `save` returns [`None`], the part that
    /// was saved last is kept, so a state that shows an error should return
    /// [`None`].
    ///
    /// # Examples
    ///
    /// ```
    /// # use expie_app::{AppWindow, WindowHandle, error::ReloadError, window};
    /// # use expie_layout::term_prelude::*;
    /// # use expie_text::term_prelude::*;
    /// # use expie_ui::{Ui, View, WindowInfo};
    /// # use serde::{Deserialize, Serialize};
    /// #[derive(Clone, Default, Serialize, Deserialize)]
    /// #[serde(default)]
    /// struct Notes {
    ///     contents: String,
    /// }
    ///
    /// enum App {
    ///     Open(Notes),
    ///     Broken(ReloadError),
    /// }
    ///
    /// impl App {
    ///     fn save(&self) -> Option<Notes> {
    ///         match self {
    ///             Self::Open(notes) => Some(notes.clone()),
    ///             Self::Broken(_) => None,
    ///         }
    ///     }
    ///
    ///     fn restore(
    ///         notes: Result<Notes, ReloadError>,
    ///         _handle: WindowHandle<Self>,
    ///     ) -> Result<Self, ReloadError> {
    ///         Ok(notes.map_or_else(Self::Broken, Self::Open))
    ///     }
    /// }
    ///
    /// impl Ui for App {
    ///     type Msg = ();
    ///
    ///     fn update(&mut self, (): ()) {}
    ///
    ///     fn view<'id>(&self, _window: &WindowInfo) -> impl View<'id, ()> {
    ///         text(match self {
    ///             Self::Open(notes) => notes.contents.clone(),
    ///             Self::Broken(error) => error.to_string(),
    ///         })
    ///     }
    /// }
    ///
    /// fn app() -> AppWindow<App, Notes> {
    ///     window(|_| App::Open(Notes::default())).on_reload(App::save, App::restore)
    /// }
    /// ```
    ///
    /// [`run`]: crate::run
    pub fn on_reload<S: Serialize + DeserializeOwned>(
        self,
        save: impl Fn(&U) -> Option<S> + 'static,
        restore: impl FnOnce(Result<S, ReloadError>, WindowHandle<U>) -> Result<U, ReloadError>
        + 'static,
    ) -> AppWindow<U, S> {
        let Self { open, options, .. } = self;
        #[cfg(not(feature = "hot-reload"))]
        let _ = (save, restore);
        AppWindow {
            open,
            options,
            #[cfg(feature = "hot-reload")]
            reload: Some(Reload {
                save: Box::new(save),
                restore: Box::new(restore),
            }),
            saved: PhantomData,
        }
    }
}

impl<U, S> AppWindow<U, S> {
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

    /// Change the state each time before the window is drawn, for example to
    /// move something.
    ///
    /// `change` receives the state of the user interface, and the time since
    /// the previous frame. If `change` returns `true`, another frame is drawn
    /// as soon as the display is ready for it. If `change` returns `false`, no
    /// frames are drawn until the state may have changed for another reason,
    /// such as input. `change` is then called again.
    ///
    /// The time is zero for the first frame, and for the first frame after
    /// `change` returned `false` or after the window was hidden.
    ///
    /// # Examples
    ///
    /// ```
    /// # use std::time::Duration;
    /// # use expie_app::window;
    /// struct Countdown {
    ///     remaining: Duration,
    /// }
    ///
    /// impl Countdown {
    ///     fn advance(&mut self, elapsed: Duration) -> bool {
    ///         self.remaining = self.remaining.saturating_sub(elapsed);
    ///         !self.remaining.is_zero()
    ///     }
    /// }
    ///
    /// let remaining = Duration::from_secs(10);
    /// let countdown = window(move |_| Countdown { remaining }).on_frame(Countdown::advance);
    /// ```
    pub fn on_frame(mut self, change: impl FnMut(&mut U, Duration) -> bool + 'static) -> Self {
        self.options.on_frame = Box::new(change);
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
