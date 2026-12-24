//! Error types defined in this crate.

use expie_layout::error::LayoutError;
use expie_paint::error::PaintError;

/// Error that may occur when building a [`UiFrame`].
///
/// [`UiFrame`]: crate::UiFrame
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum BuildError {
    /// The layout has no solution.
    #[error(transparent)]
    Layout(#[from] LayoutError),
    /// A paint or an area has no shape.
    #[error(transparent)]
    Paint(#[from] PaintError),
}
