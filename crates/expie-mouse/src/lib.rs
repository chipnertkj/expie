#![doc = include_str!("../README.md")]

pub mod area;
pub mod event;
pub mod state;

mod mouse;

pub use self::{
    area::{MouseArea, MouseDragThreshold},
    event::{MouseBinding, MouseClick, MouseDialect, MouseDrag},
    mouse::{Mouse, MouseSettings},
    state::MouseState,
};

/// Prelude for building term trees that respond to the mouse.
pub mod term_prelude {
    pub use crate::{
        area::{MouseArea, MouseDragThreshold},
        event::{MouseClick, MouseDrag},
        state::MouseState,
    };
}
