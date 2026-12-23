//! Attribution of constraints to the layout rules that add them.

use expie_elab::NodeId;

/// The reason for a group of layout constraints.
///
/// Reads as a sentence when displayed after the name of a term.
#[derive(Debug, Clone, Copy, PartialEq, Eq, derive_more::Display)]
pub enum Rule {
    /// A root node is placed at the origin of the layout.
    #[display("starts at the layout origin")]
    Root,
    /// The take-AABB equals the give-AABB of the parent.
    #[display("fills its parent")]
    Fill,
    /// The take-AABB size is set by the term itself.
    #[display("sets its own size")]
    Size,
    /// The give-AABB equals the take-AABB.
    #[display("gives its whole area to its children")]
    Give,
    /// Children are placed at the give-AABB origin.
    #[display("pins its children to its origin")]
    Pin,
    /// Children are placed one after another.
    #[display("packs its children")]
    Pack,
    /// The size is taken from the take-AABBs of the children.
    #[display("hugs its children")]
    Hug,
    /// The give-AABB is the take-AABB inset by edges.
    #[display("insets its area by its edges")]
    Inset,
    /// Children are placed by matching anchor points.
    #[display("aligns its children")]
    Align,
    /// Tracks share the length that is left.
    #[display("shares its remaining length between tracks")]
    Balance,
    /// A rule of a term defined outside of this crate.
    #[display("{_0}")]
    Custom(&'static str),
}

/// The node and rule that constraints originate from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleSource<'id> {
    /// The node that applies the rule.
    pub node: NodeId<'id>,
    /// The applied rule.
    pub rule: Rule,
}

/// Sources of all constraints in a system, by constraint index.
// PERF: Consecutive constraints usually share a source, so only the changes are
// recorded instead of storing a source for each constraint.
#[derive(Debug, Default)]
pub(in crate::store) struct RuleSpans<'id> {
    /// Index of the first constraint of each span and the source of the span.
    /// Sorted by index.
    spans: Vec<(usize, Option<RuleSource<'id>>)>,
}

impl<'id> RuleSpans<'id> {
    /// Attribute constraints to `source`, from index `start` onward.
    ///
    /// `start` must not be lower than in any previous call.
    pub(in crate::store) fn begin(&mut self, start: usize, source: Option<RuleSource<'id>>) {
        // Replace the previous span if no constraints were added to it.
        self.spans.pop_if(|(index, _)| *index == start);
        if self.current() != source {
            self.spans.push((start, source));
        }
    }

    /// Get the source of the constraint at `index`.
    #[must_use = "getter"]
    pub(in crate::store) fn get(&self, index: usize) -> Option<RuleSource<'id>> {
        let end = self.spans.partition_point(|&(start, _)| start <= index);
        let (_, source) = self.spans[..end].last()?;
        *source
    }

    /// Get the source that new constraints are attributed to.
    #[must_use = "getter"]
    pub(in crate::store) fn current(&self) -> Option<RuleSource<'id>> {
        self.spans.last().and_then(|&(_, source)| source)
    }
}
