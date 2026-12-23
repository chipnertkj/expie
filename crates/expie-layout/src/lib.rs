#![doc = include_str!("../README.md")]

pub mod helpers;
pub mod primitive;
pub mod term;

mod assert;
mod host;
mod store;
mod var;

pub use self::{
    helpers::HugChildrenJob,
    host::LayoutHost,
    store::{JobCx, LayoutPass, LayoutStore, LengthBind, Rule, RuleSource, Sizing, TermInfo},
    var::{AabbSlot, ErasedLayoutVar, LayoutSlot, LayoutVar, LocalSlot, ProtocolSlot},
};

/// Error types defined in this crate.
pub mod error {
    pub use crate::{
        host::{DecodeError, LayoutError},
        store::{JobError, ResolveLengthError, RunDeferredError},
    };
}

/// Prelude for building layout term trees.
pub mod term_prelude {
    pub use crate::{primitive::prelude::*, term::prelude::*};
}
