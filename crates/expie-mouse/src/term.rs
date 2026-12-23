//! Settings and state of areas that respond to the mouse.

mod area;
mod state;

/// Explicit prelude for this module to be exported from
/// [`crate::term_prelude`].
pub(crate) mod prelude {
    pub use super::{
        area::{MouseArea, MouseDragThreshold},
        state::MouseState,
    };
}

pub use self::prelude::*;
