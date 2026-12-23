//! Verify that unsolvable layouts are explained by terms and rules.

use std::{assert_matches, panic::Location, task::Poll};

use expie_elab::{NoEffects, markers, trait_prelude::*};
use expie_layout::{
    JobCx, LayoutHost, LayoutJob, LayoutPass as _, Rule, Sizing, TermInfo,
    error::{
        ConflictError, JobError, JobFailure, LayoutError, LengthError, LengthErrorKind, RuleTrace,
        TermTrace, UnresolvedError,
    },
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

/// Filling needs a parent, so a root has nothing to take its size from.
#[test]
fn unresolved_names_term_without_parent() {
    let error = solve_err!(align().child(frame(40, 20)));
    let message = error.to_string();
    let LayoutError::Unresolved(UnresolvedError { vars, orphan, .. }) = error else {
        panic!("expected unresolved, got: {error:?}");
    };
    assert_eq!(vars.len(), 8);
    let info = orphan.expect("orphan").info.expect("term info");
    assert_eq!(info.name, "align");
    assert!(message.contains("help: `align` fills its parent"));
}

/// Lengths that depend on each other are listed with the rule that needs them.
#[test]
fn unresolved_names_circular_lengths() {
    let error = LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass; a => a_ref, b => b_ref);
        pass.cx(&mut effects, |mut cx| {
            let a = frame(1.tw(b_ref), 20).mark(a);
            let b = frame(1.tw(a_ref), 20).mark(b);
            frame(240, 120).child((a, b)).lower(&mut cx);
        });
        pass.finalize(effects).expect_err("layout error")
    });
    let LayoutError::Unresolved(UnresolvedError { vars, orphan, .. }) = error else {
        panic!("expected unresolved, got: {error:?}");
    };
    assert_eq!(orphan, None);
    let rule = vars[0].rules.first().copied();
    assert_eq!(name_and_rule(rule), ("frame", Rule::Size));
}

/// A marker that was never lowered can't be measured.
#[test]
fn length_names_rule_using_unknown_marker() {
    let error = LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        markers!(pass; _unused => unused_ref);
        pass.cx(&mut effects, |mut cx| {
            frame(1.tw(unused_ref), 20).lower(&mut cx);
        });
        pass.finalize(effects).expect_err("layout error")
    });
    let LayoutError::Length(LengthError { kind, rule }) = error else {
        panic!("expected length error, got: {error:?}");
    };
    assert_eq!(kind, LengthErrorKind::UnknownNode);
    assert_eq!(name_and_rule(rule), ("frame", Rule::Size));
}

/// A job which always fails.
#[derive(Debug)]
struct FailingJob;

impl<'id> LayoutJob<'id> for FailingJob {
    fn poll(&mut self, _cx: &mut JobCx<'id, '_>) -> Result<Poll<()>, JobError> {
        Err(JobError::Custom("out of ink".into()))
    }
}

/// Custom job messages are reported along with the rule that queued the job.
#[test]
fn job_failure_names_rule() {
    let error = LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        pass.cx(&mut effects, |mut cx| {
            cx.register(None, |cx, node| {
                let info = TermInfo::new("printer", Location::caller(), Axes::uniform(Sizing::Own));
                cx.register_layout(node, info);
                let rule = Rule::Custom("prints its children");
                cx.with_rule(node, rule, |cx| cx.push_job(FailingJob));
            });
        });
        pass.finalize(effects).expect_err("layout error")
    });
    let message = error.to_string();
    let LayoutError::Job(JobFailure { rule, .. }) = error else {
        panic!("expected job failure, got: {error:?}");
    };
    let expected = ("printer", Rule::Custom("prints its children"));
    assert_eq!(name_and_rule(rule), expected);
    assert!(message.starts_with("out of ink, reported where `printer` prints its children"));
}

/// Assert that `error` is a cycle between the named terms on the given axes.
#[track_caller]
fn assert_cycle(error: &LayoutError, child: &str, parent: &str, axes: Axes<bool>) {
    let LayoutError::Cycle(cycle) = error else {
        panic!("expected cycle, got: {error:?}");
    };
    let name = |term: TermTrace| term.info.expect("term info").name;
    assert_eq!(name(cycle.child), child);
    assert_eq!(name(cycle.parent), parent);
    assert_eq!(cycle.axes, axes);
}

/// A single child leaves the sizes undetermined.
#[test]
fn cycle_fill_in_array() {
    let error = solve_err!(frame(240, 120).child(Array::vertical().child(align())));
    assert_cycle(&error, "align", "array", Axes::uniform(true));
}

/// Siblings force different values onto the child, but the cause is the same.
#[test]
fn cycle_fill_in_array_with_sibling() {
    let error = solve_err!(Array::vertical().child((frame(40, 20), align())));
    assert_cycle(&error, "align", "array", Axes::uniform(true));
}

/// Hugging two or more children is done by a job, which never finishes.
#[test]
fn cycle_fill_in_margin_job() {
    let error = solve_err!(Margin::uniform(10).child((frame(40, 20), Inset::uniform(5))));
    assert_cycle(&error, "inset", "margin", Axes::uniform(true));
}

/// Fit tracks only hug along the packing axis.
#[test]
fn cycle_fill_in_fit_track() {
    let error =
        solve_err!(frame(240, 120).child(Flex::horizontal().items(|items| items.fit(align()))));
    assert_cycle(&error, "align", "fit track", axes(true, false));
}

/// Filling a term with a known size inside of a hugging term is fine.
#[test]
fn no_cycle_through_known_size() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        pass.cx(&mut effects, |mut cx| {
            let sized = frame(40, 20).child(align());
            Array::vertical().child(sized).lower(&mut cx);
        });
        pass.finalize(effects).expect("layout");
    });
}

/// Stretching makes both heights equal, which they are except for rounding.
#[test]
fn no_conflict_within_tolerance() {
    LayoutHost::default().scope(|mut pass, mut effects: NoEffects| {
        pass.cx(&mut effects, |mut cx| {
            Array::horizontal()
                .cross_align(CrossAlign::Stretch)
                .child((frame(40, 30.), frame(40, 30.000_002)))
                .lower(&mut cx);
        });
        pass.finalize(effects).expect("layout");
    });
}
