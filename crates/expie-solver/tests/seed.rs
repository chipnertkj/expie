//! Verify seeding semantics and error cases.

use std::assert_matches;

use expie_solver::{
    Seed, System, Tolerance,
    error::{BindError, SeedError, SolveError},
};

#[test]
fn double_seed_conflict() {
    let x = 0;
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
                target: 0,
                has: -1.,
                tried: 1.,
                origin: 0,
            },
        }))
    );
}
