#![doc = include_str!("../README.md")]

pub mod event;
pub mod term;

mod areas;
mod modifiers;
mod response;
mod store;

pub use self::{areas::Areas, modifiers::Modifiers, response::InputResponse, store::InputStore};

/// Prelude for building input term trees.
pub mod term_prelude {
    pub use crate::term::prelude::*;
}
