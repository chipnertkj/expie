//! Error types defined in this crate.

use std::fmt::{self, Display, Formatter};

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
    /// The state can't be used by the new code of the app.
    #[error("app can't be reloaded")]
    Reload(#[source] ReloadError),
}

impl From<ReloadError> for RunError {
    fn from(error: ReloadError) -> Self {
        match error {
            ReloadError::Build(error) => Self::Build(error),
            error => Self::Reload(error),
        }
    }
}

/// Error that occurs when changing the state of a window that is closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, miette::Diagnostic)]
#[error("window is closed")]
pub struct WindowClosedError;

/// Error that may occur when the code of a running app is replaced.
#[derive(Debug, Clone, thiserror::Error, miette::Diagnostic)]
#[non_exhaustive]
pub enum ReloadError {
    /// The state can't be saved before replacing the code.
    #[error("state can't be saved{_0}")]
    Save(StateError),
    /// The new code can't use the state saved by the previous code.
    #[error("saved state can't be restored{_0}")]
    Restore(StateError),
    /// The new code can't be loaded, for the given reason.
    #[error("new code can't be loaded\n  {_0}\n  help: restart the app")]
    Load(String),
    /// The view of the new code can't be drawn.
    #[error(transparent)]
    Build(#[from] BuildError),
}

/// Part of a state that can't be saved or restored, with the reason.
#[derive(Debug, Clone)]
pub struct StateError {
    /// Name of the part, or [`None`] for the whole state.
    pub(crate) path: Option<String>,
    /// Why the part can't be saved or restored.
    pub(crate) reason: String,
    /// How to fix the error.
    pub(crate) help: &'static str,
}

/// Lines that follow the message of a [`ReloadError`].
impl Display for StateError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { path, reason, help } = self;
        write!(f, "\n  ")?;
        if let Some(path) = path {
            write!(f, "`{path}`: ")?;
        }
        write!(f, "{reason}\n  help: {help}")
    }
}
