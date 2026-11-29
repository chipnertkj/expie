#![doc = include_str!("../README.md")]

mod constraint;
mod solve;
mod system;
mod tolerance;

pub(crate) use self::constraint::ForwardEq;
pub use self::{
    constraint::{AbsDiff, Constraint, LinearEq, LinearEqTerm, Max, Min, Seed, VarDiff},
    solve::{Solution, SolverOutput, Undetermined},
    system::{System, Var},
    tolerance::Tolerance,
};

pub mod error {
    pub use crate::solve::{
        BindError, ClassifyError, ForwardPropagateError, LinearPropagateError, PropagateError,
        SeedError, SolveError,
    };
}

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

#[macro_export]
macro_rules! assert_solution {
    ($solution:expr, $iter:expr, $values:pat) => {
        assert_matches!($solution, Ok(solution) if {
            assert_matches!(
                $iter.into_iter()
                    .map(|v| solution.get(v))
                    .collect::<Vec<_>>()[..],
                $values
            );
            true
        });
    };
}
