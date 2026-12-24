#![doc = include_str!("../README.md")]

pub mod error;

mod host;
mod inputs;
mod kit;
mod store;

pub use self::{
    host::{UiFrame, UiHost},
    inputs::{AllInputs, AllInputsStore},
    kit::Kit,
    store::UiStore,
};
