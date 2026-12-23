//! Explanations for layouts that can't be solved.
//!
//! These only run after solving fails, so they don't have to be fast.

use std::collections::HashSet;

use expie_elab::{Hierarchy, NodeId};
use expie_solver::{
    SolveSession, Undetermined,
    error::{
        BindError, ClassifyError, ForwardPropagateError, LinearPropagateError, PropagateError,
        SeedError, SolveError,
    },
};

use crate::{
    LayoutSlot, LayoutStore, LayoutVar, Sizing,
    error::{
        ConflictError, ConflictInput, CycleError, JobError, JobFailure, LayoutError, LengthError,
        LengthErrorKind, RuleTrace, TermTrace, UnresolvedError, UnresolvedVar, VarTrace,
    },
    primitive::{Axes, Float},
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
            hint: match var.slot {
                LayoutSlot::Local(slot) => self.locals.get(slot.identity()).copied(),
                LayoutSlot::Protocol(_) => None,
            },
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

    /// Explain an error of a session.
    pub(in crate::store) fn explain_solve(
        &self,
        hierarchy: &Hierarchy<'id>,
        session: &SolveSession<LayoutVar<'id>, Float>,
        error: &SolveError<LayoutVar<'id>, Float>,
    ) -> LayoutError {
        match error {
            SolveError::Seed(error) => self.explain_seed(*error).into(),
            SolveError::Propagate(error) => self.explain_propagate(hierarchy, session, *error),
            SolveError::Classify(_) => self.explain_unresolved(hierarchy, session),
        }
    }

    /// Explain an equation that disagrees with the values of its variables.
    pub(in crate::store) fn explain_propagate(
        &self,
        hierarchy: &Hierarchy<'id>,
        session: &SolveSession<LayoutVar<'id>, Float>,
        error: PropagateError<LayoutVar<'id>, Float>,
    ) -> LayoutError {
        let (eq_index, difference) = match error {
            PropagateError::Linear(LinearPropagateError::Unsatisfied { eq_index, residual }) => {
                (eq_index, residual)
            }
            PropagateError::Forward(ForwardPropagateError::Inconsistent { source, eq_index }) => {
                (eq_index, source.has - source.tried)
            }
        };
        // The parent and child of a cycle may also be forced to different
        // values by the siblings of the child.
        let nodes = session.eq_vars(eq_index).map(|var| var.node);
        if let Some(cycle) = self.find_cycle(hierarchy, nodes) {
            return cycle.into();
        }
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
        .into()
    }

    /// Explain a length that can't be resolved.
    pub(in crate::store) fn explain_length(
        &self,
        kind: LengthErrorKind,
        source: Option<RuleSource<'id>>,
    ) -> LengthError {
        let rule = source.map(|source| self.trace_source(source));
        LengthError { kind, rule }
    }

    /// Explain a failed job.
    pub(in crate::store) fn explain_job(
        &self,
        error: JobError,
        source: Option<RuleSource<'id>>,
    ) -> LayoutError {
        match error {
            JobError::Conflict(conflict) => conflict.into(),
            JobError::Cycle(cycle) => cycle.into(),
            JobError::Custom(message) => {
                let rule = source.map(|source| self.trace_source(source));
                JobFailure { message, rule }.into()
            }
        }
    }

    /// Explain variables that were left without a value.
    pub(in crate::store) fn explain_unresolved(
        &self,
        hierarchy: &Hierarchy<'id>,
        session: &SolveSession<LayoutVar<'id>, Float>,
    ) -> LayoutError {
        let referenced = match session.classify() {
            Ok(()) => vec![],
            Err(ClassifyError::Stalled { undetermined }) => undetermined,
        };
        // Layout nodes need a take-AABB even if no constraint refers to it.
        let mentioned: HashSet<_> = referenced.iter().map(|var| var.target).collect();
        let unmentioned = self
            .terms
            .nodes()
            .flat_map(LayoutVar::aabb_take)
            .filter(|var| session.get(var).is_none() && !mentioned.contains(var))
            .map(|var| Undetermined::new(var, []));
        let mut undetermined: Vec<_> = referenced.into_iter().chain(unmentioned).collect();
        undetermined.sort_unstable();
        let nodes = undetermined.iter().map(|var| var.target.node);
        if let Some(cycle) = self.find_cycle(hierarchy, nodes) {
            return cycle.into();
        }
        let orphan = undetermined
            .iter()
            .map(|var| var.target.node)
            .find(|&node| self.is_orphan(hierarchy, node))
            .map(|node| self.trace_term(node));
        UnresolvedError {
            vars: undetermined
                .into_iter()
                .map(|var| self.trace_unresolved(var))
                .collect(),
            jobs: self
                .jobs
                .sources()
                .map(|source| self.trace_source(source))
                .collect(),
            orphan,
        }
        .into()
    }

    /// Describe a variable without a value.
    fn trace_unresolved(&self, var: Undetermined<LayoutVar<'id>>) -> UnresolvedVar {
        let Undetermined { target, eqs } = var;
        // The value may be waiting for the length it is bound to.
        let binds = self
            .length_binds
            .iter()
            .filter(|queued| queued.bind.sink == target)
            .filter_map(|queued| queued.source);
        let mut rules: Vec<_> = binds
            .chain(eqs.into_iter().filter_map(|index| self.rules.get(index)))
            .map(|source| self.trace_source(source))
            .collect();
        rules.dedup();
        UnresolvedVar {
            var: self.trace_var(target),
            rules,
        }
    }

    /// Find the first of `nodes` which fills a parent that hugs its children.
    fn find_cycle(
        &self,
        hierarchy: &Hierarchy<'id>,
        nodes: impl IntoIterator<Item = NodeId<'id>>,
    ) -> Option<CycleError> {
        nodes.into_iter().find_map(|child| {
            let parent = hierarchy.parent_of(child)?;
            let axes = (self.terms.get(child)?.sizing)
                .merge(self.terms.get(parent)?.sizing, |child, parent| {
                    (child, parent) == (Sizing::Fill, Sizing::Hug)
                });
            if axes == Axes::uniform(false) {
                return None;
            }
            let ancestors = std::iter::successors(Some(child), |&node| hierarchy.parent_of(node));
            let mut path: Vec<_> = ancestors.map(|node| self.trace_term(node)).collect();
            path.reverse();
            Some(CycleError {
                child: self.trace_term(child),
                parent: self.trace_term(parent),
                axes,
                path,
            })
        })
    }

    /// Whether `node` fills its parent, but has no layout parent.
    fn is_orphan(&self, hierarchy: &Hierarchy<'id>, node: NodeId<'id>) -> bool {
        let fills = self.terms.get(node).is_some_and(|info| {
            let Axes {
                horizontal,
                vertical,
            } = info.sizing;
            [horizontal, vertical].contains(&Sizing::Fill)
        });
        let parent = hierarchy.parent_of(node);
        fills && !parent.is_some_and(|parent| self.is_layout(parent))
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
