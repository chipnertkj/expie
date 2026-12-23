//! Text [`Term`]s.
//!
//! [`Term`]: expie_elab::Term

mod span;
mod text;

/// Explicit prelude for this module to be exported from
/// [`crate::term_prelude`].
pub(crate) mod prelude {
    pub use super::{
        span::{Span, span},
        text::{Text, text},
    };
}

pub use self::{prelude::*, text::Font};
