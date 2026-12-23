#![doc = include_str!("../README.md")]

pub mod item;
pub mod style;
pub mod term;

mod arrange;
mod cache;
mod decoration;
mod engine;
mod feature;

pub use self::engine::{TextEngine, TextStore};

/// Access to the fonts used by a [`TextEngine`].
pub mod font {
    pub use parley::{FontContext, fontique};
}

/// Prelude for building text term trees.
pub mod term_prelude {
    pub use crate::{
        style::{Feature, Styled as _},
        term::prelude::*,
    };
}
