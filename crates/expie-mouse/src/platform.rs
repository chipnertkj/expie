//! Support for different windowing systems.

#[cfg(not(windows))]
use std::time::Duration;

use raw_window_handle::{HasDisplayHandle, RawWindowHandle, WindowHandle};

use crate::{error::ListenError, listener::Queue};

#[cfg(target_os = "linux")]
mod wayland;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub(crate) use self::windows::double_click_time;

/// Get the longest time between two presses of a double click.
#[cfg(not(windows))]
pub(crate) const fn double_click_time() -> Duration {
    // Wayland has no setting for it.
    Duration::from_millis(500)
}

/// Fills a [`Queue`] with input of a window until it is dropped.
#[derive(Debug)]
pub(crate) enum Backend {
    /// Listens to window messages.
    #[cfg(windows)]
    Windows {
        /// Stops listening when dropped.
        _listener: windows::Listener,
    },
    /// Shares the connection of the app to the Wayland compositor.
    #[cfg(target_os = "linux")]
    Wayland(wayland::Listener),
}

impl Backend {
    /// Start listening, using the backend for the type of the window.
    #[cfg_attr(
        not(target_os = "linux"),
        expect(unused_variables, reason = "used by Wayland")
    )]
    pub(crate) fn new(
        window: WindowHandle<'_>,
        display: impl HasDisplayHandle + 'static,
        queue: &Queue,
    ) -> Result<Self, ListenError> {
        match window.as_raw() {
            #[cfg(windows)]
            RawWindowHandle::Win32(_) => {
                let listener = windows::Listener::new(window, queue.clone())?;
                Ok(Self::Windows {
                    _listener: listener,
                })
            }
            #[cfg(target_os = "linux")]
            RawWindowHandle::Wayland(handle) => {
                let surface = handle.surface.as_ptr() as usize;
                let listener = wayland::Listener::new(surface, display, queue.clone())?;
                Ok(Self::Wayland(listener))
            }
            _ => Err(ListenError::Unsupported),
        }
    }

    /// Add input to the queue, if the system does not do that by itself.
    #[cfg_attr(
        not(target_os = "linux"),
        expect(unused_variables, reason = "used by Wayland")
    )]
    #[cfg_attr(
        not(target_os = "linux"),
        expect(clippy::missing_const_for_fn, reason = "not const for Wayland")
    )]
    pub(crate) fn poll(&self, scale: f64) {
        match self {
            #[cfg(windows)]
            Self::Windows { .. } => {}
            #[cfg(target_os = "linux")]
            Self::Wayland(listener) => listener.poll(scale),
        }
    }
}
