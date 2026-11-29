//! Verify post-propagation groundedness (classify / leftovers).

use std::assert_matches;

use expie_solver::{
    LinearEq, LinearEqTerm, Seed, System, Tolerance, Undetermined,
    error::{ClassifyError, SolveError},
    vars,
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
    vars! { a: "a", b: "b", c: "c" };
    // c = 1 => self-sufficient
    let seed_c = Seed::authorative(c, 1.);
    // a + b = 5 => both unknown
    let linear_eq = LinearEq::new(5., [LinearEqTerm::bare(a), LinearEqTerm::bare(b)]);
    // verify
    let system = System::from([seed_c.into(), linear_eq.into()]);
    let solution = system.solve(Tolerance::default());
    assert_stalled!(solution,
        a => [1],
        b => [1],
    );
}

#[test]
fn undetermined_forward() {
    vars! { a: "a", b: "b", out: "out" };
    // out = |(a - b) * 1| => none known
    let abs_diff = out.abs_of(a - b);
    // verify
    let system = System::from([abs_diff.into()]);
    let solution = system.solve(Tolerance::<f64>::default());
    assert_stalled!(solution,
        a => [0],
        b => [0],
        out => [0],
    );
}
