//! Deferred arrangement of text into lines.

use std::{cell::OnceCell, rc::Rc, task::Poll};

use expie_elab::NodeId;
use expie_layout::{AabbSlot, JobCx, LayoutJob, LayoutVar, ProtocolSlot, error::JobError};
use expie_solver::Seed;

use crate::{
    TextEngine,
    cache::{Lines, ShapedText, TextKey},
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

/// Arranges a text into lines, once everything they depend on is known.
///
/// Determines the size of the text.
#[derive(Debug)]
pub(crate) struct ArrangeJob<'id> {
    /// Node of the text.
    pub(crate) node: NodeId<'id>,
    /// The engine to shape text with.
    pub(crate) engine: TextEngine,
    /// The text to shape. Taken once arranged.
    pub(crate) key: Option<TextKey>,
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
    /// Style outside of spans, followed by the style of each span.
    pub(crate) styles: OnceCell<Vec<PaintStyle>>,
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
            max_width,
            arranged,
        } = self;
        let size = LayoutVar::size_take(*node);
        let width = cx.get(size.width);
        if *max_width == MaxWidth::Node && width.is_none() {
            cx.watch_slot(*node, ProtocolSlot::Take(AabbSlot::Width));
            return Ok(Poll::Pending);
        }
        let Some(key) = key.take() else {
            return Ok(Poll::Ready(()));
        };
        let text = engine.shape(key);
        let Some(lines) = max_width.arrange(&text, width) else {
            return Ok(Poll::Pending);
        };
        if *max_width != MaxWidth::Node {
            cx.push_seed(Seed::authorative(size.width, lines.width().ceil()))?;
        }
        cx.push_seed(Seed::authorative(size.height, lines.height().ceil()))?;
        // The text is only arranged once, so the lines are not set yet.
        let _ = arranged.lines.set(lines);
        Ok(Poll::Ready(()))
    }
}
