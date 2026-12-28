//! Step-based evaluator for the collected constraints of a layout pass.

use expie_solver::{
    Constraint, Seed, SolveSession, Tolerance,
    error::{ClassifyError, SolveError},
};

use crate::{LayoutVar, primitive::Float, store::evaluation::Evaluation};

/// Determines the values of layout variables.
///
/// A session starts as an [`Evaluation`]. If the evaluation finds a
/// contradiction, or can not apply every constraint, a [`SolveSession`] solves
/// the same constraints instead. All errors come from the [`SolveSession`].
// PERF: This type is optimized for solvable layouts. An `Evaluation` is faster
// than a `SolveSession`, but does not report which constraints contradict each
// other or which variables are unknown. If the evaluation finds a contradiction
// or can't apply every constraint, a `SolveSession` solves all constraints again
// from the start to report the contradiction or the unknown variables.
#[derive(Debug)]
pub(crate) enum LayoutSession<'id> {
    /// The constraints are evaluated directly.
    Evaluation(Evaluation<'id>),
    /// The constraints are solved by the solver.
    Solver(SolveSession<LayoutVar<'id>, Float>),
}

impl<'id> LayoutSession<'id> {
    /// Create a session from the constraints in `system`.
    ///
    /// # Errors
    /// See [`Self::use_solver`].
    pub(super) fn new(
        system: Vec<Constraint<LayoutVar<'id>, Float>>,
        tolerance: Tolerance<Float>,
    ) -> Result<Self, SolveError<LayoutVar<'id>, Float>> {
        let mut evaluation = Evaluation::new(system);
        let is_contradiction = evaluation.start(tolerance).is_err();
        let mut session = Self::Evaluation(evaluation);
        if is_contradiction {
            session.use_solver(tolerance)?;
        }
        Ok(session)
    }

    /// Get the value of `var`, if known.
    // PERF: `#[inline]` is needed because jobs in other modules call this method
    // for every value they wait for, in every round.
    // Without the attribute, `solve/deep_hug/256` can take ~33% longer.
    #[inline]
    #[must_use = "getter"]
    pub(crate) fn value(&self, var: &LayoutVar<'id>) -> Option<Float> {
        match self {
            Self::Evaluation(evaluation) => evaluation.value(var),
            Self::Solver(solver) => solver.value(var).copied(),
        }
    }

    /// Push an additional [`Seed`] into the session.
    ///
    /// # Errors
    /// - [`SolveError::Seed`] when the seed conflicts with an existing bind.
    /// - From [`Self::use_solver`].
    pub(crate) fn push_seed(
        &mut self,
        seed: Seed<LayoutVar<'id>, Float>,
        tolerance: Tolerance<Float>,
    ) -> Result<(), SolveError<LayoutVar<'id>, Float>> {
        match self {
            Self::Evaluation(evaluation) => {
                // The evaluation keeps the seed even if the seed leads to a
                // contradiction, so the solver finds the same contradiction.
                if evaluation.push_seed(seed, tolerance).is_err() {
                    self.use_solver(tolerance)?;
                }
            }
            Self::Solver(solver) => solver.push_seed(seed, tolerance)?,
        }
        Ok(())
    }

    /// Propagate constraints to fixpoint.
    ///
    /// # Errors
    /// See [`SolveSession::propagate`].
    pub(crate) fn propagate(
        &mut self,
        tolerance: Tolerance<Float>,
    ) -> Result<(), SolveError<LayoutVar<'id>, Float>> {
        match self {
            // An evaluation propagates each seed as soon as it is pushed.
            Self::Evaluation(_) => {}
            Self::Solver(solver) => solver.propagate(tolerance)?,
        }
        Ok(())
    }

    /// Solve the constraints using a [`SolveSession`] from now on.
    ///
    /// # Returns
    /// - `true` if the constraints were evaluated directly until now.
    /// - `false` if the session already uses a [`SolveSession`].
    ///
    /// # Errors
    /// See [`SolveSession::new`] and [`SolveSession::propagate`].
    pub(super) fn use_solver(
        &mut self,
        tolerance: Tolerance<Float>,
    ) -> Result<bool, SolveError<LayoutVar<'id>, Float>> {
        let Self::Evaluation(evaluation) = self else {
            return Ok(false);
        };
        // The evaluation is replaced below, so the constraints can be moved
        // instead of cloned.
        let system = evaluation.take_system();
        *self = Self::Solver(SolveSession::new(system, tolerance)?);
        self.propagate(tolerance)?;
        Ok(true)
    }

    /// Whether every constraint was applied.
    #[must_use = "getter"]
    pub(super) fn is_complete(&self) -> bool {
        match self {
            Self::Evaluation(evaluation) => evaluation.is_complete(),
            Self::Solver(solver) => solver.classify().is_ok(),
        }
    }

    /// Check that the value of every variable is known.
    ///
    /// Must be called after [`LayoutStore::run_deferred`], which only returns
    /// complete evaluations.
    ///
    /// [`LayoutStore::run_deferred`]: crate::LayoutStore::run_deferred
    ///
    /// # Errors
    /// See [`SolveSession::classify`].
    pub(crate) fn classify(&self) -> Result<(), ClassifyError<LayoutVar<'id>>> {
        match self {
            Self::Evaluation(evaluation) => {
                debug_assert!(evaluation.is_complete(), "evaluation is not complete");
                Ok(())
            }
            Self::Solver(solver) => solver.classify(),
        }
    }
}

#[cfg(test)]
mod tests {
    use expie_solver::{LinearEq, Seed, Tolerance, error::SolveError};

    use super::LayoutSession;
    use crate::var::with_vars;

    /// The solver receives the seeds that were pushed into the evaluation, and
    /// reports the variables that can not be determined.
    #[test]
    fn reports_undetermined_variables() {
        with_vars(|[a, b, c]| {
            let tolerance = Tolerance::default();
            let system = vec![LinearEq::eq_sum(a, [b, c]).into()];
            let mut session = LayoutSession::new(system, tolerance).expect("session");
            session
                .push_seed(Seed::computed(b, 4.), tolerance)
                .expect("seed");
            assert!(!session.is_complete());
            assert_eq!(session.use_solver(tolerance), Ok(true));
            assert_eq!(session.value(&b), Some(4.));
            assert!(!session.is_complete());
            assert!(session.classify().is_err());
            assert_eq!(session.use_solver(tolerance), Ok(false));
        });
    }

    /// The solver explains why an evaluation failed.
    #[test]
    fn reports_errors_of_solver() {
        with_vars(|[a, b]| {
            let tolerance = Tolerance::default();
            let system = vec![
                LinearEq::between(a, b).into(),
                Seed::authorative(a, 1.).into(),
            ];
            let mut session = LayoutSession::new(system, tolerance).expect("session");
            let result = session.push_seed(Seed::authorative(b, 2.), tolerance);
            assert!(matches!(result, Err(SolveError::Propagate(_))));
        });
    }
}
