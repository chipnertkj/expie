#![doc = include_str!("../README.md")]

/// Floating-point type used for geometric calculations.
pub type Float = f32;

pub mod geom;
mod host;
mod pass;

pub use self::host::LayoutHost;
