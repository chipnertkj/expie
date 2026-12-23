//! Error types defined in this crate.

use std::panic::Location;

/// Reasons for why a paint can't be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PaintErrorKind {
    /// Neither the target node nor any of its ancestors participate in layout.
    #[error("paint is not inside of a layout term")]
    NoArea,
    /// The layout term does not describe the area it gives to its children.
    #[error("layout term gives no area to its children")]
    NoContent,
    /// A length refers to a marker which was never attached to a lowered term.
    #[error("length refers to a marker which is not attached to any term")]
    UnknownNode,
    /// A length refers to a marked node which does not participate in layout.
    #[error("length refers to a marker which is not attached to a layout term")]
    NotLayout,
    /// A length is [`infer`], but paints have no constraints to infer it from.
    ///
    /// [`infer`]: expie_layout::primitive::infer
    #[error("length of a paint can't be inferred")]
    Infer,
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
