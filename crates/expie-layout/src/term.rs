//! [`Term`]s that lower to [`Layout`] constraints.
//!
//! [`Layout`]: crate::primitive::Layout
//! [`Term`]: expie_elab::Term

mod frame;
mod point;

pub use self::{
    frame::{Frame, frame, frame_square},
    point::{Point, point},
};
