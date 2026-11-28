//! Verify linear-equation solving and related edges.

use std::assert_matches;

use expie_solver::{LinearEq, LinearEqTerm, Seed, System, Tolerance, vars};

#[test]
fn like_terms_double_var_binds() {
    vars! { a: "a" };
    // a + a = 5
    let linear_eq = LinearEq {
        var_terms: vec![
            LinearEqTerm {
                target: a,
                coeff: 1.,
            },
            LinearEqTerm {
                target: a,
                coeff: 1.,
            },
        ],
        const_term: 5.,
    }
    .into();
    // prepare system
    let system = System::from([linear_eq]);
    let solution = system.solve(Tolerance::default());
    // check solution
    assert_matches!(solution, Ok(solution) if {
        assert_matches!(solution.get(a), Some(2.5));
        true
    });
}

#[test]
fn reverse_scale_binds_rhs() {
    vars! { a: "a", b: "b" };
    // a = 100
    let seed_a = Seed {
        target: a,
        value: 100.,
    }
    .into();
    // a - 2b = 0 => b = 50
    let linear_eq = LinearEq {
        var_terms: vec![
            LinearEqTerm {
                target: a,
                coeff: 1.,
            },
            LinearEqTerm {
                target: b,
                coeff: -2.,
            },
        ],
        const_term: 0.,
    }
    .into();
    // prepare system
    let system = System::from([seed_a, linear_eq]);
    // solve system
    let solution = system.solve(Tolerance::default());
    // check solution
    assert_matches!(solution, Ok(solution) if {
        assert_matches!(solution.get(a), Some(100.));
        assert_matches!(solution.get(b), Some(50.));
        true
    });
}
