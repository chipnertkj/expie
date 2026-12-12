//! Known coordinate propagation.

use std::collections::{HashMap, VecDeque};

use delegate_match::delegate_match;
use expie_elab::{ErasedNodeId, NodeId};
use expie_solver::Tolerance;

use crate::{
    ProtocolSlot,
    primitive::{Aabb, Float},
    store::KnownKey,
};

/// Known coordinate propagation state.
#[derive(Debug, Clone, Default)]
pub struct Known<'id> {
    /// A collection of known [`Take`] [`Aabb`]s for each node, progressively
    /// updated by propagation.
    ///
    /// [`Take`]: crate::ProtocolSlot::Take
    take_aabbs: HashMap<NodeId<'id>, Aabb<Option<Float>>>,
    /// A collection of known [`Give`] [`Aabb`]s for each node, progressively
    /// updated by propagation.
    ///
    /// [`Give`]: crate::ProtocolSlot::Give
    give_aabbs: HashMap<NodeId<'id>, Aabb<Option<Float>>>,
    /// A collection of events signalling that a known value has been set.
    events: VecDeque<KnownEvent<'id>>,
}

/// An event signalling that a known value has been set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::store) struct KnownEvent<'id> {
    /// The node whose known value has been set.
    node: NodeId<'id>,
    /// The protocol slot that was affected.
    slot: ProtocolSlot,
}

impl<'id> From<KnownEvent<'id>> for KnownKey<'id> {
    fn from(event: KnownEvent<'id>) -> Self {
        Self {
            node: event.node,
            slot: event.slot,
        }
    }
}

/// Error that may occur when reassigning a known slot, if the new value is
/// not within tolerance of the current known value.
///
/// Once known, a known cannot change. That suggests an inconsistency.
#[derive(Debug, Clone, Copy, thiserror::Error)]
#[error("node `{node}` slot `{slot}` is already known as `{has}`, tried `{tried}`")]
pub struct KnownError {
    /// The node whose known slot is being reassigned.
    pub node: ErasedNodeId,
    /// The slot to which the known value is being reassigned.
    pub slot: ProtocolSlot,
    /// The current known value.
    pub has: Float,
    /// The new value that was attempted.
    pub tried: Float,
}

impl<'id> Known<'id> {
    /// Known [`Take`] AABB for `node`, or default if none recorded.
    ///
    /// [`Take`]: crate::ProtocolSlot::Take
    fn take_aabb(&self, node: NodeId<'id>) -> Aabb<Option<Float>> {
        self.take_aabbs.get(&node).copied().unwrap_or_default()
    }

    /// Known [`Give`] AABB for `node`, or default if none recorded.
    ///
    /// [`Give`]: crate::ProtocolSlot::Give
    fn give_aabb(&self, node: NodeId<'id>) -> Aabb<Option<Float>> {
        self.give_aabbs.get(&node).copied().unwrap_or_default()
    }

    /// Get the known value for a protocol slot, if present.
    #[must_use = "getter"]
    pub(in crate::store) fn known_slot(
        &self,
        node: NodeId<'id>,
        slot: ProtocolSlot,
    ) -> Option<Float> {
        delegate_match!(match slot {
            ProtocolSlot::{ Take: take_aabb, Give: give_aabb }(aabb_slot) => {
                let aabb = self.$assoc_ts(node);
                *aabb_slot.coord_ref(&aabb)
            },
        })
    }

    /// Set the known protocol coordinate for a given node and slot.
    ///
    /// # Errors
    /// - The new value is not within [`Tolerance`] of the current known value.
    pub(in crate::store) fn set_known_slot(
        &mut self,
        tolerance: Tolerance<Float>,
        node: NodeId<'id>,
        slot: ProtocolSlot,
        value: Float,
    ) -> Result<bool, KnownError> {
        let coord_slot = delegate_match!(match slot {
            ProtocolSlot::{ Take: take_aabbs, Give: give_aabbs }(aabb_slot) => {
                let entry = self.$assoc_ts.entry(node).or_default();
                aabb_slot.coord_mut(entry)
            },
        });
        if let Some(coord) = coord_slot {
            if tolerance.eq_residual(*coord, value) {
                Ok(false)
            } else {
                Err(KnownError {
                    node: node.erased(),
                    slot,
                    has: *coord,
                    tried: value,
                })
            }
        } else {
            *coord_slot = Some(value);
            self.events.push_back(KnownEvent { node, slot });
            Ok(true)
        }
    }

    /// Take all pending known events.
    ///
    /// Caller drains these and may enqueue more knowns (which push new events)
    /// until a full pass produces an empty queue.
    pub(in crate::store) fn drain_events(&mut self) -> impl Iterator<Item = KnownEvent<'id>> {
        self.events.drain(..)
    }
}
