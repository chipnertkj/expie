//! Known values of layout variables.

use expie_solver::{
    AbsDiff, Constraint, DenseKey as _, LinearEq, Max, Min, Seed, SeedProvenance, Tolerance,
};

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

    /// Apply `constraint`, unless too many of its variables are not known.
    ///
    /// # Errors
    /// If `constraint` contradicts the known values.
    pub(super) fn apply<'id>(
        &mut self,
        constraint: &Constraint<LayoutVar<'id>, Float>,
        tolerance: Tolerance<Float>,
    ) -> Result<Applied<'id>, Contradiction> {
        match constraint {
            Constraint::Seed(seed) => self.apply_seed(seed, tolerance),
            Constraint::LinearEq(eq) => self.apply_linear(eq, tolerance),
            Constraint::AbsDiff(AbsDiff {
                target,
                lhs,
                rhs,
                coeff,
            }) => self.apply_forward(target, lhs, rhs, tolerance, |lhs, rhs| {
                ((lhs - rhs) * coeff).abs()
            }),
            Constraint::Min(Min { target, lhs, rhs }) => {
                self.apply_forward(target, lhs, rhs, tolerance, Float::min)
            }
            Constraint::Max(Max { target, lhs, rhs }) => {
                self.apply_forward(target, lhs, rhs, tolerance, Float::max)
            }
        }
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

    /// Compute the last unknown variable of `eq`. If all variables are known,
    /// check that the known values satisfy `eq`.
    ///
    /// # Errors
    /// If the known values do not satisfy `eq`.
    fn apply_linear<'id>(
        &mut self,
        eq: &LinearEq<LayoutVar<'id>, Float>,
        tolerance: Tolerance<Float>,
    ) -> Result<Applied<'id>, Contradiction> {
        // What remains of the constant term after subtracting all known terms.
        let mut remainder = eq.const_term;
        let mut unknown_term = None;
        for term in eq.terms() {
            if !tolerance.relevant_coeff(term.coeff) {
                continue;
            }
            match self.value(&term.target) {
                Some(value) => remainder = term.coeff.mul_add(-value, remainder),
                None if unknown_term.is_none() => unknown_term = Some(term),
                // This is the second unknown variable.
                None => return Ok(Applied::Blocked),
            }
        }
        match unknown_term {
            Some(term) => {
                self.set(&term.target, remainder / term.coeff);
                Ok(Applied::Determined(term.target))
            }
            None if tolerance.relevant_residual(remainder) => Err(Contradiction),
            None => Ok(Applied::Satisfied),
        }
    }

    /// Compute `target` from `lhs` and `rhs`. If `target` is already known,
    /// compare the known value with the computed value.
    ///
    /// # Errors
    /// If the computed value does not agree with the known value of `target`.
    fn apply_forward<'id>(
        &mut self,
        target: &LayoutVar<'id>,
        lhs: &LayoutVar<'id>,
        rhs: &LayoutVar<'id>,
        tolerance: Tolerance<Float>,
        compute: impl FnOnce(Float, Float) -> Float,
    ) -> Result<Applied<'id>, Contradiction> {
        let (Some(lhs), Some(rhs)) = (self.value(lhs), self.value(rhs)) else {
            return Ok(Applied::Blocked);
        };
        let computed = Seed::new(*target, compute(lhs, rhs), SeedProvenance::Computed);
        self.apply_seed(&computed, tolerance)
    }
}
