//! Input part of the store of a host.

use expie_elab::StableId;
use expie_paint::Regions;

use crate::{Areas, InputState};

/// Gives areas their state while they are built, and collects them into
/// [`Areas`].
///
/// Meant to be a part of a host's own store, next to a [`PaintStore`].
///
/// [`PaintStore`]: expie_paint::PaintStore
#[derive(Debug, Clone, Default)]
pub struct InputStore {
    /// State that the areas are built with.
    state: InputState,
    /// Every area, followed by the area around it.
    parents: Vec<(StableId, Option<StableId>)>,
    /// Areas with their own drag threshold.
    drag_thresholds: Vec<(StableId, f64)>,
    /// The innermost area being lowered.
    current: Option<StableId>,
}

impl InputStore {
    /// Begin a pass which builds areas using `state`.
    #[must_use = "constructor"]
    pub fn new(state: &InputState) -> Self {
        Self {
            state: state.clone(),
            ..Self::default()
        }
    }

    /// Get the state that the areas are built with.
    #[must_use = "getter"]
    pub const fn state(&self) -> &InputState {
        &self.state
    }

    /// Finish the pass, using the regions of the [`PaintStore`] from the same
    /// pass.
    ///
    /// [`PaintStore`]: expie_paint::PaintStore
    #[must_use = "conversion"]
    pub fn finish(self, regions: Regions) -> Areas {
        let Self {
            parents,
            drag_thresholds,
            ..
        } = self;
        Areas {
            regions,
            parents,
            drag_thresholds,
        }
    }

    /// Change the drag threshold of an area.
    pub(crate) fn push_drag_threshold(&mut self, area: StableId, threshold: f64) {
        self.drag_thresholds.push((area, threshold));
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
