#![doc = include_str!("../README.md")]
#![deny(unsafe_code)]

pub mod area;
pub mod error;
pub mod event;
pub mod input;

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
    pub use crate::{
        area::{MouseArea, MouseDragThreshold, MouseState},
        event::*,
    };
}
