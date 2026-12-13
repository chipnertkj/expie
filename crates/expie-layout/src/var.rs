//! Layout variable protocol.

use expie_elab::{ErasedNodeId, NodeId};

use crate::primitive::{AaOffset, AaSize, Aabb};

mod erase;
mod local;
mod protocol;

pub(crate) use self::erase::EraseLayoutKeys;
pub use self::{
    local::LocalSlot,
    protocol::{AabbSlot, ProtocolSlot},
};

/// A layout variable uniquely identifying a value to be evaluated in a
/// [`System`].
///
/// [`System`]: expie_solver::System
#[derive(Debug, Clone, Copy, PartialEq, Hash, Eq, PartialOrd, Ord)]
pub struct LayoutVar<'id> {
    /// The node that the variable describes.
    pub node: NodeId<'id>,
    /// The slot that this variable refers to.
    pub slot: LayoutSlot,
}

/// Lifetime-erased [`LayoutVar`] for `'static` error payloads.
#[derive(Debug, Clone, Copy, PartialEq, Hash, Eq, PartialOrd, Ord)]
pub struct ErasedLayoutVar {
    /// Erased node identity.
    pub node: ErasedNodeId,
    /// The slot that this variable refers to.
    pub slot: LayoutSlot,
}

impl<'id> LayoutVar<'id> {
    /// Create a new layout variable for a given node from a layout variable
    /// slot.
    #[must_use = "constructor"]
    pub fn new(node: NodeId<'id>, slot: impl Into<LayoutSlot>) -> Self {
        let slot = slot.into();
        Self { node, slot }
    }

    /// Erase the generative `'id` lifetime from this variable.
    #[must_use = "conversion"]
    pub const fn erased(self) -> ErasedLayoutVar {
        ErasedLayoutVar {
            node: self.node.erased(),
            slot: self.slot,
        }
    }

    /// Create an [`AaOffset`] of layout variable slots for [`Take`].
    ///
    /// [`Take`]: ProtocolSlot::Take
    #[must_use = "constructor"]
    pub fn position_take(node: NodeId<'id>) -> AaOffset<Self> {
        ProtocolSlot::position_take().map(|slot| Self::new(node, slot))
    }

    /// Create an [`AaOffset`] of layout variable slots for [`Give`].
    ///
    /// [`Give`]: ProtocolSlot::Give
    #[must_use = "constructor"]
    pub fn position_give(node: NodeId<'id>) -> AaOffset<Self> {
        ProtocolSlot::position_give().map(|slot| Self::new(node, slot))
    }

    /// Create an [`AaSize`] of layout variable slots for [`Take`].
    ///
    /// [`Take`]: ProtocolSlot::Take
    #[must_use = "constructor"]
    pub fn size_take(node: NodeId<'id>) -> AaSize<Self> {
        ProtocolSlot::size_take().map(|slot| Self::new(node, slot))
    }

    /// Create an [`AaSize`] of layout variable slots for [`Give`].
    ///
    /// [`Give`]: ProtocolSlot::Give
    #[must_use = "constructor"]
    pub fn size_give(node: NodeId<'id>) -> AaSize<Self> {
        ProtocolSlot::size_give().map(|slot| Self::new(node, slot))
    }

    /// Create an [`Aabb`] of layout variable slots for [`Take`].
    ///
    /// [`Take`]: ProtocolSlot::Take
    #[must_use = "constructor"]
    pub fn aabb_take(node: NodeId<'id>) -> Aabb<Self> {
        ProtocolSlot::aabb_take().map(|slot| Self::new(node, slot))
    }

    /// Create an [`Aabb`] of layout variable slots for [`Give`].
    ///
    /// [`Give`]: ProtocolSlot::Give
    #[must_use = "constructor"]
    pub fn aabb_give(node: NodeId<'id>) -> Aabb<Self> {
        ProtocolSlot::aabb_give().map(|slot| Self::new(node, slot))
    }
}

/// A [`System`] variable kind representable in the layout engine.
///
/// [`System`]: expie_solver::System
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Hash,
    Eq,
    PartialOrd,
    Ord,
    derive_more::From,
    derive_more::Display,
)]
pub enum LayoutSlot {
    /// Build-in layout variable.
    #[display("{_0}")]
    Protocol(ProtocolSlot),
    /// Implementation-defined scoped variable.
    #[display("local")]
    Local(LocalSlot),
}
