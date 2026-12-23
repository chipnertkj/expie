#![doc = include_str!("../README.md")]

pub mod term;

mod cache;
mod engine;

pub use parley::{
    Alignment, FontContext, FontFamily, FontStyle, FontWeight, GenericFamily, fontique,
};

pub use self::engine::{TextEngine, TextStore};

/// Prelude for building text term trees.
pub mod term_prelude {
    pub use crate::term::prelude::*;
}
