#![doc = include_str!("../README.md")]

mod constraint;
mod solve;
mod system;
mod tolerance;

pub(crate) use self::constraint::ForwardEq;
pub use self::{
    constraint::{AbsDiff, Constraint, LinearEq, LinearEqTerm, Max, Min, Seed},
    solve::{Solution, UndeterminedError},
    system::{System, Var},
    tolerance::Tolerance,
};

pub mod error {
    pub use crate::solve::{
        AlreadyBoundError, ClassifyError, ForwardEqPropagationError, LinearEqPropagationError,
        PropagateError, SeedError, SolveError,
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
