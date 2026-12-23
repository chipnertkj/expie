//! Layout [`Host`] implementation.

use expie_elab::{EffectDialect, Effects, Hierarchy, Host};
use expie_solver::Tolerance;

use crate::{
    LayoutStore,
    error::{ConflictError, CycleError, JobFailure, LengthError, UnresolvedError},
    primitive::{Float, Layout},
};

/// Error that may occur when solving a layout via
/// [`LayoutHost::finalize_pass`].
#[derive(Debug, Clone, thiserror::Error)]
pub enum LayoutError {
    /// Rules of the layout contradict each other.
    #[error(transparent)]
    Conflict(#[from] ConflictError),
    /// The sizes of a term and its parent depend on each other.
    #[error(transparent)]
    Cycle(#[from] CycleError),
    /// A length depends on a node that can't be measured.
    #[error(transparent)]
    Length(#[from] LengthError),
    /// A deferred layout job failed.
    #[error(transparent)]
    Job(#[from] JobFailure),
    /// Nothing determines the value of some variables.
    #[error(transparent)]
    Unresolved(#[from] UnresolvedError),
}

/// The layout [`Host`] is responsible for collecting information about layout
/// [`Term`]s and computing an [`Aabb`] for each node that wishes to contribute.
///
/// [`Term`]: expie_elab::Term
/// [`Aabb`]: crate::primitive::Aabb
///
/// Layout is opt-in. Nodes that do not register with the [`LayoutStore`] will
/// not be included in the output [`Layout`].
///
/// [`Layout`]: crate::primitive::Layout
#[derive(Debug, Clone, Copy, Default)]
pub struct LayoutHost {
    /// Floating-point tolerance for the solver used to compute the [`Layout`].
    ///
    /// [`Layout`]: crate::primitive::Layout
    pub tolerance: Tolerance<Float>,
}

impl Host for LayoutHost {
    type Store<'id> = LayoutStore<'id>;
    type Output<'id, D: EffectDialect + 'id, E: 'id> = Result<Layout<'id, Float>, LayoutError>;

    fn new_store<'id>(&self) -> Self::Store<'id> {
        LayoutStore::default()
    }

    fn finalize_pass<'id, D: EffectDialect + 'id, E: 'id>(
        &self,
        hierarchy: Hierarchy<'id>,
        mut store: Self::Store<'id>,
        _effects: Effects<'id, D, E>,
    ) -> Self::Output<'id, D, E>
where {
        // Seed take origins for hierarchy roots that participate in layout.
        for root in hierarchy.roots() {
            if store.is_layout(root) {
                store.seed_take_origins_zero([root]);
            }
        }
        let session = store.run_deferred(&hierarchy, self.tolerance)?;
        store.decode(&hierarchy, &session)
    }
}
