#![doc = include_str!("../README.md")]

pub mod term;

mod arrange;
mod cache;
mod decoration;
mod engine;
mod item;
mod style;

pub use parley::{
    Alignment, FontContext, FontFamily, FontStyle, FontWeight, GenericFamily, VerticalAlign,
    fontique,
};

pub use self::{
    engine::{TextEngine, TextStore},
    item::{TextCx, TextItem},
    style::{Styled, TextStyle},
};

/// Prelude for building text term trees.
pub mod term_prelude {
    pub use crate::{style::Styled as _, term::prelude::*};
}
