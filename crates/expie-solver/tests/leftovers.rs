//! Verify post-propagation groundedness (classify / leftovers).

use std::assert_matches;

use expie_solver::{
    LinearEq, LinearEqTerm, Seed, System, Tolerance, Undetermined, Var,
    error::{ClassifyError, SolveError},
};

macro_rules! assert_stalled {
    ($solution:expr, $($var:expr => $eqs:expr),* $(,)?) => {
        assert_matches!($solution, Err(SolveError::Classify(ClassifyError::Stalled {
            undetermined
        })) if undetermined
            == [
                $(Undetermined::new($var, $eqs),)*
            ]
        );
    };
}

#[test]
fn undetermined_linear() {
    let a = "a";
    let b = "b";
    let c = "c";
    // c = 1 => self-sufficient
    let seed_c = Seed::authorative(c, 1.);
    // a + b = 5 => both unknown
    let linear_eq = LinearEq::new(5., [LinearEqTerm::new(a), LinearEqTerm::new(b)]);
    // verify
    let solution = [seed_c.constraint(), linear_eq.constraint()].solve(Tolerance::default());
    assert_stalled!(solution,
        a => [1],
        b => [1],
    );
}

#[test]
fn undetermined_forward() {
    let a = "a";
    let b = "b";
    let out = "out";
    // out = |(a - b) * 1| => none known
    let abs_diff = Var(out).abs_of(Var(a) - Var(b));
    // verify
    let solution = [abs_diff.constraint()].solve(Tolerance::<f64>::default());
    assert_stalled!(solution,
        a => [0],
        b => [0],
        out => [0],
    );
}
