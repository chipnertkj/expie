//! Size and drawing of text.

mod common;

use common::{TestHost, render};
use expie_elab::{markers, trait_prelude::*};
use expie_layout::{
    primitive::unit::{SceneMetrics, SceneScale},
    term_prelude::*,
};
use expie_paint::{peniko::color::palette::css, term_prelude::*};
use expie_text::{term::Text, term_prelude::*};

/// Get the width and height of a text.
fn measure(text: Text<'_>) -> [f64; 2] {
    measure_with(SceneMetrics::default(), text)
}

/// Get the width and height of a text using the given metrics.
fn measure_with(scene_metrics: SceneMetrics, text: Text<'_>) -> [f64; 2] {
    let Text {
        content,
        brush,
        location,
        ..
    } = text;
    let host = TestHost {
        scene_metrics,
        ..TestHost::default()
    };
    let output = render!(host, |_pass| Text {
        content,
        brush,
        location,
        marker: None,
    });
    let root = output.areas[0];
    [root.width(), root.height()]
}

#[test]
fn takes_size_of_text() {
    let [width, height] = measure(text("hello"));
    assert!(width > 0. && height >= 16.);
    let [longer, same_height] = measure(text("hello hello"));
    assert!(longer > width);
    assert_eq!(same_height, height);
    let [narrow, two_lines] = measure(text("hello\nhello"));
    assert_eq!(narrow, width);
    assert_eq!(two_lines, height * 2.);
}

#[test]
fn size_is_scaled() {
    let double = SceneMetrics {
        scene_scale: SceneScale(2.),
        ..SceneMetrics::default()
    };
    let [width, height] = measure(text("hello"));
    let [double_width, double_height] = measure_with(double, text("hello"));
    assert!(double_width > width && double_height > height);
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
    assert!(output.scene.encoding().resources.glyph_runs.is_empty());
    assert_eq!(output.areas[0].width(), 0.);
}
