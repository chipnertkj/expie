//! Input part of the store of a host.

use expie_elab::StableId;
use expie_paint::Regions;

use crate::Areas;

/// Collects the areas built in a pass into [`Areas`].
///
/// Meant to be a part of a host's own store, next to a [`PaintStore`].
///
/// [`PaintStore`]: expie_paint::PaintStore
#[derive(Debug, Clone, Default)]
pub struct InputStore {
    /// Every area, followed by the area around it.
    parents: Vec<(StableId, Option<StableId>)>,
    /// The innermost area being lowered.
    current: Option<StableId>,
}

impl InputStore {
    /// Finish the pass, using the regions of the [`PaintStore`] from the same
    /// pass.
    ///
    /// [`PaintStore`]: expie_paint::PaintStore
    #[must_use = "conversion"]
    pub fn finish(self, regions: Regions) -> Areas {
        let Self { parents, .. } = self;
        Areas { regions, parents }
    }

    /// Get the innermost area being lowered.
    #[must_use = "getter"]
    pub(crate) const fn current_area(&self) -> Option<StableId> {
        self.current
    }

    /// Begin an area within the current one, and return the current one.
    pub(crate) fn begin_area(&mut self, id: StableId) -> Option<StableId> {
        let outer = self.current.replace(id);
        self.parents.push((id, outer));
        outer
    }

    /// End the innermost area, going back to `outer`.
    pub(crate) const fn end_area(&mut self, outer: Option<StableId>) {
        self.current = outer;
    }
}

/// Implement [`AsRef<Self>`] for hosts that use this store directly.
impl AsRef<Self> for InputStore {
    fn as_ref(&self) -> &Self {
        self
    }
}

/// Implement [`AsMut<Self>`] for hosts that use this store directly.
impl AsMut<Self> for InputStore {
    fn as_mut(&mut self) -> &mut Self {
        self
    }
}
