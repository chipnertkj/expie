//! Verify post-propagation groundedness (classify / leftovers).

use std::assert_matches;

use expie_solver::{
    AbsDiff, LinearEq, LinearEqTerm, Seed, System, Tolerance, UndeterminedError, Var,
    error::{ClassifyError, SolveError},
    vars,
};

#[test]
fn undetermined_linear() {
    vars! { a: "a", b: "b", c: "c" };
    // c = 1
    // (unrelated ground)
    let seed_c = Seed {
        target: c,
        value: 1.,
    }
    .into();
    // a + b = 5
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
    // prepare system
    let system = System::from([seed_c, linear_eq]);
    let solution = system.solve(Tolerance::default());
    // check solution
    assert_matches!(
        solution,
        Err(SolveError::Classify(ClassifyError::Stalled {
            undetermined
        })) if undetermined
            == [
                UndeterminedError {
                    target: Var("a"),
                    eqs: vec![1],
                },
                UndeterminedError {
                    target: Var("b"),
                    eqs: vec![1],
                },
            ]
    );
}

#[test]
fn undetermined_forward() {
    vars! { a: "a", b: "b", out: "out" };
    // out = |(a - b) * 1|
    let abs_diff = AbsDiff {
        target: out,
        lhs: a,
        rhs: b,
        coeff: 1.,
    }
    .into();
    // prepare system
    let system = System::from([abs_diff]);
    let solution = system.solve(Tolerance::default());
    // check solution
    assert_matches!(
        solution,
        Err(SolveError::Classify(ClassifyError::Stalled {
            undetermined
        })) if undetermined
            == [
                UndeterminedError {
                    target: Var("a"),
                    eqs: vec![0],
                },
                UndeterminedError {
                    target: Var("b"),
                    eqs: vec![0],
                },
                UndeterminedError {
                    target: Var("out"),
                    eqs: vec![0],
                },
            ]
    );
}
