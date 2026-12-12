#![doc = include_str!("../README.md")]

mod constraint;
mod solve;
mod system;
mod tolerance;

pub(crate) use self::constraint::ForwardEq;
pub use self::{
    constraint::{
        AbsDiff, Constraint, LinearEq, LinearEqTerm, Max, Min, Seed, SeedProvenance, VarDiff,
    },
    solve::{Solution, SolveSession, SolverOutput, Undetermined},
    system::{System, Var},
    tolerance::Tolerance,
};

/// Module re-exporting error types used in the crate.
pub mod error {
    pub use crate::solve::{
        BindError, ClassifyError, ForwardPropagateError, LinearPropagateError, PropagateError,
        SeedError, SolveError,
    };
}

/// Convenience macro for binding [`System`] variables ([`Var`]).
///
/// # Syntax
/// ```
/// # use std::assert_matches;
/// # use expie_solver::{Var, vars};
/// let b = 1;
/// vars! { a: 2, b };
///
/// assert_matches!(a, Var(2));
/// assert_matches!(b, Var(1));
/// ```
#[macro_export]
macro_rules! vars {
    // Dispatch to @single arms.
    ($($name:ident$(: $v:expr)?),* $(,)?) => {
        $($crate::vars!(@single; $name$(: $v)?);)*
    };
    // Expansion to a single `expr` binding.
    (@single; $name:ident: $v:expr) => {
        let $name = $crate::Var($v);
    };
    // Expansion to a single `ident` binding.
    (@single; $name:ident) => {
        let $name = $crate::Var($name);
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
/// # use expie_solver::{vars, assert_solution, Tolerance, System as _, Seed};
/// vars! { a: "a", b: "b" };
/// let seed_a = Seed::authorative(a, 1.).constraint();
/// let seed_b = Seed::authorative(b, 2.).constraint();
/// let tolerance = Tolerance::default();
/// let solution = [seed_a, seed_b].solve(tolerance);
/// assert_solution!(solution, [a, b], [Some(1.), Some(2.)]);
#[macro_export]
macro_rules! assert_solution {
    ($solution:expr, $vars:expr, $values:pat) => {
        assert_matches!($solution, Ok(solution) if {
            assert_matches!(
                $vars.into_iter()
                    .map(|v| solution.get(v))
                    .collect::<Vec<_>>()[..],
                $values
            );
            true
        });
    };
}
