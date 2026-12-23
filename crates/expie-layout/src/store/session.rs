//! Solving with a fallback for details.

use std::ops::Deref;

use expie_solver::{
    Constraint, Seed, SolveSession, Tolerance,
    error::{SeedError, SolveError},
};

use crate::{LayoutVar, primitive::Float};

/// A [`SolveSession`] that only distinguishes equal variables if it has to.
///
/// Starts out as [`SolveSession::merged`]. Once anything fails, the same steps
/// are repeated by [`SolveSession::new`], which continues in its place. All
/// errors come from the latter, so they name the exact variables and rules.
// PERF: Most layout constraints state that two variables are equal. Merging
// them leaves few equations to solve, and only failed layouts pay for details.
#[derive(Debug)]
pub(in crate::store) struct LayoutSession<'id> {
    /// The session that is currently used.
    solver: SolveSession<LayoutVar<'id>, Float>,
    /// Everything needed to repeat the session, while it is merged.
    replay: Option<Replay<'id>>,
}

/// History of a merged session.
#[derive(Debug)]
struct Replay<'id> {
    /// The initial constraints.
    system: Vec<Constraint<LayoutVar<'id>, Float>>,
    /// Steps taken since the session was created.
    steps: Vec<Step<'id>>,
}

/// A change made to a session.
#[derive(Debug)]
enum Step<'id> {
    /// Call to [`SolveSession::push_seed`].
    Seed(Seed<LayoutVar<'id>, Float>),
    /// Call to [`SolveSession::propagate`].
    Propagate,
}

impl<'id> Step<'id> {
    /// Apply the step to a session.
    ///
    /// # Errors
    /// See [`SolveSession::push_seed`] and [`SolveSession::propagate`].
    fn apply(
        self,
        solver: &mut SolveSession<LayoutVar<'id>, Float>,
        tolerance: Tolerance<Float>,
    ) -> Result<(), SolveError<LayoutVar<'id>, Float>> {
        match self {
            Self::Seed(seed) => solver.push_seed(seed, tolerance)?,
            Self::Propagate => solver.propagate(tolerance)?,
        }
        Ok(())
    }
}

impl<'id> LayoutSession<'id> {
    /// Seed a new session.
    ///
    /// # Errors
    /// - [`SeedError`] when initial seeds conflict.
    pub(in crate::store) fn new(
        system: Vec<Constraint<LayoutVar<'id>, Float>>,
        tolerance: Tolerance<Float>,
    ) -> Result<Self, SeedError<LayoutVar<'id>, Float>> {
        let (solver, replay) = match SolveSession::merged(&system, tolerance) {
            Ok(solver) => {
                let steps = Vec::new();
                (solver, Some(Replay { system, steps }))
            }
            Err(_) => (SolveSession::new(system, tolerance)?, None),
        };
        Ok(Self { solver, replay })
    }

    /// Push an additional [`Seed`] into the session.
    ///
    /// # Errors
    /// - [`SolveError::Seed`] when the seed conflicts with an existing value.
    /// - Any error from [`Self::unmerge`].
    pub(in crate::store) fn push_seed(
        &mut self,
        seed: Seed<LayoutVar<'id>, Float>,
        tolerance: Tolerance<Float>,
    ) -> Result<(), SolveError<LayoutVar<'id>, Float>> {
        let Some(replay) = &mut self.replay else {
            return Ok(self.solver.push_seed(seed, tolerance)?);
        };
        replay.steps.push(Step::Seed(seed.clone()));
        match self.solver.push_seed(seed, tolerance) {
            Ok(()) => Ok(()),
            Err(_) => self.unmerge(tolerance),
        }
    }

    /// Propagate constraints to fixpoint.
    ///
    /// # Errors
    /// - [`SolveError::Propagate`] when constraints contradict each other.
    /// - Any error from [`Self::unmerge`].
    pub(in crate::store) fn propagate(
        &mut self,
        tolerance: Tolerance<Float>,
    ) -> Result<(), SolveError<LayoutVar<'id>, Float>> {
        let Some(replay) = &mut self.replay else {
            return Ok(self.solver.propagate(tolerance)?);
        };
        replay.steps.push(Step::Propagate);
        match self.solver.propagate(tolerance) {
            Ok(()) => Ok(()),
            Err(_) => self.unmerge(tolerance),
        }
    }

    /// Distinguish equal variables from now on.
    ///
    /// Repeats all previous steps, unless this was already done.
    ///
    /// # Errors
    /// The first error encountered by the repeated steps.
    pub(in crate::store) fn unmerge(
        &mut self,
        tolerance: Tolerance<Float>,
    ) -> Result<(), SolveError<LayoutVar<'id>, Float>> {
        let Some(Replay { system, steps }) = self.replay.take() else {
            return Ok(());
        };
        self.solver = SolveSession::new(system, tolerance)?;
        steps
            .into_iter()
            .try_for_each(|step| step.apply(&mut self.solver, tolerance))
    }

    /// Drain variables bound since the last drain.
    ///
    /// Yields one variable for each group of equal variables.
    pub(in crate::store) fn drain_newly_bound(&mut self) -> impl Iterator<Item = &LayoutVar<'id>> {
        self.solver.drain_newly_bound()
    }
}

/// Read access to the session that is currently used.
impl<'id> Deref for LayoutSession<'id> {
    type Target = SolveSession<LayoutVar<'id>, Float>;

    fn deref(&self) -> &Self::Target {
        &self.solver
    }
}
