//! Error types defined in this crate.

/// Error that may occur when creating a [`MouseListener`].
///
/// [`MouseListener`]: crate::MouseListener
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ListenError {
    /// The window has no handle at the moment.
    #[error("window handle is not available")]
    Handle(#[from] raw_window_handle::HandleError),
    /// This crate does not support the windowing system.
    #[error("windowing system is not supported")]
    Unsupported,
    /// The system refused, for example because the window belongs to a
    /// different thread or the connection to the system is broken.
    #[error("system does not allow listening to the window")]
    Refused,
}
