//! Progressive [`SolveSession`] behavior.

use std::{assert_matches, collections::HashSet};

use expie_solver::{
    LinearEq, LinearEqTerm, Max, Seed, SolveSession, Tolerance, error::ClassifyError,
};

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

    assert_matches!(session.get(&a), Some(100.));
    assert_matches!(session.get(&b), Some(100.));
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
    assert_matches!(session.get(&a), None);
    assert_matches!(session.get(&b), None);
    assert_matches!(session.classify(), Err(ClassifyError::Stalled { .. }));

    session
        .push_seed(Seed::authorative(a, 50.), Tolerance::default())
        .expect("push seed");
    session
        .propagate(Tolerance::default())
        .expect("propagate after seed");

    assert_matches!(session.get(&a), Some(50.));
    assert_matches!(session.get(&b), Some(50.));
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

/// Verifies bound vars aren't just seed but also include derived values like
/// those computed via linear eqs.
#[test]
fn session_drain_newly_bound_includes_propagated() {
    let a = 0;
    let b = 1;
    let seed_a = Seed::authorative(a, 100.).constraint();
    let eq = LinearEq::between(a, b).constraint();

    let mut session = SolveSession::new([seed_a, eq], Tolerance::default()).expect("seed");
    session.propagate(Tolerance::default()).expect("propagate");

    let bound: HashSet<_> = session.drain_newly_bound().copied().collect();
    assert!(bound.contains(&a));
    assert!(bound.contains(&b));
    assert!(session.drain_newly_bound().next().is_none());
}

/// Values and equations can be traced back to constraint indices, including
/// seeds pushed after the initial system.
#[test]
fn session_traces_constraints() {
    let a = 0;
    let b = 1;
    let c = 2;
    let out = 3;
    let tolerance = Tolerance::default();
    let system = [
        // a = 10
        Seed::authorative(a, 10.).constraint(),
        // b = a
        LinearEq::between(b, a).constraint(),
        // out = max(b, c)
        Max::new(out, b, c).into(),
    ];
    let mut session = SolveSession::new(system, tolerance).expect("seed");
    session.propagate(tolerance).expect("propagate");
    assert_eq!(session.origin(&a), Some(0));
    assert_eq!(session.origin(&b), Some(1));
    assert_eq!(session.origin(&c), None);

    assert_eq!(session.next_eq_index(), 3);
    session
        .push_seed(Seed::authorative(c, 20.), tolerance)
        .expect("seed");
    session.propagate(tolerance).expect("propagate");
    assert_eq!(session.origin(&c), Some(3));
    assert_eq!(session.origin(&out), Some(2));

    let eq_vars = |index| session.eq_vars(index).copied().collect::<HashSet<_>>();
    assert_eq!(eq_vars(0), HashSet::new());
    assert_eq!(eq_vars(1), HashSet::from([a, b]));
    assert_eq!(eq_vars(2), HashSet::from([b, c, out]));
}
