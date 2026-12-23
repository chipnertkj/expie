//! Support for different windowing systems.

use raw_window_handle::{RawWindowHandle, WindowHandle};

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
    #[cfg_attr(not(windows), expect(unused_variables, reason = "no backends"))]
    pub(crate) fn new(window: WindowHandle<'_>, queue: &Queue) -> Result<Self, ListenError> {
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
}
