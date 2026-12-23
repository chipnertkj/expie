#![doc = include_str!("../README.md")]

mod engine;

pub use parley::{FontContext, fontique};

pub use self::engine::TextEngine;
