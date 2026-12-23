//! Finding areas by position.

use expie_elab::StableId;
use expie_paint::{Regions, kurbo::Point};

/// Areas of a finished pass, used to find what the pointer is over.
///
/// Kept by an app for as long as the scene from the same pass is shown.
#[derive(Debug, Clone, Default)]
pub struct Areas {
    /// Shapes of the areas, identified by the area.
    pub(crate) regions: Regions,
    /// Every area, followed by the area around it.
    // PERF: Areas are searched only a few times for each event, so a map would
    // take longer to fill than it could save.
    pub(crate) parents: Vec<(StableId, Option<StableId>)>,
    /// Areas with their own drag threshold.
    pub(crate) drag_thresholds: Vec<(StableId, f64)>,
}

impl Areas {
    /// Get the top area at `position`.
    #[must_use = "getter"]
    pub fn at(&self, position: Point) -> Option<StableId> {
        let mut regions = self.regions.at(position);
        regions.find(|id| self.parents.iter().any(|(area, _)| area == id))
    }

    /// Get the drag threshold of an area, if it has its own.
    ///
    /// The last one is used if it was set several times.
    pub(crate) fn drag_threshold(&self, area: StableId) -> Option<f64> {
        let mut thresholds = self.drag_thresholds.iter().rev();
        let (_, threshold) = thresholds.find(|(id, _)| *id == area)?;
        Some(*threshold)
    }

    /// Iterate over an area and all areas around it, starting with `area`.
    pub fn outwards(&self, area: StableId) -> impl Iterator<Item = StableId> + '_ {
        std::iter::successors(Some(area), |area| {
            let mut parents = self.parents.iter();
            let (_, parent) = parents.find(|(id, _)| id == area)?;
            *parent
        })
    }
}
