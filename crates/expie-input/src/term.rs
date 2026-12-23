//! Input [`Term`]s.
//!
//! [`Term`]: expie_elab::Term

mod area;

pub use self::{
    area::{AreaPart, ReadState},
    prelude::*,
};

/// Explicit prelude for this module to be exported from
/// [`crate::term_prelude`].
pub(crate) mod prelude {
    pub use super::area::{Area, area};
}
