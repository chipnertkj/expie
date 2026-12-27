//! Direct evaluation of constraints.

use expie_solver::{Constraint, Tolerance};

use self::values::{Contradiction, Values};
use crate::{LayoutVar, primitive::Float};

mod values;
mod waiting;

/// Evaluates constraints one after another.
///
/// A constraint is applied as soon as enough of its variables are known. An
/// evaluation does not keep track of which constraint determined which value.
// PERF: This type is optimized for solvable layouts. An evaluation only computes
// values. It does not record which constraints contradict each other or which
// variables are still unknown. `LayoutSession` uses a `SolveSession` to report
// contradictions and unknown variables.
#[derive(Debug)]
pub(crate) struct Evaluation<'id> {
    /// All constraints.
    system: Vec<Constraint<LayoutVar<'id>, Float>>,
    /// Values that are known so far.
    values: Values,
}

impl<'id> Evaluation<'id> {
    /// Create an evaluation of `system`.
    ///
    /// [`Self::start`] must be called before any other method.
    #[must_use = "constructor"]
    pub(super) fn new(system: Vec<Constraint<LayoutVar<'id>, Float>>) -> Self {
        Self {
            system,
            values: Values::default(),
        }
    }

    /// Apply all constraints that can be applied.
    ///
    /// # Errors
    /// If the constraints contradict each other.
    pub(super) fn start(&mut self, tolerance: Tolerance<Float>) -> Result<(), Contradiction> {
        for constraint in &self.system {
            if matches!(constraint, Constraint::Seed(_)) {
                self.values.apply(constraint, tolerance)?;
            }
        }
        for constraint in &self.system {
            self.values.apply(constraint, tolerance)?;
        }
        Ok(())
    }

    /// Get the value of `var`, if known.
    #[must_use = "getter"]
    pub(super) fn value(&self, var: &LayoutVar<'id>) -> Option<Float> {
        self.values.value(var)
    }
}
