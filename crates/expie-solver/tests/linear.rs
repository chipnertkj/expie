//! Verify linear-equation solving and related edges.

use std::assert_matches;

use expie_solver::{LinearEq, LinearEqTerm, Seed, System, Tolerance, assert_solution, vars};

#[test]
fn like_terms_double_var_binds() {
    vars! { a: "a" };
    // 5 = a + a => a = 2.5
    let linear_eq = LinearEq::new(5., [LinearEqTerm::bare(a), LinearEqTerm::bare(a)]);
    // verify
    let solution = [linear_eq.constraint()].solve(Tolerance::default());
    assert_solution!(solution, [a], [Some(2.5)]);
}

#[test]
fn reverse_scale_binds_rhs() {
    vars! { a: "a", b: "b" };
    // a = 100
    let seed_a = Seed::authorative(a, 100.);
    // 0 = a - 2b => 50 = b
    let linear_eq = LinearEq::new(0., [LinearEqTerm::bare(a), LinearEqTerm::scaled(b, -2.)]);
    // verify
    let solution = [seed_a.constraint(), linear_eq.constraint()].solve(Tolerance::default());
    assert_solution!(solution, [a, b], [Some(100.), Some(50.)]);
}
