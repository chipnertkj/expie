//! Error types defined in this crate.
//!
//! Errors refer to layout by the terms that the user wrote: their names, source
//! locations and the rules they apply.

use std::fmt::{self, Display, Formatter};

use expie_elab::ErasedNodeId;

use crate::{
    LayoutSlot, ProtocolSlot, Rule, TermInfo,
    primitive::{Axes, Float},
};
pub use crate::{host::LayoutError, store::JobError};

/// A term that an error refers to.
///
/// The alternate form (`{:#}`) includes the source location.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermTrace {
    /// The node registered by the term.
    pub node: ErasedNodeId,
    /// Description of the term.
    ///
    /// This is [`None`] if the node does not participate in layout.
    pub info: Option<TermInfo>,
}

impl Display for TermTrace {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.info {
            Some(TermInfo { name, location, .. }) => {
                write!(f, "`{name}`")?;
                if f.alternate() {
                    write!(f, " ({location})")?;
                }
                Ok(())
            }
            None => write!(f, "node `{}`", self.node),
        }
    }
}

/// A rule applied by a term that an error refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleTrace {
    /// The term that applies the rule.
    pub term: TermTrace,
    /// The applied rule.
    pub rule: Rule,
}

impl Display for RuleTrace {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { term, rule } = self;
        write!(f, "{term} {rule}")?;
        match term.info {
            Some(TermInfo { location, .. }) => write!(f, " ({location})"),
            None => Ok(()),
        }
    }
}

/// A layout variable that an error refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VarTrace {
    /// The term that the variable describes.
    pub term: TermTrace,
    /// The slot that the variable refers to.
    pub slot: LayoutSlot,
    /// Name of the variable, if it is local to a rule.
    pub hint: Option<&'static str>,
}

impl Display for VarTrace {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} of {}", SlotName(self), self.term)
    }
}

/// Displays the name of a layout variable as seen by the user.
struct SlotName<'a>(/** Variable to name. */ &'a VarTrace);

impl Display for SlotName<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self(VarTrace { slot, hint, .. }) = self;
        match slot {
            LayoutSlot::Protocol(ProtocolSlot::Take(slot)) => write!(f, "{slot}"),
            LayoutSlot::Protocol(ProtocolSlot::Give(slot)) => write!(f, "inner {slot}"),
            LayoutSlot::Local(_) => write!(f, "{}", hint.unwrap_or("local variable")),
        }
    }
}

/// A value that takes part in a [`ConflictError`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConflictInput {
    /// The variable holding the value.
    pub var: VarTrace,
    /// The value of the variable.
    pub value: Float,
    /// The rule that determined the value, if known.
    pub rule: Option<RuleTrace>,
}

/// Error indicating that rules disagree about the value of a layout variable.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub struct ConflictError {
    /// The rule that can't be satisfied, if known.
    pub rule: Option<RuleTrace>,
    /// How far the rule is from being satisfied.
    pub difference: Float,
    /// Values that the rule has to agree with. If a value was copied from
    /// another variable, then that variable directly follows.
    pub inputs: Vec<ConflictInput>,
}

impl Display for ConflictError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "conflicting layout, off by {}: ", self.difference)?;
        match self.rule {
            Some(rule) => write!(f, "{rule}")?,
            None => write!(f, "unable to satisfy a constraint")?,
        }
        for ConflictInput { var, value, rule } in &self.inputs {
            write!(f, "\n  {var} is {value}")?;
            if let Some(rule) = rule {
                write!(f, ", since {rule}")?;
            }
        }
        Ok(())
    }
}

/// A variable that nothing determines the value of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnresolvedVar {
    /// The variable without a value.
    pub var: VarTrace,
    /// Rules that refer to the variable.
    pub rules: Vec<RuleTrace>,
}

/// Error indicating that rules are not enough to determine all layout
/// variables.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub struct UnresolvedError {
    /// Variables without a value, sorted by node.
    pub vars: Vec<UnresolvedVar>,
    /// Rules of deferred layout jobs that never finished.
    pub jobs: Vec<RuleTrace>,
    /// A term that fills its parent, but has no layout parent.
    pub orphan: Option<TermTrace>,
}

impl UnresolvedError {
    /// Maximum number of terms listed when displaying this error.
    const MAX_LISTED: usize = 8;
}

impl Display for UnresolvedError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { vars, jobs, orphan } = self;
        write!(
            f,
            "unresolved layout, nothing determines {} values",
            vars.len()
        )?;
        let mut terms = vars.chunk_by(|a, b| a.var.term == b.var.term);
        for vars in terms.by_ref().take(Self::MAX_LISTED) {
            for (i, UnresolvedVar { var, .. }) in vars.iter().enumerate() {
                match i {
                    0 => write!(f, "\n  {:#}: ", var.term)?,
                    _ => write!(f, ", ")?,
                }
                write!(f, "{}", SlotName(var))?;
            }
        }
        if let hidden @ 1.. = terms.count() {
            write!(f, "\n  ...and {hidden} more terms")?;
        }
        for job in jobs {
            write!(f, "\n  unfinished: {job}")?;
        }
        if let Some(term) = orphan {
            write!(
                f,
                "\n  help: {term} fills its parent, but it is not inside of a layout term. Wrap \
                 it in a term with a known size, such as `frame`"
            )?;
        }
        Ok(())
    }
}

/// Reasons for why a length that depends on a node can't be resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, derive_more::Display)]
pub enum LengthErrorKind {
    /// The marker was never attached to a term that got lowered.
    #[display("length refers to a marker which is not attached to any term")]
    UnknownNode,
    /// The marked node does not participate in layout.
    #[display("length refers to a marker which is not attached to a layout term")]
    NotLayout,
}

/// Error that may occur when resolving a length that depends on a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub struct LengthError {
    /// Reason for the failure.
    pub kind: LengthErrorKind,
    /// The rule that uses the length, if known.
    pub rule: Option<RuleTrace>,
}

impl Display for LengthError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { kind, rule } = self;
        write!(f, "{kind}")?;
        if let Some(rule) = rule {
            write!(f, ", used where {rule}")?;
        }
        Ok(())
    }
}

/// Error reported by a deferred layout job.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub struct JobFailure {
    /// Message reported by the job.
    pub message: String,
    /// The rule that the job originates from, if known.
    pub rule: Option<RuleTrace>,
}

impl Display for JobFailure {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { message, rule } = self;
        write!(f, "{message}")?;
        if let Some(rule) = rule {
            write!(f, ", reported where {rule}")?;
        }
        Ok(())
    }
}

/// Error indicating that a term takes its size from its parent, while the
/// parent takes its size from its children.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub struct CycleError {
    /// The term that fills its parent.
    pub child: TermTrace,
    /// The term that hugs its children.
    pub parent: TermTrace,
    /// The axes on which both terms size each other.
    pub axes: Axes<bool>,
    /// Terms from the root of the hierarchy to [`Self::child`].
    pub path: Vec<TermTrace>,
}

impl Display for CycleError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self {
            child,
            parent,
            axes,
            path,
        } = self;
        let lengths = match axes {
            Axes {
                horizontal: true,
                vertical: true,
            } => "width and height",
            Axes {
                horizontal: true, ..
            } => "width",
            Axes { .. } => "height",
        };
        write!(f, "{child} and its parent {parent} size each other")?;
        write!(f, "\n  {child:#} takes its {lengths} from its parent")?;
        write!(f, "\n  {parent:#} takes its {lengths} from its children")?;
        write!(f, "\n  path: ")?;
        for (i, term) in path.iter().enumerate() {
            if i > 0 {
                write!(f, " > ")?;
            }
            write!(f, "{term}")?;
        }
        write!(
            f,
            "\n  help: wrap {child} in a term with a known size, such as `frame`"
        )
    }
}
