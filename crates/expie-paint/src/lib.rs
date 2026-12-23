#![doc = include_str!("../README.md")]

mod dash;
pub mod error;
pub mod glyphs;
pub mod image;
pub mod shape;
pub mod term;

mod outline;
mod region;
mod store;
mod vello;

pub use ::vello::{Scene, kurbo, peniko};

pub use self::{
    region::Regions,
    shape::{Shape, ShapeCx},
    store::{PaintPass, PaintStore},
};

/// Prelude for building paint term trees.
pub mod term_prelude {
    pub use crate::{shape::prelude::*, term::prelude::*};
}
