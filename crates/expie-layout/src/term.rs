//! [`Term`]s that lower to [`Layout`] constraints.
//!
//! [`Layout`]: crate::primitive::Layout
//! [`Term`]: expie_elab::Term

mod align;
mod array;
mod flex;
mod frame;
mod inset;
mod margin;
mod point;

pub use self::{
    align::{Align, align},
    array::{Array, array},
    flex::{Flex, FlexCx, flex},
    frame::{Frame, frame},
    inset::{Inset, inset},
    margin::{Margin, margin},
    point::{Point, point},
};
