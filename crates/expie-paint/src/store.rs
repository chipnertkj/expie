//! State accumulation for painting.

use expie_elab::{EffectDialect, Host, NodeId, PassCx};

use crate::{
    Shape,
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
    /// Draw a paint or begin a clip layer.
    Draw {
        /// The node under which the operation was lowered.
        node: Option<NodeId<'id>>,
        /// The paint or clip to draw.
        // PERF: Boxing costs one small allocation per paint, which is little
        // compared to solving the layout of the node it belongs to.
        draw: Box<dyn Draw<'id> + 'id>,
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

    fn with_clip<S: Shape<'id>, R>(
        &mut self,
        node: Option<NodeId<'id>>,
        clip: Clip<S>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.push_draw(node, clip);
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

    fn with_clip<S: Shape<'id>, R>(
        &mut self,
        node: Option<NodeId<'id>>,
        clip: Clip<S>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        self.store_mut().as_mut().push_draw(node, clip);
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
