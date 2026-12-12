//! Progressive [`SolveSession`] behavior.

use std::{assert_matches, collections::HashSet};

use expie_solver::{
    LinearEq, LinearEqTerm, Seed, SolveSession, Tolerance, error::ClassifyError, vars,
};

/// This just checks API.
#[test]
fn session_propagates_without_classify() {
    vars! { a: "a", b: "b" };
    // a = 100
    let seed_a = Seed::authorative(a, 100.).constraint();
    // 0 = a - b => b = a
    let eq = LinearEq::zero_with([LinearEqTerm::new(a), LinearEqTerm::scaled(b, -1.)]).constraint();

    let mut session = SolveSession::new([&seed_a, &eq], Tolerance::default()).expect("seed");
    session.propagate(Tolerance::default()).expect("propagate");

    assert_matches!(session.get(a), Some(100.));
    assert_matches!(session.get(b), Some(100.));
    session.classify().expect("complete");
}

/// Verifies we can push seeds after propagation and solve with new info.
#[test]
fn session_push_seed_then_propagate() {
    vars! { a: "a", b: "b" };
    // 0 = a - b => b = a
    let eq = LinearEq::zero_with([LinearEqTerm::new(a), LinearEqTerm::scaled(b, -1.)]).constraint();

    let mut session = SolveSession::new([&eq], Tolerance::default()).expect("seed");
    session.propagate(Tolerance::default()).expect("propagate");
    assert_matches!(session.get(a), None);
    assert_matches!(session.get(b), None);
    assert_matches!(session.classify(), Err(ClassifyError::Stalled { .. }));

    session
        .push_seed(&Seed::authorative(a, 50.), Tolerance::default())
        .expect("push seed");
    session
        .propagate(Tolerance::default())
        .expect("propagate after seed");

    assert_matches!(session.get(a), Some(50.));
    assert_matches!(session.get(b), Some(50.));
    session.classify().expect("complete");
}

/// Verifies we can't push seeds that conflict with existing bindings.
#[test]
fn session_push_seed_conflict() {
    vars! { a: "a" };
    let seed_a = Seed::authorative(a, 1.).constraint();
    let mut session = SolveSession::new([&seed_a], Tolerance::default()).expect("seed");
    let err = session.push_seed(&Seed::authorative(a, 2.), Tolerance::default());
    assert_matches!(err, Err(_));
}

/// Verifies bound vars aren't just seed but also include derived values like
/// those computed via linear eqs.
#[test]
fn session_drain_newly_bound_includes_propagated() {
    vars! { a: "a", b: "b" };
    let seed_a = Seed::authorative(a, 100.).constraint();
    let eq = LinearEq::zero_with([LinearEqTerm::new(a), -LinearEqTerm::new(b)]).constraint();

    let mut session = SolveSession::new([&seed_a, &eq], Tolerance::default()).expect("seed");
    session.propagate(Tolerance::default()).expect("propagate");

    let bound: HashSet<_> = session.drain_newly_bound().collect();
    assert!(bound.contains(a.key()));
    assert!(bound.contains(b.key()));
    assert!(session.drain_newly_bound().next().is_none());
}
