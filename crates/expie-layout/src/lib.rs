#![doc = include_str!("../README.md")]

/// Floating-point type used for geometric calculations.
pub type Float = f32;

pub mod geom;
mod host;
mod pass;

pub use self::{
    host::LayoutHost,
    pass::{KnownLength, LayoutPass, LayoutStore},
};

/// Error types defined in this crate.
pub mod error {
    pub use crate::pass::KnownError;
}
