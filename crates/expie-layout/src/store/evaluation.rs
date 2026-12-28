//! Direct evaluation of constraints.

use expie_solver::{AbsDiff, Constraint, LinearEq, Max, Min, Seed, Tolerance};

use self::{
    values::{Applied, Contradiction, Values},
    waiting::Waiting,
};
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
    values: Values<'id>,
    /// Constraints that were not applied yet.
    waiting: Waiting<'id>,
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
            waiting: Waiting::default(),
        }
    }

    /// Apply all constraints that can be applied.
    ///
    /// # Errors
    /// If the constraints contradict each other.
    pub(super) fn start(&mut self, tolerance: Tolerance<Float>) -> Result<(), Contradiction> {
        // Seeds do not depend on other constraints, so all seeds are applied
        // first.
        for constraint in &self.system {
            if matches!(constraint, Constraint::Seed(_)) {
                self.values.apply(constraint, tolerance)?;
            }
        }
        // PERF: A constraint can come before the constraints that determine its
        // variables. Waiting needs a list for each unknown variable, so every
        // blocked constraint is tried a second time. Only constraints that are
        // still blocked after the second try have to wait.
        let mut blocked = vec![];
        // This also applies the seeds again, which only compares them with the
        // values they have set.
        for (index, constraint) in self.system.iter().enumerate() {
            if self.values.apply(constraint, tolerance)? == Applied::Blocked {
                blocked.push(index);
            }
        }
        for &index in &blocked {
            self.combine_terms(index);
        }
        // `evaluate` starts with the last constraint in the list. Reversing the
        // list keeps the order of the system.
        blocked.reverse();
        self.evaluate(blocked, tolerance)
    }

    /// Get the value of `var`, if known.
    #[must_use = "getter"]
    pub(super) fn value(&self, var: &LayoutVar<'id>) -> Option<Float> {
        self.values.value(var)
    }

    /// Whether every constraint was applied.
    ///
    /// A variable may still be unknown if its coefficient is not relevant in
    /// any of the constraints that mention the variable, or if its terms cancel
    /// out. See [`Tolerance::relevant_coeff`].
    #[must_use = "getter"]
    pub(super) fn is_complete(&self) -> bool {
        self.waiting.is_empty()
    }

    /// Take all constraints out of the evaluation, including the seeds from
    /// [`Self::push_seed`].
    pub(super) fn take_system(&mut self) -> Vec<Constraint<LayoutVar<'id>, Float>> {
        std::mem::take(&mut self.system)
    }

    /// Add a [`Seed`] and apply the constraints that waited for the seed.
    ///
    /// # Errors
    /// If the seed or the constraints contradict the known values.
    pub(super) fn push_seed(
        &mut self,
        seed: Seed<LayoutVar<'id>, Float>,
        tolerance: Tolerance<Float>,
    ) -> Result<(), Contradiction> {
        let index = self.system.len();
        self.system.push(seed.into());
        self.evaluate(vec![index], tolerance)
    }

    /// Try to apply the constraints at the indices in `to_apply`, starting with
    /// the last index. Constraints that become ready are applied too. Blocked
    /// constraints wait until they can be applied.
    ///
    /// # Errors
    /// If the constraints contradict each other.
    fn evaluate(
        &mut self,
        mut to_apply: Vec<usize>,
        tolerance: Tolerance<Float>,
    ) -> Result<(), Contradiction> {
        // Every determined variable can make more constraints ready. The list
        // is used instead of recursion, since a chain of constraints can be as
        // long as the hierarchy is deep.
        while let Some(index) = to_apply.pop() {
            match self.values.apply(&self.system[index], tolerance)? {
                Applied::Blocked => self.wait(index, tolerance),
                Applied::Satisfied => {}
                Applied::Determined(var) => self.waiting.wake(&var, &mut to_apply),
            }
        }
        Ok(())
    }

    /// Combine the terms of the constraint at `index` that mention the same
    /// variable. For example, `x + x = 4` becomes `2x = 4`.
    ///
    /// Without this, each of the terms counts as another unknown variable, and
    /// the constraint waits even if `x` is the only unknown variable.
    // PERF: Repeated terms only matter in blocked equations, so the terms of
    // other equations are not combined.
    fn combine_terms(&mut self, index: usize) {
        // Only linear equations have terms.
        let Constraint::LinearEq(LinearEq { terms, .. }) = &mut self.system[index] else {
            return;
        };
        // PERF: If the variables are already in order without repeats, there is
        // nothing to combine. Without this check, `solve/flex_rows/1024` takes
        // ~4% longer.
        if terms.is_sorted_by(|previous, next| previous.target < next.target) {
            return;
        }
        // `dedup_by` only compares neighbors, so terms with the same variable
        // have to be next to each other. The order of terms has no meaning.
        terms.sort_unstable_by_key(|term| term.target);
        terms.dedup_by(|removed, kept| {
            let is_repeated = removed.target == kept.target;
            if is_repeated {
                kept.coeff += removed.coeff;
            }
            is_repeated
        });
    }

    /// Let the constraint at `index` wait until the constraint can be applied.
    fn wait(&mut self, index: usize, tolerance: Tolerance<Float>) {
        let is_unknown = |var: &&LayoutVar<'id>| self.values.value(var).is_none();
        match &self.system[index] {
            // The value of a seed does not depend on any variable.
            Constraint::Seed(_) => {}
            Constraint::LinearEq(eq) => {
                let relevant = eq
                    .terms
                    .iter()
                    .filter(|term| tolerance.relevant_coeff(term.coeff));
                let unknown = relevant.map(|term| &term.target).filter(is_unknown);
                // The equation can be applied while one variable is unknown,
                // and then determines that variable. This does not underflow,
                // since an equation is only blocked by two or more unknown
                // variables, and `combine_terms` left one term for each.
                let missing = unknown.clone().count() - 1;
                self.waiting.push(index, missing, unknown);
            }
            Constraint::AbsDiff(AbsDiff { lhs, rhs, .. })
            | Constraint::Min(Min { lhs, rhs, .. })
            | Constraint::Max(Max { lhs, rhs, .. }) => {
                let unknown = [lhs, rhs].into_iter().filter(is_unknown);
                // These constraints only compute the target, so both of the
                // other variables have to be known.
                let missing = unknown.clone().count();
                self.waiting.push(index, missing, unknown);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use expie_solver::{LinearEq, LinearEqTerm, Seed, Tolerance};

    use super::{Contradiction, Evaluation};
    use crate::var::with_vars;

    /// Constraints that are added before the constraints they depend on are
    /// still evaluated, even if they depend on a seed that is pushed later.
    #[test]
    fn evaluates_in_any_order() {
        with_vars(|[a, b, c, d]| {
            let tolerance = Tolerance::default();
            let mut evaluation = Evaluation::new(vec![
                LinearEq::eq_sum(d, [c, b]).into(),
                LinearEq::eq_sum(c, [a, b]).into(),
                Seed::authorative(a, 1.).into(),
            ]);
            assert_eq!(evaluation.start(tolerance), Ok(()));
            assert!(!evaluation.is_complete());
            let seed = Seed::computed(b, 2.);
            assert_eq!(evaluation.push_seed(seed, tolerance), Ok(()));
            assert!(evaluation.is_complete());
            assert_eq!(evaluation.value(&c), Some(3.));
            assert_eq!(evaluation.value(&d), Some(5.));
            let seed = Seed::computed(d, 6.);
            assert_eq!(evaluation.push_seed(seed, tolerance), Err(Contradiction));
        });
    }

    /// Terms that mention the same unknown variable count as one term, or as no
    /// term if they cancel out.
    #[test]
    fn combines_repeated_terms() {
        with_vars(|[a, b, c]| {
            let tolerance = Tolerance::default();
            let term = LinearEqTerm::new;
            let mut evaluation = Evaluation::new(vec![
                // Determines `a`.
                LinearEq::new(4., [term(a), term(a)]).into(),
                // Determines `b`, although `c` is not known.
                LinearEq::new(3., [term(c), term(b), -term(c)]).into(),
                // Determines `c` once `a` and `b` are known.
                LinearEq::new(9., [term(c), term(a), term(b), term(c)]).into(),
            ]);
            assert_eq!(evaluation.start(tolerance), Ok(()));
            assert!(evaluation.is_complete());
            assert_eq!(evaluation.value(&a), Some(2.));
            assert_eq!(evaluation.value(&b), Some(3.));
            assert_eq!(evaluation.value(&c), Some(2.));
        });
    }

    /// An equation can still be a contradiction after all of its terms cancel
    /// out.
    #[test]
    fn detects_contradiction_of_canceled_terms() {
        with_vars(|[a]| {
            let terms = [LinearEqTerm::new(a), -LinearEqTerm::new(a)];
            let mut evaluation = Evaluation::new(vec![LinearEq::new(4., terms).into()]);
            assert_eq!(evaluation.start(Tolerance::default()), Err(Contradiction));
        });
    }
}
