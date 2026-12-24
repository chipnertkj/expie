//! Access to the state of a window from other threads.

use std::sync::mpsc::Sender;

use expie_window::winit::event_loop::EventLoopProxy;

use crate::error::WindowClosedError;

/// Function that changes the state of a user interface, sent by another thread.
pub(crate) type SentChangeFn<U> = Box<dyn FnOnce(&mut U) + Send>;

/// Changes the state of a user interface from any thread.
///
/// Passed to the function that creates the state, see [`window`].
///
/// # Examples
///
/// Read a file without blocking the window:
///
/// ```no_run
/// # use expie_app::{WindowHandle, run, window};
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
/// impl Notes {
///     fn open(handle: WindowHandle<Self>) -> Self {
///         std::thread::spawn(move || {
///             let contents = std::fs::read_to_string("notes.txt").unwrap_or_default();
///             handle.change(|notes| notes.contents = contents)
///         });
///         Self { contents: "Loading".into() }
///     }
/// }
///
/// # fn main() -> miette::Result<()> {
/// run(|| window(Notes::open))?;
/// # Ok(())
/// # }
/// ```
///
/// [`window`]: crate::window()
#[derive(derive_more::Debug)]
pub struct WindowHandle<U> {
    /// Sends changes to the window.
    #[debug(skip)]
    pub(crate) sender: Sender<SentChangeFn<U>>,
    /// Wakes the event loop of the window.
    #[debug(skip)]
    pub(crate) proxy: EventLoopProxy<()>,
}

/// Implemented without requiring `U` to implement [`Clone`].
impl<U> Clone for WindowHandle<U> {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
            proxy: self.proxy.clone(),
        }
    }
}

impl<U> WindowHandle<U> {
    /// Call `change` with the state of the user interface, then draw the window
    /// again.
    ///
    /// This method returns immediately. `change` is called later by the thread
    /// that runs the window, so the window can't react to input until `change`
    /// returns. Changes from the same thread are made in the order they were
    /// sent.
    ///
    /// # Errors
    /// If the window is closed.
    pub fn change(
        &self,
        change: impl FnOnce(&mut U) + Send + 'static,
    ) -> Result<(), WindowClosedError> {
        let sent = self.sender.send(Box::new(change));
        sent.map_err(|_| WindowClosedError)?;
        self.proxy.send_event(()).map_err(|_| WindowClosedError)
    }
}
