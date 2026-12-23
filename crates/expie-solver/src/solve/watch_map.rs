//! Solver dependency tracking.

use crate::solve::var_table::VarId;

/// An index into the lists of [`LinearEq`]s or [`ForwardEq`]s in a
/// [`SeededSystem`].
///
/// [`SeededSystem`]: crate::solve::seed::SeededSystem
/// [`LinearEq`]: crate::LinearEq
/// [`ForwardEq`]: crate::ForwardEq
///
/// Note that this index type is internal and separate from the absolute index
/// of a [`Constraint`] in a [`System`].
///
/// [`SeededSystem`] only ever pushes to these lists. These indices must remain
/// stable for the entire lifetime of the [`SeededSystem`].
///
/// [`Constraint`]: crate::Constraint
/// [`System`]: crate::System
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::solve) enum EqWatchIndex {
    /// An index into the [`SeededSystem::linear_eqs`] list.
    ///
    /// [`SeededSystem::linear_eqs`]: crate::solve::seed::SeededSystem::linear_eqs
    Linear(usize),
    /// An index into the [`SeededSystem::forward_eqs`] list.
    ///
    /// [`SeededSystem::forward_eqs`]: crate::solve::seed::SeededSystem::forward_eqs
    Forward(usize),
}

/// A map between variables and the equations that depend on them.
#[derive(Debug, Default)]
pub(in crate::solve) struct WatchMap {
    /// Associated equations, by index of the variable.
    inner: Vec<Vec<EqWatchIndex>>,
}

impl WatchMap {
    /// Records that a variable is associated with an equation.
    ///
    /// This does not perform deduplication – multiple calls for the same
    /// variable in the same equation lead to equal number of entries in the
    /// map.
    pub(in crate::solve) fn mention(&mut self, var: VarId, index: EqWatchIndex) {
        if var.index() >= self.inner.len() {
            self.inner.resize_with(var.index() + 1, Vec::new);
        }
        self.inner[var.index()].push(index);
    }

    /// Returns the equations that depend on a variable.
    ///
    /// Returns an empty slice if the variable is not associated with any
    /// equations.
    #[must_use = "getter"]
    pub(in crate::solve) fn watches(&self, var: VarId) -> &[EqWatchIndex] {
        self.inner.get(var.index()).map_or_default(Vec::as_slice)
    }
}
