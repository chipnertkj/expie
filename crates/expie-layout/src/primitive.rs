//! Geometric and numerical primitives for reasoning about coordinate spaces and
//! [`Layout`].
//!
//! The primitives assume a [Cartesian coordinate system] and are either one- or
//! two-dimensional.
//!
//! [Cartesian coordinate system]: https://en.wikipedia.org/wiki/Cartesian_coordinate_system

mod align;
mod axis;
mod geom;
mod length;
pub mod unit;

/// Explicit prelude for this module to be exported from
/// [`crate::term_prelude`].
pub(crate) mod prelude {
    pub use super::{
        Float, Int,
        align::{
            AAlign, HAlign, VAlign, bottom_center, bottom_left, bottom_right, middle_center,
            middle_left, middle_right, top_center, top_left, top_right,
        },
        axis::{Axis, CrossAlign, LinearDirection, backward, forward, horizontal, vertical},
        geom::{
            AaEdges, AaOffset, AaSize, Aabb, Axes, Extent, Layout, LayoutNode, aa_edges, aa_offset,
            aa_size, aabb, axes, extent,
        },
        length::{
            IntoLength, Length, LengthConvertError, LengthPending, ProtocolLength, Value, infer,
        },
    };
}

pub use self::prelude::*;

/// Floating-point type used for [`Layout`] calculations.
pub type Float = f32;
/// Integer type used for [`Layout`] calculations.
pub type Int = i32;
