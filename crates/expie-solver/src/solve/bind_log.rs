//! Append-only log of newly bound variables.

use crate::solve::var_table::VarId;

/// Ordered record of variables bound during seeding and propagation.
#[derive(Debug, Clone, Default)]
pub(in crate::solve) struct BindLog {
    /// Variables bound in arrival order.
    vars: Vec<VarId>,
    /// Index of the first variable not yet returned by [`Self::next_wake`].
    ///
    /// Stays in `0..=vars.len()`.
    wake_cursor: usize,
}

impl BindLog {
    /// Record a newly bound variable.
    pub(in crate::solve) fn record(&mut self, var: VarId) {
        self.vars.push(var);
    }

    /// Get the next variable whose dependent equations should be woken.
    ///
    /// Each variable is returned once, in arrival order.
    /// Returns [`None`] when every variable has been returned.
    #[must_use = "advances the wake cursor"]
    pub(in crate::solve) fn next_wake(&mut self) -> Option<VarId> {
        let var = self.vars.get(self.wake_cursor).copied()?;
        self.wake_cursor += 1;
        Some(var)
    }
}
