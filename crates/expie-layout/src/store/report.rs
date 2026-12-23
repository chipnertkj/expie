//! Explanations for layouts that can't be solved.
//!
//! These only run after solving fails, so they don't have to be fast.

use expie_elab::NodeId;
use expie_solver::{
    SolveSession,
    error::{BindError, ForwardPropagateError, LinearPropagateError, PropagateError, SeedError},
};

use crate::{
    LayoutStore, LayoutVar,
    error::{ConflictError, ConflictInput, RuleTrace, TermTrace, VarTrace},
    primitive::Float,
    store::RuleSource,
};

impl<'id> LayoutStore<'id> {
    /// Describe the term that registered `node`.
    fn trace_term(&self, node: NodeId<'id>) -> TermTrace {
        TermTrace {
            node: node.erased(),
            info: self.terms.get(node).copied(),
        }
    }

    /// Describe a layout variable.
    fn trace_var(&self, var: LayoutVar<'id>) -> VarTrace {
        VarTrace {
            term: self.trace_term(var.node),
            slot: var.slot,
        }
    }

    /// Describe a rule applied by a node.
    fn trace_source(&self, source: RuleSource<'id>) -> RuleTrace {
        RuleTrace {
            term: self.trace_term(source.node),
            rule: source.rule,
        }
    }

    /// Describe the rule that a constraint originates from.
    fn trace_rule(&self, eq_index: usize) -> Option<RuleTrace> {
        let source = self.rules.get(eq_index)?;
        Some(self.trace_source(source))
    }

    /// Describe the value of a layout variable, if known.
    fn trace_input(
        &self,
        session: &SolveSession<LayoutVar<'id>, Float>,
        var: LayoutVar<'id>,
    ) -> Option<ConflictInput> {
        Some(ConflictInput {
            var: self.trace_var(var),
            value: *session.get(&var)?,
            rule: self.trace_rule(session.origin(&var)?),
        })
    }

    /// Explain a seed that disagrees with the current value of its variable.
    pub(in crate::store) fn explain_seed(
        &self,
        error: SeedError<LayoutVar<'id>, Float>,
    ) -> ConflictError {
        let SeedError::AlreadyBound {
            source:
                BindError {
                    target,
                    has,
                    tried,
                    origin,
                },
            eq_index,
        } = error;
        ConflictError {
            rule: self.trace_rule(eq_index),
            difference: (has - tried).abs(),
            inputs: vec![ConflictInput {
                var: self.trace_var(target),
                value: has,
                rule: self.trace_rule(origin),
            }],
        }
    }

    /// Explain an equation that disagrees with the values of its variables.
    pub(in crate::store) fn explain_propagate(
        &self,
        session: &SolveSession<LayoutVar<'id>, Float>,
        error: PropagateError<LayoutVar<'id>, Float>,
    ) -> ConflictError {
        let (eq_index, difference) = match error {
            PropagateError::Linear(LinearPropagateError::Unsatisfied { eq_index, residual }) => {
                (eq_index, residual)
            }
            PropagateError::Forward(ForwardPropagateError::Inconsistent { source, eq_index }) => {
                (eq_index, source.has - source.tried)
            }
        };
        let inputs = session
            .eq_vars(eq_index)
            .flat_map(|&var| copied_from(session, var))
            .filter_map(|var| self.trace_input(session, var))
            .collect();
        ConflictError {
            rule: self.trace_rule(eq_index),
            difference: difference.abs(),
            inputs,
        }
    }
}

/// Follow a variable to where its value was copied from.
///
/// Yields `var` itself first. Values are often only passed along by
/// constraints with one other variable, which would hide the term that chose
/// the value.
fn copied_from<'id>(
    session: &SolveSession<LayoutVar<'id>, Float>,
    var: LayoutVar<'id>,
) -> impl Iterator<Item = LayoutVar<'id>> {
    std::iter::successors(Some(var), |&var| {
        let mut sources = session
            .eq_vars(session.origin(&var)?)
            .filter(|&&source| source != var);
        let source = *sources.next()?;
        // The value was computed from many others, rather than copied.
        if sources.next().is_some() {
            return None;
        }
        Some(source)
    })
}
