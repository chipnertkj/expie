//! Verify linear-equation solving and related edges.

use std::assert_matches;

use expie_solver::{
    LinearEq, LinearEqTerm, Seed, System, Tolerance, assert_solution,
    error::{LinearPropagateError, PropagateError, SolveError},
};

#[test]
fn smoke_linear_eq() {
    let x = "x";
    let y = "y";
    // x = 1
    let seed_x = Seed::authorative(x, 1.);
    // 3 = x + y => y = 2
    let linear_eq = LinearEq::new(3., [LinearEqTerm::new(x), LinearEqTerm::new(y)]);
    // verify
    let solution = [seed_x.constraint(), linear_eq.constraint()].solve(Tolerance::default());
    assert_solution!(solution, &[x, y], [Some(1.), Some(2.)]);
}

#[test]
fn unsatisfied_linear_basic() {
    let x = "x";
    // x = 1
    let seed_x = Seed::authorative(x, 1.);
    // 0 = x != x
    let linear_eq = LinearEq::new(0., [LinearEqTerm::new(x)]);
    // verify
    let solution = [seed_x.constraint(), linear_eq.constraint()].solve(Tolerance::default());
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

#[test]
fn like_terms_double_var_binds() {
    let a = "a";
    // 5 = a + a => a = 2.5
    let linear_eq = LinearEq::new(5., [LinearEqTerm::new(a), LinearEqTerm::new(a)]);
    // verify
    let solution = [linear_eq.constraint()].solve(Tolerance::default());
    assert_solution!(solution, &[a], [Some(2.5)]);
}

#[test]
fn reverse_scale_binds_rhs() {
    let a = "a";
    let b = "b";
    // a = 100
    let seed_a = Seed::authorative(a, 100.);
    // 0 = a - 2b => 50 = b
    let linear_eq = LinearEq::new(0., [LinearEqTerm::new(a), LinearEqTerm::scaled(b, -2.)]);
    // verify
    let solution = [seed_a.constraint(), linear_eq.constraint()].solve(Tolerance::default());
    assert_solution!(solution, &[a, b], [Some(100.), Some(50.)]);
}
