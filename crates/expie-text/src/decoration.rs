//! Lines drawn along with text.

use expie_paint::kurbo::Rect;
use parley::{FontMetrics, GlyphRun, Line, PositionedLayoutItem};

use crate::style::PaintStyle;

/// Places [`PaintStyle::underline`] and [`PaintStyle::strikethrough`].
#[derive(Debug, Default)]
pub(crate) struct Decorations {
    /// Metrics used by the current style, along with its index.
    metrics: Option<(u16, FontMetrics)>,
}

impl Decorations {
    /// Get the decorations of a run, relative to the area of the text.
    ///
    /// They are limited to the visible part of the line, given by its start and
    /// end.
    pub(crate) fn place(
        &mut self,
        style: &PaintStyle,
        run: &GlyphRun<'_, Option<usize>>,
        [start, end]: [f32; 2],
    ) -> impl Iterator<Item = Rect> + use<> {
        // Characters missing from the font use another one, but their
        // decorations should stay in line with the rest.
        let index = run.style_index();
        let metrics = match &self.metrics {
            Some((current, metrics)) if *current == index => *metrics,
            _ => *run.run().font_metrics(),
        };
        let baseline = run.baseline();
        let left = run.offset().max(start);
        let right = (run.offset() + run.advance()).min(end);
        let line = |offset: f32, thickness: f32| {
            let top = baseline - offset;
            let [left, top, right, bottom] = [left, top, right, top + thickness].map(f64::from);
            Rect::new(left, top, right, bottom)
        };
        let underline = line(metrics.underline_offset, metrics.underline_size);
        let strikethrough = line(metrics.strikethrough_offset, metrics.strikethrough_size);
        self.metrics = Some((index, metrics));
        let visible = left < right;
        [
            (visible && style.underline).then_some(underline),
            (visible && style.strikethrough).then_some(strikethrough),
        ]
        .into_iter()
        .flatten()
    }
}

/// Get the start and end of a line, leaving out spaces where it was wrapped.
#[must_use = "computed value"]
pub(crate) fn visible_extent(line: &Line<'_, Option<usize>>, is_rtl: bool) -> [f32; 2] {
    let extents = line.items().map(|item| match item {
        PositionedLayoutItem::GlyphRun(run) => [run.offset(), run.offset() + run.advance()],
        PositionedLayoutItem::InlineBox(item) => [item.x, item.x + item.width],
    });
    let [start, end] = extents
        .reduce(|[start, _], [_, end]| [start, end])
        .unwrap_or_default();
    let hanging = line.metrics().hanging_advance;
    if is_rtl {
        [start + hanging, end]
    } else {
        [start, end - hanging]
    }
}
