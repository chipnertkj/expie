#![doc = include_str!("../README.md")]

pub mod error;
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
    store::{
        JobCx, LayoutJob, LayoutPass, LayoutStore, LengthBind, Rule, RuleSource, Sizing, TermInfo,
    },
    var::{AabbSlot, ErasedLayoutVar, LayoutSlot, LayoutVar, LocalSlot, ProtocolSlot},
};

/// Prelude for building layout term trees.
pub mod term_prelude {
    pub use crate::{primitive::prelude::*, term::prelude::*};
}
