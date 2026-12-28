//! Constraints that wait for variables to become known.

use expie_solver::DenseMap;

use crate::LayoutVar;

/// A constraint that can not be applied yet.
#[derive(Debug)]
struct WaitingConstraint {
    /// Index of the constraint in the evaluated system.
    index: usize,
    /// Number of variables that have to become known before the constraint can
    /// be applied.
    missing: usize,
}

/// Constraints that can't be applied until more variables are known.
// PERF: Retrying every blocked constraint each time a value is found can get
// slow in deeply nested layouts. Instead, each variable has a list of the
// constraints that wait for the variable. When the variable becomes known, only
// the constraints in this list are checked.
#[derive(Debug, Default)]
pub(super) struct Waiting<'id> {
    /// All constraints that were added.
    constraints: Vec<WaitingConstraint>,
    /// The constraints that wait for each variable. Each constraint is given by
    /// its position in [`Self::constraints`].
    waiting_for: DenseMap<LayoutVar<'id>, Vec<usize>>,
}

impl<'id> Waiting<'id> {
    /// Let the constraint at `index` wait until `missing` of the `unknown`
    /// variables are known.
    pub(super) fn push<'a>(
        &mut self,
        index: usize,
        missing: usize,
        unknown: impl IntoIterator<Item = &'a LayoutVar<'id>>,
    ) where
        'id: 'a,
    {
        let position = self.constraints.len();
        self.constraints.push(WaitingConstraint { index, missing });
        for var in unknown {
            self.waiting_for.get_mut_or_default(var).push(position);
        }
    }

    /// Update the constraints that wait for `var`, after `var` became known.
    ///
    /// The indices of constraints that can be applied now are added to `ready`.
    pub(super) fn wake(&mut self, var: &LayoutVar<'id>, ready: &mut Vec<usize>) {
        // No constraint waits for `var` if the map has no entry for `var`.
        let Some(positions) = self.waiting_for.get_mut(var) else {
            return;
        };
        // A variable becomes known only once, so its list is not needed
        // anymore.
        for position in std::mem::take(positions) {
            let constraint = &mut self.constraints[position];
            // An equation waits for all of its unknown variables, but is ready
            // when one of them is still unknown. By the time the last variable
            // becomes known, the equation was already applied.
            if constraint.missing == 0 {
                continue;
            }
            constraint.missing -= 1;
            if constraint.missing == 0 {
                ready.push(constraint.index);
            }
        }
    }

    /// Whether no constraint is still waiting.
    #[must_use = "getter"]
    pub(super) fn is_empty(&self) -> bool {
        self.constraints
            .iter()
            .all(|constraint| constraint.missing == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::Waiting;
    use crate::var::with_vars;

    /// A constraint becomes ready exactly once, after enough of its variables
    /// are known.
    #[test]
    fn wakes_once() {
        with_vars(|[a, b, c]| {
            let mut waiting = Waiting::default();
            waiting.push(7, 2, [&a, &b, &c]);
            waiting.push(8, 1, [&b]);
            let mut ready = vec![];
            waiting.wake(&a, &mut ready);
            assert_eq!(ready, []);
            assert!(!waiting.is_empty());
            waiting.wake(&b, &mut ready);
            assert_eq!(ready, [7, 8]);
            assert!(waiting.is_empty());
            waiting.wake(&c, &mut ready);
            assert_eq!(ready, [7, 8]);
        });
    }
}
