//! Undetermined variable classification.

use std::hash::Hash;

use crate::{Var, solve::seed::SeededSystem};

/// An error indicating that a variable's value cannot be determined.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[error("undetermined variable `{target:?}`")]
pub struct Undetermined<K> {
    /// The variable whose value could not be determined.
    pub target: Var<K>,
    /// Indices of the constraints that reference this variable.
    pub eqs: Vec<usize>,
}

impl<K> Undetermined<K> {
    /// Creates a new [`Undetermined`] error.
    #[must_use = "constructor"]
    pub fn new(target: impl Into<Var<K>>, eqs: impl IntoIterator<Item = usize>) -> Self {
        let target = target.into();
        let eqs = eqs.into_iter().collect();
        Self { target, eqs }
    }
}

/// An error indicating that the solver could not determine the value of all
/// variables constrained by the [`System`].
///
/// [`System`]: crate::System
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("encountered leftover constraints")]
pub enum ClassifyError<K> {
    /// The solver is stalled and cannot proceed with solving until the
    /// undetermined variables are resolved by a new source of information (e.g.
    /// [`Seed`]).
    ///
    /// [`Seed`]: crate::Seed
    #[error("solver is stalled by undetermined variables")]
    Stalled {
        /// Undetermined variables.
        undetermined: Vec<Undetermined<K>>,
    },
}

impl<K, V> SeededSystem<K, V> {
    /// Returns the indices of the constraints that reference a given variable.
    fn associated_eqs(&self, key: &K) -> Vec<usize>
    where
        K: Eq + Hash,
    {
        let mut eqs: Vec<_> = self
            .recorded
            .watches(key)
            .iter()
            .map(|w| self.watch_to_eq_ix(w))
            .collect();
        eqs.sort_unstable();
        eqs.dedup();
        eqs
    }

    /// Filters variables referenced by constraints to only those without a
    /// value bound.
    ///
    /// # Errors
    /// Variables found this way are considered undetermined and will be
    /// reported in the error.
    /// The returned variables are sorted using [`slice::sort_unstable`].
    pub(in crate::solve) fn classify(&self) -> Result<(), ClassifyError<K>>
    where
        K: Hash + Clone + Ord,
    {
        let mut undetermined: Vec<_> = self
            .recorded
            .keys()
            .filter(|k| self.var_map.get_by_key(k).is_none())
            .map(|k| Undetermined {
                target: Var(k.clone()),
                eqs: self.associated_eqs(k),
            })
            .collect();
        if undetermined.is_empty() {
            Ok(())
        } else {
            undetermined.sort_unstable();
            Err(ClassifyError::Stalled { undetermined })
        }
    }
}
