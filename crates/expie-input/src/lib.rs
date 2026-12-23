#![doc = include_str!("../README.md")]

pub mod event;
pub mod state;
pub mod term;

mod areas;
mod modifiers;
mod part;
mod store;

pub use self::{
    areas::Areas, event::Event, modifiers::Modifiers, part::AreaPart, state::ReadState,
    store::InputStore,
};

/// Prelude for building input term trees.
pub mod term_prelude {
    pub use crate::term::prelude::*;
}
