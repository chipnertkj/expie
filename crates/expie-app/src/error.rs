//! Error types defined in this crate.

use expie_mouse::error::ListenError;
use expie_ui::error::BuildError;
use expie_window::{
    error::RenderError,
    winit::error::{EventLoopError, OsError},
};

/// Error that may occur while running a window.
///
/// Return a [`miette::Result`] from `main` to print a readable report.
#[derive(Debug, thiserror::Error, miette::Diagnostic)]
#[non_exhaustive]
pub enum RunError {
    /// The system does not allow receiving events.
    #[error("event loop failed")]
    EventLoop(#[from] EventLoopError),
    /// The window can't be created.
    #[error("window can't be created")]
    Window(#[from] OsError),
    /// Input from the mouse can't be received.
    #[error("mouse input can't be received")]
    Mouse(#[from] ListenError),
    /// The graphics device can't be used.
    #[error("window can't be drawn to")]
    Render(#[from] RenderError),
    /// The view can't be drawn.
    #[error("view can't be drawn")]
    Build(#[from] BuildError),
}

/// Error that occurs when changing the state of a window that is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, miette::Diagnostic)]
#[error("window is closed")]
pub struct WindowClosedError;
