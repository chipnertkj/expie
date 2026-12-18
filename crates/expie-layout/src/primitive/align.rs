//! Axis-alignment primitives, for reasoning about the alignment of geometric
//! primitives relative to others.

use delegate_match::delegate_match;

use crate::primitive::{AaOffset, Float, aa_offset};

/// Alignment across a horizontal length.
#[derive(Debug, Clone, Copy, derive_more::Display, PartialEq, Eq, Default)]
pub enum HAlign {
    /// Leftmost point of a length.
    #[default]
    #[display("left")]
    Left,
    /// Exact center of a length.
    #[display("center")]
    Center,
    /// Rightmost point of a length.
    #[display("right")]
    Right,
}

impl HAlign {
    /// Convert this horizontal alignment into a coefficient representing an
    /// offset relative to a length.
    #[must_use = "conversion"]
    pub const fn coeff(self) -> Float {
        delegate_match!(match self {
            Self::{ Left: 0., Center: 0.5, Right: 1. } => $assoc_ts,
        })
    }
}

/// Alignment across a vertical length.
#[derive(Debug, Clone, Copy, derive_more::Display, PartialEq, Eq, Default)]
pub enum VAlign {
    /// Topmost point of a length.
    #[default]
    #[display("top")]
    Top,
    /// Exact middle of a length.
    #[display("middle")]
    Middle,
    /// Bottom point of the length.
    #[display("bottom")]
    Bottom,
}

impl VAlign {
    /// Convert this vertical alignment into a coefficient representing an
    /// offset relative to a length.
    #[must_use = "conversion"]
    pub const fn coeff(self) -> Float {
        delegate_match!(match self {
            Self::{ Top: 0., Middle: 0.5, Bottom: 1. } => $assoc_ts,
        })
    }
}

/// An axis-alignment primitive.
///
/// Describes an arbitrary primitives alignment relative to a particular origin.
#[derive(Debug, Clone, Copy, derive_more::Display, PartialEq, Eq, Default)]
#[display("{}-{}", vertical, horizontal)]
pub struct AAlign {
    /// Horizontal axis alignment.
    pub horizontal: HAlign,
    /// Vertical axis alignment.
    pub vertical: VAlign,
}

impl AAlign {
    /// Construct a new [`AAlign`] from parts.
    #[must_use = "constructor"]
    pub const fn new(horizontal: HAlign, vertical: VAlign) -> Self {
        Self {
            horizontal,
            vertical,
        }
    }

    /// Convert both parts of the [`AAlign`] into an [`AaOffset`] of
    /// coefficients, representing an offset relative to an [`Aabb`].
    ///
    /// [`Aabb`]: crate::primitive::Aabb
    #[must_use = "conversion"]
    pub const fn coeff(self) -> AaOffset<Float> {
        aa_offset(self.horizontal.coeff(), self.vertical.coeff())
    }
}

/// Implement [`AAlign`] constructor fns for specified variant combinations.
macro_rules! alignment_fns {
    ($(
        $(#[$attr:meta])*
        $name:ident: $vertical:ident + $horizontal:ident
    ),*
    $(,)?) => {
        $(
            $(#[$attr])*
            #[must_use = "constructor"]
            pub const fn $name() -> AAlign {
                AAlign {
                    horizontal: HAlign::$horizontal,
                    vertical: VAlign::$vertical,
                }
            }

            impl AAlign {
                $(#[$attr])*
                #[must_use = "constructor"]
                pub const fn $name() -> AAlign {
                    AAlign {
                        horizontal: HAlign::$horizontal,
                        vertical: VAlign::$vertical,
                    }
                }
            }
        )*
    };
}

alignment_fns! {
    /// Construct the top-left alignment anchor.
    top_left: Top + Left,
    /// Construct the top-center alignment anchor.
    top_center: Top + Center,
    /// Construct the top-right alignment anchor.
    top_right: Top + Right,
    /// Construct the middle-left alignment anchor.
    middle_left: Middle + Left,
    /// Construct the center alignment anchor.
    middle_center: Middle + Center,
    /// Construct the middle-right alignment anchor.
    middle_right: Middle + Right,
    /// Construct the bottom-left alignment anchor.
    bottom_left: Bottom + Left,
    /// Construct the bottom-center alignment anchor.
    bottom_center: Bottom + Center,
    /// Construct the bottom-right alignment anchor.
    bottom_right: Bottom + Right
}
