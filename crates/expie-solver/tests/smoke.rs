//! Smoke tests for minimal solving capabilities.

use std::assert_matches;

use expie_solver::{
    LinearEq, LinearEqTerm, Seed, System, Tolerance,
    error::{LinearEqPropagationError, PropagateError, SolveError},
    vars,
};

#[test]
fn smoke_linear_eq() {
    vars! { x: "x", y: "y" };
    // x = 1
    let seed_x = Seed {
        target: x,
        value: 1.,
    }
    .into();
    // x + y = 3
    let linear_eq = LinearEq {
        var_terms: vec![
            LinearEqTerm {
                target: x,
                coeff: 1.,
            },
            LinearEqTerm {
                target: y,
                coeff: 1.,
            },
        ],
        const_term: 3.,
    }
    .into();
    // prepare system
    let system = System::from([seed_x, linear_eq]);
    let solution = system.solve(Tolerance::default());
    // check solution
    assert_matches!(solution, Ok(solution) if {
        assert_matches!(solution.get(x), Some(1.));
        assert_matches!(solution.get(y), Some(2.));
        true
    });
}

#[test]
fn unsatisfied_linear_basic() {
    vars! { x: "x" };
    // x = 1
    let seed_x = Seed {
        target: x,
        value: 1.,
    }
    .into();
    // x = 0 (linear equation)
    let linear_eq = LinearEq {
        var_terms: vec![LinearEqTerm {
            target: x,
            coeff: 1.,
        }],
        const_term: 0.,
    }
    .into();
    // prepare system
    let system = System::from([seed_x, linear_eq]);
    let solution = system.solve(Tolerance::default());
    // check solution
    assert_matches!(
        solution,
        Err(SolveError::Propagate(PropagateError::LinearEq(
            LinearEqPropagationError::Unsatisfied {
                eq_index: 1,
                residual: -1.
            }
        )))
    );
}
