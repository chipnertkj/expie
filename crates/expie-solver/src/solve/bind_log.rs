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

    /// Variables whose dependents were not woken yet.
    #[must_use = "getter"]
    pub(in crate::solve) fn pending_wake(&self) -> &[VarId] {
        &self.vars[self.wake_cursor..]
    }

    /// Set [`Self::wake_cursor`] to the current length of the log.
    pub(in crate::solve) const fn advance_wake(&mut self) {
        self.wake_cursor = self.vars.len();
    }

    /// Yield all variables bound since the last call.
    ///
    /// This does not affect [`Self::pending_wake`].
    pub(in crate::solve) fn drain(&mut self) -> &[VarId] {
        let start = std::mem::replace(&mut self.drain_cursor, self.vars.len());
        &self.vars[start..]
    }
}
