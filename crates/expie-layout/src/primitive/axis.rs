//! Axis, direction, and length-alignment primitives of the coordinate system.

/// One axis of the 2D Cartesian coordinate system.
#[derive(Debug, Clone, Copy, derive_more::Display, PartialEq, Eq, Default)]
pub enum Axis {
    /// The horizontal axis.
    #[default]
    #[display("horizontal")]
    Horizontal,
    /// The vertical axis.
    #[display("vertical")]
    Vertical,
}

/// The horizontal axis.
#[must_use = "constructor"]
pub const fn horizontal() -> Axis {
    Axis::Horizontal
}

/// The vertical axis.
#[must_use = "constructor"]
pub const fn vertical() -> Axis {
    Axis::Vertical
}

/// Direction of travel along an axis.
#[derive(Debug, Clone, Copy, derive_more::Display, PartialEq, Eq, Default)]
pub enum LinearDirection {
    /// Toward increasing coordinates.
    #[default]
    #[display("forward")]
    Forward,
    /// Toward decreasing coordinates.
    #[display("backward")]
    Backward,
}

/// The [`Forward`] direction along an axis.
///
/// [`Forward`]: LinearDirection::Forward
#[must_use = "constructor"]
pub const fn forward() -> LinearDirection {
    LinearDirection::Forward
}

/// The [`Backward`] direction along an axis.
///
/// [`Backward`]: LinearDirection::Backward
#[must_use = "constructor"]
pub const fn backward() -> LinearDirection {
    LinearDirection::Backward
}

/// Alignment across a length (on the cross-axis of the target axis).
#[derive(Debug, Clone, Copy, derive_more::Display, PartialEq, Eq, Default)]
pub enum CrossAlign {
    /// Align to the origin of the length.
    #[default]
    #[display("start")]
    Start,
    /// Align to the middle of the length.
    #[display("center")]
    Center,
    /// Align to the far end of the length.
    #[display("end")]
    End,
    /// Stretch across the whole length.
    #[display("stretch")]
    Stretch,
}
