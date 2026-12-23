#![doc = include_str!("../README.md")]
#![deny(unsafe_code)]

pub mod error;
pub mod event;
pub mod input;
pub mod term;

mod binding;
mod listener;
mod mouse;
mod platform;
mod press;
mod settings;
mod shown;

pub use self::{
    binding::{MouseBinding, MouseDialect},
    listener::MouseListener,
    mouse::{Mouse, MouseResponse},
    settings::MouseSettings,
};

/// Prelude for building term trees that respond to the mouse.
pub mod term_prelude {
    pub use crate::{event::*, term::prelude::*};
}
