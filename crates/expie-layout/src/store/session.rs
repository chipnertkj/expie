//! Step-based evaluator for the collected constraints of a layout pass.

use expie_solver::{
    Constraint, Seed, SolveSession, Tolerance,
    error::{ClassifyError, PropagateError, SeedError},
};

use crate::{LayoutVar, primitive::Float};

/// A [`SolveSession`] for layout variables.
#[derive(Debug)]
pub(crate) struct LayoutSession<'id> {
    /// The inner solver session.
    solver: SolveSession<LayoutVar<'id>, Float>,
}

impl<'id> LayoutSession<'id> {
    /// Create a session from the constraints in `system`.
    ///
    /// # Errors
    /// See [`SolveSession::new`].
    pub(super) fn new(
        system: Vec<Constraint<LayoutVar<'id>, Float>>,
        tolerance: Tolerance<Float>,
    ) -> Result<Self, SeedError<LayoutVar<'id>, Float>> {
        let solver = SolveSession::new(system, tolerance)?;
        Ok(Self { solver })
    }

    /// Get the value of `var`, if known.
    // PERF: `#[inline]` is needed because jobs in other modules call this method
    // for every value they wait for, in every round.
    // Without the attribute, `solve/deep_hug/256` can take ~33% longer.
    #[inline]
    #[must_use = "getter"]
    pub(crate) fn value(&self, var: &LayoutVar<'id>) -> Option<Float> {
        self.solver.value(var).copied()
    }

    /// Push an additional [`Seed`] into the session.
    ///
    /// # Errors
    /// See [`SolveSession::push_seed`].
    pub(crate) fn push_seed(
        &mut self,
        seed: Seed<LayoutVar<'id>, Float>,
        tolerance: Tolerance<Float>,
    ) -> Result<(), SeedError<LayoutVar<'id>, Float>> {
        self.solver.push_seed(seed, tolerance)
    }

    /// Propagate constraints to fixpoint.
    ///
    /// # Errors
    /// See [`SolveSession::propagate`].
    pub(crate) fn propagate(
        &mut self,
        tolerance: Tolerance<Float>,
    ) -> Result<(), PropagateError<LayoutVar<'id>, Float>> {
        self.solver.propagate(tolerance)
    }

    /// Check that the value of every variable is known.
    ///
    /// # Errors
    /// See [`SolveSession::classify`].
    pub(crate) fn classify(&self) -> Result<(), ClassifyError<LayoutVar<'id>>> {
        self.solver.classify()
    }
}
