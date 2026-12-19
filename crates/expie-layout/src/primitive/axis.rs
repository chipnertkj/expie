//! Axis, direction, and length-alignment primitives of the coordinate system.

use crate::primitive::Axes;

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

impl Axis {
    /// Get the cross-axis of the target axis.
    #[must_use = "conversion"]
    pub const fn cross(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }

    /// Extract the corresponding value of the axis from an [`Axes`] primitive.
    #[must_use = "conversion"]
    pub fn of<T>(self, axes: Axes<T>) -> T {
        match self {
            Self::Horizontal => axes.horizontal,
            Self::Vertical => axes.vertical,
        }
    }

    /// Borrow the corresponding value of the axis from an [`Axes`] primitive.
    #[must_use = "getter"]
    pub const fn ref_of<T>(self, axes: &Axes<T>) -> &T {
        match self {
            Self::Horizontal => &axes.horizontal,
            Self::Vertical => &axes.vertical,
        }
    }

    /// Mutably borrow the corresponding value of the axis from an [`Axes`]
    /// primitive.
    #[must_use = "getter"]
    pub const fn mut_of<T>(self, axes: &mut Axes<T>) -> &mut T {
        match self {
            Self::Horizontal => &mut axes.horizontal,
            Self::Vertical => &mut axes.vertical,
        }
    }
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

impl LinearDirection {
    /// Reverse the direction of travel.
    #[must_use = "builder"]
    pub const fn reverse(self) -> Self {
        match self {
            Self::Forward => Self::Backward,
            Self::Backward => Self::Forward,
        }
    }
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
