//! Size and drawing of text.

mod common;

use std::cell::RefCell;

use common::{TestHost, TestOutput, render};
use expie_elab::{EffectDialect, PassCx, StableId, Term, markers, trait_prelude::*};
use expie_layout::{
    error::LayoutError,
    primitive::{
        IntoLength as _,
        unit::{SceneMetrics, SceneScale},
    },
    term_prelude::*,
};
use expie_paint::{peniko::color::palette::css, term_prelude::*};
use expie_text::{
    style::{Alignment, GenericFamily},
    term_prelude::*,
};

/// Get the width and height of a text, optionally using the given metrics.
macro_rules! measure {
    ($text:expr) => {
        measure!(SceneMetrics::default(), $text)
    };
    ($scene_metrics:expr, $text:expr) => {{
        let host = TestHost {
            scene_metrics: $scene_metrics,
            ..TestHost::default()
        };
        let root = render!(host, |_pass| $text).expect("layout").areas[0];
        [root.width(), root.height()]
    }};
}

#[test]
fn takes_size_of_text() {
    let [width, height] = measure!(text("hello"));
    assert!(width > 0. && height >= 16.);
    let [longer, same_height] = measure!(text("hello hello"));
    assert!(longer > width);
    assert_eq!(same_height, height);
    let [narrow, two_lines] = measure!(text("hello\nhello"));
    assert_eq!(narrow, width);
    assert_eq!(two_lines, height * 2.);
}

#[test]
fn style_affects_size() {
    let [width, height] = measure!(text("hello"));
    let [large_width, large_height] = measure!(text("hello").size(32));
    assert!(large_width > width && large_height > height);
    let [bold, _] = measure!(text("hello").bold());
    assert!(bold > width);
    let monospace = |content: &'static str| {
        let [width, _] = measure!(text(content).family(GenericFamily::Monospace));
        width
    };
    assert_eq!(monospace("iiii"), monospace("wwww"));
}

/// Spans take their style from the text, unless they set their own.
#[test]
fn spans_inherit_style() {
    assert_eq!(measure!(text(("hel", "lo"))), measure!(text("hello")));
    assert_eq!(
        measure!(text(("", span("hello"), "")).size(32).bold()),
        measure!(text("hello").size(32).bold())
    );
    let mixed = measure!(text(("hello ", span("hello").size(32).bold())));
    let [large_width, large_height] = measure!(text("hello").size(32).bold());
    assert_eq!(
        mixed,
        measure!(
            text([
                Some(span("hello ").size(16)),
                None,
                Some(span("hello").bold())
            ])
            .size(32)
        )
    );
    assert!(mixed[0] > large_width);
    assert_eq!(mixed[1], large_height);
}

/// Every brush is used for its own span.
#[test]
fn draws_spans_with_their_brush() {
    let output = render!(TestHost::default(), |_pass| {
        text((
            "a",
            span(("b", span("c").fill(css::GREEN), "d")).fill(css::RED),
            "e",
        ))
        .fill(css::BLUE)
    });
    let scene = output.expect("layout").scene;
    let encoding = scene.encoding();
    let [blue, red, green] =
        [css::BLUE, css::RED, css::GREEN].map(|color| color.premultiply().to_rgba8().to_u32());
    let colors = encoding.draw_data.iter().copied();
    assert_eq!(colors.collect::<Vec<_>>(), [blue, red, green, red, blue]);
}

/// Get the horizontal extent of each decoration, and check that it is on whole
/// pixels vertically.
fn decorations(output: &TestOutput) -> Vec<[f32; 2]> {
    // Rectangles are the only paths besides glyphs, made of five points each.
    let path = &output.scene.encoding().path_data;
    let coords: Vec<_> = path.iter().map(|&word| f32::from_bits(word)).collect();
    let rects = coords.as_chunks::<10>().0.iter();
    rects
        .map(|&[left, top, right, _, _, bottom, ..]| {
            assert!(top.fract() == 0. && bottom.fract() == 0. && bottom > top);
            [left, right]
        })
        .collect()
}

/// Lines are drawn only where text is visible.
#[test]
fn draws_decorations() {
    let output = render!(TestHost::default(), |_pass| {
        text(("plain ", span("under").underline().strikethrough()))
    });
    let [width, _] = measure!(text("plain "));
    let output = output.expect("layout");
    let [under, through] = decorations(&output)[..] else {
        panic!("expected two decorations");
    };
    assert_eq!(under, through);
    assert!((f64::from(under[0]) - width).abs() < 1.);

    let output = render!(TestHost::default(), |_pass| {
        frame(100, 500).child(text(WORDS).wrap().align(Alignment::End).underline())
    });
    let lines = decorations(&output.expect("layout"));
    assert!(lines.len() > 1);
    // Spaces that the lines were split at are left out.
    assert!(lines.iter().all(|[_, end]| (end - 100.).abs() < 0.1));
}

#[test]
fn spacing_affects_size() {
    let [width, height] = measure!(text("a b\nc d").line_height(2.));
    assert_eq!(height, 16. * 2. * 2.);
    let [wide_letters, _] = measure!(text("a b\nc d").letter_spacing(10));
    assert!(wide_letters >= width + 20.);
    let [wide_words, _] = measure!(text("a b\nc d").word_spacing(10));
    assert!((wide_words - width - 10.).abs() <= 1.);
    let [narrow, _] = measure!(text("a b\nc d").letter_spacing(-1));
    assert!(narrow < width);
}

/// Features are turned on or off for each span.
#[test]
fn features_affect_shape() {
    let [kerned, _] = measure!(text("AVAVAVAV"));
    let [plain, _] = measure!(text("AVAVAVAV").feature(Feature::KERNING.off()));
    assert!(plain > kerned);
    let [restored, _] =
        measure!(text(span("AVAVAVAV").feature(Feature::KERNING)).feature(Feature::KERNING.off()));
    assert_eq!(restored, kerned);
}

/// Font sizes are lengths, and only pixels ignore the scale of the scene.
#[test]
fn size_is_scaled() {
    let double = SceneMetrics {
        scene_scale: SceneScale(2.),
        ..SceneMetrics::default()
    };
    assert_eq!(
        measure!(double, text("hello")),
        measure!(text("hello").size(32))
    );
    assert_eq!(
        measure!(double, text("hello").size(16.px())),
        measure!(text("hello"))
    );
}

/// Glyphs are drawn between the paints lowered before and after them.
#[test]
fn draws_glyphs_in_order() {
    let output = render!(TestHost::default(), |pass| {
        markers!(pass; label => label_ref);
        frame(400, 100).child((
            full().fill(css::WHITE),
            Margin::uniform(10).child(text("hello").mark(label)),
            frame(1.tw(label_ref), 2).child(full().fill(css::BLUE)),
        ))
    });
    let output = output.expect("layout");
    let resources = &output.scene.encoding().resources;
    let [run] = &resources.glyph_runs[..] else {
        panic!("expected a single run");
    };
    assert_eq!(run.glyphs.len(), 5);
    assert_eq!(run.transform.translation, [10., 10.]);
    // Both of the boxes are drawn along with the text.
    assert_eq!(output.scene.encoding().draw_tags.len(), 3);
}

#[test]
fn empty_text_draws_nothing() {
    let output = render!(TestHost::default(), |_pass| text(""));
    let output = output.expect("layout");
    assert!(output.scene.encoding().resources.glyph_runs.is_empty());
    assert_eq!(output.areas[0].width(), 0.);
}

/// Text that takes several lines in a narrow parent.
const WORDS: &str = "several words that need more than one line";

/// Wrapped text fills the width of its parent and grows downwards.
#[test]
fn wraps_to_width_of_parent() {
    let [_, line_height] = measure!(text(WORDS));
    let output = render!(TestHost::default(), |_pass| {
        frame(100, 500).child(text(WORDS).wrap())
    });
    let output = output.expect("layout");
    let area = output.areas[1];
    assert_eq!(area.width(), 100.);
    assert!(area.height() >= line_height * 2.);
    // There is one run for each line.
    let lines = output.scene.encoding().resources.glyph_runs.len();
    let lines = u32::try_from(lines).expect("few lines");
    assert_eq!(area.height(), line_height * f64::from(lines));
}

/// Get the horizontal position of the first glyph in a short and a long line.
fn line_starts(alignment: Alignment, wrap: bool) -> Vec<f32> {
    let output = render!(TestHost::default(), |_pass| {
        let lines = text("i\nlonger").align(alignment);
        frame(200, 500).child(if wrap { lines.wrap() } else { lines })
    });
    let scene = output.expect("layout").scene;
    let resources = &scene.encoding().resources;
    let runs = resources.glyph_runs.iter();
    runs.map(|run| resources.glyphs[run.glyphs.start].x)
        .collect()
}

/// Lines are aligned to the parent when wrapped, and to each other otherwise.
#[test]
fn aligns_lines() {
    let unwrapped = line_starts(Alignment::End, false);
    let wrapped = line_starts(Alignment::End, true);
    let centered = line_starts(Alignment::Center, true);
    assert_eq!(unwrapped.len(), 2);
    assert!(unwrapped[0] > 0.);
    assert_eq!(unwrapped[1], 0.);
    assert!(wrapped[1] > 100.);
    assert!((wrapped[0] - wrapped[1] - unwrapped[0]).abs() < 0.1);
    assert!((centered[0] - wrapped[0] / 2.).abs() < 0.1);
}

/// Text with a maximum width is as wide as its longest line.
#[test]
fn wraps_to_maximum_width() {
    let [_, line_height] = measure!(text(WORDS));
    let [width, height] = measure!(text(WORDS).max_width(100));
    assert!(width > 50. && width <= 100.);
    assert!(height >= line_height * 2.);
    assert_eq!(measure!(text("hi").max_width(100)), measure!(text("hi")));
    // Words that are too long don't change how the others are split.
    let long = "extraordinary i i";
    assert_eq!(
        measure!(text(long).max_width(20).align(Alignment::End)),
        measure!(text(long).max_width(20))
    );
    // The longest line touches both sides, regardless of the alignment.
    let output = render!(TestHost::default(), |_pass| {
        text(WORDS).max_width(100).align(Alignment::End).underline()
    });
    let output = output.expect("layout");
    assert_eq!(output.areas[0].width(), width);
    let lines = decorations(&output);
    assert!(lines.iter().any(|[start, _]| start.abs() < 0.1));
    let end = lines[0][1];
    assert!(lines.iter().all(|line| (line[1] - end).abs() < 0.1));
}

/// Terms move the text after them, and are placed on the line.
#[test]
fn places_terms_within_text() {
    let [text_width, _] = measure!(text("a "));
    let output = render!(TestHost::default(), |_pass| {
        frame(400, 300).child(Margin::uniform(10).child(text((
            "a ",
            inline(frame(30, 50).child(full().fill(css::RED))),
            span(("b ", inline(frame(5, 5)))).bold(),
        ))))
    });
    let output = output.expect("layout");
    let [_, _, text, slot, icon, _, small] = output.areas[..] else {
        panic!("expected seven areas, got {:?}", output.areas);
    };
    assert_eq!(slot, icon);
    assert!((icon.x0 - 10. - text_width).abs() <= 1.);
    assert_eq!(icon.y0, text.y0);
    assert!(text.height() > 50. && text.width() > text_width + 35.);
    // Both terms are at the bottom of letters.
    assert_eq!(small.y1, icon.y1);
    // The box is drawn after both runs of glyphs.
    let encoding = output.scene.encoding();
    assert_eq!(encoding.resources.glyph_runs.len(), 2);
    let red = css::RED.premultiply().to_rgba8().to_u32();
    assert_eq!(encoding.draw_data.last(), Some(&red));
}

/// Lines are split around terms that don't fit.
#[test]
fn wraps_around_terms() {
    let output = render!(TestHost::default(), |_pass| {
        frame(100, 500).child(
            text((
                inline(text("nested")),
                " ",
                inline(frame(80, 10)),
                " ",
                inline(frame(80, 10)),
            ))
            .wrap(),
        )
    });
    let areas = output.expect("layout").areas;
    let [_, text, _, nested, _, first, _, second] = areas[..] else {
        panic!("expected eight areas, got {areas:?}");
    };
    assert_eq!(text.width(), 100.);
    assert_eq!([nested.x0, first.x0, second.x0], [0., 0., 0.]);
    assert!(nested.y1 <= first.y0 && first.y1 <= second.y0);
    assert!(second.y1 <= text.y1);
}

/// Terms within a text must have a size of their own.
#[test]
fn filling_a_line_is_an_error() {
    let output = render!(TestHost::default(), |_pass| text(inline(align())));
    assert!(output.is_err());
}

/// Paragraphs in a column push each other down.
#[test]
fn wrapped_height_moves_siblings() {
    let paragraph_starts = |width: i32| {
        let output = render!(TestHost::default(), |_pass| {
            frame(width, 500).child(Flex::vertical().items(|items| {
                items.fit(text(WORDS).wrap());
                items.fit(text(WORDS).wrap());
            }))
        });
        let runs = output.expect("layout").scene;
        let runs = &runs.encoding().resources.glyph_runs;
        let mut starts: Vec<_> = runs
            .iter()
            .map(|run| run.transform.translation[1])
            .collect();
        starts.dedup();
        starts
    };
    let [_, line_height] = measure!(text(WORDS));
    let wide = paragraph_starts(1000);
    assert_eq!(wide.len(), 2);
    assert_eq!(f64::from(wide[1] - wide[0]), line_height);
    let narrow = paragraph_starts(100);
    assert_eq!(narrow.len(), 2);
    assert!(f64::from(narrow[1] - narrow[0]) >= line_height * 2.);
}

/// The width of a hugging parent can't depend on text that adapts to it.
#[test]
fn wrapping_inside_of_hug_is_a_cycle() {
    let output = render!(TestHost::default(), |_pass| {
        Array::vertical().child(text(WORDS).wrap())
    });
    let Err(LayoutError::Cycle(cycle)) = output.map(|_| ()) else {
        panic!("expected cycle");
    };
    assert_eq!(cycle.child.info.expect("term info").name, "text");
    assert_eq!(cycle.axes, axes(true, false));
}

/// Term with a size that records its identity.
struct Probe<'a>(&'a RefCell<Vec<StableId>>);

impl<'id, D: EffectDialect, E> Term<'id, TestHost, D, E> for Probe<'_> {
    fn lower(self, cx: &mut PassCx<'id, '_, '_, TestHost, D, E>) {
        let Self(ids) = self;
        ids.borrow_mut().push(cx.stable_id());
        frame(10, 10).lower(cx);
    }
}

#[test]
fn hidden_items_keep_the_identity_of_other_terms() {
    let [shown, hidden] = [true, false].map(|shown| {
        let ids = RefCell::default();
        let probe = || inline(Probe(&ids));
        let host = TestHost::default();
        render!(host, |_pass| text((
            shown.then(|| ("optional", probe())),
            span((probe(), "text")),
            [probe(), probe()],
        )))
        .expect("layout");
        ids.into_inner()
    });
    assert_eq!(shown[1..], hidden);
    assert!((1..shown.len()).all(|n| !shown[n..].contains(&shown[n - 1])));
}
