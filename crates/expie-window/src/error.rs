//! Error types defined in this crate.

/// Error that may occur when setting up the renderer or presenting a scene.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RenderError {
    /// The system has no graphics device that can be used.
    #[error("no compatible graphics device")]
    NoDevice,
    /// The contents of the window can't be accessed.
    #[error("surface failed validation")]
    Validation,
    /// Vello failed to set up or draw.
    #[error("vello failed to render")]
    Vello(#[from] vello::Error),
}
