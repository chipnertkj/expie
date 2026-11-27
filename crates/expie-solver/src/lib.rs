#![doc = include_str!("../README.md")]

mod constraint;
mod solve;
mod system;
mod tolerance;

pub(crate) use self::constraint::ForwardConstraint;
pub use self::{
    constraint::{AbsDiff, Constraint, LinearEq, LinearEqTerm, Max, Min, Seed},
    solve::{SeedError, SolveError},
    system::{System, Var},
    tolerance::Tolerance,
};
