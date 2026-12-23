//! Error types defined in this crate.
//!
//! Errors refer to layout by the terms that the user wrote: their names, source
//! locations and the rules they apply.

use std::fmt::{self, Display, Formatter};

use expie_elab::ErasedNodeId;

use crate::{LayoutSlot, ProtocolSlot, Rule, TermInfo, primitive::Float};
pub use crate::{
    host::{DecodeError, LayoutError},
    store::{JobError, ResolveLengthError},
};

/// A term that an error refers to.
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
            Some(TermInfo { name, .. }) => write!(f, "`{name}`"),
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
}

impl Display for VarTrace {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { term, slot } = self;
        match slot {
            LayoutSlot::Protocol(ProtocolSlot::Take(slot)) => write!(f, "{slot} of {term}"),
            LayoutSlot::Protocol(ProtocolSlot::Give(slot)) => write!(f, "inner {slot} of {term}"),
            LayoutSlot::Local(slot) => write!(f, "{} of {term}", slot.hint()),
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
