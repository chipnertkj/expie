//! Part of a running window that depends on the types of an app.

use std::{
    sync::mpsc::{self, Receiver},
    time::Duration,
};

use expie_mouse::input::MouseInput;
use expie_paint::{Scene, kurbo::Size, peniko::Color};
use expie_ui::{Kit, Screen, Ui, WindowInfo, error::BuildError};
use expie_window::winit::event_loop::EventLoopProxy;
use serde::{Serialize, de::DeserializeOwned};

use crate::{AppWindow, WindowHandle, handle::SentChangeFn, window::WindowOptions};
#[cfg(feature = "hot-reload")]
use crate::{
    error::ReloadError,
    saved::SavedState,
    window::{Reload, SaveFn},
};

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

    /// Call the function passed to [`AppWindow::on_frame`] with the time since
    /// the previous frame. Returns `true` if another frame has to be drawn.
    fn advance(&mut self, elapsed: Duration) -> bool;

    /// Build the view.
    fn build(&mut self, window: WindowInfo) -> Result<&Scene, BuildError>;

    /// Handle a click on the close button. Returns `true` if the click closes
    /// the window.
    fn request_close(&mut self) -> bool;

    /// Whether the condition passed to [`AppWindow::close_when`] is true.
    fn is_finished(&self) -> bool;

    /// Save the state, if there is a state to save.
    #[cfg(feature = "hot-reload")]
    fn save(&self) -> Option<Result<SavedState, ReloadError>>;
}

/// Create the state of a user interface, and the [`Content`] that shows it.
pub(crate) fn open<U, S, K>(window: AppWindow<U, S>, proxy: EventLoopProxy<()>) -> Box<dyn Content>
where
    U: Ui<K> + 'static,
    S: Serialize + DeserializeOwned + 'static,
    K: Kit<Input: From<MouseInput>> + Default,
{
    #[cfg(feature = "hot-reload")]
    let save = window.reload.map(|Reload { save, .. }| save_state(save));
    let (sender, changes) = mpsc::channel();
    let ui = (window.open)(WindowHandle { sender, proxy });
    Box::new(UiContent {
        ui,
        screen: Screen::default(),
        changes,
        options: window.options,
        #[cfg(feature = "hot-reload")]
        save,
    })
}

/// Create the state of a user interface from a saved one, and the [`Content`]
/// that shows it.
///
/// If `window` can't restore a state, or if there is no saved state, the state
/// is created by [`open`].
///
/// # Errors
/// If the function that restores the state returns the error, or if `window`
/// can't restore a state and `saved` is an error.
#[cfg(feature = "hot-reload")]
pub(crate) fn reopen<U, S, K>(
    window: AppWindow<U, S>,
    saved: Result<Option<&SavedState>, ReloadError>,
    proxy: EventLoopProxy<()>,
) -> Result<Box<dyn Content>, ReloadError>
where
    U: Ui<K> + 'static,
    S: Serialize + DeserializeOwned + 'static,
    K: Kit<Input: From<MouseInput>> + Default,
{
    let Some(saved) = saved.transpose() else {
        return Ok(open(window, proxy));
    };
    let Some(Reload { save, restore }) = window.reload else {
        return saved.map(|_| open(window, proxy));
    };
    let (sender, changes) = mpsc::channel();
    let saved = saved.and_then(SavedState::restore);
    let ui = restore(saved, WindowHandle { sender, proxy })?;
    Ok(Box::new(UiContent {
        ui,
        screen: Screen::default(),
        changes,
        options: window.options,
        save: Some(save_state(save)),
    }))
}

/// Function that saves the state of a user interface, if it has a state to
/// save.
#[cfg(feature = "hot-reload")]
type SaveStateFn<U> = Box<dyn Fn(&U) -> Option<Result<SavedState, ReloadError>>>;

/// Create a function that saves the part of the state returned by `save`.
#[cfg(feature = "hot-reload")]
fn save_state<U: 'static, S: Serialize + 'static>(save: SaveFn<U, S>) -> SaveStateFn<U> {
    Box::new(move |ui| save(ui).as_ref().map(SavedState::save))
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
    /// Saves the state, see [`AppWindow::on_reload`].
    #[cfg(feature = "hot-reload")]
    save: Option<SaveStateFn<U>>,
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

    fn advance(&mut self, elapsed: Duration) -> bool {
        (self.options.on_frame)(&mut self.ui, elapsed)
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

    #[cfg(feature = "hot-reload")]
    fn save(&self) -> Option<Result<SavedState, ReloadError>> {
        self.save.as_ref().and_then(|save| save(&self.ui))
    }
}
