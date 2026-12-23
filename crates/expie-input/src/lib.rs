#![doc = include_str!("../README.md")]

pub mod state;
pub mod term;

mod areas;
mod part;
mod store;

pub use self::{
    areas::Areas,
    part::AreaPart,
    state::{AreaState, InputState, ReadState},
    store::InputStore,
};

/// Prelude for building input term trees.
pub mod term_prelude {
    pub use crate::{state::AreaState, term::prelude::*};
}
