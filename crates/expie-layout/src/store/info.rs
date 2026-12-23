//! Descriptions of the terms behind layout nodes.

use std::panic::Location;

use expie_elab::NodeId;

use crate::primitive::Axes;

/// Where the take-AABB length of a term comes from on one axis.
///
/// This is only a description used for diagnosing layouts that could not be
/// solved. It does not size the term.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sizing {
    /// The length does not depend on the parent nor on the children.
    Own,
    /// The length comes from the give-AABB of the parent.
    Fill,
    /// The length comes from the take-AABBs of the children.
    Hug,
}

/// Description of the term that registered a layout node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermInfo {
    /// Name of the term.
    pub name: &'static str,
    /// Source location where the term was constructed.
    pub location: &'static Location<'static>,
    /// Where the length of the term comes from on each axis.
    pub sizing: Axes<Sizing>,
}

impl TermInfo {
    /// Describe a term.
    ///
    /// Term constructors should capture `location` using [`Location::caller`]
    /// and be marked with `#[track_caller]`.
    #[must_use = "constructor"]
    pub const fn new(
        name: &'static str,
        location: &'static Location<'static>,
        sizing: Axes<Sizing>,
    ) -> Self {
        Self {
            name,
            location,
            sizing,
        }
    }
}

/// Descriptions of all nodes that participate in layout.
#[derive(Debug, Default)]
pub(in crate::store) struct TermTable<'id> {
    /// Each layout node and its description, by node index.
    // PERF: Participation is checked for every child while lowering, so this is
    // indexed directly instead of hashing nodes.
    terms: Vec<Option<(NodeId<'id>, TermInfo)>>,
}

impl<'id> TermTable<'id> {
    /// Declare that `node` participates in layout.
    pub(in crate::store) fn insert(&mut self, node: NodeId<'id>, info: TermInfo) {
        let index = node.erased().raw_value();
        if index >= self.terms.len() {
            self.terms.resize(index + 1, None);
        }
        self.terms[index] = Some((node, info));
    }

    /// Get the description of `node`, if it participates in layout.
    #[must_use = "getter"]
    pub(in crate::store) fn get(&self, node: NodeId<'id>) -> Option<&TermInfo> {
        let (_, info) = self.terms.get(node.erased().raw_value())?.as_ref()?;
        Some(info)
    }

    /// Iterate over all nodes that participate in layout, in allocation order.
    pub(in crate::store) fn nodes(&self) -> impl Iterator<Item = NodeId<'id>> {
        self.terms.iter().flatten().map(|&(node, _)| node)
    }
}
