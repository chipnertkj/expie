//! Geometric and numerical primitives for reasoning about coordinate spaces and
//! [`Layout`].

mod geom;
mod length;
mod unit;

pub use self::{
    geom::{AaOffset, AaSize, Aabb, Layout},
    length::{IntoLength, Length, LengthPending, NodeLength, Value},
    unit::{
        Centimeter, Inch, LayoutLength, Millimeter, Pixel, Point, Ppi, SceneLength, SceneMetrics,
        SceneScale,
    },
};

/// Floating-point type used for [`Layout`] calculations.
pub type Float = f32;
/// Integer type used for [`Layout`] calculations.
pub type Int = i32;
