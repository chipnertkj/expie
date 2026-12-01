//! Layout [`Host`] implementation.

use expie_elab::{EffectDialect, Host};
use expie_solver::Tolerance;

use crate::{Float, geom, pass::LayoutPass};

/// The layout [`Host`] is responsible for collecting information about layout
/// [`Term`]s and computing an [`Aabb`] for each node that wishes to contribute.
///
/// [`Term`]: expie_elab::Term
/// [`Aabb`]: crate::geom::Aabb
///
/// Layout is opt-in. Nodes that do not register with the [`LayoutPass`] will
/// not be included in the output [`Layout`].
///
/// [`Layout`]: crate::geom::Layout
#[derive(Debug, Clone, Copy)]
pub struct LayoutHost {
    /// Floating-point tolerance for the solver used to compute the [`Layout`].
    ///
    /// [`Layout`]: crate::geom::Layout
    pub tolerance: Tolerance<Float>,
}

impl Host for LayoutHost {
    type Store<'id> = LayoutPass;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = geom::Layout<'id, Float>;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        LayoutPass {}
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        _hierarchy: expie_elab::Hierarchy<'id>,
        _store: Self::Store<'id>,
        _effects: expie_elab::Effects<'id, D, E>,
    ) -> Self::Output<'id, D, E>
where {
        todo!("solve store and output layout")
    }
}
