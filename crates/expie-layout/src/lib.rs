#![doc = include_str!("../README.md")]

pub mod helpers;
pub mod job;
pub mod primitive;
pub mod term;

mod assert;
mod host;
mod store;
mod var;

pub use self::{
    helpers::HugChildrenJob,
    host::LayoutHost,
    store::{LayoutPass, LayoutStore, LengthBind},
    var::{AabbSlot, ErasedLayoutVar, LayoutSlot, LayoutVar, LocalSlot, ProtocolSlot},
};

/// Error types defined in this crate.
pub mod error {
    pub use crate::{
        host::{DecodeError, LayoutError},
        job::error::JobError,
        store::{ResolveLengthError, RunDeferredError},
    };
}

/// Prelude for building layout term trees.
pub mod term_prelude {
    pub use crate::{primitive::prelude::*, term::prelude::*};
}
