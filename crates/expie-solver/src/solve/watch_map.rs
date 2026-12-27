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

/// Position of a variable's watches in [`WatchMap::watches`].
#[derive(Debug, Clone, Copy, Default)]
struct WatchGroup {
    /// Index of the first watch in the group.
    start: usize,
    /// Number of watches in the group.
    len: usize,
}

/// A map between variables and the equations that depend on them.
// PERF: One contiguous list avoids allocating a `Vec` for each variable.
#[derive(Debug, Default)]
pub(in crate::solve) struct WatchMap {
    /// Group of each variable.
    groups: Vec<WatchGroup>,
    /// Watches of all variables, grouped by variable.
    watches: Vec<EqWatchIndex>,
}

impl WatchMap {
    /// Group `entries` by variable, preserving the order of entries within each
    /// group.
    ///
    /// This does not perform deduplication – multiple entries for the same
    /// variable in the same equation are all kept.
    ///
    /// # Panics
    /// Panics when the index of a variable in `entries` is not less than
    /// `var_count`.
    #[must_use = "constructor"]
    pub(in crate::solve) fn new(var_count: usize, entries: &[(VarId, EqWatchIndex)]) -> Self {
        let Some(&(_, filler)) = entries.first() else {
            return Self::default();
        };
        let mut groups = Self::empty_groups(var_count, entries);
        // Append each watch to the group of its variable.
        let mut watches = vec![filler; entries.len()];
        for &(var, watch) in entries {
            let WatchGroup { start, len } = &mut groups[var.index()];
            watches[*start + *len] = watch;
            *len += 1;
        }
        Self { groups, watches }
    }

    /// Place one empty group for each variable, leaving enough space after the
    /// start of each group for the watches of the variable.
    fn empty_groups(var_count: usize, entries: &[(VarId, EqWatchIndex)]) -> Vec<WatchGroup> {
        // Count the watches of each variable.
        let mut groups = vec![WatchGroup::default(); var_count];
        for (var, _) in entries {
            groups[var.index()].len += 1;
        }
        // Place the groups one after another.
        // Each group starts out empty.
        let mut start = 0;
        for group in &mut groups {
            let len = std::mem::take(&mut group.len);
            group.start = start;
            start += len;
        }
        groups
    }

    /// Returns the equations that depend on a variable.
    ///
    /// Returns an empty slice if the variable is not associated with any
    /// equations.
    #[must_use = "getter"]
    pub(in crate::solve) fn watches(&self, var: VarId) -> &[EqWatchIndex] {
        let Some(&WatchGroup { start, len }) = self.groups.get(var.index()) else {
            return &[];
        };
        &self.watches[start..start + len]
    }
}
