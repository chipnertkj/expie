//! State accumulation for the layout [`Pass`].
//!
//! [`Pass`]: expie_elab::Pass

use std::collections::HashMap;

use expie_elab::{EffectDialect, Host, NodeId, PassCx};
use expie_solver::{Constraint, Tolerance};

use crate::{AabbSlot, Float, LayoutVar, geom::Aabb};

/// Error that may occur when reassigning a known slot, if the new value is not
/// within tolerance of the current known value.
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

/// Mutable state for the layout [`Pass`].
///
/// [`Pass`]: expie_elab::Pass
///
/// During a pass, layout [`Term`]s contribute information to the pass's state,
/// which is used by [`LayoutHost`] to compute the final node [`Layout`].
///
/// [`Term`]: expie_elab::Term
/// [`LayoutHost`]: crate::host::LayoutHost
/// [`Layout`]: crate::geom::Layout
#[derive(Debug, Clone, Default)]
pub struct LayoutStore<'id> {
    /// A collection of constraints encoding a [`System`].
    ///
    /// [`System`]: expie_solver::System
    system: Vec<Constraint<LayoutVar<'id>, Float>>,
    /// A collection of known [`Take`] [`Aabb`]s for each node, progressively
    /// updated by propagation.
    ///
    /// [`Take`]: crate::ProtocolSlot::Take
    known_take: HashMap<NodeId<'id>, Aabb<Option<Float>>>,
}

impl<'id> LayoutStore<'id> {
    /// Get an immutable reference to the encoded [`System`].
    ///
    /// [`System`]: expie_solver::System
    #[must_use = "getter"]
    pub fn system(&self) -> &[Constraint<LayoutVar<'id>, Float>] {
        &self.system
    }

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

    pub(crate) fn run_deferred(&mut self) {}
}

/// Implement [`AsRef<Self>`] for [`LayoutPass`] usage.
impl AsRef<Self> for LayoutStore<'_> {
    fn as_ref(&self) -> &Self {
        self
    }
}

/// Implement [`AsMut<Self>`] for [`LayoutPass`] usage.
impl AsMut<Self> for LayoutStore<'_> {
    fn as_mut(&mut self) -> &mut Self {
        self
    }
}

/// Extension trait for [`PassCx`] for elaborating layout constraints.
pub trait LayoutPass<'id> {
    /// Push a constraint onto the contained [`System`].
    ///
    /// [`System`]: expie_solver::System
    fn push_constraint(&mut self, constraint: impl Into<Constraint<LayoutVar<'id>, Float>>);
    /// Extend the contained [`System`] with a collection of constraints.
    ///
    /// [`System`]: expie_solver::System
    fn extend_constraints(
        &mut self,
        constraints: impl IntoIterator<Item = impl Into<Constraint<LayoutVar<'id>, Float>>>,
    );
}

impl<'id, H, D, E> LayoutPass<'id> for PassCx<'id, '_, '_, H, D, E>
where
    H: Host,
    D: EffectDialect,
    for<'a> <H as Host>::Store<'id>: AsMut<&'a mut LayoutStore<'id>>,
{
    fn push_constraint(&mut self, constraint: impl Into<Constraint<LayoutVar<'id>, Float>>) {
        let layout = self.store_mut().as_mut();
        let system = &mut layout.system;
        system.push(constraint.into());
    }

    fn extend_constraints(
        &mut self,
        constraints: impl IntoIterator<Item = impl Into<Constraint<LayoutVar<'id>, Float>>>,
    ) {
        let layout = self.store_mut().as_mut();
        let system = &mut layout.system;
        system.extend(constraints.into_iter().map(Into::into));
    }
}
