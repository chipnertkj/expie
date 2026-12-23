//! Error types defined in this crate.

use std::panic::Location;

/// Reasons for why a paint can't be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PaintErrorKind {
    /// Neither the target node nor any of its ancestors participate in layout.
    #[error("paint is not inside of a layout term")]
    NoArea,
    /// The layout term does not describe the area it gives to its children.
    #[error("paint is inside of a layout term which gives no area to its children")]
    NoContent,
}

/// Error that may occur when drawing a paint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("{kind} ({location})")]
pub struct PaintError {
    /// Reason for the failure.
    pub kind: PaintErrorKind,
    /// Source location where the paint was constructed.
    pub location: &'static Location<'static>,
}
