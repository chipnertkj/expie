//! Verify seeding semantics and error cases.

use std::assert_matches;

use expie_solver::{
    Seed, System, Tolerance, Var,
    error::{AlreadyBoundError, SeedError, SolveError},
    vars,
};

#[test]
fn double_seed_conflict() {
    vars! { x: "x" };
    // x = -1
    let seed_1 = Seed {
        target: x,
        value: -1.,
    }
    .into();
    // x = 1
    let seed_2 = Seed {
        target: x,
        value: 1.,
    }
    .into();
    // prepare system
    let system = System::from([seed_1, seed_2]);
    let solution = system.solve(Tolerance::default());
    // check solution
    assert_matches!(
        solution,
        Err(SolveError::Seed(SeedError::AlreadyBound {
            eq_index: 1,
            source: AlreadyBoundError {
                target: Var("x"),
                has: -1.,
                tried: 1.,
            },
        }))
    );
}
