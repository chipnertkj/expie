//! Areas of the scene that can be found by position.

use expie_elab::{Hierarchy, StableId};
use expie_layout::primitive::{
    Layout,
    unit::{SceneMetrics, SceneScale},
};

use crate::{
    PaintStore,
    error::PaintError,
    kurbo::{Point, Rect},
    outline::{Outline, ResolveOutline},
    shape::ShapeCx,
    store::PaintOp,
};

/// Regions of a painted scene, in the order they are stacked.
///
/// A region is a shape with an identity, such as the area of a button. It is
/// covered by regions pushed after it, and visible only inside of the clips
/// that surround it.
///
/// Created by [`PaintStore::regions`], from regions pushed using
/// [`PaintPass::push_region`].
///
/// [`PaintPass::push_region`]: crate::PaintPass::push_region
#[derive(Debug, Clone, PartialEq)]
pub struct Regions {
    /// All regions, starting with the bottom one.
    stack: Vec<Region>,
    /// Clips that surround any of the regions.
    clips: Vec<ClipOutline>,
    /// Number of pixels for each scene unit.
    scale: f64,
}

impl Default for Regions {
    fn default() -> Self {
        Self {
            stack: Vec::new(),
            clips: Vec::new(),
            scale: 1.,
        }
    }
}

/// One of the [`Regions`].
#[derive(Debug, Clone, PartialEq)]
struct Region {
    /// Identity that the region was pushed with.
    id: StableId,
    /// Outline of the region.
    outline: Outline,
    /// Index of the innermost clip around the region.
    clip: Option<usize>,
}

/// Outline of a clip within [`Regions`].
#[derive(Debug, Clone, PartialEq)]
struct ClipOutline {
    /// Outline of the clip.
    outline: Outline,
    /// Index of the next clip around this one.
    parent: Option<usize>,
}

impl Regions {
    /// Get the identities of all regions visible at `position`, starting with
    /// the top one.
    pub fn at(&self, position: Point) -> impl Iterator<Item = StableId> + '_ {
        let regions = self.stack.iter().rev();
        let hit = regions.filter(move |region| {
            region.outline.contains(position) && self.clip_contains(region.clip, position)
        });
        hit.map(|region| region.id)
    }

    /// Get the smallest box around a region, in pixels. Includes parts of the
    /// region that are not visible.
    #[must_use = "getter"]
    pub fn bounds(&self, id: StableId) -> Option<Rect> {
        let region = self.stack.iter().find(|region| region.id == id)?;
        Some(region.outline.bounds())
    }

    /// Get the number of pixels for each [scene unit] of the pass.
    ///
    /// [scene unit]: expie_layout::primitive::unit::SceneUnit
    #[must_use = "getter"]
    pub const fn scale(&self) -> f64 {
        self.scale
    }

    /// Check if `position` is inside of a clip and all clips around it.
    fn clip_contains(&self, clip: Option<usize>, position: Point) -> bool {
        let clip = clip.map(|index| &self.clips[index]);
        std::iter::successors(clip, |clip| clip.parent.map(|index| &self.clips[index]))
            .all(|clip| clip.outline.contains(position))
    }
}

impl<'id> PaintStore<'id> {
    /// Compute the outlines of all pushed regions.
    ///
    /// Takes the same arguments as [`Self::render`].
    ///
    /// # Errors
    /// If a region, or a clip, depends on geometry that is not a part of
    /// `layout`.
    pub fn regions(
        &self,
        hierarchy: &Hierarchy<'id>,
        layout: &Layout<'id, f32>,
        scene_metrics: SceneMetrics,
    ) -> Result<Regions, PaintError> {
        let resolve = |node, shape: &dyn ResolveOutline<'id>, location| {
            ShapeCx::new(hierarchy, layout, scene_metrics, node)
                .and_then(|cx| shape.outline(&cx))
                .map_err(|kind| PaintError { kind, location })
        };
        let SceneMetrics {
            scene_scale: SceneScale(scale),
            ..
        } = scene_metrics;
        let mut result = Regions {
            scale: scale.into(),
            ..Regions::default()
        };
        let Regions { stack, clips, .. } = &mut result;
        // Innermost clip of each open layer.
        let mut layers = Vec::new();
        for op in &self.ops {
            let clip = layers.last().copied().flatten();
            match op {
                PaintOp::Draw { .. } => {}
                PaintOp::PushClip {
                    node,
                    shape,
                    location,
                } => {
                    let outline = resolve(*node, shape.as_ref(), location)?;
                    layers.push(Some(clips.len()));
                    clips.push(ClipOutline {
                        outline,
                        parent: clip,
                    });
                }
                PaintOp::Region {
                    node,
                    id,
                    shape,
                    location,
                } => {
                    let outline = resolve(*node, shape.as_ref(), location)?;
                    stack.push(Region {
                        id: *id,
                        outline,
                        clip,
                    });
                }
                PaintOp::PushOpacity(_) => layers.push(clip),
                PaintOp::PopLayer => {
                    layers.pop();
                }
            }
        }
        Ok(result)
    }
}
