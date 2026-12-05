//! State accumulation for the layout [`Pass`].
//!
//! [`Pass`]: expie_elab::Pass

use expie_elab::{EffectDialect, Host, PassCx};
use expie_solver::{Constraint, Tolerance};

use crate::{Float, LayoutSlot, LayoutVar, ProtocolSlot};

mod deps;
mod known;

pub use self::known::KnownError;
use self::{
    deps::{KnownDeps, KnownKey},
    known::Known,
};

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
    /// Known coordinate propagation state.
    known: Known<'id>,
    /// Dependency registry for known propagation.
    deps: KnownDeps<'id>,
}

impl<'id> LayoutStore<'id> {
    /// Get an immutable reference to the encoded [`System`].
    ///
    /// [`System`]: expie_solver::System
    #[must_use = "getter"]
    pub fn system(&self) -> &[Constraint<LayoutVar<'id>, Float>] {
        &self.system
    }

    /// Bootstrap known take-AABB coords from [`Seed`] constraints, then drain
    /// known events until the queue is empty.
    ///
    /// [`Seed`]: expie_solver::Seed
    ///
    /// # Errors
    /// Forwards [`KnownError`] when two seeds disagree on the same take slot.
    pub(crate) fn propagate_known(
        &mut self,
        tolerance: Tolerance<Float>,
    ) -> Result<(), KnownError<'id>> {
        Self::bootstrap_knowns_from_seeds(&self.system, &mut self.known, tolerance)?;
        loop {
            let mut delta = false;
            for event in self.known.drain_events() {
                delta = true;
                let key = KnownKey::from(event);
                for _listener in self.deps.listeners(key) {}
            }
            if !delta {
                break;
            }
        }
        Ok(())
    }

    /// Copy concrete [`Seed`] values for [`ProtocolSlot::Take`] coords into the
    /// known table.
    /// TODO: Seeds for give/local slots are solver-only for now.
    ///
    /// [`Seed`]: expie_solver::Seed
    fn bootstrap_knowns_from_seeds<'c>(
        system: impl IntoIterator<Item = &'c Constraint<LayoutVar<'id>, Float>>,
        known: &mut Known<'id>,
        tolerance: Tolerance<Float>,
    ) -> Result<(), KnownError<'id>>
    where
        'id: 'c,
    {
        system
            .into_iter()
            .filter_map(|constraint| {
                // Look only for Seed constraints.
                let Constraint::Seed(seed) = constraint else {
                    return None;
                };
                // Look only for Take slots.
                let var = seed.target.key();
                let LayoutSlot::Protocol(ProtocolSlot::Take(slot)) = var.slot else {
                    return None;
                };
                Some((var.node, slot, seed.value))
            })
            .try_for_each(|(node, slot, value)| {
                known.set_known_slot(tolerance, node, slot, value)?;
                Ok(())
            })
    }

    /// Run deferred layout jobs after known-axis propagation.
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_ref_mut,
        clippy::missing_const_for_fn,
        reason = "stub until deferred jobs exist"
    )]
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
