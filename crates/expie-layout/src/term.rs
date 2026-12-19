//! [`Term`]s that lower to [`Layout`] constraints.
//!
//! [`Layout`]: crate::primitive::Layout
//! [`Term`]: expie_elab::Term

mod align;
mod frame;
mod inset;
mod margin;
mod point;

pub use self::{
    align::{Align, align, align_centered},
    frame::{Frame, frame, frame_square},
    inset::{Inset, inset, inset_horizontal, inset_uniform, inset_vertical},
    margin::{Margin, margin, margin_horizontal, margin_uniform, margin_vertical},
    point::{Point, point},
};
