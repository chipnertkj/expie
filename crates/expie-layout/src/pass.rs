//! State accumulation for the layout [`Pass`].
//!
//! [`Pass`]: expie_elab::Pass

/// Mutable state for the layout [`Pass`].
///
/// [`Pass`]: expie_elab::Pass
///
/// During a pass, layout [`Term`]s contribute information to the pass's state,
/// which is used by [`LayoutHost`] to compute the final node [`Layout`].
///
/// [`Term`]: expie_elab::Term
/// [`LayoutHost`]: crate::host::LayoutHost
/// [`Layout`]: crate::geom::Layout
#[derive(Debug, Clone, Copy)]
pub struct LayoutPass {}
