//! State accumulation for painting.

use expie_elab::{EffectDialect, Host, NodeId, PassCx};

use crate::{Shape, term::Paint, vello::Draw};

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
pub(crate) struct PaintOp<'id> {
    /// The node under which the operation was lowered.
    pub(crate) node: Option<NodeId<'id>>,
    /// The paint to draw.
    // PERF: Boxing costs one small allocation per paint, which is little
    // compared to solving the layout of the node it belongs to.
    pub(crate) paint: Box<dyn Draw<'id> + 'id>,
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
}

/// Implement [`PaintPass`] for [`PaintStore`].
impl<'id> PaintPass<'id> for PaintStore<'id> {
    fn push_paint<S: Shape<'id>>(&mut self, node: Option<NodeId<'id>>, paint: Paint<'id, S>) {
        let paint = Box::new(paint);
        self.ops.push(PaintOp { node, paint });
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
}
