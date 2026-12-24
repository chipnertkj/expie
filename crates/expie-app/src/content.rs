//! Part of a running window that depends on the types of an app.

use std::sync::mpsc::{self, Receiver};

use expie_mouse::input::MouseInput;
use expie_paint::{Scene, kurbo::Size, peniko::Color};
use expie_ui::{Kit, Screen, Ui, WindowInfo, error::BuildError};
use expie_window::winit::event_loop::EventLoopProxy;

use crate::{AppWindow, WindowHandle, handle::SentChangeFn, window::WindowOptions};

/// Contents and behavior of a window, for any type of user interface.
pub(crate) trait Content {
    /// Get the text in the title bar.
    fn title(&self) -> &str;

    /// Get the initial size of the contents, see [`AppWindow::size`].
    fn size(&self) -> Option<Size>;

    /// Get the color to fill the window with before drawing the view.
    fn background(&self) -> Color;

    /// Handle input. Returns `true` if the view has to be built again.
    fn input(&mut self, input: MouseInput) -> bool;

    /// Make all changes sent by other threads. Returns `true` if there were
    /// any changes.
    fn make_changes(&mut self) -> bool;

    /// Build the view.
    fn build(&mut self, window: WindowInfo) -> Result<&Scene, BuildError>;

    /// Handle a click on the close button. Returns `true` if the click closes
    /// the window.
    fn request_close(&mut self) -> bool;

    /// Whether the condition passed to [`AppWindow::close_when`] is true.
    fn is_finished(&self) -> bool;
}

/// Create the state of a user interface, and the [`Content`] that shows it.
pub(crate) fn open<U, S, K>(window: AppWindow<U, S>, proxy: EventLoopProxy<()>) -> Box<dyn Content>
where
    U: Ui<K> + 'static,
    K: Kit<Input: From<MouseInput>> + Default,
{
    let AppWindow { open, options, .. } = window;
    let (sender, changes) = mpsc::channel();
    let ui = open(WindowHandle { sender, proxy });
    Box::new(UiContent {
        ui,
        screen: Screen::default(),
        changes,
        options,
    })
}

/// [`Content`] of a window that shows a [`Ui`].
struct UiContent<U: Ui<K>, K: Kit> {
    /// The user interface shown by the window.
    ui: U,
    /// Builds the view and handles input.
    screen: Screen<U, K>,
    /// Receives changes from other threads.
    changes: Receiver<SentChangeFn<U>>,
    /// How the window looks and behaves.
    options: WindowOptions<U>,
}

impl<U: Ui<K>, K: Kit<Input: From<MouseInput>>> Content for UiContent<U, K> {
    fn title(&self) -> &str {
        &self.options.title
    }

    fn size(&self) -> Option<Size> {
        self.options.size
    }

    fn background(&self) -> Color {
        self.options.background
    }

    fn input(&mut self, input: MouseInput) -> bool {
        self.screen.input(&mut self.ui, input.into())
    }

    fn make_changes(&mut self) -> bool {
        let mut changed = false;
        for change in self.changes.try_iter() {
            change(&mut self.ui);
            changed = true;
        }
        changed
    }

    fn build(&mut self, window: WindowInfo) -> Result<&Scene, BuildError> {
        self.screen.build(&mut self.ui, window)
    }

    fn request_close(&mut self) -> bool {
        let Some(change) = &mut self.options.on_close_request else {
            return true;
        };
        change(&mut self.ui);
        false
    }

    fn is_finished(&self) -> bool {
        (self.options.close_when)(&self.ui)
    }
}
