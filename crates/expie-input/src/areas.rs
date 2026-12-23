//! Finding areas by position.

use expie_elab::StableId;
use expie_paint::{
    Regions,
    kurbo::{Point, Rect},
};

/// Areas of a finished pass, used to find which one is under the mouse or a
/// finger.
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
}

impl Areas {
    /// Get the top area at `position`, in [scene units].
    ///
    /// [scene units]: Self::scale
    #[must_use = "getter"]
    pub fn at(&self, position: Point) -> Option<StableId> {
        let position = position.to_vec2() * self.scale();
        let mut regions = self.regions.at(position.to_point());
        regions.find(|id| self.parents.iter().any(|(area, _)| area == id))
    }

    /// Get the smallest box around an area, in [scene units].
    ///
    /// [scene units]: Self::scale
    #[must_use = "getter"]
    pub fn rect(&self, area: StableId) -> Option<Rect> {
        let bounds = self.regions.bounds(area)?;
        Some(bounds.scale_from_origin(1. / self.scale()))
    }

    /// Get the number of pixels for each scene unit, which is the unit of
    /// lengths without a suffix, such as in `frame(56, 28)`.
    #[must_use = "getter"]
    pub const fn scale(&self) -> f64 {
        self.regions.scale()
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
