#![doc = include_str!("../README.md")]

pub mod error;

mod runtime;
mod window;

pub use self::window::{AppWindow, window};
