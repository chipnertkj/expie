//! Support for different windowing systems.

use raw_window_handle::{HasDisplayHandle, RawWindowHandle, WindowHandle};

use crate::{error::ListenError, listener::Queue};

#[cfg(windows)]
mod windows;

/// Fills a [`Queue`] with input of a window until it is dropped.
#[derive(Debug)]
pub(crate) enum Backend {
    /// Listens to window messages.
    #[cfg(windows)]
    Windows {
        /// Stops listening when dropped.
        _listener: windows::Listener,
    },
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
            _ => Err(ListenError::Unsupported),
        }
    }

    /// Add input to the queue, if the system does not do that by itself.
    pub(crate) const fn poll(&self, _scale: f64) {
        match self {
            #[cfg(windows)]
            Self::Windows { .. } => {}
        }
    }
}
