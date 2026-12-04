//! State accumulation for the layout [`Pass`].
//!
//! [`Pass`]: expie_elab::Pass

use std::collections::HashMap;

use expie_elab::{EffectDialect, Host, NodeId, PassCx};
use expie_solver::Constraint;

use crate::{Float, LayoutVar, geom::Aabb};

mod known;

pub use self::known::KnownError;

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
