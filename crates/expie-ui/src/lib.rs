#![doc = include_str!("../README.md")]

pub mod error;

mod host;
mod inputs;
mod kit;
mod store;
mod view;

pub use self::{
    host::{UiDialect, UiFrame, UiHost},
    inputs::{AllInputs, AllInputsStore},
    kit::Kit,
    store::UiStore,
    view::View,
};
