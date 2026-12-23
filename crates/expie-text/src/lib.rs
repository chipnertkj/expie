#![doc = include_str!("../README.md")]

pub mod term;

mod arrange;
mod cache;
mod decoration;
mod engine;
mod feature;
mod item;
mod style;

pub use parley::{
    Alignment, FontContext, FontFamily, FontStyle, FontWeight, GenericFamily, VerticalAlign,
    fontique,
};

pub use self::{
    engine::{TextEngine, TextStore},
    feature::Feature,
    item::{TextCx, TextItem},
    style::{Styled, TextStyle},
};

/// Prelude for building text term trees.
pub mod term_prelude {
    pub use crate::{feature::Feature, style::Styled as _, term::prelude::*};
}
