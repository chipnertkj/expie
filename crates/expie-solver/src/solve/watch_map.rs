//! Solver dependency tracking.

use std::{collections::HashMap, hash::Hash};

use crate::Var;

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
#[derive(derive_more::Debug)]
pub(in crate::solve) struct WatchMap<K> {
    /// A [`HashMap`] is used to record the relationship.
    inner: HashMap<K, Vec<EqWatchIndex>>,
}

impl<K> WatchMap<K> {
    /// Creates a new, empty map for variable dependency tracking.
    pub(in crate::solve) fn new() -> Self {
        Self {
            inner: HashMap::new(),
        }
    }

    /// Records that a variable is associated with an equation.
    ///
    /// This does not perform deduplication – multiple calls for the same
    /// variable in the same equation lead to equal number of entries in the
    /// map.
    pub(in crate::solve) fn mention(&mut self, var: &Var<K>, index: EqWatchIndex)
    where
        K: Eq + Hash + Clone,
    {
        // Note we don't perform deduplication.
        self.inner
            .entry(var.key().clone())
            .and_modify(|indices| indices.push(index))
            .or_insert_with(|| vec![index]);
    }

    /// Returns the equations that depend on a variable.
    ///
    /// Returns an empty slice if the variable is not associated with any
    /// equations.
    pub(in crate::solve) fn watches(&self, var: &K) -> &[EqWatchIndex]
    where
        K: Eq + Hash,
    {
        self.inner.get(var).map_or_default(Vec::as_slice)
    }

    /// Returns all variables that are associated with any of the recorded
    /// equations.
    pub(in crate::solve) fn keys(&self) -> impl Iterator<Item = &K> {
        self.inner.keys()
    }
}
