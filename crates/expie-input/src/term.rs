//! Input [`Term`]s.
//!
//! [`Term`]: expie_elab::Term

mod area;
mod contents;
mod on;
mod part;
mod state;

pub use self::{
    area::{Area, area},
    part::AreaPart,
    state::ReadState,
};

/// Explicit prelude for this module to be exported from
/// [`crate::term_prelude`].
pub(crate) mod prelude {
    pub use super::area::{Area, area};
}
