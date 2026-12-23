//! Solver dependency tracking.

use crate::solve::{packed_index::PackedIndex, var_table::VarId};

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::solve) enum EqWatchIndex {
    /// An index into the [`SeededSystem::linear_eqs`] list.
    ///
    /// [`SeededSystem::linear_eqs`]: crate::solve::seed::SeededSystem::linear_eqs
    Linear(PackedIndex),
    /// An index into the [`SeededSystem::forward_eqs`] list.
    ///
    /// [`SeededSystem::forward_eqs`]: crate::solve::seed::SeededSystem::forward_eqs
    Forward(PackedIndex),
}

/// An equation that depends on a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::solve) struct Watch<V> {
    /// The dependent equation.
    pub(in crate::solve) eq: EqWatchIndex,
    /// The coefficient of the variable in the equation.
    ///
    /// Always one for forward equations.
    pub(in crate::solve) coeff: V,
}

/// A map between variables and the equations that depend on them.
///
/// The watches of all variables share one contiguous list, grouped by variable.
#[derive(Debug)]
pub(in crate::solve) struct WatchMap<V> {
    /// Start of each variable's group in [`Self::watches`], followed by the
    /// total length.
    starts: Vec<usize>,
    /// Watches grouped by variable.
    watches: Vec<Watch<V>>,
}

impl<V> Default for WatchMap<V> {
    fn default() -> Self {
        Self {
            starts: Vec::new(),
            watches: Vec::new(),
        }
    }
}

impl<V> WatchMap<V> {
    /// Group `entries` by variable, preserving their order within a group.
    ///
    /// `var_count` must exceed the index of every variable in `entries`.
    ///
    /// This does not perform deduplication – multiple entries for the same
    /// variable in the same equation are all kept.
    #[must_use = "constructor"]
    pub(in crate::solve) fn new(var_count: usize, entries: &[(VarId, Watch<V>)]) -> Self
    where
        V: Copy,
    {
        let Some(&(_, filler)) = entries.first() else {
            return Self::default();
        };
        // Count the entries of each variable, then sum up the counts to find
        // where each group starts.
        let mut starts = vec![0; var_count + 1];
        for (var, _) in entries {
            starts[var.index() + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        // Place every entry at the next free position of its group.
        let mut next = starts.clone();
        let mut watches = vec![filler; entries.len()];
        for &(var, watch) in entries {
            let position = &mut next[var.index()];
            watches[*position] = watch;
            *position += 1;
        }
        Self { starts, watches }
    }

    /// Returns the equations that depend on a variable.
    ///
    /// Returns an empty slice if the variable is not associated with any
    /// equations.
    #[must_use = "getter"]
    pub(in crate::solve) fn watches(&self, var: VarId) -> &[Watch<V>] {
        match self.starts.get(var.index()..=var.index() + 1) {
            Some(&[start, end]) => &self.watches[start..end],
            _ => &[],
        }
    }
}
