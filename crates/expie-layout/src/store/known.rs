//! Known coordinate propagation.

use std::collections::{HashMap, VecDeque};

use expie_elab::{ErasedNodeId, NodeId};
use expie_solver::Tolerance;

use crate::{
    AabbSlot,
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
    /// A collection of events signalling that a known value has been set.
    events: VecDeque<KnownEvent<'id>>,
}

/// An event signalling that a known value has been set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::store) struct KnownEvent<'id> {
    /// The node whose known value has been set.
    node: NodeId<'id>,
    /// The slot of the [`Aabb`] that was affected.
    slot: AabbSlot,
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
    pub slot: AabbSlot,
    /// The current known value.
    pub has: Float,
    /// The new value that was attempted.
    pub tried: Float,
}

impl<'id> Known<'id> {
    /// Get the known [`Take`] coordinates for a given node.
    ///
    /// [`Take`]: crate::ProtocolSlot::Take
    #[must_use = "getter"]
    pub(in crate::store) fn take_aabb(&self, node: NodeId<'id>) -> Aabb<Option<Float>> {
        self.take_aabbs.get(&node).copied().unwrap_or_default()
    }

    /// Set the known [`Take`] coordinate for a given node and slot.
    ///
    /// [`Take`]: crate::ProtocolSlot::Take
    ///
    /// # Errors
    /// - The new value is not within [`Tolerance`] of the current known value.
    pub(in crate::store) fn set_known_slot(
        &mut self,
        tolerance: Tolerance<Float>,
        node: NodeId<'id>,
        slot: AabbSlot,
        value: Float,
    ) -> Result<bool, KnownError> {
        let entry = self.take_aabbs.entry(node).or_default();
        let coord_slot = slot.coord_mut(entry);
        if let Some(coord) = coord_slot {
            if tolerance.check_residual_eq(*coord, value) {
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
