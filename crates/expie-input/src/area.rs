//! Extension points of areas, for crates that add their own kind of input.

mod part;
mod state;

pub use self::{part::AreaPart, state::ReadState};
