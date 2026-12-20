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

/// Explicit prelude for this module to be exported from
/// [`crate::term_prelude`].
pub(crate) mod prelude {
    pub use super::{
        align::{Align, align},
        array::{Array, array},
        flex::{Flex, flex},
        frame::{Frame, frame},
        inset::{Inset, inset},
        margin::{Margin, margin},
        point::{Point, point},
    };
}

pub use self::{flex::FlexCx, prelude::*};
