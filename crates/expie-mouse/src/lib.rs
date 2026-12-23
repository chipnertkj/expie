#![doc = include_str!("../README.md")]
#![deny(unsafe_code)]

pub mod area;
pub mod binding;
pub mod button;
pub mod error;
pub mod event;
pub mod input;
pub mod state;

mod listener;
mod mouse;
mod platform;
mod press;
mod settings;
mod shown;

pub use self::{
    area::{MouseArea, MouseDragThreshold},
    binding::{MouseBinding, MouseDialect},
    button::MouseButton,
    event::{
        MouseClick, MouseDoubleClick, MouseDrag, MousePress, MouseRelease, MouseWheel, WheelDelta,
    },
    input::{MouseInput, MouseInputKind, MouseResponse},
    listener::MouseListener,
    mouse::Mouse,
    settings::MouseSettings,
    state::MouseState,
};

/// Prelude for building term trees that respond to the mouse.
pub mod term_prelude {
    pub use crate::{
        area::{MouseArea, MouseDragThreshold},
        button::MouseButton,
        event::{
            MouseClick, MouseDoubleClick, MouseDrag, MousePress, MouseRelease, MouseWheel,
            WheelDelta,
        },
        state::MouseState,
    };
}
