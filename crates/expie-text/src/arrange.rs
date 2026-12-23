//! Deferred arrangement of text into lines.

use std::{cell::OnceCell, rc::Rc, task::Poll};

use expie_elab::NodeId;
use expie_layout::{
    AabbSlot, JobCx, LayoutJob, LayoutVar, ProtocolSlot,
    error::JobError,
    primitive::{AaOffset, AaSize, aa_offset},
};
use expie_solver::Seed;
use parley::{PositionedLayoutItem, VerticalAlign};

use crate::{
    TextEngine,
    cache::{BoxKey, Lines, ShapedText, TextKey},
    style::PaintStyle,
};

/// Width to fit the lines of a text into, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum MaxWidth {
    /// Unlimited.
    None,
    /// Width of the node, which is determined by its parent.
    Node,
    /// A fixed width.
    Fixed(f32),
}

/// A term placed within a text.
#[derive(Debug)]
pub(crate) struct InlineNode<'id> {
    /// Node of the term.
    pub(crate) node: NodeId<'id>,
    /// Position relative to the text, to be determined.
    pub(crate) offset: AaOffset<LayoutVar<'id>>,
    /// Position of the term in the text, in bytes.
    pub(crate) index: usize,
    /// Vertical position within the line.
    pub(crate) vertical_align: VerticalAlign,
}

/// Arranges a text into lines, once everything they depend on is known.
///
/// Determines the size of the text, and the position of terms within it.
#[derive(Debug)]
pub(crate) struct ArrangeJob<'id> {
    /// Node of the text.
    pub(crate) node: NodeId<'id>,
    /// The engine to shape text with.
    pub(crate) engine: TextEngine,
    /// The text to shape, without the terms within it. Taken once arranged.
    pub(crate) key: Option<TextKey>,
    /// Terms within the text.
    pub(crate) inline: Vec<InlineNode<'id>>,
    /// Width to fit the lines into.
    pub(crate) max_width: MaxWidth,
    /// Receives the lines.
    pub(crate) arranged: Rc<ArrangedText>,
}

/// Everything needed to draw a text, filled in after adding it to the scene.
#[derive(Debug, Default)]
pub(crate) struct ArrangedText {
    /// Lines to draw, known once the layout is solved.
    pub(crate) lines: OnceCell<Rc<Lines>>,
    /// Style outside of spans.
    pub(crate) style: OnceCell<PaintStyle>,
    /// Style of each span.
    pub(crate) spans: OnceCell<Vec<PaintStyle>>,
}

impl MaxWidth {
    /// Arrange a text into lines, unless they depend on an unknown width of
    /// the node.
    #[must_use = "returns the lines"]
    pub(crate) fn arrange(self, text: &ShapedText, node_width: Option<f32>) -> Option<Rc<Lines>> {
        match self {
            Self::None => Some(Rc::clone(text.unwrapped())),
            Self::Node => Some(text.wrapped(node_width?)),
            Self::Fixed(width) => Some(text.wrapped_tight(width)),
        }
    }
}

impl<'id> LayoutJob<'id> for ArrangeJob<'id> {
    fn poll(&mut self, cx: &mut JobCx<'id, '_>) -> Result<Poll<()>, JobError> {
        let Self {
            node,
            engine,
            key,
            inline,
            max_width,
            arranged,
        } = self;
        let size = LayoutVar::size_take(*node);
        let width = cx.get(size.width);
        if *max_width == MaxWidth::Node && width.is_none() {
            cx.watch_slot(*node, ProtocolSlot::Take(AabbSlot::Width));
            return Ok(Poll::Pending);
        }
        let mut boxes = Vec::with_capacity(inline.len());
        for item in &*inline {
            let Some(size) = known_size(cx, item.node) else {
                return Ok(Poll::Pending);
            };
            boxes.push(BoxKey {
                index: item.index,
                size,
                vertical_align: item.vertical_align,
            });
        }
        let Some(key) = key.take() else {
            return Ok(Poll::Ready(()));
        };
        let text = engine.shape(TextKey { boxes, ..key });
        let Some(lines) = max_width.arrange(&text, width) else {
            return Ok(Poll::Pending);
        };
        if *max_width != MaxWidth::Node {
            cx.push_seed(Seed::authorative(size.width, lines.width().ceil()))?;
        }
        cx.push_seed(Seed::authorative(size.height, lines.height().ceil()))?;
        for (id, origin) in box_origins(&lines) {
            let Some(item) = usize::try_from(id).ok().and_then(|id| inline.get(id)) else {
                continue;
            };
            for seed in item.offset.merge(origin, Seed::authorative) {
                cx.push_seed(seed)?;
            }
        }
        // The text is only arranged once, so the lines are not set yet.
        let _ = arranged.lines.set(lines);
        Ok(Poll::Ready(()))
    }
}

/// Get the size of a node, or wait until it is known.
fn known_size<'id>(cx: &mut JobCx<'id, '_>, node: NodeId<'id>) -> Option<AaSize<f32>> {
    let size = LayoutVar::size_take(node)
        .map(|var| cx.get(var))
        .transpose();
    if size.is_none() {
        cx.watch_aabb(LayoutVar::aabb_take(node));
    }
    size
}

/// Get the number and position of each box, on whole pixels to keep it sharp.
fn box_origins(lines: &Lines) -> impl Iterator<Item = (u64, AaOffset<f32>)> {
    let items = lines.lines().flat_map(|line| line.items());
    items.filter_map(|item| match item {
        PositionedLayoutItem::InlineBox(item) => {
            Some((item.id, aa_offset(item.x.round(), item.y.round())))
        }
        PositionedLayoutItem::GlyphRun(_) => None,
    })
}
