#![doc = include_str!("../README.md")]

mod constraint;
mod dense_map;
mod key;
mod solve;
mod system;
mod tolerance;

pub(crate) use self::constraint::ForwardEq;
pub use self::{
    constraint::{AbsDiff, Constraint, LinearEq, LinearEqTerm, Max, Min, Seed, SeedProvenance},
    dense_map::DenseMap,
    key::DenseKey,
    solve::{Solution, SolveSession, SolverOutput, Undetermined},
    system::System,
    tolerance::Tolerance,
};

/// Module re-exporting error types used in the crate.
pub mod error {
    pub use crate::solve::{
        BindError, ClassifyError, ForwardPropagateError, LinearPropagateError, PropagateError,
        SeedError, SolveError,
    };
}

/// Convenience macro that calls [`assert_matches`] on two levels:
/// 1. Verifies that the `$solution` is [`Ok`].
/// 2. Verifies that `$values` matches the values behind variables provided in
///    `$vars`.
///
/// [`assert_matches`]: std::assert_matches
///
/// # Arguments
/// - `$vars` must implement [`IntoIterator`].
/// - `$values` must be a pattern that matches against a slice with the values
///   retrieved from the `$solution`.
///
/// # Example
/// ```
/// # use std::assert_matches;
/// # use expie_solver::{assert_solution, Tolerance, System as _, Seed};
/// let a = 1;
/// let b = 2;
/// let seed_a = Seed::authorative(a, 1.).constraint();
/// let seed_b = Seed::authorative(b, 2.).constraint();
/// let tolerance = Tolerance::default();
/// let solution = [seed_a, seed_b].solve(tolerance);
/// assert_solution!(solution, &[a, b], [Some(1.), Some(2.)]);
/// ```
#[macro_export]
macro_rules! assert_solution {
    ($solution:expr, $vars:expr, $values:pat) => {
        assert_matches!($solution, Ok(solution) if {
            assert_matches!(
                $vars.into_iter()
                    .map(|v| solution.value(v))
                    .collect::<Vec<_>>()[..],
                $values
            );
            true
        });
    };
}
