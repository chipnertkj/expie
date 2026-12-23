//! Sessions that store equal variables as one.

use std::assert_matches;

use expie_solver::{
    Constraint, LinearEq, LinearEqTerm, Max, Seed, SolveSession, Tolerance, error::PropagateError,
};

/// State that `a` equals `b`.
fn equal(a: usize, b: usize) -> Constraint<usize, f64> {
    LinearEq::zero_with([LinearEqTerm::new(a), LinearEqTerm::scaled(b, -1.)]).constraint()
}

/// Groups that were built separately end up sharing a value.
#[test]
fn joins_groups() {
    let system = [
        equal(5, 4),
        equal(1, 0),
        equal(3, 2),
        equal(4, 3),
        equal(2, 1),
        equal(8, 7),
        Seed::authorative(3, 10.).constraint(),
    ];
    let tolerance = Tolerance::default();
    let mut session = SolveSession::merged(&system, tolerance).expect("seed");
    session.propagate(tolerance).expect("propagate");
    for var in 0..=5 {
        assert_matches!(session.get(&var), Some(10.));
    }
    assert_matches!(session.get(&7), None);
    session
        .push_seed(Seed::authorative(8, 3.), tolerance)
        .expect("push seed");
    assert_matches!(session.get(&7), Some(3.));
    session.classify().expect("complete");
}

/// Both kinds of sessions find the same values under the same indices.
#[test]
fn agrees_with_unmerged() {
    let [a, b, c, d, wide, out] = [0, 1, 2, 3, 4, 5];
    let padded = LinearEq::zero_with([
        LinearEqTerm::new(d),
        LinearEqTerm::scaled(c, -1.),
        LinearEqTerm::scaled(a, -0.5),
    ]);
    let system = vec![
        padded.constraint(),
        equal(a, b),
        Max::new(out, d, wide).constraint(),
        equal(b, c),
        Seed::authorative(c, 8.).constraint(),
        Seed::authorative(wide, 11.).constraint(),
    ];
    let tolerance = Tolerance::default();
    let mut merged = SolveSession::merged(&system, tolerance).expect("seed");
    let mut unmerged = SolveSession::new(system, tolerance).expect("seed");
    for session in [&mut merged, &mut unmerged] {
        session.propagate(tolerance).expect("propagate");
        session.classify().expect("complete");
    }
    for var in [a, b, c, d, wide, out] {
        assert_eq!(merged.get(&var), unmerged.get(&var));
    }
    for var in [c, d, wide, out] {
        assert_eq!(merged.origin(&var), unmerged.origin(&var));
    }
    assert_eq!(merged.next_eq_index(), unmerged.next_eq_index());
}

/// Terms of equal variables cancel out, leaving only the constant.
#[test]
fn contradiction_between_equal_vars() {
    let [a, b] = [0, 1];
    // a - b = 10
    let terms = [LinearEqTerm::new(a), LinearEqTerm::scaled(b, -1.)];
    let mut offset = LinearEq::zero_with(terms);
    offset.const_term = 10.;
    let tolerance = Tolerance::default();
    let system = [equal(a, b), offset.constraint()];
    let mut session = SolveSession::merged(&system, tolerance).expect("seed");
    assert_matches!(session.propagate(tolerance), Err(PropagateError::Linear(_)));
}
