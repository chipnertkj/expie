//! Append-only log of newly bound variables.

use crate::solve::var_table::VarId;

/// Ordered record of variables bound during seeding and propagation.
#[derive(Debug, Clone, Default)]
pub(in crate::solve) struct BindLog {
    /// Bound variables in arrival order.
    vars: Vec<VarId>,
    /// Start index of variables whose dependents were not woken yet.
    ///
    /// Stays in `0..=vars.len()`.
    wake_cursor: usize,
    /// Start index of variables not yet yielded by [`Self::drain`].
    ///
    /// Stays in `0..=vars.len()`.
    drain_cursor: usize,
}

impl BindLog {
    /// Append a newly bound variable.
    pub(in crate::solve) fn record(&mut self, var: VarId) {
        self.vars.push(var);
    }

    /// Get the next variable whose dependents should be woken, if any.
    #[must_use = "advances the wake cursor"]
    pub(in crate::solve) fn next_wake(&mut self) -> Option<VarId> {
        let var = self.vars.get(self.wake_cursor).copied()?;
        self.wake_cursor += 1;
        Some(var)
    }

    /// Yield all variables bound since the last call.
    ///
    /// This does not affect [`Self::next_wake`].
    pub(in crate::solve) fn drain(&mut self) -> &[VarId] {
        let start = std::mem::replace(&mut self.drain_cursor, self.vars.len());
        &self.vars[start..]
    }
}
