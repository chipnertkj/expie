//! Text [`Term`]s.
//!
//! [`Term`]: expie_elab::Term

mod inline;
mod span;
mod text;

/// Explicit prelude for this module to be exported from
/// [`crate::term_prelude`].
pub(crate) mod prelude {
    pub use super::{
        inline::{Inline, inline},
        span::{Span, span},
        text::{Text, text},
    };
}

pub use self::{prelude::*, text::Wrap};
pub use crate::item::{TextCx, TextItem};
