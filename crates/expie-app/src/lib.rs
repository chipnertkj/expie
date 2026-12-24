#![doc = include_str!("../README.md")]
#![deny(unsafe_code)]

pub mod error;

mod content;
mod handle;
#[cfg(feature = "hot-reload")]
mod hot;
mod runtime;
#[cfg(feature = "hot-reload")]
mod saved;
mod window;

pub use self::{
    handle::WindowHandle,
    runtime::run,
    window::{AppWindow, window},
};
