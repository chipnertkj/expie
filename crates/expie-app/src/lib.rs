#![doc = include_str!("../README.md")]

pub mod error;

mod content;
mod handle;
mod runtime;
#[cfg(feature = "hot-reload")]
#[cfg_attr(not(test), expect(dead_code, reason = "code is not replaced yet"))]
mod saved;
mod window;

pub use self::{
    handle::WindowHandle,
    runtime::run,
    window::{AppWindow, window},
};
