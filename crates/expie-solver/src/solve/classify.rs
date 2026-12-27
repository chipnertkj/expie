//! Undetermined variable classification.

use crate::solve::{seed::SeededSystem, var_table::VarId};

/// An error indicating that a variable's value cannot be determined.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[error("undetermined variable `{target:?}`")]
pub struct Undetermined<K> {
    /// The variable whose value could not be determined.
    pub target: K,
    /// Indices of the constraints that reference this variable.
    pub eqs: Vec<usize>,
}

impl<K> Undetermined<K> {
    /// Creates a new [`Undetermined`] error.
    #[must_use = "constructor"]
    pub fn new(target: K, eqs: impl IntoIterator<Item = usize>) -> Self {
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
    /// Filters variables referenced by constraints to only those without a
    /// value bound.
    ///
    /// # Errors
    /// Variables found this way are considered undetermined and will be
    /// reported in the error.
    /// The returned variables are sorted using [`slice::sort_unstable`].
    pub(in crate::solve) fn classify(&self) -> Result<(), ClassifyError<K>>
    where
        K: Clone + Ord,
    {
        if self.vars.is_bound() {
            return Ok(());
        }
        let mut eqs = self.eqs_by_unbound_var();
        let mut undetermined: Vec<_> = self
            .vars
            .unbound()
            .map(|var| {
                let eqs = std::mem::take(&mut eqs[var.index()]);
                Undetermined::new(self.vars.key(var).clone(), eqs)
            })
            .collect();
        undetermined.sort_unstable();
        Err(ClassifyError::Stalled { undetermined })
    }

    /// Collect the sorted indices of the constraints that reference each
    /// variable, by [`VarId::index`].
    ///
    /// The list of a variable is empty if the variable is bound.
    fn eqs_by_unbound_var(&self) -> Vec<Vec<usize>> {
        let mut eqs = vec![Vec::new(); self.vars.len()];
        let mut reference = |var: VarId, eq_index| {
            if self.vars.value(var).is_none() {
                eqs[var.index()].push(eq_index);
            }
        };
        for eq in &self.linear_eqs {
            for term in &self.terms[eq.terms()] {
                reference(term.target, eq.eq_index.raw());
            }
        }
        for eq in &self.forward_eqs {
            for &var in eq.inner.vars() {
                reference(var, eq.eq_index.raw());
            }
        }
        for eqs in &mut eqs {
            eqs.sort_unstable();
            eqs.dedup();
        }
        eqs
    }
}
