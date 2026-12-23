//! [`Term`]s that lower to paints.
//!
//! Paint terms are drawn in the order they are lowered, using the area of the
//! layout term that they are placed in.
//!
//! [`Term`]: expie_elab::Term

mod clip;
mod image;
mod opacity;
mod paint;

/// Explicit prelude for this module to be exported from
/// [`crate::term_prelude`].
pub(crate) mod prelude {
    pub use super::{
        clip::{Clip, clip},
        image::{Image, image},
        opacity::{Opacity, opacity},
        paint::Paint,
    };
}

pub use self::{
    paint::{Dash, Stroke, StrokeStyle},
    prelude::*,
};
