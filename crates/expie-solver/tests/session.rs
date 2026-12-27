//! Progressive [`SolveSession`] behavior.

use std::assert_matches;

use expie_solver::{LinearEq, LinearEqTerm, Seed, SolveSession, Tolerance, error::ClassifyError};

/// This just checks API.
#[test]
fn session_propagates_without_classify() {
    let a = 0;
    let b = 1;
    // a = 100
    let seed_a = Seed::authorative(a, 100.).constraint();
    // 0 = a - b => b = a
    let eq = LinearEq::zero_with([LinearEqTerm::new(a), LinearEqTerm::scaled(b, -1.)]).constraint();

    let mut session = SolveSession::new([seed_a, eq], Tolerance::default()).expect("seed");
    session.propagate(Tolerance::default()).expect("propagate");

    assert_matches!(session.value(&a), Some(100.));
    assert_matches!(session.value(&b), Some(100.));
    session.classify().expect("complete");
}

/// Verifies we can push seeds after propagation and solve with new info.
#[test]
fn session_push_seed_then_propagate() {
    let a = 0;
    let b = 1;
    // 0 = a - b => b = a
    let eq = LinearEq::zero_with([LinearEqTerm::new(a), LinearEqTerm::scaled(b, -1.)]).constraint();

    let mut session = SolveSession::new([eq], Tolerance::default()).expect("seed");
    session.propagate(Tolerance::default()).expect("propagate");
    assert_matches!(session.value(&a), None);
    assert_matches!(session.value(&b), None);
    assert_matches!(session.classify(), Err(ClassifyError::Stalled { .. }));

    session
        .push_seed(Seed::authorative(a, 50.), Tolerance::default())
        .expect("push seed");
    session
        .propagate(Tolerance::default())
        .expect("propagate after seed");

    assert_matches!(session.value(&a), Some(50.));
    assert_matches!(session.value(&b), Some(50.));
    session.classify().expect("complete");
}

/// Verifies we can't push seeds that conflict with existing bindings.
#[test]
fn session_push_seed_conflict() {
    let a = 0;
    let seed_a = Seed::authorative(a, 1.).constraint();
    let mut session = SolveSession::new([seed_a], Tolerance::default()).expect("seed");
    let err = session.push_seed(Seed::authorative(a, 2.), Tolerance::default());
    assert_matches!(err, Err(_));
}
