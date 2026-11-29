//! Smoke tests for minimal solving capabilities.

use std::assert_matches;

use expie_solver::{
    LinearEq, LinearEqTerm, Seed, System, Tolerance, assert_solution,
    error::{LinearPropagateError, PropagateError, SolveError},
    vars,
};

#[test]
fn smoke_linear_eq() {
    vars! { x: "x", y: "y" };
    // x = 1
    let seed_x = Seed::authorative(x, 1.);
    // 3 = x + y => y = 2
    let linear_eq = LinearEq::new(3., [LinearEqTerm::bare(x), LinearEqTerm::bare(y)]);
    // verify
    let system = System::from([seed_x.into(), linear_eq.into()]);
    let solution = system.solve(Tolerance::default());
    assert_solution!(solution, [x, y], [Some(1.), Some(2.)]);
}

#[test]
fn unsatisfied_linear_basic() {
    vars! { x: "x" };
    // x = 1
    let seed_x = Seed::authorative(x, 1.);
    // 0 = x != x
    let linear_eq = LinearEq::new(0., [LinearEqTerm::bare(x)]);
    // verify
    let system = System::from([seed_x.into(), linear_eq.into()]);
    let solution = system.solve(Tolerance::default());
    assert_matches!(
        solution,
        Err(SolveError::Propagate(PropagateError::Linear(
            LinearPropagateError::Unsatisfied {
                eq_index: 1,
                residual: -1.
            }
        )))
    );
}
