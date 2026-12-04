//! Known coordinate propagation.

use expie_elab::NodeId;
use expie_solver::Tolerance;

use crate::{AabbSlot, Float, LayoutStore, geom::Aabb};

/// Error that may occur when reassigning a known slot, if the new value is
/// not within tolerance of the current known value.
///
/// Once known, a known cannot change. That suggests an inconsistency.
#[derive(Debug, Clone, thiserror::Error)]
#[error("reassign to known slot `{slot}` of node `{node}` was not within tolerance")]
pub struct KnownError<'id> {
    /// The node whose known slot is being reassigned.
    node: NodeId<'id>,
    /// The slot to which the known value is being reassigned.
    slot: AabbSlot,
    /// The current known value.
    has: Float,
    /// The new value that was attempted.
    tried: Float,
}

impl<'id> LayoutStore<'id> {
    /// Get the known [`Take`] coordinates for a given node.
    ///
    /// [`Take`]: crate::ProtocolSlot::Take
    #[must_use = "getter"]
    pub fn known(&self, node: &NodeId<'id>) -> Aabb<Option<Float>> {
        self.known_take.get(node).copied().unwrap_or_default()
    }

    /// Set the known [`Take`] coordinate for a given node and slot.
    ///
    /// [`Take`]: crate::ProtocolSlot::Take
    ///
    /// # Errors
    /// - The new value is not within [`Tolerance`] of the current known value.
    pub fn set_known_slot(
        &mut self,
        tolerance: Tolerance<Float>,
        node: NodeId<'id>,
        slot: AabbSlot,
        value: Float,
    ) -> Result<bool, KnownError<'id>> {
        let entry = self.known_take.entry(node).or_default();
        let coord_slot = slot.coord_mut(entry);
        if let Some(coord) = coord_slot {
            if tolerance.check_residual_eq(*coord, value) {
                Ok(false)
            } else {
                Err(KnownError {
                    node,
                    slot,
                    has: *coord,
                    tried: value,
                })
            }
        } else {
            *coord_slot = Some(value);
            Ok(true)
        }
    }

    pub(crate) fn propagate_known(&mut self) {}
}
