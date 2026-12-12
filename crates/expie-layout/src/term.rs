//! [`Term`]s that lower to [`Layout`] constraints.
//!
//! [`Layout`]: crate::primitive::Layout
//! [`Term`]: expie_elab::Term

mod frame;
mod inset;
mod point;

pub use self::{
    frame::{Frame, frame, frame_square},
    inset::{Inset, inset, inset_horizontal, inset_uniform, inset_vertical},
    point::{Point, point},
};
