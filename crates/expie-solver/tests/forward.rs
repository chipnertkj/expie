//! Verify forward-equation solving and error cases.

use std::assert_matches;

use expie_solver::{
    AbsDiff, LinearEq, LinearEqTerm, Max, Min, Seed, System, Tolerance, Var,
    error::{ForwardEqPropagationError, PropagateError, SolveError},
    vars,
};

#[test]
fn abs_diff_binds() {
    vars! { a: "a", b: "b", out: "out" };
    // a = 10
    let seed_a = Seed {
        target: a,
        value: 10.,
    }
    .into();
    // b = 40
    let seed_b = Seed {
        target: b,
        value: 40.,
    }
    .into();
    // out = |(a - b) * 1|
    let abs_diff = AbsDiff {
        target: out,
        lhs: a,
        rhs: b,
        coeff: 1.,
    }
    .into();
    // prepare system
    let system = System::from([seed_a, seed_b, abs_diff]);
    let solution = system.solve(Tolerance::default());
    // check solution
    assert_matches!(solution, Ok(solution) if {
        assert_matches!(solution.get(out), Some(30.));
        true
    });
}

#[test]
fn min_max_bind() {
    vars! { a: "a", b: "b", mn: "mn", mx: "mx" };
    // a = 40
    let seed_a = Seed {
        target: a,
        value: 40.,
    }
    .into();
    // b = 10
    let seed_b = Seed {
        target: b,
        value: 10.,
    }
    .into();
    // mn = min(a, b)
    let min = Min {
        target: mn,
        lhs: a,
        rhs: b,
    }
    .into();
    // mx = max(a, b)
    let max = Max {
        target: mx,
        lhs: a,
        rhs: b,
    }
    .into();
    // prepare system
    let system = System::from([seed_a, seed_b, min, max]);
    let solution = system.solve(Tolerance::default());
    // check solution
    assert_matches!(solution, Ok(solution) if {
        assert_matches!(solution.get(mn), Some(10.));
        assert_matches!(solution.get(mx), Some(40.));
        true
    });
}

#[test]
fn forward_inconsistent_with_seeded_target() {
    vars! { a: "a", b: "b", out: "out" };
    // a = 10
    let seed_a = Seed {
        target: a,
        value: 10.,
    }
    .into();
    // b = 40
    let seed_b = Seed {
        target: b,
        value: 40.,
    }
    .into();
    // out = 0
    // (conflicts with abs-diff below)
    let seed_out = Seed {
        target: out,
        value: 0.,
    }
    .into();
    // out = |(a - b) * 1|
    let abs_diff = AbsDiff {
        target: out,
        lhs: a,
        rhs: b,
        coeff: 1.,
    }
    .into();
    // prepare system
    let system = System::from([seed_a, seed_b, seed_out, abs_diff]);
    let solution = system.solve(Tolerance::default());
    // check solution
    assert_matches!(
        solution,
        Err(SolveError::Propagate(PropagateError::ForwardEq(
            ForwardEqPropagationError::Inconsistent {
                eq_index: 3,
                target: Var("out"),
                has: 0.,
                expected: 30.,
            }
        )))
    );
}

#[test]
fn wake_linear_then_forward() {
    vars! { a: "a", b: "b", out: "out" };
    // a = 2
    let seed_a = Seed {
        target: a,
        value: 2.,
    }
    .into();
    // a + b = 5 => b = 3
    let linear_eq = LinearEq {
        var_terms: vec![
            LinearEqTerm {
                target: a,
                coeff: 1.,
            },
            LinearEqTerm {
                target: b,
                coeff: 1.,
            },
        ],
        const_term: 5.,
    }
    .into();
    // out = |(a - b) * 1| => |2 - 3| = 1
    let abs_diff = AbsDiff {
        target: out,
        lhs: a,
        rhs: b,
        coeff: 1.,
    }
    .into();
    // prepare system
    let system = System::from([seed_a, linear_eq, abs_diff]);
    let solution = system.solve(Tolerance::default());
    // check solution
    assert_matches!(solution, Ok(solution) if {
        assert_matches!(solution.get(a), Some(2.));
        assert_matches!(solution.get(b), Some(3.));
        assert_matches!(solution.get(out), Some(1.));
        true
    });
}
