//! Receiving input from the system.

use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::{error::ListenError, input::MouseInput, platform::Backend};

/// Input that was received, but not handled by the app yet.
#[derive(Debug, Clone, Default)]
pub(crate) struct Queue(Rc<RefCell<VecDeque<MouseInput>>>);

impl Queue {
    /// Add input after all previous input.
    pub(crate) fn push(&self, input: MouseInput) {
        let Self(queue) = self;
        queue.borrow_mut().push_back(input);
    }

    /// Remove the oldest input.
    fn pop(&self) -> Option<MouseInput> {
        let Self(queue) = self;
        queue.borrow_mut().pop_front()
    }
}

/// Receives [`MouseInput`] of a window directly from the system.
///
/// Works with any library that creates windows. Fingers and pens are left out,
/// even where the system would present them as a mouse.
///
/// Only Windows and Wayland are supported at the moment.
#[derive(Debug)]
pub struct MouseListener {
    /// Input to be returned by [`Self::inputs`].
    queue: Queue,
    /// Fills the queue until it is dropped.
    backend: Backend,
}

impl MouseListener {
    /// Start listening to a window.
    ///
    /// The `display` has to keep the connection to the system open for as long
    /// as it exists. When using winit, get it from `owned_display_handle` of
    /// the event loop, since a window does not do that.
    ///
    /// Has to be called on the thread that created the window.
    ///
    /// # Errors
    /// - [`ListenError::Handle`] if the window has no handle at the moment.
    /// - [`ListenError::Unsupported`] if the windowing system is not supported.
    /// - [`ListenError::Refused`] if the window belongs to a different thread,
    ///   or the connection to the system is broken.
    pub fn new(
        window: &impl HasWindowHandle,
        display: impl HasDisplayHandle + 'static,
    ) -> Result<Self, ListenError> {
        let queue = Queue::default();
        let backend = Backend::new(window.window_handle()?, display, &queue)?;
        Ok(Self { queue, backend })
    }

    /// Take all input received since the last call, starting with the oldest.
    ///
    /// The `scale` of the window is used to get positions in physical pixels on
    /// systems that report them in a different unit.
    ///
    /// Should be called each time the event loop has processed its events, such
    /// as in `about_to_wait` when using winit.
    pub fn inputs(&self, scale: f64) -> impl Iterator<Item = MouseInput> + '_ {
        self.backend.poll(scale);
        std::iter::from_fn(|| self.queue.pop())
    }
}
