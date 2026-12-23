//! Input [`Term`]s.
//!
//! [`Term`]: expie_elab::Term

mod area;
mod on;
mod part;
mod state;

pub use self::{
    area::{Area, area, area_with},
    part::AreaPart,
    state::ReadState,
};

/// Explicit prelude for this module to be exported from
/// [`crate::term_prelude`].
pub(crate) mod prelude {
    pub use super::{Area, area, area_with};
}
