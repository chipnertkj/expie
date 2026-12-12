//! Geometric and numerical primitives for reasoning about coordinate spaces and
//! [`Layout`].

mod geom;
mod length;
mod unit;

pub use self::{
    geom::{
        AaEdges, AaOffset, AaSize, Aabb, Layout, aa_edges, aa_edges_cross_uniform,
        aa_edges_uniform, aa_offset, aa_offset_uniform, aa_size, aa_size_uniform, aabb,
        aabb_from_parts,
    },
    length::{IntoLength, Length, LengthPending, ProtocolLength, Value},
    unit::{
        Centimeter, Inch, LayoutLength, Millimeter, Pixel, Point, Ppi, SceneMetrics, SceneScale,
        SceneUnit,
    },
};

/// Floating-point type used for [`Layout`] calculations.
pub type Float = f32;
/// Integer type used for [`Layout`] calculations.
pub type Int = i32;
