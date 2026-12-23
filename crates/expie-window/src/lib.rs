#![doc = include_str!("../README.md")]

pub mod error;

mod renderer;
mod surface;

pub use vello;
pub use winit;

pub use self::{renderer::Renderer, surface::Surface};
