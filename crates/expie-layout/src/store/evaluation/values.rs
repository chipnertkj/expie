//! Known values of layout variables.

use expie_solver::{DenseKey as _, Seed, Tolerance};

use crate::{LayoutVar, primitive::Float};

/// Two constraints determine different values for the same variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Contradiction;

/// Result of applying a constraint to the known [`Values`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Applied<'id> {
    /// Too many variables of the constraint are not known.
    Blocked,
    /// The known values satisfy the constraint.
    Satisfied,
    /// The constraint determined the value of a variable.
    Determined(LayoutVar<'id>),
}

/// Known values of layout variables.
// PERF: Applying a constraint reads the value of each of its variables. Using a
// list instead of a hash map avoids hashing the variable for each read.
#[derive(Debug, Default)]
pub(super) struct Values {
    /// The value of each variable, by [`DenseKey::index`].
    ///
    /// [`DenseKey::index`]: expie_solver::DenseKey::index
    values: Vec<Option<Float>>,
}

impl Values {
    /// Get the value of `var`, if known.
    #[must_use = "getter"]
    pub(super) fn value(&self, var: &LayoutVar<'_>) -> Option<Float> {
        self.values.get(var.index()).copied().flatten()
    }

    /// Set the value of `var`.
    fn set(&mut self, var: &LayoutVar<'_>, value: Float) {
        let index = var.index();
        if index >= self.values.len() {
            self.values.resize(index + 1, None);
        }
        self.values[index] = Some(value);
    }

    /// Set the value of the seeded variable. If the value is already known,
    /// compare the known value with the value of the seed.
    ///
    /// Never returns [`Applied::Blocked`].
    ///
    /// # Errors
    /// If the seed does not agree with the known value. See
    /// [`SeedProvenance::agrees`].
    fn apply_seed<'id>(
        &mut self,
        seed: &Seed<LayoutVar<'id>, Float>,
        tolerance: Tolerance<Float>,
    ) -> Result<Applied<'id>, Contradiction> {
        let Some(known) = self.value(&seed.target) else {
            self.set(&seed.target, seed.value);
            return Ok(Applied::Determined(seed.target));
        };
        if seed.provenance.agrees(seed.value, known, tolerance) {
            Ok(Applied::Satisfied)
        } else {
            Err(Contradiction)
        }
    }
}
