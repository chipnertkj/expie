//! Verify that unsolvable layouts are explained by terms and rules.

use std::assert_matches;

use expie_elab::{NoEffects, trait_prelude::*};
use expie_layout::{
    LayoutHost, Rule,
    error::{ConflictError, LayoutError, RuleTrace},
    term_prelude::*,
};

/// Lower and solve a tree which is expected to fail.
macro_rules! solve_err {
    ($term:expr) => {
        LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
            pass.cx(&mut effects, |mut cx| $term.lower(&mut cx));
            pass.finalize(effects).expect_err("layout error")
        })
    };
}

/// Get the name of the term and the rule it applies.
const fn name_and_rule(trace: Option<RuleTrace>) -> (&'static str, Rule) {
    let RuleTrace { term, rule } = trace.expect("rule");
    (term.info.expect("term info").name, rule)
}

/// Stretching fixes both heights to the tallest child, but frames have a size
/// of their own.
#[test]
fn conflict_names_rules_and_values() {
    let error = solve_err!(
        Array::horizontal()
            .cross_align(CrossAlign::Stretch)
            .child((frame(40, 20), frame(40, 30)))
    );
    let message = error.to_string();
    let LayoutError::Conflict(ConflictError {
        rule,
        difference,
        inputs,
    }) = error
    else {
        panic!("expected conflict, got: {error:?}");
    };
    assert_eq!(name_and_rule(rule), ("array", Rule::Pack));
    assert_matches!(difference, 10.);
    // The height that can't be stretched comes from the first frame.
    let frame = inputs.iter().rfind(|input| matches!(input.value, 20.));
    let frame = frame.expect("frame height").rule;
    assert_eq!(name_and_rule(frame), ("frame", Rule::Size));
    assert!(message.contains(file!()));
}
