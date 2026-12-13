//! Synthetic [`System`] shapes for propagation benchmarks.
//!
//! Each builder returns an owned constraint list sized by `n`.
//! Variable keys are dense `usize`s so hashing cost does not impact benchmarks.

use expie_solver::{Constraint, LinearEq, LinearEqTerm, Seed, Var};

/// Builder used by a named solve profile.
pub type ProfileBuilder = fn(usize) -> Vec<Constraint<usize, f64>>;

/// Seed `x0`, then `x_i = x_(i-1)` for `i in 1..n` (unit-prop chain).
///
/// # Panics
/// If `n < 1`.
#[must_use]
pub fn chain(n: usize) -> Vec<Constraint<usize, f64>> {
    assert!(n >= 1, "chain needs at least one variable");
    let mut out = Vec::with_capacity(n);
    out.push(Seed::authorative(Var(0), 1.0).constraint());
    // 0 = x_(i-1) - x_i => x_i = x_(i-1)
    (1..n)
        .map(|i| {
            let t1 = LinearEqTerm::new(Var(i - 1));
            let t2 = LinearEqTerm::scaled(Var(i), -1.0);
            LinearEq::new(0.0, [t1, t2]).constraint()
        })
        .for_each(|c| out.push(c));
    out
}

/// Seed hub `0`, then `x_i = hub` for each `i in 1..=n` (bind fanout).
#[must_use]
pub fn wide(n: usize) -> Vec<Constraint<usize, f64>> {
    let hub = Var(0);
    let mut out = Vec::with_capacity(n + 1);
    out.push(Seed::authorative(hub, 1.0).constraint());
    // 0 = hub - x_i => x_i = hub
    (1..=n)
        .map(|i| {
            let t1 = LinearEqTerm::new(hub);
            let t2 = LinearEqTerm::scaled(Var(i), -1.0);
            LinearEq::new(0.0, [t1, t2]).constraint()
        })
        .for_each(|c| out.push(c));
    out
}

/// Every `x_i` seeded.
/// Each linear only checks a known residual (0-unknown path).
#[must_use]
pub fn already_bound(n: usize) -> Vec<Constraint<usize, f64>> {
    let mut out = Vec::with_capacity(2 * n);
    // 1 = x_i
    (0..n)
        .map(|i| {
            let seed = Seed::authorative(Var(i), 1.0).constraint();
            let term = LinearEqTerm::new(Var(i));
            let eq = LinearEq::new(1.0, [term]).constraint();
            [seed, eq]
        })
        .for_each(|c| out.extend(c));
    out
}

/// `n` independent two-unknown linears (stall / leftovers path).
#[must_use]
pub fn underdetermined(n: usize) -> Vec<Constraint<usize, f64>> {
    Vec::from_fn(n, |i| {
        let a = Var(2 * i);
        let b = Var(2 * i + 1);
        LinearEq::new(5.0, [LinearEqTerm::new(a), LinearEqTerm::new(b)]).constraint()
    })
}

/// Seed inputs `0..n`, abs-diff each consecutive pair into `n..` (forward
/// wakes).
///
/// # Panics
/// If `n < 2`.
#[must_use]
pub fn forward_mix(n: usize) -> Vec<Constraint<usize, f64>> {
    assert!(n >= 2, "forward_mix needs at least two inputs");
    let mut out = Vec::with_capacity(2 * n - 1);
    (0..n)
        .map(|i| {
            // Bench sizes stay well below the f64 mantissa limit.
            #[allow(clippy::cast_precision_loss)]
            let value = (i + 1) as f64;
            Seed::authorative(Var(i), value).constraint()
        })
        .for_each(|c| out.push(c));
    (1..n)
        .map(|i| {
            let lhs = Var(i - 1);
            let rhs = Var(i);
            let target = Var(n + i - 1);
            target.abs_of(lhs - rhs).constraint()
        })
        .for_each(|c| out.push(c));
    out
}

/// Seeded value that contradicts a fully-known linear (fail-fast path).
#[must_use]
pub fn conflict(n: usize) -> Vec<Constraint<usize, f64>> {
    // Scale noise with n so the profile still grows, but keep one hard
    // conflict.
    let mut out = already_bound(n.max(1));
    // Force unsatisfied: 0 = x_0 while x_0 was seeded to 1.
    out.push(LinearEq::new(0.0, [LinearEqTerm::new(Var(0))]).constraint());
    out
}

/// Seed `0..n`, then one linear `sum(x_i) = n` (many terms in a single eq).
///
/// Stresses fat residual absorb / like-term gather.
///
/// # Panics
/// If `n < 1`.
#[must_use]
pub fn fat_linear(n: usize) -> Vec<Constraint<usize, f64>> {
    assert!(n >= 1, "fat_linear needs at least one variable");
    let mut out = Vec::with_capacity(n + 1);
    (0..n)
        .map(|i| Seed::authorative(Var(i), 1.0).constraint())
        .for_each(|c| out.push(c));
    // Bench sizes stay well below the f64 mantissa limit.
    #[allow(clippy::cast_precision_loss)]
    let sum = n as f64;
    let terms = (0..n).map(|i| LinearEqTerm::new(Var(i)));
    out.push(LinearEq::new(sum, terms).constraint());
    out
}

/// Seed `x0`, pairwise-chain `x_i = x_(i-1)`, and one fat linear
/// `y = sum(x_0..x_(n-1))` with `y = Var(n)`.
///
/// The fat equation starts with many unknowns and shrinks on each chain wake
/// until it unit-propagates `y`.
///
/// # Panics
/// If `n < 1`.
#[must_use]
pub fn fat_shrink(n: usize) -> Vec<Constraint<usize, f64>> {
    assert!(n >= 1, "fat_shrink needs at least one summand");
    let mut out = Vec::with_capacity(n + 1);
    out.push(Seed::authorative(Var(0), 1.0).constraint());
    // 0 = x_(i-1) - x_i => x_i = x_(i-1)
    (1..n)
        .map(|i| {
            let t1 = LinearEqTerm::new(Var(i - 1));
            let t2 = LinearEqTerm::scaled(Var(i), -1.0);
            LinearEq::new(0.0, [t1, t2]).constraint()
        })
        .for_each(|c| out.push(c));
    // 0 = sum(x_i) - y
    let mut terms: Vec<_> = (0..n).map(|i| LinearEqTerm::new(Var(i))).collect();
    terms.push(LinearEqTerm::scaled(Var(n), -1.0));
    out.push(LinearEq::zero_with(terms).constraint());
    out
}

/// A named profile builder.
type Profile = (&'static str, ProfileBuilder);

/// Named profile builders used by the Criterion harness.
#[must_use]
pub fn profiles() -> &'static [Profile] {
    &[
        ("chain", chain),
        ("wide", wide),
        ("already_bound", already_bound),
        ("underdetermined", underdetermined),
        ("forward_mix", forward_mix),
        ("conflict", conflict),
        ("fat_linear", fat_linear),
        ("fat_shrink", fat_shrink),
    ]
}
