#![doc = include_str!("../README.md")]

pub mod term;

mod cache;
mod engine;
mod style;

pub use parley::{
    Alignment, FontContext, FontFamily, FontStyle, FontWeight, GenericFamily, fontique,
};

pub use self::{
    engine::{TextEngine, TextStore},
    style::{Styled, TextStyle},
};

/// Prelude for building text term trees.
pub mod term_prelude {
    pub use crate::{style::Styled as _, term::prelude::*};
}
