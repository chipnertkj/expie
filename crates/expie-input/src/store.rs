//! State accumulation for input.

use expie_elab::StableId;
use expie_paint::Regions;

use crate::{Areas, InputState};

/// Areas collected while lowering terms.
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
        let Self { parents, .. } = self;
        Areas { regions, parents }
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
