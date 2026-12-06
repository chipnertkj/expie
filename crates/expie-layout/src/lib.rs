#![doc = include_str!("../README.md")]

pub mod primitive;

mod host;
mod store;
mod var;

pub use self::{
    host::LayoutHost,
    store::{JobCx, LayoutPass, LayoutStore},
    var::{AabbSlot, LayoutSlot, LayoutVar, LocalSlot, ProtocolSlot},
};

/// Error types defined in this crate.
pub mod error {
    pub use crate::store::{JobError, KnownError, RunDeferredError};
}
