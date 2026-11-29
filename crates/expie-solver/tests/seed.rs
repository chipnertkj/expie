//! Verify seeding semantics and error cases.

use std::assert_matches;

use expie_solver::{
    Seed, System, Tolerance, Var,
    error::{BindError, SeedError, SolveError},
    vars,
};

#[test]
fn double_seed_conflict() {
    vars! { x: "x" };
    // x = -1
    let seed_1 = Seed::authorative(x, -1.);
    // x = 1 != x
    let seed_2 = Seed::authorative(x, 1.);
    // verify
    let solution = [seed_1.constraint(), seed_2.constraint()].solve(Tolerance::default());
    assert_matches!(
        solution,
        Err(SolveError::Seed(SeedError::AlreadyBound {
            eq_index: 1,
            source: BindError {
                target: Var("x"),
                has: -1.,
                tried: 1.,
            },
        }))
    );
}
