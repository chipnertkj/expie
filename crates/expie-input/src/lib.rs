#![doc = include_str!("../README.md")]

pub mod state;

mod areas;
mod store;

pub use self::{
    areas::Areas,
    state::{AreaState, InputState, ReadState},
    store::InputStore,
};
