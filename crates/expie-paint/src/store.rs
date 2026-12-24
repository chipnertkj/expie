//! State accumulation for painting.

use std::panic::Location;

use expie_elab::{EffectDialect, Host, NodeId, PassCx, StableId};

use crate::{
    glyphs::{GlyphPaint, Glyphs},
    image::ImagePaint,
    outline::ResolveOutline,
    shape::Shape,
    term::{Clip, Paint},
    vello::Draw,
};

/// Paints collected while lowering terms.
///
/// Meant to be a part of a host's own store, next to a [`LayoutStore`]. The
/// host solves the layout first, then passes it to [`Self::render`].
///
/// [`LayoutStore`]: expie_layout::LayoutStore
#[derive(Debug, Default)]
pub struct PaintStore<'id> {
    /// Drawing operations in the order they are applied.
    pub(crate) ops: Vec<PaintOp<'id>>,
}

/// A single drawing operation.
#[derive(Debug)]
pub(crate) enum PaintOp<'id> {
    /// Draw a paint, glyphs or an image.
    Draw {
        /// The node under which the operation was lowered.
        node: Option<NodeId<'id>>,
        /// The paint, glyphs or image to draw.
        // PERF: Boxing costs one small allocation per paint, which is little
        // compared to solving the layout of the node it belongs to.
        draw: Box<dyn Draw<'id> + 'id>,
    },
    /// Begin a layer limited to the interior of a shape.
    PushClip {
        /// The node under which the operation was lowered.
        node: Option<NodeId<'id>>,
        /// The shape to clip to.
        shape: Box<dyn ResolveOutline<'id> + 'id>,
        /// Source location of the clip.
        location: &'static Location<'static>,
    },
    /// Add one of the [`Regions`](crate::Regions).
    Region {
        /// The node under which the operation was lowered.
        node: Option<NodeId<'id>>,
        /// Identity of the region.
        id: StableId,
        /// Shape of the region.
        shape: Box<dyn ResolveOutline<'id> + 'id>,
        /// Source location of the region.
        location: &'static Location<'static>,
    },
    /// Begin a layer with the given opacity.
    PushOpacity(f32),
    /// End the most recently started layer.
    PopLayer,
}

impl<'id> PaintStore<'id> {
    /// Append a [`PaintOp::Draw`].
    fn push_draw(&mut self, node: Option<NodeId<'id>>, draw: impl Draw<'id> + 'id) {
        let draw = Box::new(draw);
        self.ops.push(PaintOp::Draw { node, draw });
    }

    /// Append a [`PaintOp::PushClip`].
    fn push_clip<S: Shape<'id>>(&mut self, node: Option<NodeId<'id>>, clip: Clip<S>) {
        let Clip {
            shape, location, ..
        } = clip;
        let shape = Box::new(shape);
        self.ops.push(PaintOp::PushClip {
            node,
            shape,
            location,
        });
    }
}

/// Implement [`AsRef<Self>`] for hosts that use this store directly.
impl AsRef<Self> for PaintStore<'_> {
    fn as_ref(&self) -> &Self {
        self
    }
}

/// Implement [`AsMut<Self>`] for [`PaintPass`] usage.
impl AsMut<Self> for PaintStore<'_> {
    fn as_mut(&mut self) -> &mut Self {
        self
    }
}

/// Extension trait for [`PassCx`] for elaborating paints.
pub trait PaintPass<'id> {
    /// Draw a paint on top of everything drawn so far.
    ///
    /// The paint uses the area of the closest layout node, starting with `node`
    /// and continuing with its ancestors.
    fn push_paint<S: Shape<'id>>(&mut self, node: Option<NodeId<'id>>, paint: Paint<'id, S>);

    /// Draw glyphs on top of everything drawn so far.
    ///
    /// The glyphs use the same area as a paint pushed with `node`.
    fn push_glyphs<G: Glyphs<'id>>(&mut self, node: Option<NodeId<'id>>, glyphs: GlyphPaint<G>);

    /// Draw an image on top of everything drawn so far.
    ///
    /// The image uses the same area as a paint pushed with `node`.
    fn push_image(&mut self, node: Option<NodeId<'id>>, image: ImagePaint);

    /// Add a region on top of everything drawn so far, without drawing it.
    ///
    /// The shape uses the same area as a paint pushed with `node`. The region
    /// can be found using [`PaintStore::regions`].
    fn push_region<S: Shape<'id>>(
        &mut self,
        node: Option<NodeId<'id>>,
        id: StableId,
        shape: S,
        location: &'static Location<'static>,
    );

    /// Clip everything drawn inside of `f`.
    ///
    /// The shape of the clip uses the same area as a paint pushed with `node`.
    fn with_clip<S: Shape<'id>, R>(
        &mut self,
        node: Option<NodeId<'id>>,
        clip: Clip<S>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R;

    /// Blend everything drawn inside of `f` as a single image with opacity
    /// `alpha`.
    fn with_opacity<R>(&mut self, alpha: f32, f: impl FnOnce(&mut Self) -> R) -> R;
}

/// Implement [`PaintPass`] for [`PaintStore`].
impl<'id> PaintPass<'id> for PaintStore<'id> {
    fn push_paint<S: Shape<'id>>(&mut self, node: Option<NodeId<'id>>, paint: Paint<'id, S>) {
        self.push_draw(node, paint);
    }

    fn push_glyphs<G: Glyphs<'id>>(&mut self, node: Option<NodeId<'id>>, glyphs: GlyphPaint<G>) {
        self.push_draw(node, glyphs);
    }

    fn push_image(&mut self, node: Option<NodeId<'id>>, image: ImagePaint) {
        self.push_draw(node, image);
    }

    fn push_region<S: Shape<'id>>(
        &mut self,
        node: Option<NodeId<'id>>,
        id: StableId,
        shape: S,
        location: &'static Location<'static>,
    ) {
        let shape = Box::new(shape);
        self.ops.push(PaintOp::Region {
            node,
            id,
            shape,
            location,
        });
    }

    fn with_clip<S: Shape<'id>, R>(
        &mut self,
        node: Option<NodeId<'id>>,
        clip: Clip<S>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.push_clip(node, clip);
        let result = f(self);
        self.ops.push(PaintOp::PopLayer);
        result
    }

    fn with_opacity<R>(&mut self, alpha: f32, f: impl FnOnce(&mut Self) -> R) -> R {
        self.ops.push(PaintOp::PushOpacity(alpha));
        let result = f(self);
        self.ops.push(PaintOp::PopLayer);
        result
    }
}

/// Forward [`PaintPass`] calls to the contained [`PaintStore`].
impl<'id, H, D, E> PaintPass<'id> for PassCx<'id, '_, '_, H, D, E>
where
    H: Host,
    D: EffectDialect,
    <H as Host>::Store<'id>: AsMut<PaintStore<'id>>,
{
    fn push_paint<S: Shape<'id>>(&mut self, node: Option<NodeId<'id>>, paint: Paint<'id, S>) {
        self.store_mut().as_mut().push_paint(node, paint);
    }

    fn push_glyphs<G: Glyphs<'id>>(&mut self, node: Option<NodeId<'id>>, glyphs: GlyphPaint<G>) {
        self.store_mut().as_mut().push_glyphs(node, glyphs);
    }

    fn push_image(&mut self, node: Option<NodeId<'id>>, image: ImagePaint) {
        self.store_mut().as_mut().push_image(node, image);
    }

    fn push_region<S: Shape<'id>>(
        &mut self,
        node: Option<NodeId<'id>>,
        id: StableId,
        shape: S,
        location: &'static Location<'static>,
    ) {
        let store = self.store_mut().as_mut();
        store.push_region(node, id, shape, location);
    }

    fn with_clip<S: Shape<'id>, R>(
        &mut self,
        node: Option<NodeId<'id>>,
        clip: Clip<S>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.store_mut().as_mut().push_clip(node, clip);
        let result = f(self);
        self.store_mut().as_mut().ops.push(PaintOp::PopLayer);
        result
    }

    fn with_opacity<R>(&mut self, alpha: f32, f: impl FnOnce(&mut Self) -> R) -> R {
        let ops = &mut self.store_mut().as_mut().ops;
        ops.push(PaintOp::PushOpacity(alpha));
        let result = f(self);
        self.store_mut().as_mut().ops.push(PaintOp::PopLayer);
        result
    }
}
