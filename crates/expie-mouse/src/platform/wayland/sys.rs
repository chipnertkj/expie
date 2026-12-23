//! Safe access to a Wayland connection that was opened by a different library.
#![expect(unsafe_code, reason = "shares a connection with a different library")]

use raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use wayland_client::{Connection, EventQueue, QueueHandle, backend::Backend};

/// Connection to the compositor that belongs to a `display`.
///
/// Events are received by the owner of the connection. The ones for objects
/// created here are kept until [`Self::dispatch`].
pub(super) struct SharedConnection<S> {
    // Fields are dropped in this order, so the display outlives the others.
    /// The connection, which stays open when this is dropped.
    connection: Connection,
    /// Events of objects that were created here.
    events: EventQueue<S>,
    /// Keeps the connection open.
    _display: Box<dyn HasDisplayHandle>,
}

impl<S> SharedConnection<S> {
    /// Use the connection of `display`.
    ///
    /// Returns [`None`] if it is not a Wayland display.
    pub(super) fn new(display: impl HasDisplayHandle + 'static) -> Option<Self> {
        let display = Box::new(display);
        let RawDisplayHandle::Wayland(handle) = display.display_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: The handle is valid while the display exists, which is stored
        // together with everything that uses the pointer.
        let backend = unsafe { Backend::from_foreign_display(handle.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        let events = connection.new_event_queue();
        Some(Self {
            connection,
            events,
            _display: display,
        })
    }

    /// Create the first object, using a function that must not keep the
    /// connection.
    pub(super) fn init(&self, init: impl FnOnce(&Connection, &QueueHandle<S>)) {
        init(&self.connection, &self.events.handle());
    }

    /// Wait until the compositor has handled all requests and handle its
    /// events, or return [`None`] if the connection is broken.
    pub(super) fn roundtrip(&mut self, state: &mut S) -> Option<()> {
        self.events.roundtrip(state).ok()?;
        Some(())
    }

    /// Handle events that were received so far.
    ///
    /// Errors are left to the owner of the connection, who also receives them.
    pub(super) fn dispatch(&mut self, state: &mut S) {
        let _ = self.events.dispatch_pending(state);
        self.flush();
    }

    /// Send pending requests to the compositor.
    pub(super) fn flush(&self) {
        let _ = self.connection.flush();
    }
}
