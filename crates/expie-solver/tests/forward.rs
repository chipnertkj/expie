//! Verify forward-equation solving and error cases.

use std::assert_matches;

use expie_solver::{
    LinearEq, LinearEqTerm, Seed, System, Tolerance, Var, assert_solution,
    error::{BindError, ForwardPropagateError, PropagateError, SolveError},
};

#[test]
fn abs_diff_binds() {
    let a = "a";
    let b = "b";
    let out = "out";
    // a = 10
    let seed_a = Seed::authorative(a, 10.);
    // b = 40
    let seed_b = Seed::authorative(b, 40.);
    // out = |(a - b)| => out = 30
    let abs_diff = Var(out).abs_of(Var(a) - Var(b));
    // verify
    let solution = [
        seed_a.constraint(),
        seed_b.constraint(),
        abs_diff.constraint(),
    ]
    .solve(Tolerance::default());
    assert_solution!(solution, &[out], [Some(30.)]);
}

#[test]
fn min_max_bind() {
    let a = "a";
    let b = "b";
    let mn = "mn";
    let mx = "mx";
    // a = 40
    let seed_a = Seed::authorative(a, 40.);
    // b = 10
    let seed_b = Seed::authorative(b, 10.);
    // mn = min(a, b) => mn = 10
    let min = Var(mn).min_of(Var(a), Var(b));
    // mx = max(a, b) => mx = 40
    let max = Var(mx).max_of(Var(a), Var(b));
    // verify
    let solution = [
        seed_a.constraint(),
        seed_b.constraint(),
        min.constraint(),
        max.constraint(),
    ]
    .solve(Tolerance::default());
    assert_solution!(solution, &[mn, mx], [Some(10.), Some(40.)]);
}

#[test]
fn forward_inconsistent_with_seeded_target() {
    let a = "a";
    let b = "b";
    let out = "out";
    // a = 10
    let seed_a = Seed::authorative(a, 10.);
    // b = 40
    let seed_b = Seed::authorative(b, 40.);
    // out = 0
    let seed_out = Seed::authorative(out, 0.);
    // out = |(a - b) * 1| => out = |10 - 40| = 30 != out
    let abs_diff = Var(out).abs_of(Var(a) - Var(b));
    // verify
    let solution = [
        seed_a.constraint(),
        seed_b.constraint(),
        seed_out.constraint(),
        abs_diff.constraint(),
    ]
    .solve(Tolerance::default());
    assert_matches!(
        solution,
        Err(SolveError::Propagate(PropagateError::Forward(
            ForwardPropagateError::Inconsistent {
                eq_index: 3,
                source: BindError {
                    target: "out",
                    has: 0.,
                    tried: 30.,
                },
            }
        )))
    );
}

#[test]
fn wake_linear_then_forward() {
    let a = "a";
    let b = "b";
    let out = "out";
    // a = 2
    let seed_a = Seed::authorative(a, 2.);
    // 5 = a + b => 3 = b
    let linear_eq = LinearEq::new(5., [LinearEqTerm::new(a), LinearEqTerm::new(b)]);
    // out = |(a - b) * 1| => out = |2 - 3| = 1
    let abs_diff = Var(out).abs_of(Var(a) - Var(b));
    // verify
    let solution = [
        seed_a.constraint(),
        linear_eq.constraint(),
        abs_diff.constraint(),
    ]
    .solve(Tolerance::default());
    assert_solution!(solution, &[a, b, out], [Some(2.), Some(3.), Some(1.)]);
}
