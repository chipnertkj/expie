//! Access to the state of a window from other threads.

use std::sync::{Arc, Mutex, PoisonError, mpsc::Sender};

use expie_window::winit::event_loop::EventLoopProxy;

use crate::error::WindowClosedError;

/// Function that changes the state of a user interface, sent by another thread.
pub(crate) type SentChangeFn<U> = Box<dyn FnOnce(&mut U) + Send>;

/// Changes the state of a user interface from any thread.
///
/// Created by [`AppWindow::handle`].
///
/// [`AppWindow::handle`]: crate::AppWindow::handle
#[derive(derive_more::Debug)]
pub struct WindowHandle<U> {
    /// Sends changes to the window.
    #[debug(skip)]
    sender: Sender<SentChangeFn<U>>,
    /// Wakes the event loop of the window, or [`None`] until the event loop
    /// exists.
    #[debug(skip)]
    proxy: Arc<Mutex<Option<EventLoopProxy<()>>>>,
}

/// Implemented without requiring `U` to implement [`Clone`].
impl<U> Clone for WindowHandle<U> {
    fn clone(&self) -> Self {
        Self {
            sender: self.sender.clone(),
            proxy: Arc::clone(&self.proxy),
        }
    }
}

impl<U> WindowHandle<U> {
    /// Create a handle that sends changes to `sender`.
    pub(crate) fn new(sender: Sender<SentChangeFn<U>>) -> Self {
        Self {
            sender,
            proxy: Arc::default(),
        }
    }

    /// Wake the event loop of `proxy` each time a change is sent.
    pub(crate) fn connect(&self, proxy: EventLoopProxy<()>) {
        let mut connected = self.proxy.lock().unwrap_or_else(PoisonError::into_inner);
        *connected = Some(proxy);
    }

    /// Call `change` with the state of the user interface, then draw the window
    /// again.
    ///
    /// This method returns immediately. `change` is called later by the thread
    /// that runs the window, so the window can't react to input until `change`
    /// returns. Changes from the same thread are made in the order they were
    /// sent. A change that is sent before [`AppWindow::run`] is made once the
    /// window runs.
    ///
    /// [`AppWindow::run`]: crate::AppWindow::run
    ///
    /// # Errors
    /// If the window is closed.
    pub fn change(
        &self,
        change: impl FnOnce(&mut U) + Send + 'static,
    ) -> Result<(), WindowClosedError> {
        let sent = self.sender.send(Box::new(change));
        sent.map_err(|_| WindowClosedError)?;
        let proxy = (self.proxy.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(proxy) = proxy {
            proxy.send_event(()).map_err(|_| WindowClosedError)?;
        }
        Ok(())
    }
}
