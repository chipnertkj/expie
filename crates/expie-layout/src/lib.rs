#![doc = include_str!("../README.md")]

/// Floating-point type used for geometric calculations.
pub type Float = f32;

pub mod geom;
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
