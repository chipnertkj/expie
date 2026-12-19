//! [`Term`]s that lower to [`Layout`] constraints.
//!
//! [`Layout`]: crate::primitive::Layout
//! [`Term`]: expie_elab::Term

mod align;
mod array;
mod frame;
mod inset;
mod margin;
mod point;

pub use self::{
    align::{Align, align},
    array::{Array, array, array_horizontal, array_vertical},
    frame::{Frame, frame, frame_square},
    inset::{Inset, inset, inset_horizontal, inset_uniform, inset_vertical},
    margin::{Margin, margin, margin_horizontal, margin_uniform, margin_vertical},
    point::{Point, point},
};
